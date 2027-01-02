use calamine::{open_workbook, Reader, Xlsx};
use chrono::NaiveDate;
use skulli_core::academics::{
    get_gradebook_assessments, get_gradebook_term_marks, get_report_card, save_assessments,
    save_gradebook_marks, save_report_comment, setup_term_assessments, AssessmentEditItem,
    SaveAssessmentsInput, SaveMarkEntry, SaveMarksInput, SaveReportCommentInput,
};
use skulli_core::auth::{bootstrap_admin, save_user, Role, SaveUserInput};
use skulli_core::db::Database;
use skulli_core::exports::{
    export_gradebook_assessments, export_gradebook_term_marks, export_report_cards_summary,
    ExportFormat,
};
use skulli_core::importer::{import_xlsm, ImportOptions};
use skulli_core::pdf::{export_class_report_cards_pdf, export_report_card_pdf};
use std::path::PathBuf;

fn workbook_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join("School_Management.xlsm")
}

fn setup_db() -> (Database, skulli_core::auth::UserDto, NaiveDate, i64, i64, i64) {
    let mut db = Database::open_in_memory().unwrap();
    let admin = bootstrap_admin(db.conn_mut(), "admin", "Principal", "Secret1234").unwrap();
    import_xlsm(
        db.conn_mut(),
        Some(admin.id),
        &workbook_path(),
        ImportOptions {
            as_demo_mode: true,
            pictures_folder: None,
        },
    )
    .unwrap();
    let today = NaiveDate::from_ymd_opt(2026, 11, 4).unwrap();
    let class_id: i64 = db
        .conn()
        .query_row("SELECT id FROM class WHERE code = '6B'", [], |r| r.get(0))
        .unwrap();
    let term3_id: i64 = db
        .conn()
        .query_row("SELECT id FROM term WHERE name = 'Term 3'", [], |r| r.get(0))
        .unwrap();
    let maths_id: i64 = db
        .conn()
        .query_row("SELECT id FROM subject WHERE name = 'Maths'", [], |r| r.get(0))
        .unwrap();
    (db, admin, today, class_id, term3_id, maths_id)
}

#[test]
fn test_gradebook_marks_validation_and_assessment_soft_archive() {
    let (mut db, admin, today, class_id, term3_id, maths_id) = setup_db();

    let tm = get_gradebook_term_marks(db.conn(), &admin, today, class_id, term3_id).unwrap();
    assert_eq!(tm.rows.len(), 20);
    assert_eq!(tm.prev_term_name.as_deref(), Some("Term 2"));
    assert!(tm.class_term_average.is_some());

    let av = get_gradebook_assessments(db.conn(), &admin, today, class_id, term3_id, maths_id).unwrap();
    assert_eq!(av.assessments.len(), 4);
    assert!((av.weight_total - 100.0).abs() < 0.001);
    assert!(!av.weight_warning);

    let aid = av.assessments[0].id;
    let lid = av.rows[0].learner_id;

    // Out-of-range marks rejected
    assert!(save_gradebook_marks(
        db.conn_mut(),
        &admin,
        today,
        SaveMarksInput {
            class_id,
            term_id: term3_id,
            subject_id: maths_id,
            entries: vec![SaveMarkEntry {
                assessment_id: aid,
                learner_id: lid,
                score: Some(150.0),
            }],
        }
    )
    .is_err());

    // Valid mark update succeeds
    let updated = save_gradebook_marks(
        db.conn_mut(),
        &admin,
        today,
        SaveMarksInput {
            class_id,
            term_id: term3_id,
            subject_id: maths_id,
            entries: vec![SaveMarkEntry {
                assessment_id: aid,
                learner_id: lid,
                score: Some(95.0),
            }],
        },
    )
    .unwrap();
    assert_eq!(updated.rows[0].scores[0], Some(95.0));

    // Grade-wide assessment save + soft-archiving removed assessment
    let res = save_assessments(
        db.conn_mut(),
        &admin,
        today,
        SaveAssessmentsInput {
            class_id,
            term_id: term3_id,
            subject_id: maths_id,
            apply_to_grade: true,
            items: av.assessments[..3]
                .iter()
                .map(|a| AssessmentEditItem {
                    id: Some(a.id),
                    original_name: Some(a.name.clone()),
                    name: a.name.clone(),
                    weight: a.weight,
                    out_of: a.out_of,
                    assessment_date: a.assessment_date.clone(),
                })
                .collect(),
        },
    )
    .unwrap();
    assert_eq!(res.classes_updated, 2); // 6A & 6B
    assert_eq!(res.archived_count, 2);
    assert!(res.weight_warning); // weights now 50 != 100

    // Marks of archived assessment are still preserved in DB
    let preserved_marks: i64 = db
        .conn()
        .query_row(
            "SELECT COUNT(*) FROM mark WHERE assessment_id = ?1",
            [av.assessments[3].id],
            |r| r.get(0),
        )
        .unwrap();
    assert!(preserved_marks > 0);
}

#[test]
fn test_setup_term_and_report_card_pdf_and_exports() {
    let (mut db, admin, today, class_id, term3_id, maths_id) = setup_db();

    // Term 1 has 0 assessments -> setup creates default assessments for 14 classes * 8 subjects * 4 types = 448
    let term1_id: i64 = db
        .conn()
        .query_row("SELECT id FROM term WHERE name = 'Term 1'", [], |r| r.get(0))
        .unwrap();
    let created = setup_term_assessments(db.conn_mut(), &admin, term1_id).unwrap();
    assert_eq!(created, 448);
    // Re-running does not duplicate
    assert_eq!(setup_term_assessments(db.conn_mut(), &admin, term1_id).unwrap(), 0);

    // Report card & comments
    let lid: i64 = db
        .conn()
        .query_row(
            "SELECT e.learner_id FROM enrolment e WHERE e.class_id = ?1 LIMIT 1",
            [class_id],
            |r| r.get(0),
        )
        .unwrap();
    save_report_comment(
        db.conn_mut(),
        &admin,
        SaveReportCommentInput {
            learner_id: lid,
            term_id: term3_id,
            teacher_comment: "Great progress this term.".into(),
            principal_comment: "Well done!".into(),
        },
    )
    .unwrap();
    let rc = get_report_card(db.conn(), &admin, today, lid, term3_id).unwrap();
    assert_eq!(rc.teacher_comment, "Great progress this term.");
    assert_eq!(rc.principal_comment, "Well done!");
    assert!(rc.demo_mode);

    let tmp = std::env::temp_dir().join("skulli_phase4_test");
    std::fs::create_dir_all(&tmp).unwrap();

    // Single PDF
    let pdf_path = tmp.join("sample_rc.pdf");
    export_report_card_pdf(db.conn(), &admin, today, lid, term3_id, &pdf_path).unwrap();
    let bytes = std::fs::read(&pdf_path).unwrap();
    assert!(bytes.starts_with(b"%PDF-"), "Generated file must be a valid PDF");

    // Class PDFs
    let class_dir = tmp.join("class_6b");
    let paths = export_class_report_cards_pdf(db.conn(), &admin, today, class_id, term3_id, &class_dir).unwrap();
    assert_eq!(paths.len(), 20);

    // CSV & XLSX exports for Gradebook Term Marks, Assessments, Report Cards Summary
    let tm_csv = tmp.join("gb_tm.csv");
    assert_eq!(export_gradebook_term_marks(db.conn(), &admin, today, class_id, term3_id, &tm_csv, ExportFormat::Csv).unwrap(), 21);
    let tm_xlsx = tmp.join("gb_tm.xlsx");
    assert_eq!(export_gradebook_term_marks(db.conn(), &admin, today, class_id, term3_id, &tm_xlsx, ExportFormat::Xlsx).unwrap(), 21);
    let mut wb: Xlsx<_> = open_workbook(&tm_xlsx).unwrap();
    assert_eq!(wb.worksheet_range("6B Term 3").unwrap().height(), 22);

    let as_csv = tmp.join("gb_as.csv");
    assert_eq!(export_gradebook_assessments(db.conn(), &admin, today, class_id, term3_id, maths_id, &as_csv, ExportFormat::Csv).unwrap(), 20);
    let as_xlsx = tmp.join("gb_as.xlsx");
    assert_eq!(export_gradebook_assessments(db.conn(), &admin, today, class_id, term3_id, maths_id, &as_xlsx, ExportFormat::Xlsx).unwrap(), 20);

    let rc_csv = tmp.join("rc_sum.csv");
    assert_eq!(export_report_cards_summary(db.conn(), &admin, today, class_id, term3_id, &rc_csv, ExportFormat::Csv).unwrap(), 20);
    let rc_xlsx = tmp.join("rc_sum.xlsx");
    assert_eq!(export_report_cards_summary(db.conn(), &admin, today, class_id, term3_id, &rc_xlsx, ExportFormat::Xlsx).unwrap(), 20);
}

#[test]
fn test_teacher_rbac_gradebook() {
    let (mut db, admin, today, class_id, term3_id, _maths_id) = setup_db();
    let other_class_id: i64 = db
        .conn()
        .query_row("SELECT id FROM class WHERE id != ?1 LIMIT 1", [class_id], |r| r.get(0))
        .unwrap();
    let t_id: i64 = db
        .conn()
        .query_row("SELECT class_teacher_id FROM class WHERE id = ?1", [class_id], |r| r.get(0))
        .unwrap();
    let teacher = save_user(
        db.conn_mut(),
        &admin,
        SaveUserInput {
            id: None,
            username: "sam".into(),
            display_name: "Mr. Samuel".into(),
            role: Role::Teacher,
            teacher_id: Some(t_id),
            password: Some("TeacherPass1!".into()),
            active: Some(true),
        },
    )
    .unwrap();
    assert!(get_gradebook_term_marks(db.conn(), &teacher, today, class_id, term3_id).is_ok());
    assert!(get_gradebook_term_marks(db.conn(), &teacher, today, other_class_id, term3_id).is_err());
    assert!(setup_term_assessments(db.conn_mut(), &teacher, term3_id).is_err());
}
