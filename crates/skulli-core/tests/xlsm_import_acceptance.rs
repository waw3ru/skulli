use chrono::NaiveDate;
use skulli_core::auth::bootstrap_admin;
use skulli_core::db::Database;
use skulli_core::engine::compute_term_summary;
use skulli_core::importer::{clear_sample_data, import_xlsm, preview_xlsm, ImportOptions};
use skulli_core::settings::get_setting;
use std::path::PathBuf;

fn workbook_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join("School_Management.xlsm")
}

#[test]
fn test_xlsm_import_meets_all_acceptance_checks() {
    let path = workbook_path();
    assert!(path.exists(), "Expected workbook at {}", path.display());

    let preview = preview_xlsm(&path).expect("preview_xlsm failed");
    assert_eq!(preview.learners, 280);
    assert_eq!(preview.classes, 14);
    assert_eq!(preview.teachers, 18);

    let mut db = Database::open_in_memory().expect("open_in_memory failed");
    let admin = bootstrap_admin(db.conn_mut(), "admin", "Admin", "Secret1234").unwrap();

    let report = import_xlsm(
        db.conn_mut(),
        Some(admin.id),
        &path,
        ImportOptions {
            as_demo_mode: true,
            pictures_folder: None,
        },
    )
    .expect("import_xlsm failed");

    assert!(
        report.rejected_rows.is_empty(),
        "Unexpected rejected rows: {:?}",
        report.rejected_rows
    );
    assert_eq!(report.learners, 280);
    assert_eq!(report.classes, 14);
    assert_eq!(report.teachers, 18);
    assert_eq!(report.registers, 600);
    assert_eq!(report.attendance_marks, 670);
    assert_eq!(report.assessments, 560);
    assert_eq!(report.marks, 11_200);
    assert_eq!(report.payments, 418);
    assert_eq!(report.payment_plans, 9);
    assert_eq!(report.demo_mode, true);
    assert_eq!(report.demo_today.as_deref(), Some("2026-11-04"));

    // Resolve Term 3 ID
    let term3_id: i64 = db
        .conn()
        .query_row("SELECT id FROM term WHERE name = 'Term 3'", [], |r| r.get(0))
        .expect("Term 3 not found");

    let today = NaiveDate::from_ymd_opt(2026, 11, 4).unwrap();
    let summary = compute_term_summary(db.conn(), term3_id, today).expect("compute_term_summary failed");

    assert_eq!(summary.active_learners, 280);
    assert_eq!(summary.total_classes, 14);
    assert_eq!(summary.billed_minor, 146_475 * 100, "Billed mismatch");
    assert_eq!(summary.paid_minor, 135_450 * 100, "Paid mismatch");
    assert_eq!(summary.balance_minor, 11_025 * 100, "Balance mismatch");
    assert_eq!(summary.overdue_learners, 29, "Overdue learner count mismatch");
    assert_eq!(summary.overdue_minor, 8_655 * 100, "Overdue amount mismatch");
    assert_eq!(summary.at_risk_count, 6, "At risk mismatch");
    assert_eq!(summary.watch_list_count, 36, "Watch list mismatch");
    assert_eq!(summary.registers_taken_today, 12, "Registers taken today mismatch");
    assert_eq!(summary.registers_not_taken_today, 2, "Registers not taken today mismatch");
    assert_eq!(summary.present_today, 228, "Present today mismatch");
    assert_eq!(summary.enrolled_today, 241, "Enrolled today mismatch");

    // Verify clear_sample_data removes records while keeping Admin settings/lists & disabling demo mode
    clear_sample_data(db.conn_mut(), &admin).expect("clear_sample_data failed");
    let remaining_learners: i64 = db
        .conn()
        .query_row("SELECT COUNT(*) FROM learner", [], |r| r.get(0))
        .unwrap();
    assert_eq!(remaining_learners, 0);
    assert_eq!(
        get_setting(db.conn(), "demo_mode").unwrap().as_deref(),
        Some("false")
    );
    let subjects_kept: i64 = db
        .conn()
        .query_row("SELECT COUNT(*) FROM subject", [], |r| r.get(0))
        .unwrap();
    assert!(subjects_kept > 0, "Admin subjects should remain after clearing sample data");
}
