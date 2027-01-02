use calamine::{open_workbook, Reader, Xlsx};
use chrono::NaiveDate;
use skulli_core::auth::{bootstrap_admin, save_user, Role, SaveUserInput};
use skulli_core::calendar::{get_calendar_month, save_holiday, SaveHolidayInput};
use skulli_core::db::Database;
use skulli_core::exports::{export_learners, ExportFormat};
use skulli_core::importer::{import_xlsm, ImportOptions};
use skulli_core::people::{
    archive_class, archive_learner, close_payment_plan, get_class_detail, get_learner_detail,
    get_learner_term_glance, list_classes, list_learners, save_class, save_learner,
    save_payment_plan, save_teacher, LearnerFilter, SaveClassInput, SaveLearnerInput,
    SavePaymentPlanInput, SaveTeacherInput, SubjectAssignmentInput,
};
use std::path::PathBuf;

fn workbook_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join("School_Management.xlsm")
}

fn setup_imported_db() -> (Database, skulli_core::auth::UserDto, NaiveDate) {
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
    (db, admin, today)
}

#[test]
fn test_learner_crud_transfer_archive_and_plan() {
    let (mut db, admin, today) = setup_imported_db();
    let classes = list_classes(db.conn(), &admin, today, None, false).unwrap();
    let c1 = classes[0].id;
    let c2 = classes[1].id;

    // Create learner
    let new_id = save_learner(
        db.conn_mut(),
        &admin,
        today,
        SaveLearnerInput {
            id: None,
            learner_no: "S-NEW-01".into(),
            first_name: "Zuri".into(),
            last_name: "K.".into(),
            class_id: c1,
            dob: Some("2020-05-10".into()),
            gender: "F".into(),
            status: "Active".into(),
            enrolment_date: Some("2026-09-07".into()),
            medical_note: "None".into(),
            notes: "".into(),
            guardian_name: "Amara K.".into(),
            guardian_relationship: "Mother".into(),
            guardian_phone: "555-9999".into(),
            guardian_email: "amara@test.example".into(),
            guardian_address: "10 Test Rd".into(),
            optional_fee_ids: vec![],
        },
    )
    .unwrap();

    let detail = get_learner_detail(db.conn(), &admin, today, new_id).unwrap();
    assert_eq!(detail.class_id, Some(c1));
    assert_eq!(detail.guardian_name, "Amara K.");

    // Transfer to class c2 on a later date
    let transfer_day = NaiveDate::from_ymd_opt(2026, 11, 5).unwrap();
    save_learner(
        db.conn_mut(),
        &admin,
        transfer_day,
        SaveLearnerInput {
            id: Some(new_id),
            learner_no: "S-NEW-01".into(),
            first_name: "Zuri".into(),
            last_name: "K.".into(),
            class_id: c2,
            dob: Some("2020-05-10".into()),
            gender: "F".into(),
            status: "Active".into(),
            enrolment_date: Some("2026-09-07".into()),
            medical_note: "None".into(),
            notes: "Transferred".into(),
            guardian_name: "Amara K.".into(),
            guardian_relationship: "Mother".into(),
            guardian_phone: "555-9999".into(),
            guardian_email: "amara@test.example".into(),
            guardian_address: "10 Test Rd".into(),
            optional_fee_ids: vec![],
        },
    )
    .unwrap();

    let enrol_rows: i64 = db
        .conn()
        .query_row(
            "SELECT COUNT(*) FROM enrolment WHERE learner_id = ?1",
            [new_id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(enrol_rows, 2, "Transfer should preserve previous enrolment row");

    // Payment plan create & close
    let term3_id: i64 = db
        .conn()
        .query_row("SELECT id FROM term WHERE name = 'Term 3'", [], |r| r.get(0))
        .unwrap();
    let plan_id = save_payment_plan(
        db.conn_mut(),
        &admin,
        SavePaymentPlanInput {
            id: None,
            learner_id: new_id,
            term_id: term3_id,
            agreed_on: "2026-11-05".into(),
            instalment_minor: 15000,
            next_due_date: "2026-11-20".into(),
            note: "Two instalments".into(),
        },
    )
    .unwrap();
    close_payment_plan(db.conn_mut(), &admin, plan_id).unwrap();
    let after_plan = get_learner_detail(db.conn(), &admin, transfer_day, new_id).unwrap();
    assert_eq!(after_plan.payment_plans.len(), 1);
    assert!(!after_plan.payment_plans[0].active);

    // Archive learner (never hard-deleted)
    archive_learner(db.conn_mut(), &admin, transfer_day, new_id, Some("Moved away".into())).unwrap();
    let active_list = list_learners(
        db.conn(),
        &admin,
        transfer_day,
        LearnerFilter {
            search: Some("S-NEW-01".into()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(active_list.is_empty());
    let still_exists: i64 = db
        .conn()
        .query_row("SELECT COUNT(*) FROM learner WHERE id = ?1", [new_id], |r| r.get(0))
        .unwrap();
    assert_eq!(still_exists, 1);
}

#[test]
fn test_teacher_rbac_isolation_and_class_archive_guard() {
    let (mut db, admin, today) = setup_imported_db();
    let classes = list_classes(db.conn(), &admin, today, None, false).unwrap();
    let first_class = &classes[0];
    let teacher_id = first_class.class_teacher_id.unwrap();

    // Archive guard: cannot archive class with active learners
    assert!(archive_class(db.conn_mut(), &admin, first_class.id).is_err());

    // Create a Teacher user linked to the first class teacher
    let teacher_user = save_user(
        db.conn_mut(),
        &admin,
        SaveUserInput {
            id: None,
            username: "grace".into(),
            display_name: "Ms. Grace".into(),
            role: Role::Teacher,
            teacher_id: Some(teacher_id),
            password: Some("TeacherPass1!".into()),
            active: Some(true),
        },
    )
    .unwrap();

    // Teacher sees only their own class(es) and learners
    let t_classes = list_classes(db.conn(), &teacher_user, today, None, false).unwrap();
    assert_eq!(t_classes.len(), 1);
    assert_eq!(t_classes[0].id, first_class.id);

    let t_learners = list_learners(db.conn(), &teacher_user, today, LearnerFilter::default()).unwrap();
    assert_eq!(t_learners.len(), 20);

    // Teacher blocked from seeing another class detail
    assert!(get_class_detail(db.conn(), &teacher_user, today, classes[1].id).is_err());

    // Specialist assignment grants access to a second class
    let subj_id: i64 = db
        .conn()
        .query_row("SELECT id FROM subject LIMIT 1", [], |r| r.get(0))
        .unwrap();
    save_teacher(
        db.conn_mut(),
        &admin,
        SaveTeacherInput {
            id: Some(teacher_id),
            name: first_class.teacher_name.clone(),
            phone: "555-0140".into(),
            email: "grace@valley.example".into(),
            subjects_text: "Class teacher".into(),
            notes: "".into(),
            subject_assignments: vec![SubjectAssignmentInput {
                class_id: classes[1].id,
                subject_id: subj_id,
            }],
        },
    )
    .unwrap();
    let t_classes_after = list_classes(db.conn(), &teacher_user, today, None, false).unwrap();
    assert_eq!(t_classes_after.len(), 2);

    // Teacher cannot create a new class
    assert!(save_class(
        db.conn_mut(),
        &teacher_user,
        SaveClassInput {
            id: None,
            code: "9Z".into(),
            grade_id: first_class.grade_id,
            stream: "Z".into(),
            class_teacher_id: None,
            room: "Room 99".into(),
            notes: "".into(),
        }
    )
    .is_err());
}

#[test]
fn test_learner_term_glance_and_calendar_month() {
    let (mut db, admin, today) = setup_imported_db();

    // Term at a glance for first learner
    let first_learner_id: i64 = db
        .conn()
        .query_row("SELECT id FROM learner ORDER BY id ASC LIMIT 1", [], |r| r.get(0))
        .unwrap();
    let glance = get_learner_term_glance(db.conn(), &admin, today, first_learner_id).unwrap();
    assert_eq!(glance.term_name, "Term 3");
    assert!(!glance.subject_bars.is_empty());
    assert!(!glance.last_10_days.is_empty());
    assert!(glance.use_fees);

    // Calendar November 2026
    let nov = get_calendar_month(db.conn(), today, 2026, 11, None).unwrap();
    assert_eq!(nov.cells.len(), 42);
    assert!(nov.holidays_in_month >= 2); // Founders' Day + Staff training day
    assert!(nov
        .month_events
        .iter()
        .any(|e| e.label == "Send 29 fee reminders" && e.date == "2026-11-06"));
    assert!(nov
        .month_events
        .iter()
        .any(|e| e.label == "Founders' Day" && e.kind == "holiday"));

    // Adding a holiday reduces school days count
    let before_days = nov.school_days_in_month;
    save_holiday(
        db.conn_mut(),
        &admin,
        SaveHolidayInput {
            id: None,
            academic_year_id: nov.academic_year_id,
            name: "Extra Day Off".into(),
            holiday_type: "School closure".into(),
            date: "2026-11-12".into(),
        },
    )
    .unwrap();
    let nov2 = get_calendar_month(db.conn(), today, 2026, 11, None).unwrap();
    assert_eq!(nov2.school_days_in_month, before_days - 1);
}

#[test]
fn test_exports_csv_and_xlsx() {
    let (db, admin, today) = setup_imported_db();
    let tmp = std::env::temp_dir().join("skulli_phase2_export_test");
    std::fs::create_dir_all(&tmp).unwrap();

    let csv_path = tmp.join("learners.csv");
    let count_csv = export_learners(db.conn(), &admin, today, &csv_path, ExportFormat::Csv, None).unwrap();
    assert_eq!(count_csv, 280);
    let csv_text = std::fs::read_to_string(&csv_path).unwrap();
    assert_eq!(csv_text.lines().count(), 281); // header + 280 rows

    let xlsx_path = tmp.join("learners.xlsx");
    let count_xlsx = export_learners(db.conn(), &admin, today, &xlsx_path, ExportFormat::Xlsx, None).unwrap();
    assert_eq!(count_xlsx, 280);

    let mut wb: Xlsx<_> = open_workbook(&xlsx_path).expect("failed to re-open exported xlsx");
    let range = wb.worksheet_range("Learners").expect("missing Learners sheet");
    assert_eq!(range.height(), 281);
}
