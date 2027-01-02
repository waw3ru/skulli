use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use calamine::{open_workbook, Reader, Xlsx};
use chrono::{FixedOffset, NaiveDate, TimeZone};
use skulli_core::auth::{bootstrap_admin, Role, UserDto};
use skulli_core::db::Database;
use skulli_core::exports::{export_fees_summary, ExportFormat};
use skulli_core::fees::{
    get_fees_board, get_receipt, record_payment, void_payment, RecordPaymentInput,
};
use skulli_core::importer::{import_xlsm, ImportOptions};
use skulli_core::mpesa::{daraja_password, daraja_timestamp_eat, normalize_kenyan_phone};
use skulli_core::pdf::export_receipt_pdf;
use skulli_core::settings::get_setting;
use std::path::{Path, PathBuf};

fn xlsm_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../School_Management.xlsm")
        .canonicalize()
        .expect("School_Management.xlsm should exist")
}

fn setup_imported_db() -> (Database, UserDto, NaiveDate) {
    let mut db = Database::open_in_memory().expect("in-memory db");
    let admin = bootstrap_admin(db.conn_mut(), "admin", "Admin User", "Password123!")
        .expect("bootstrap admin");
    let _report = import_xlsm(
        db.conn_mut(),
        Some(admin.id),
        &xlsm_path(),
        ImportOptions {
            as_demo_mode: true,
            pictures_folder: None,
        },
    )
    .expect("import xlsm");
    let today = NaiveDate::from_ymd_opt(2026, 11, 4).unwrap();
    (db, admin, today)
}

#[test]
fn kenya_defaults_on_fresh_database() {
    let db = Database::open_in_memory().expect("fresh db");
    assert_eq!(
        get_setting(db.conn(), "currency_symbol").unwrap().as_deref(),
        Some("KES ")
    );
    assert_eq!(
        get_setting(db.conn(), "timezone").unwrap().as_deref(),
        Some("Africa/Nairobi")
    );
    let first_method: String = db
        .conn()
        .query_row(
            "SELECT name FROM pay_method ORDER BY sort_order ASC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(first_method, "M-Pesa");
}

#[test]
fn kenyan_phone_and_daraja_helpers() {
    assert_eq!(normalize_kenyan_phone("0712 345 678").unwrap(), "254712345678");
    assert_eq!(normalize_kenyan_phone("0110-123-456").unwrap(), "254110123456");
    assert_eq!(normalize_kenyan_phone("+254722000111").unwrap(), "254722000111");
    assert_eq!(normalize_kenyan_phone("722000111").unwrap(), "254722000111");
    assert!(normalize_kenyan_phone("12345").is_err());

    let eat = FixedOffset::east_opt(3 * 3600).unwrap();
    let dt = eat.with_ymd_and_hms(2026, 11, 4, 14, 5, 9).unwrap();
    let ts = daraja_timestamp_eat(dt);
    assert_eq!(ts, "20261104140509");

    let pwd = daraja_password("174379", "bfb279", &ts);
    assert_eq!(pwd, BASE64.encode("174379bfb27920261104140509"));
}

#[test]
fn fees_board_matches_acceptance_and_lifecycle_works() {
    let (db, admin, today) = setup_imported_db();

    // 1. Acceptance totals from workbook
    let board = get_fees_board(db.conn(), &admin, today, None, None, None).expect("fees board");
    assert_eq!(board.billed_minor, 146_475_00);
    assert_eq!(board.paid_minor, 135_450_00);
    assert_eq!(board.balance_minor, 11_025_00);
    assert_eq!(board.overdue_learners, 29);
    assert_eq!(board.overdue_minor, 8_655_00);

    // 2. Teacher RBAC denied
    let teacher = UserDto {
        id: 99,
        username: "t1".into(),
        display_name: "Teacher".into(),
        role: Role::Teacher,
        teacher_id: Some(1),
        teacher_name: Some("Teacher".into()),
        active: true,
        created_at: String::new(),
    };
    assert!(get_fees_board(db.conn(), &teacher, today, None, None, None).is_err());

    // 3. Pick first owing learner and record partial or full payment -> R-2026-0419
    let target = board
        .owes_rows
        .iter()
        .find(|r| r.balance_minor > 0)
        .expect("at least one owing learner");
    let method_id = board.pay_methods[0].id;
    let partial_amt = (target.balance_minor / 2).max(100);

    let r1 = record_payment(
        db.conn(),
        &admin,
        today,
        RecordPaymentInput {
            learner_id: target.learner_id,
            term_id: board.term_id,
            payment_date: "2026-11-04".into(),
            amount_minor: partial_amt,
            pay_method_id: method_id,
            reference: Some("TGH48X29PL".into()),
            paid_by: Some("Guardian".into()),
            note: Some("Test payment".into()),
            confirm_overpayment: None,
        },
    )
    .expect("record payment");
    assert_eq!(r1.receipt_no, "R-2026-0419");
    assert_eq!(r1.stamp, "PART PAID");

    // 4. Overpayment guard blocks without confirm, allows with confirm and shows credit
    let overpay_amt = target.balance_minor + 500_00;
    let err = record_payment(
        db.conn(),
        &admin,
        today,
        RecordPaymentInput {
            learner_id: target.learner_id,
            term_id: board.term_id,
            payment_date: "2026-11-04".into(),
            amount_minor: overpay_amt,
            pay_method_id: method_id,
            reference: None,
            paid_by: None,
            note: None,
            confirm_overpayment: Some(false),
        },
    )
    .unwrap_err();
    assert!(err.to_string().contains("OVERPAYMENT"));

    let r2 = record_payment(
        db.conn(),
        &admin,
        today,
        RecordPaymentInput {
            learner_id: target.learner_id,
            term_id: board.term_id,
            payment_date: "2026-11-04".into(),
            amount_minor: overpay_amt,
            pay_method_id: method_id,
            reference: Some("OVERPAY1".into()),
            paid_by: None,
            note: None,
            confirm_overpayment: Some(true),
        },
    )
    .expect("confirmed overpayment");
    assert_eq!(r2.receipt_no, "R-2026-0420");
    assert_eq!(r2.stamp, "PAID");
    assert!(r2.credit_minor > 0);

    // 5. Void requires non-empty reason, excludes from paid totals, receipt stays accessible
    assert!(void_payment(db.conn(), &admin, today, r2.payment_id, "   ".into()).is_err());
    let voided = void_payment(
        db.conn(),
        &admin,
        today,
        r2.payment_id,
        "Reversed M-Pesa transfer".into(),
    )
    .expect("void payment");
    assert_eq!(voided.stamp, "VOID");
    assert!(voided.is_voided);
    assert_eq!(
        voided.void_reason.as_deref(),
        Some("Reversed M-Pesa transfer")
    );
    let refetch = get_receipt(db.conn(), &admin, today, r2.payment_id).unwrap();
    assert_eq!(refetch.stamp, "VOID");

    let after_board = get_fees_board(db.conn(), &admin, today, None, None, None).unwrap();
    assert_eq!(after_board.paid_minor, board.paid_minor + partial_amt);

    // 6. Export receipt PDF & fees summary CSV/XLSX
    let tmp_dir = std::env::temp_dir().join("skulli_phase5_test");
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).unwrap();

    let pdf_path = tmp_dir.join("receipt.pdf");
    export_receipt_pdf(db.conn(), &admin, today, r1.payment_id, &pdf_path).expect("receipt pdf");
    let pdf_bytes = std::fs::read(&pdf_path).unwrap();
    assert!(pdf_bytes.starts_with(b"%PDF-"));

    let csv_path = tmp_dir.join("fees.csv");
    let csv_rows = export_fees_summary(
        db.conn(),
        &admin,
        today,
        Some(board.term_id),
        None,
        &csv_path,
        ExportFormat::Csv,
    )
    .expect("fees csv");
    assert!(csv_rows > 0);
    assert!(std::fs::read_to_string(&csv_path)
        .unwrap()
        .contains("Learner No,Learner,Class,Billed"));

    let xlsx_path = tmp_dir.join("fees.xlsx");
    let xlsx_rows = export_fees_summary(
        db.conn(),
        &admin,
        today,
        Some(board.term_id),
        None,
        &xlsx_path,
        ExportFormat::Xlsx,
    )
    .expect("fees xlsx");
    assert_eq!(xlsx_rows, csv_rows);
    let wb: Xlsx<_> = open_workbook(Path::new(&xlsx_path)).expect("open xlsx");
    assert_eq!(wb.sheet_names().len(), 1);

    let _ = std::fs::remove_dir_all(&tmp_dir);
}
