use crate::academics::{
    get_gradebook_assessments, get_gradebook_term_marks, list_report_cards_for_class,
};
use crate::auth::UserDto;
use crate::error::{CoreError, CoreResult};
use crate::fees::get_fees_board;
use crate::ops::{query_audit_log, AuditFilter};
use crate::people::{list_classes, list_learners, list_teachers, LearnerFilter};
use crate::settings::get_setting;
use chrono::NaiveDate;
use rusqlite::Connection;
use rust_xlsxwriter::{Color, Format, Workbook};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Csv,
    Xlsx,
}

fn csv_escape(field: &str) -> String {
    if field.contains(',') || field.contains('"') || field.contains('\n') || field.contains('\r') {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

pub fn export_rows(
    path: &Path,
    format: ExportFormat,
    sheet_name: &str,
    headers: &[&str],
    rows: &[Vec<String>],
) -> CoreResult<usize> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }

    match format {
        ExportFormat::Csv => {
            let mut out = String::new();
            out.push_str(
                &headers
                    .iter()
                    .map(|h| csv_escape(h))
                    .collect::<Vec<_>>()
                    .join(","),
            );
            out.push('\n');
            for row in rows {
                out.push_str(
                    &row.iter()
                        .map(|c| csv_escape(c))
                        .collect::<Vec<_>>()
                        .join(","),
                );
                out.push('\n');
            }
            std::fs::write(path, out)?;
        }
        ExportFormat::Xlsx => {
            let mut workbook = Workbook::new();
            let ws = workbook.add_worksheet();
            ws.set_name(sheet_name)
                .map_err(|e| CoreError::Io(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())))?;

            let hdr_fmt = Format::new()
                .set_bold()
                .set_font_color(Color::White)
                .set_background_color(Color::RGB(0x3E2353));

            for (col, h) in headers.iter().enumerate() {
                ws.write_string_with_format(0, col as u16, *h, &hdr_fmt)
                    .map_err(|e| CoreError::Io(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())))?;
            }
            for (r_idx, row) in rows.iter().enumerate() {
                for (c_idx, val) in row.iter().enumerate() {
                    ws.write_string((r_idx + 1) as u32, c_idx as u16, val)
                        .map_err(|e| CoreError::Io(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())))?;
                }
            }
            ws.autofit();
            workbook
                .save(path)
                .map_err(|e| CoreError::Io(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())))?;
        }
    }

    Ok(rows.len())
}

fn format_money_plain(minor: i64, sym: &str, dec: usize) -> String {
    let major = minor as f64 / 100.0;
    format!("{sym}{major:.dec$}")
}

pub fn export_learners(
    conn: &Connection,
    actor: &UserDto,
    today: NaiveDate,
    path: &Path,
    format: ExportFormat,
    search: Option<String>,
) -> CoreResult<usize> {
    let sym = get_setting(conn, "currency_symbol")?.unwrap_or_else(|| "$".into());
    let dec: usize = get_setting(conn, "currency_decimals")?
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);

    let items = list_learners(
        conn,
        actor,
        today,
        LearnerFilter {
            search,
            search_by: Some("all".into()),
            class_id: None,
            include_archived: false,
        },
    )?;

    let headers = [
        "Learner No",
        "First Name",
        "Last Name",
        "Class",
        "Status",
        "Guardian",
        "Phone",
        "Attendance %",
        "Term Avg",
        "Balance",
        "Flags",
    ];
    let rows: Vec<Vec<String>> = items
        .into_iter()
        .map(|l| {
            vec![
                l.learner_no,
                l.first_name,
                l.last_name,
                l.class_code,
                l.status,
                l.guardian_name,
                l.guardian_phone,
                l.attendance_pct
                    .map(|p| format!("{:.1}%", p * 100.0))
                    .unwrap_or_default(),
                l.term_average
                    .map(|a| format!("{a:.1}"))
                    .unwrap_or_default(),
                format_money_plain(l.balance_minor, &sym, dec),
                if l.flags > 0 {
                    l.flags.to_string()
                } else {
                    String::new()
                },
            ]
        })
        .collect();

    export_rows(path, format, "Learners", &headers, &rows)
}

pub fn export_classes(
    conn: &Connection,
    actor: &UserDto,
    today: NaiveDate,
    path: &Path,
    format: ExportFormat,
    search: Option<String>,
) -> CoreResult<usize> {
    let items = list_classes(conn, actor, today, search, false)?;
    let headers = [
        "Class",
        "Grade",
        "Stream",
        "Class Teacher",
        "Room",
        "Learners",
        "Attendance %",
        "Term Avg",
    ];
    let rows: Vec<Vec<String>> = items
        .into_iter()
        .map(|c| {
            vec![
                c.code,
                c.grade_name,
                c.stream,
                c.teacher_name,
                c.room,
                c.learner_count.to_string(),
                c.attendance_pct
                    .map(|p| format!("{:.1}%", p * 100.0))
                    .unwrap_or_default(),
                c.term_average
                    .map(|a| format!("{a:.1}"))
                    .unwrap_or_default(),
            ]
        })
        .collect();

    export_rows(path, format, "Classes", &headers, &rows)
}

pub fn export_teachers(
    conn: &Connection,
    actor: &UserDto,
    path: &Path,
    format: ExportFormat,
    search: Option<String>,
) -> CoreResult<usize> {
    let items = list_teachers(conn, actor, search, false)?;
    let headers = ["Name", "Subjects", "Phone", "Email", "Homeroom Classes"];
    let rows: Vec<Vec<String>> = items
        .into_iter()
        .map(|t| {
            vec![
                t.name,
                t.subjects_text,
                t.phone,
                t.email,
                t.class_count.to_string(),
            ]
        })
        .collect();

    export_rows(path, format, "Teachers", &headers, &rows)
}

pub fn export_gradebook_term_marks(
    conn: &Connection,
    actor: &UserDto,
    today: NaiveDate,
    class_id: i64,
    term_id: i64,
    path: &Path,
    format: ExportFormat,
) -> CoreResult<usize> {
    let view = get_gradebook_term_marks(conn, actor, today, class_id, term_id)?;
    let mut headers: Vec<String> = vec!["Learner No".into(), "Learner".into()];
    for s in &view.subjects {
        headers.push(s.name.clone());
    }
    headers.push("Term Avg".into());
    headers.push(
        view.prev_term_name
            .as_deref()
            .map(|p| format!("vs {p}"))
            .unwrap_or_else(|| "vs Prev".into()),
    );
    headers.push("Pos.".into());
    headers.push("Attend. %".into());
    let header_refs: Vec<&str> = headers.iter().map(String::as_str).collect();

    let mut rows: Vec<Vec<String>> = view
        .rows
        .into_iter()
        .map(|r| {
            let mut cols = vec![r.learner_no, r.full_name];
            for m in r.subject_marks {
                cols.push(m.map(|v| v.to_string()).unwrap_or_default());
            }
            cols.push(r.term_average.map(|a| format!("{a:.1}")).unwrap_or_default());
            cols.push(r.avg_change.map(|c| format!("{c:+.1}")).unwrap_or_default());
            cols.push(r.position.map(|p| p.to_string()).unwrap_or_default());
            cols.push(
                r.attendance_pct
                    .map(|p| format!("{:.1}%", p * 100.0))
                    .unwrap_or_default(),
            );
            cols
        })
        .collect();

    // Class average row
    let mut avg_row = vec!["".into(), "Class average".into()];
    for ca in &view.subject_class_averages {
        avg_row.push(ca.map(|v| format!("{v:.1}")).unwrap_or_default());
    }
    avg_row.push(
        view.class_term_average
            .map(|a| format!("{a:.1}"))
            .unwrap_or_default(),
    );
    avg_row.push(String::new());
    avg_row.push(String::new());
    avg_row.push(
        view.class_attendance_pct
            .map(|p| format!("{:.1}%", p * 100.0))
            .unwrap_or_default(),
    );
    rows.push(avg_row);

    export_rows(
        path,
        format,
        &format!("{} {}", view.class_code, view.term_name),
        &header_refs,
        &rows,
    )
}

pub fn export_gradebook_assessments(
    conn: &Connection,
    actor: &UserDto,
    today: NaiveDate,
    class_id: i64,
    term_id: i64,
    subject_id: i64,
    path: &Path,
    format: ExportFormat,
) -> CoreResult<usize> {
    let view = get_gradebook_assessments(conn, actor, today, class_id, term_id, subject_id)?;
    let mut headers: Vec<String> = vec!["Learner No".into(), "Learner".into()];
    for a in &view.assessments {
        headers.push(format!("{} ({}% /{})", a.name, a.weight, a.out_of));
    }
    headers.push("Term Mark".into());
    headers.push("Grade".into());
    headers.push("Pos.".into());
    headers.push("Attend. %".into());
    let header_refs: Vec<&str> = headers.iter().map(String::as_str).collect();

    let rows: Vec<Vec<String>> = view
        .rows
        .into_iter()
        .map(|r| {
            let mut cols = vec![r.learner_no, r.full_name];
            for s in r.scores {
                cols.push(s.map(|v| format!("{v}")).unwrap_or_default());
            }
            cols.push(r.term_mark.map(|m| m.to_string()).unwrap_or_default());
            cols.push(r.grade_band.unwrap_or_default());
            cols.push(r.position.map(|p| p.to_string()).unwrap_or_default());
            cols.push(
                r.attendance_pct
                    .map(|p| format!("{:.1}%", p * 100.0))
                    .unwrap_or_default(),
            );
            cols
        })
        .collect();

    let sheet_title = format!("{} {}", view.class_code, view.subject_name)
        .chars()
        .take(31)
        .collect::<String>();
    export_rows(path, format, &sheet_title, &header_refs, &rows)
}

pub fn export_report_cards_summary(
    conn: &Connection,
    actor: &UserDto,
    today: NaiveDate,
    class_id: i64,
    term_id: i64,
    path: &Path,
    format: ExportFormat,
) -> CoreResult<usize> {
    let items = list_report_cards_for_class(conn, actor, today, class_id, term_id)?;
    let headers = ["Learner No", "Learner", "Term Avg", "Position"];
    let rows: Vec<Vec<String>> = items
        .into_iter()
        .map(|i| {
            vec![
                i.learner_no,
                i.full_name,
                i.term_average.map(|a| format!("{a:.1}")).unwrap_or_default(),
                i.position.map(|p| p.to_string()).unwrap_or_default(),
            ]
        })
        .collect();
    export_rows(path, format, "Report Cards", &headers, &rows)
}

pub fn export_fees_summary(
    conn: &Connection,
    actor: &UserDto,
    today: NaiveDate,
    term_id: Option<i64>,
    class_id: Option<i64>,
    path: &Path,
    format: ExportFormat,
) -> CoreResult<usize> {
    let board = get_fees_board(conn, actor, today, term_id, class_id, None)?;
    let sym = &board.currency_symbol;
    let dec = board.currency_decimals;

    let headers = [
        "Learner No",
        "Learner",
        "Class",
        "Billed",
        "Paid",
        "Balance",
        "Overdue",
        "Status",
        "Plan Next Due",
        "Last Receipt",
        "Guardian Phone",
    ];
    let rows: Vec<Vec<String>> = board
        .owes_rows
        .into_iter()
        .map(|r| {
            let status = if r.is_overdue {
                "Overdue"
            } else if r.has_payment_plan {
                "Payment plan"
            } else if r.balance_minor > 0 {
                "Part paid"
            } else {
                "Paid"
            };
            vec![
                r.learner_no,
                r.full_name,
                r.class_code,
                format_money_plain(r.billed_minor, sym, dec),
                format_money_plain(r.paid_minor, sym, dec),
                format_money_plain(r.balance_minor, sym, dec),
                format_money_plain(r.overdue_minor, sym, dec),
                status.to_string(),
                r.plan_next_due.unwrap_or_default(),
                r.last_receipt_no.unwrap_or_default(),
                r.guardian_phone,
            ]
        })
        .collect();

    let sheet_title = format!("Fees {}", board.term_name)
        .chars()
        .take(31)
        .collect::<String>();
    export_rows(path, format, &sheet_title, &headers, &rows)
}

pub fn export_audit_log(
    conn: &Connection,
    actor: &UserDto,
    filter: AuditFilter,
    path: &Path,
    format: ExportFormat,
) -> CoreResult<usize> {
    let entries = query_audit_log(conn, actor, filter)?;
    let headers = [
        "ID",
        "Occurred At",
        "User",
        "Action",
        "Entity Type",
        "Entity ID",
        "Summary",
    ];
    let rows: Vec<Vec<String>> = entries
        .into_iter()
        .map(|e| {
            vec![
                e.id.to_string(),
                e.occurred_at,
                e.username.unwrap_or_else(|| "system".into()),
                e.action,
                e.entity_type,
                e.entity_id,
                e.summary,
            ]
        })
        .collect();
    export_rows(path, format, "Audit Log", &headers, &rows)
}
