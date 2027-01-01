#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use crate::commands::*;
use crate::db::{default_db_path, Db};
use crate::models::*;
use argon2::{Argon2, PasswordHasher, SaltString};
use rand::rngs::OsRng;
use rusqlite::params;
use std::sync::{Arc, Mutex};
use tauri::Manager;

mod commands;
mod db;
mod importer;
mod models;

fn hash_password(password: &str) -> String {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .expect("hash password")
        .to_string()
}

fn seed_defaults(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
    // Default admin user (change on first use)
    let exists: Option<i64> = conn.query_row("SELECT id FROM user WHERE username = 'admin'", [], |r| r.get(0)).optional()?;
    if exists.is_none() {
        let hash = hash_password("admin");
        conn.execute("INSERT INTO user(username, password_hash, role, active) VALUES (?1, ?2, 'Admin', 1)", params!["admin", &hash])?;
    }

    let defaults: &[(&str, &str)] = &[
        ("school_name", "Alder Valley Academy"),
        ("school_address", "1 Alder School Road, Valley Town"),
        ("school_contact", "555-0100 · office@valley.example"),
        ("currency_symbol", "$"),
        ("currency_decimals", "0"),
        ("use_fees", "Yes"),
        ("count_late_as_present", "Yes"),
        ("risk_attendance", "90"),
        ("risk_drop", "5"),
        ("demo_mode", "no"),
    ];
    for (k, v) in defaults {
        conn.execute(
            "INSERT INTO setting(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO NOTHING",
            params![k, v],
        )?;
    }
    // Default pay methods
    for m in &["Cash", "Bank transfer", "Mobile money", "Card"] {
        conn.execute(
            "INSERT INTO pay_method(name) VALUES(?1) ON CONFLICT(name) DO NOTHING",
            params![m],
        )?;
    }
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let db_path = default_db_path().expect("data dir");
            let db = Db::open(&db_path).expect("open db");
            {
                let conn = db.conn_lock();
                seed_defaults(&conn).expect("seed defaults");
            }
            app.manage(db);
            app.manage(Session { user_id: Arc::new(Mutex::new(None)) });
            #[cfg(debug_assertions)]
            {
                let window = app.get_window("main").expect("main window");
                window.open_devtools();
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            login, me, logout, require_admin,
            get_today, set_today,
            get_setting, set_setting, list_settings,
            list_terms, list_grades, list_subjects, list_teachers, list_classes, list_learners, list_guardians,
            upsert_learner, archive_learner, get_learner_profile,
            upsert_class,
            upsert_teacher,
            list_holidays, upsert_holiday,
            list_key_dates, upsert_key_date,
            upsert_term,
            list_registers, list_attendance_marks, take_register, save_mark, school_day_info, today,
            list_assessments, upsert_assessment, list_assessment_types, upsert_mark, list_marks,
            list_grade_bands, upsert_grade_band, upsert_report_comment,
            gradebook_grid, report_card_data, generate_report_card_pdf,
            list_pay_methods, upsert_pay_method,
            next_receipt_no, list_payments, record_payment, void_payment,
            list_payment_plans, upsert_payment_plan,
            fees_overview, fee_summary, receipts_today,
            dashboard_overview,
            list_email_templates, upsert_email_template, list_email_outbox, render_template, send_email,
            list_audit_log, backup, restore, year_end_plan,
            import_workbook,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
