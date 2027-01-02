use calamine::{open_workbook, Reader, Xlsx};
use chrono::{FixedOffset, NaiveDate, TimeZone};
use skulli_core::auth::bootstrap_admin;
use skulli_core::db::Database;
use skulli_core::exports::{export_audit_log, ExportFormat};
use skulli_core::importer::{import_xlsm, ImportOptions};
use skulli_core::ops::{
    create_backup, list_backups, query_audit_log, restore_backup_file, verify_backup, AuditFilter,
};
use skulli_core::scheduler::{
    cron_matches, list_cron_jobs, list_cron_runs, next_run_after, run_cron_job_now,
    update_cron_job, validate_cron_expr, CommsSecretsOwned, UpdateCronJobInput,
};
use skulli_core::yearend::{
    execute_year_end, preview_year_end, ExecuteYearEndInput, LearnerRolloverDecision,
};
use std::path::{Path, PathBuf};

fn xlsm_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../School_Management.xlsm")
        .canonicalize()
        .expect("School_Management.xlsm should exist")
}

#[test]
fn cron_expression_parser_and_matcher() {
    let eat = FixedOffset::east_opt(3 * 3600).unwrap();
    let fri_1800 = eat.with_ymd_and_hms(2026, 11, 6, 18, 0, 0).unwrap();
    let sat_1800 = eat.with_ymd_and_hms(2026, 11, 7, 18, 0, 0).unwrap();

    let sched = validate_cron_expr("0 18 * * 1-5").expect("valid weekday cron");
    assert!(cron_matches(&sched, fri_1800));
    assert!(!cron_matches(&sched, sat_1800));

    let every30 = validate_cron_expr("*/30 * * * *").expect("valid step cron");
    assert!(cron_matches(&every30, eat.with_ymd_and_hms(2026, 11, 6, 10, 0, 0).unwrap()));
    assert!(cron_matches(&every30, eat.with_ymd_and_hms(2026, 11, 6, 10, 30, 0).unwrap()));
    assert!(!cron_matches(&every30, eat.with_ymd_and_hms(2026, 11, 6, 10, 15, 0).unwrap()));

    assert!(validate_cron_expr("invalid").is_err());
    assert!(validate_cron_expr("60 12 * * *").is_err());
    assert!(next_run_after("0 18 * * 1-5", fri_1800).is_some());
}

#[test]
fn backups_restore_cron_jobs_audit_and_yearend() {
    let tmp = std::env::temp_dir().join("skulli_phase7_test");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let db_path = tmp.join("skulli.db");
    let today = NaiveDate::from_ymd_opt(2026, 11, 4).unwrap();

    let mut db = Database::open(&db_path).expect("open file db");
    let admin = bootstrap_admin(db.conn_mut(), "admin", "Admin User", "Password123!")
        .expect("bootstrap admin");
    import_xlsm(
        db.conn_mut(),
        Some(admin.id),
        &xlsm_path(),
        ImportOptions {
            as_demo_mode: true,
            pictures_folder: None,
        },
    )
    .expect("import xlsm");

    // 1. All 6 seeded cron jobs exist
    let jobs = list_cron_jobs(db.conn(), &admin).expect("list cron jobs");
    assert_eq!(jobs.len(), 6);

    let updated = update_cron_job(
        db.conn(),
        &admin,
        UpdateCronJobInput {
            job_key: "fee_reminders".into(),
            cron_expr: "30 8 * * 1".into(),
            enabled: true,
            channel: "sms".into(),
            auto_dispatch: false,
        },
    )
    .expect("update cron job");
    assert!(updated.enabled);
    assert_eq!(updated.cron_expr, "30 8 * * 1");

    // 2. Run backup, payment plan check, and fee reminders jobs
    let secrets = CommsSecretsOwned::default();
    let b_run = run_cron_job_now(db.conn(), Some(&admin), today, &tmp, "daily_backup", &secrets)
        .expect("run daily_backup");
    assert_eq!(b_run.status, "ok");

    let p_run = run_cron_job_now(db.conn(), Some(&admin), today, &tmp, "payment_plan_check", &secrets)
        .expect("run payment_plan_check");
    assert_eq!(p_run.status, "ok");

    let f_run = run_cron_job_now(db.conn(), Some(&admin), today, &tmp, "fee_reminders", &secrets)
        .expect("run fee_reminders");
    assert_eq!(f_run.status, "ok");

    let runs = list_cron_runs(db.conn(), &admin, None, Some(20)).expect("list runs");
    assert_eq!(runs.len(), 3);

    // 3. Explicit backup + verify + mutate + restore
    let backup = create_backup(db.conn(), Some(&admin), &tmp, None).expect("create backup");
    let check = verify_backup(Path::new(&backup.path)).expect("verify backup");
    assert!(check.integrity_ok);
    assert_eq!(check.learner_count, 280);
    assert_eq!(check.payment_count, 418);
    assert!(!list_backups(&tmp).unwrap().is_empty());

    // Audit log query + CSV/XLSX export
    let entries = query_audit_log(db.conn(), &admin, AuditFilter::default()).expect("audit log");
    assert!(!entries.is_empty());
    let csv_p = tmp.join("audit.csv");
    let xlsx_p = tmp.join("audit.xlsx");
    let c_n = export_audit_log(db.conn(), &admin, AuditFilter::default(), &csv_p, ExportFormat::Csv)
        .expect("audit csv");
    let x_n = export_audit_log(db.conn(), &admin, AuditFilter::default(), &xlsx_p, ExportFormat::Xlsx)
        .expect("audit xlsx");
    assert_eq!(c_n, x_n);
    let wb: Xlsx<_> = open_workbook(&xlsx_p).expect("open xlsx");
    assert_eq!(wb.sheet_names().len(), 1);

    // 4. Year-end wizard preview & execute (override first learner to 'retain')
    let preview = preview_year_end(db.conn(), &admin, None).expect("year-end preview");
    assert_eq!(preview.learner_count, 280);
    let retain_id = preview.learners[0].learner_id;
    let report = execute_year_end(
        db.conn_mut(),
        &admin,
        ExecuteYearEndInput {
            source_year_id: preview.source_year_id,
            new_year_name: "2027".into(),
            new_start_date: "2027-01-01".into(),
            new_end_date: "2027-12-31".into(),
            term1_name: "Term 1".into(),
            term1_start: "2027-01-12".into(),
            term1_end: "2027-04-03".into(),
            term1_fees_due: Some("2027-02-05".into()),
            decisions: vec![LearnerRolloverDecision {
                learner_id: retain_id,
                action: "retain".into(),
            }],
        },
    )
    .expect("execute year-end");
    assert_eq!(report.retained, 1);
    assert_eq!(report.promoted + report.retained + report.graduated, 280);

    // Historical payments preserved across rollover
    let payment_cnt_after: i64 = db
        .conn()
        .query_row("SELECT COUNT(*) FROM payment", [], |r| r.get(0))
        .unwrap();
    assert_eq!(payment_cnt_after, 418);

    // Restore backup file and confirm old academic year is restored
    drop(db);
    let restored = restore_backup_file(&db_path, Path::new(&backup.path), &tmp).expect("restore");
    assert!(restored.integrity_ok);
    let db2 = Database::open(&db_path).expect("reopen restored db");
    let cur_year_name: String = db2
        .conn()
        .query_row("SELECT name FROM academic_year WHERE is_current = 1", [], |r| r.get(0))
        .unwrap();
    assert_eq!(cur_year_name, "2026");

    let _ = std::fs::remove_dir_all(&tmp);
}
