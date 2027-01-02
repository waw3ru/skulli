use crate::error::CoreResult;
use chrono::Utc;
use rusqlite::{params, Connection};
use std::path::Path;

const MIGRATION_0001: &str = include_str!("../migrations/0001_initial.sql");
const MIGRATION_0002: &str = include_str!("../migrations/0002_communications_channels.sql");
const MIGRATION_0003: &str = include_str!("../migrations/0003_ops_scheduler.sql");

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open(path: impl AsRef<Path>) -> CoreResult<Self> {
        if let Some(parent) = path.as_ref().parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )?;
        let mut db = Self { conn };
        db.run_migrations()?;
        db.seed_defaults_if_empty()?;
        Ok(db)
    }

    pub fn open_in_memory() -> CoreResult<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )?;
        let mut db = Self { conn };
        db.run_migrations()?;
        db.seed_defaults_if_empty()?;
        Ok(db)
    }

    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    pub fn conn_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }

    fn run_migrations(&mut self) -> CoreResult<()> {
        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
                version    INTEGER PRIMARY KEY,
                applied_at TEXT NOT NULL
            );",
        )?;

        let migrations: &[(i64, &str)] = &[
            (1, MIGRATION_0001),
            (2, MIGRATION_0002),
            (3, MIGRATION_0003),
        ];
        for &(version, sql) in migrations {
            let applied: Option<i64> = self
                .conn
                .query_row(
                    "SELECT version FROM schema_migrations WHERE version = ?1",
                    params![version],
                    |row| row.get(0),
                )
                .ok();
            if applied.is_none() {
                let tx = self.conn.transaction()?;
                tx.execute_batch(sql)?;
                tx.execute(
                    "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
                    params![version, Utc::now().to_rfc3339()],
                )?;
                tx.commit()?;
            }
        }
        Ok(())
    }

    fn seed_defaults_if_empty(&mut self) -> CoreResult<()> {
        let count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM setting WHERE key = 'school_name'",
            [],
            |row| row.get(0),
        )?;
        if count > 0 {
            return Ok(());
        }

        let tx = self.conn.transaction()?;
        let default_settings = [
            ("school_name", "Your School Name"),
            ("school_address", "Street, Town"),
            ("school_contact", "Phone · E-mail"),
            ("school_logo", ""),
            ("principal_name", ""),
            ("currency_symbol", "KES "),
            ("currency_decimals", "0"),
            ("timezone", "Africa/Nairobi"),
            ("mpesa_enabled", "false"),
            ("mpesa_env", "sandbox"),
            ("mpesa_shortcode", ""),
            ("mpesa_account_ref_prefix", "SKULLI"),
            ("mpesa_callback_url", ""),
            ("use_fees", "true"),
            ("late_counts_present", "true"),
            ("risk_attendance", "0.9"),
            ("risk_drop", "5"),
            ("documents_folder", "Documents"),
            ("pictures_folder", "Pictures"),
            ("current_term_id", ""),
            ("demo_mode", "false"),
            ("demo_today", ""),
            ("smtp_host", ""),
            ("smtp_port", "587"),
            ("smtp_username", ""),
            ("smtp_from", ""),
            ("smtp_tls", "true"),
            ("whatsapp_enabled", "false"),
            ("whatsapp_phone_number_id", ""),
            ("whatsapp_api_version", "v21.0"),
            ("sms_enabled", "false"),
            ("sms_provider", "africastalking"),
            ("sms_env", "sandbox"),
            ("sms_username", "sandbox"),
            ("sms_sender_id", ""),
            ("backup_retention_count", "30"),
        ];
        for (k, v) in default_settings {
            tx.execute(
                "INSERT OR IGNORE INTO setting (key, value) VALUES (?1, ?2)",
                params![k, v],
            )?;
        }

        // Default email templates (matches workbook Communications sheet)
        let templates = [
            (
                "absent",
                "Absence alert",
                "{First} was absent today ({Date})",
                "Dear {Guardian},\n\n{First} was marked absent from {Class} today. If you have not told us the reason yet, please reply to this e-mail or call the school office.\n\nKind regards,\n{School}\n{Contact}",
            ),
            (
                "risk",
                "At-risk e-mail",
                "{First} · a word about this term",
                "Dear {Guardian},\n\nWe would like to talk with you about how {First} is doing this term:\n{Details}\n\nPlease call the school office or reply to this e-mail so we can agree a time to meet.\n\nKind regards,\n{School}\n{Contact}",
            ),
            (
                "report",
                "Report card e-mail",
                "{First}'s {Term} report card",
                "Dear {Guardian},\n\nPlease find {First}'s {Term} report card attached.\n\nKind regards,\n{School}\n{Contact}",
            ),
            (
                "fees",
                "Fee reminder",
                "{Term} fees reminder · {First}",
                "Dear {Guardian},\n\nOur records show {Overdue} still to pay for {First}'s {Term} fees, which were due on {Due}.\nIf you have already paid, please ignore this message. If you would like to agree a payment plan, please call or reply to this e-mail.\n\nKind regards,\n{School}\n{Contact}",
            ),
        ];
        for (key, label, subj, body) in templates {
            tx.execute(
                "INSERT OR IGNORE INTO email_template (key, label, subject, body) VALUES (?1, ?2, ?3, ?4)",
                params![key, label, subj, body],
            )?;
        }

        // Default lookup lists
        let lookups: &[(&str, &[&str])] = &[
            (
                "relationship",
                &[
                    "Mother",
                    "Father",
                    "Grandmother",
                    "Grandfather",
                    "Aunt",
                    "Uncle",
                    "Guardian",
                ],
            ),
            ("gender", &["F", "M"]),
            ("stream", &["A", "B", "C"]),
            ("student_status", &["Active", "Left", "Graduated"]),
        ];
        for (cat, values) in lookups {
            for (idx, val) in values.iter().enumerate() {
                tx.execute(
                    "INSERT OR IGNORE INTO lookup_item (category, value, sort_order, active) VALUES (?1, ?2, ?3, 1)",
                    params![cat, val, idx as i64 + 1],
                )?;
            }
        }

        // Default grading scale
        let bands = [
            ("A", 80.0, "Excellent", 1),
            ("B", 70.0, "Very good", 2),
            ("C", 60.0, "Good", 3),
            ("D", 50.0, "Satisfactory", 4),
            ("E", 0.0, "Needs support", 5),
        ];
        for (letter, min_mark, meaning, order) in bands {
            tx.execute(
                "INSERT OR IGNORE INTO grade_band (letter, min_mark, meaning, sort_order) VALUES (?1, ?2, ?3, ?4)",
                params![letter, min_mark, meaning, order],
            )?;
        }

        // Default assessment types
        let assess_types = [
            ("Test 1", 20.0, 1),
            ("Assignment", 15.0, 2),
            ("Project", 15.0, 3),
            ("Term exam", 50.0, 4),
        ];
        for (name, weight, order) in assess_types {
            tx.execute(
                "INSERT OR IGNORE INTO assessment_type (name, default_weight, sort_order, active) VALUES (?1, ?2, ?3, 1)",
                params![name, weight, order],
            )?;
        }

        // Default pay methods (Kenya context: M-Pesa first)
        let pay_methods = ["M-Pesa", "Bank transfer", "Cash", "Card"];
        for (idx, name) in pay_methods.iter().enumerate() {
            tx.execute(
                "INSERT OR IGNORE INTO pay_method (name, sort_order, active) VALUES (?1, ?2, 1)",
                params![name, idx as i64 + 1],
            )?;
        }

        tx.commit()?;
        Ok(())
    }
}
