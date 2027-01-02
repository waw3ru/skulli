use crate::engine::compute_term_summary;
use crate::error::CoreResult;
use crate::settings::get_setting;
use chrono::NaiveDate;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SidebarBadge {
    pub key: String,
    pub subtitle: String,
    pub alert: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SidebarSummary {
    pub school_name: String,
    pub school_contact: String,
    pub term_name: String,
    pub week_number: i64,
    pub total_weeks: i64,
    pub demo_mode: bool,
    pub badges: Vec<SidebarBadge>,
}

pub fn get_sidebar_badges(conn: &Connection, today: NaiveDate) -> CoreResult<SidebarSummary> {
    let school_name =
        get_setting(conn, "school_name")?.unwrap_or_else(|| "Your School Name".to_string());
    let school_contact = get_setting(conn, "school_contact")?.unwrap_or_default();
    let demo_mode = get_setting(conn, "demo_mode")?
        .map(|v| v == "true" || v == "Yes" || v == "1")
        .unwrap_or(false);
    let use_fees = get_setting(conn, "use_fees")?
        .map(|v| v != "false" && v != "No" && v != "0")
        .unwrap_or(true);

    let term_id: Option<i64> = get_setting(conn, "current_term_id")?
        .and_then(|v| v.parse().ok())
        .or_else(|| {
            conn.query_row(
                "SELECT id FROM term ORDER BY start_date DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .ok()
        });

    let teacher_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM teacher WHERE archived_at IS NULL",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);

    let mut term_name = String::new();
    let mut week_number = 0i64;
    let mut total_weeks = 0i64;
    let mut learners_n = 0usize;
    let mut classes_n = 0usize;
    let mut at_risk = 0usize;
    let mut reg_taken = 0usize;
    let mut reg_not = 0usize;
    let mut overdue = 0usize;
    let mut ready = 0usize;

    if let Some(tid) = term_id {
        if let Ok(sum) = compute_term_summary(conn, tid, today) {
            term_name = sum.term_name;
            learners_n = sum.active_learners;
            classes_n = sum.total_classes;
            at_risk = sum.at_risk_count;
            reg_taken = sum.registers_taken_today;
            reg_not = sum.registers_not_taken_today;
            overdue = sum.overdue_learners;
            ready = sum.reports_ready;

            if let (Ok(ts), Ok(te)) = (
                NaiveDate::parse_from_str(&sum.term_start, "%Y-%m-%d"),
                NaiveDate::parse_from_str(&sum.term_end, "%Y-%m-%d"),
            ) {
                let offset = chrono::Duration::days(ts.weekday().num_days_from_monday() as i64);
                let ts_mon = ts - offset;
                total_weeks = ((te - ts_mon).num_days() / 7) + 1;
                let w = ((today - ts_mon).num_days() / 7) + 1;
                week_number = w.clamp(1, total_weeks.max(1));
            }
        }
    }

    use chrono::Datelike as _;

    let badges = vec![
        SidebarBadge {
            key: "today".into(),
            subtitle: format!(
                "{} {} at risk",
                at_risk,
                if at_risk == 1 { "learner" } else { "learners" }
            ),
            alert: at_risk > 0,
        },
        SidebarBadge {
            key: "learners".into(),
            subtitle: format!(
                "{} {}",
                learners_n,
                if learners_n == 1 { "learner" } else { "learners" }
            ),
            alert: false,
        },
        SidebarBadge {
            key: "classes".into(),
            subtitle: format!(
                "{} {}",
                classes_n,
                if classes_n == 1 { "class" } else { "classes" }
            ),
            alert: false,
        },
        SidebarBadge {
            key: "teachers".into(),
            subtitle: format!(
                "{} {}",
                teacher_count,
                if teacher_count == 1 { "teacher" } else { "teachers" }
            ),
            alert: false,
        },
        SidebarBadge {
            key: "attendance".into(),
            subtitle: if reg_not > 0 {
                format!(
                    "{} {} not taken",
                    reg_not,
                    if reg_not == 1 { "register" } else { "registers" }
                )
            } else {
                format!(
                    "{} {} taken today",
                    reg_taken,
                    if reg_taken == 1 { "register" } else { "registers" }
                )
            },
            alert: reg_not > 0,
        },
        SidebarBadge {
            key: "gradebook".into(),
            subtitle: if term_name.is_empty() {
                "terms & marks".into()
            } else {
                format!("{term_name} · week {week_number}")
            },
            alert: false,
        },
        SidebarBadge {
            key: "reports".into(),
            subtitle: format!("{ready} ready to print"),
            alert: false,
        },
        SidebarBadge {
            key: "dashboard".into(),
            subtitle: "registers · classes".into(),
            alert: false,
        },
        SidebarBadge {
            key: "fees".into(),
            subtitle: if !use_fees {
                "fees switched off".into()
            } else {
                format!("{overdue} overdue")
            },
            alert: use_fees && overdue > 0,
        },
        SidebarBadge {
            key: "communications".into(),
            subtitle: "e-mail templates".into(),
            alert: false,
        },
        SidebarBadge {
            key: "calendar".into(),
            subtitle: "terms, key dates, holidays".into(),
            alert: false,
        },
        SidebarBadge {
            key: "settings".into(),
            subtitle: "grading, fees, currency".into(),
            alert: false,
        },
        SidebarBadge {
            key: "import".into(),
            subtitle: if demo_mode {
                "sample data active".into()
            } else {
                "import workbook".into()
            },
            alert: false,
        },
    ];

    Ok(SidebarSummary {
        school_name,
        school_contact,
        term_name,
        week_number,
        total_weeks,
        demo_mode,
        badges,
    })
}
