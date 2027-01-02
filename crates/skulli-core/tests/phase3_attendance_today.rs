use chrono::NaiveDate;
use skulli_core::attendance::{
    class_statuses_for_date, get_today_overview, load_register, mark_single_today, save_register,
    step_school_day, SaveRegisterInput, SaveRegisterMarkInput,
};
use skulli_core::auth::{bootstrap_admin, save_user, Role, SaveUserInput};
use skulli_core::db::Database;
use skulli_core::importer::{import_xlsm, ImportOptions};
use skulli_core::settings::update_settings;
use std::collections::BTreeMap;
use std::path::PathBuf;

fn workbook_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join("School_Management.xlsm")
}

fn setup_db() -> (Database, skulli_core::auth::UserDto, NaiveDate) {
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
fn test_today_overview_matches_workbook_acceptance() {
    let (db, admin, today) = setup_db();
    let ov = get_today_overview(db.conn(), &admin, today, None, None).unwrap();

    assert_eq!(ov.today, "2026-11-04");
    assert_eq!(ov.term_name, "Term 3");
    assert_eq!(ov.registers_taken_today, 12);
    assert_eq!(ov.total_classes, 14);
    assert_eq!(ov.present_today, 228);
    assert_eq!(ov.enrolled_today, 241);
    assert_eq!(ov.at_risk_count, 6);
    assert_eq!(ov.watch_list_count, 36);
    assert!(!ov.weekly_attendance.is_empty());
    assert_eq!(ov.coming_up.len(), 3);
    assert_eq!(ov.coming_up[0].date, "2026-11-06");
    assert_eq!(ov.coming_up[0].label, "Send 29 fee reminders");
    assert_eq!(ov.coming_up[1].date, "2026-11-20");
    assert_eq!(ov.coming_up[2].date, "2026-11-30");
    assert!(ov.register.is_some());
    assert!(!ov.register.unwrap().taken, "Default register should be an untaken class");
}

#[test]
fn test_mark_single_today_and_only_non_present_stored() {
    let (mut db, admin, today) = setup_db();
    let statuses = class_statuses_for_date(db.conn(), &admin, "2026-11-04").unwrap();
    let untaken = statuses
        .classes
        .iter()
        .find(|c| c.status == "not_taken")
        .expect("Expected at least one untaken class on 2026-11-04");

    let reg_before = load_register(db.conn(), &admin, today, untaken.class_id, "2026-11-04").unwrap();
    let first_learner = reg_before.rows[0].learner_id;

    let reg_after = mark_single_today(
        db.conn_mut(),
        &admin,
        today,
        untaken.class_id,
        first_learner,
        "A",
    )
    .unwrap();
    assert!(reg_after.taken);
    assert_eq!(reg_after.present_count, reg_after.enrolled_count - 1);

    // Only A/L/E stored in attendance_mark (never P)
    let p_rows: i64 = db
        .conn()
        .query_row(
            "SELECT COUNT(*) FROM attendance_mark WHERE mark = 'P'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(p_rows, 0);

    let ov_after = get_today_overview(db.conn(), &admin, today, None, None).unwrap();
    assert_eq!(ov_after.registers_taken_today, 13);
}

#[test]
fn test_late_counts_present_off_and_step_school_day() {
    let (mut db, admin, today) = setup_db();

    // Disable Count Late As Present
    let mut patch = BTreeMap::new();
    patch.insert("late_counts_present".into(), "false".into());
    update_settings(db.conn_mut(), &admin, patch).unwrap();

    let class_id: i64 = db
        .conn()
        .query_row("SELECT id FROM class ORDER BY id ASC LIMIT 1", [], |r| r.get(0))
        .unwrap();
    let reg = load_register(db.conn(), &admin, today, class_id, "2026-11-04").unwrap();
    let marks: Vec<SaveRegisterMarkInput> = reg
        .rows
        .iter()
        .enumerate()
        .map(|(i, r)| SaveRegisterMarkInput {
            learner_id: r.learner_id,
            mark: if i == 0 {
                "L".into()
            } else if i == 1 {
                "A".into()
            } else {
                "P".into()
            },
            note: if i == 0 { "Bus late".into() } else { String::new() },
        })
        .collect();
    let saved = save_register(
        db.conn_mut(),
        &admin,
        today,
        SaveRegisterInput {
            class_id,
            date: "2026-11-04".into(),
            marks,
        },
    )
    .unwrap();
    assert!(!saved.late_counts_present);
    assert_eq!(saved.present_count, saved.enrolled_count - 2);

    // Step school day: Thu 2026-11-19 + 1 skips Fri holiday (2026-11-20) and weekend -> Mon 2026-11-23
    let next = step_school_day(db.conn(), NaiveDate::from_ymd_opt(2026, 11, 19).unwrap(), 1).unwrap();
    assert_eq!(next, "2026-11-23");
    let prev = step_school_day(db.conn(), NaiveDate::from_ymd_opt(2026, 11, 23).unwrap(), -1).unwrap();
    assert_eq!(prev, "2026-11-19");
}

#[test]
fn test_teacher_rbac_register_isolation() {
    let (mut db, admin, today) = setup_db();
    let (c1_id, t1_id): (i64, i64) = db
        .conn()
        .query_row(
            "SELECT id, class_teacher_id FROM class ORDER BY id ASC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    let c2_id: i64 = db
        .conn()
        .query_row(
            "SELECT id FROM class WHERE id != ?1 ORDER BY id ASC LIMIT 1",
            [c1_id],
            |r| r.get(0),
        )
        .unwrap();

    let teacher_user = save_user(
        db.conn_mut(),
        &admin,
        SaveUserInput {
            id: None,
            username: "grace".into(),
            display_name: "Ms. Grace".into(),
            role: Role::Teacher,
            teacher_id: Some(t1_id),
            password: Some("TeacherPass1!".into()),
            active: Some(true),
        },
    )
    .unwrap();

    assert!(load_register(db.conn(), &teacher_user, today, c1_id, "2026-11-04").is_ok());
    assert!(load_register(db.conn(), &teacher_user, today, c2_id, "2026-11-04").is_err());
}
