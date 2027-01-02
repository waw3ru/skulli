use chrono::NaiveDate;
use skulli_core::auth::{bootstrap_admin, list_users, login, require_role, Role};
use skulli_core::db::Database;
use skulli_core::engine::{
    compute_flags, compute_positions, grade_band, is_school_day, next_receipt_no,
    round_half_up_1dp, round_half_up_int, subject_term_mark, validate_mark,
};
use skulli_core::settings::GradeBandItem;
use std::collections::HashSet;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

#[test]
fn test_rounding_half_up() {
    assert_eq!(round_half_up_int(72.5), 73);
    assert_eq!(round_half_up_int(72.4999999), 72);
    assert_eq!(round_half_up_int(73.5), 74);
    assert_eq!(round_half_up_int(0.5), 1);
    assert_eq!(round_half_up_int(0.49), 0);
    assert!((round_half_up_1dp(72.65) - 72.7).abs() < 1e-9);
    assert!((round_half_up_1dp(72.64) - 72.6).abs() < 1e-9);
}

#[test]
fn test_subject_term_mark() {
    // No marks
    assert_eq!(subject_term_mark(&[]), None);
    // Weight 0 ignored
    assert_eq!(subject_term_mark(&[(0.0, 100.0, 100.0)]), None);
    // Single weighted assessment out of 50
    assert_eq!(subject_term_mark(&[(20.0, 40.0, 50.0)]), Some(80));
    // Multiple assessments with missing one (partial weights)
    // (20*80 + 15*60) / (20 + 15) = 2500 / 35 = 71.428 -> 71
    assert_eq!(
        subject_term_mark(&[(20.0, 80.0, 100.0), (15.0, 60.0, 100.0)]),
        Some(71)
    );
    // Exact half: (50*72 + 50*73)/100 = 72.5 -> 73
    assert_eq!(
        subject_term_mark(&[(50.0, 72.0, 100.0), (50.0, 73.0, 100.0)]),
        Some(73)
    );
}

#[test]
fn test_validate_mark() {
    assert!(validate_mark(0.0, 100.0).is_ok());
    assert!(validate_mark(100.0, 100.0).is_ok());
    assert!(validate_mark(45.0, 50.0).is_ok());
    assert!(validate_mark(-0.1, 100.0).is_err());
    assert!(validate_mark(50.1, 50.0).is_err());
    assert!(validate_mark(10.0, 0.0).is_err());
    assert!(validate_mark(f64::NAN, 100.0).is_err());
}

#[test]
fn test_grade_bands() {
    let bands = vec![
        GradeBandItem { id: 1, letter: "A".into(), min_mark: 80.0, meaning: "Excellent".into(), sort_order: 1 },
        GradeBandItem { id: 2, letter: "B".into(), min_mark: 70.0, meaning: "Very good".into(), sort_order: 2 },
        GradeBandItem { id: 3, letter: "C".into(), min_mark: 60.0, meaning: "Good".into(), sort_order: 3 },
        GradeBandItem { id: 4, letter: "D".into(), min_mark: 50.0, meaning: "Satisfactory".into(), sort_order: 4 },
        GradeBandItem { id: 5, letter: "E".into(), min_mark: 0.0, meaning: "Needs support".into(), sort_order: 5 },
    ];
    assert_eq!(grade_band(80.0, &bands).as_deref(), Some("A"));
    assert_eq!(grade_band(79.9, &bands).as_deref(), Some("B"));
    assert_eq!(grade_band(50.0, &bands).as_deref(), Some("D"));
    assert_eq!(grade_band(49.9, &bands).as_deref(), Some("E"));
    assert_eq!(grade_band(0.0, &bands).as_deref(), Some("E"));
}

#[test]
fn test_positions_with_ties() {
    let pos = compute_positions(&[(1, 90.0), (2, 85.0), (3, 85.0), (4, 80.0)]);
    assert_eq!(pos.get(&1), Some(&1));
    assert_eq!(pos.get(&2), Some(&2));
    assert_eq!(pos.get(&3), Some(&2));
    assert_eq!(pos.get(&4), Some(&4));
}

#[test]
fn test_school_days() {
    let start = d(2026, 9, 7);
    let end = d(2026, 12, 4);
    let mut holidays = HashSet::new();
    holidays.insert(d(2026, 11, 20)); // Friday holiday

    assert!(is_school_day(d(2026, 11, 4), start, end, &holidays)); // Wed
    assert!(!is_school_day(d(2026, 11, 7), start, end, &holidays)); // Sat
    assert!(!is_school_day(d(2026, 11, 8), start, end, &holidays)); // Sun
    assert!(!is_school_day(d(2026, 11, 20), start, end, &holidays)); // Holiday
    assert!(!is_school_day(d(2026, 9, 6), start, end, &holidays)); // Before term
    assert!(!is_school_day(d(2026, 12, 5), start, end, &holidays)); // After term
}

#[test]
fn test_risk_flags() {
    // 0 flags
    assert_eq!(compute_flags(Some(0.95), Some(1.0), false, 0.9, 5.0, true), 0);
    // Boundary: exactly 90% is NOT flagged; drop of 4.9 is NOT flagged
    assert_eq!(compute_flags(Some(0.90), Some(-4.9), false, 0.9, 5.0, true), 0);
    // Boundary: 89.9% IS flagged; drop of -5.0 IS flagged
    assert_eq!(compute_flags(Some(0.899), Some(-5.0), false, 0.9, 5.0, true), 2);
    // All 3 flags
    assert_eq!(compute_flags(Some(0.80), Some(-8.0), true, 0.9, 5.0, true), 3);
    // Fees switched off disables fee flag
    assert_eq!(compute_flags(Some(0.95), Some(0.0), true, 0.9, 5.0, false), 0);
}

#[test]
fn test_receipt_number_generation_and_void_skip() {
    let db = Database::open_in_memory().unwrap();
    let conn = db.conn();
    assert_eq!(next_receipt_no(conn, 2026).unwrap(), "R-2026-0001");

    // Seed minimal FK rows
    conn.execute_batch(
        "INSERT INTO academic_year (name, start_date, end_date, is_current) VALUES ('2026','2026-01-01','2026-12-31',1);
         INSERT INTO term (academic_year_id, name, seq, start_date, end_date) VALUES (1,'Term 1',1,'2026-01-12','2026-04-03');
         INSERT INTO learner (learner_no, first_name) VALUES ('S-1','Test');
         INSERT INTO payment (learner_id, term_id, receipt_no, payment_date, amount_minor, pay_method_id, voided_at, created_at)
         VALUES (1, 1, 'R-2026-0007', '2026-02-01', 10000, 1, '2026-02-02T00:00:00Z', '2026-02-01T00:00:00Z');",
    )
    .unwrap();

    // Must skip voided receipt number and increment per year
    assert_eq!(next_receipt_no(conn, 2026).unwrap(), "R-2026-0008");
    assert_eq!(next_receipt_no(conn, 2027).unwrap(), "R-2027-0001");
}

#[test]
fn test_auth_argon2_and_rbac() {
    let mut db = Database::open_in_memory().unwrap();
    let admin = bootstrap_admin(db.conn_mut(), "admin", "Principal", "StrongPass123").unwrap();
    assert_eq!(admin.role, Role::Admin);

    // Second bootstrap forbidden
    assert!(bootstrap_admin(db.conn_mut(), "admin2", "Other", "StrongPass123").is_err());

    // Valid login
    let logged_in = login(db.conn(), "admin", "StrongPass123").unwrap();
    assert_eq!(logged_in.id, admin.id);

    // Wrong password rejected
    assert!(login(db.conn(), "admin", "WrongPassword").is_err());

    // RBAC
    assert!(list_users(db.conn(), &admin).is_ok());
    let mut teacher_user = admin.clone();
    teacher_user.role = Role::Teacher;
    assert!(require_role(&teacher_user, &[Role::Admin]).is_err());
    assert!(list_users(db.conn(), &teacher_user).is_err());
}
