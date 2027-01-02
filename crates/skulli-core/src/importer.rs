use crate::audit::write_audit;
use crate::auth::{require_role, Role, UserDto};
use crate::error::{CoreError, CoreResult};
use calamine::{open_workbook, Data, Range, Reader, Xlsx};
use chrono::{Duration, NaiveDate};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RejectedRow {
    pub sheet: String,
    pub row_number: usize,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportOptions {
    pub as_demo_mode: bool,
    pub pictures_folder: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportPreview {
    pub path: String,
    pub school_name: String,
    pub sample_mode: bool,
    pub sample_anchor: Option<String>,
    pub current_term: String,
    pub learners: usize,
    pub classes: usize,
    pub teachers: usize,
    pub registers: usize,
    pub attendance_marks: usize,
    pub assessments: usize,
    pub marks: usize,
    pub comments: usize,
    pub payments: usize,
    pub payment_plans: usize,
    pub terms: usize,
    pub holidays: usize,
    pub key_dates: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportReport {
    pub academic_year: String,
    pub demo_mode: bool,
    pub demo_today: Option<String>,
    pub learners: usize,
    pub classes: usize,
    pub teachers: usize,
    pub registers: usize,
    pub attendance_marks: usize,
    pub assessments: usize,
    pub marks: usize,
    pub comments: usize,
    pub payments: usize,
    pub payment_plans: usize,
    pub terms: usize,
    pub holidays: usize,
    pub key_dates: usize,
    pub rejected_rows: Vec<RejectedRow>,
}

fn excel_epoch() -> NaiveDate {
    NaiveDate::from_ymd_opt(1899, 12, 30).unwrap()
}

fn cell_at(range: &Range<Data>, row: usize, col: usize) -> Option<&Data> {
    range.get_value((row as u32, col as u32))
}

fn cell_str(range: &Range<Data>, row: usize, col: usize) -> String {
    match cell_at(range, row, col) {
        Some(Data::String(s)) => s.trim().to_string(),
        Some(Data::Float(f)) => {
            if f.fract() == 0.0 {
                format!("{}", *f as i64)
            } else {
                format!("{f}")
            }
        }
        Some(Data::Int(i)) => i.to_string(),
        Some(Data::Bool(b)) => if *b { "Yes".to_string() } else { "No".to_string() },
        Some(Data::DateTime(dt)) => {
            let days = dt.as_f64().floor() as i64;
            (excel_epoch() + Duration::days(days))
                .format("%Y-%m-%d")
                .to_string()
        }
        Some(Data::DateTimeIso(s)) => s.chars().take(10).collect(),
        _ => String::new(),
    }
}

fn cell_num(range: &Range<Data>, row: usize, col: usize) -> Option<f64> {
    match cell_at(range, row, col) {
        Some(Data::Float(f)) => Some(*f),
        Some(Data::Int(i)) => Some(*i as f64),
        Some(Data::String(s)) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

fn cell_i64(range: &Range<Data>, row: usize, col: usize) -> Option<i64> {
    cell_num(range, row, col).map(|f| f.round() as i64)
}

fn cell_date(range: &Range<Data>, row: usize, col: usize) -> Option<String> {
    match cell_at(range, row, col) {
        Some(Data::DateTime(dt)) => {
            let days = dt.as_f64().floor() as i64;
            if days <= 0 {
                return None;
            }
            Some(
                (excel_epoch() + Duration::days(days))
                    .format("%Y-%m-%d")
                    .to_string(),
            )
        }
        Some(Data::Float(f)) => {
            let days = f.floor() as i64;
            if days <= 0 {
                return None;
            }
            Some(
                (excel_epoch() + Duration::days(days))
                    .format("%Y-%m-%d")
                    .to_string(),
            )
        }
        Some(Data::DateTimeIso(s)) => {
            let part: String = s.chars().take(10).collect();
            NaiveDate::parse_from_str(&part, "%Y-%m-%d")
                .ok()
                .map(|d| d.format("%Y-%m-%d").to_string())
        }
        Some(Data::String(s)) => {
            let t = s.trim();
            if t.is_empty() {
                return None;
            }
            if let Ok(d) = NaiveDate::parse_from_str(t, "%Y-%m-%d") {
                return Some(d.format("%Y-%m-%d").to_string());
            }
            if let Ok(d) = NaiveDate::parse_from_str(t, "%m/%d/%Y") {
                return Some(d.format("%Y-%m-%d").to_string());
            }
            None
        }
        _ => None,
    }
}

fn range_end_row(range: &Range<Data>) -> usize {
    range.end().map(|(r, _)| r as usize + 1).unwrap_or(0)
}

fn count_db_rows(wb: &mut Xlsx<std::io::BufReader<std::fs::File>>, name: &str) -> usize {
    let Ok(range) = wb.worksheet_range(name) else {
        return 0;
    };
    let mut n = 0;
    for r in 3..range_end_row(&range) {
        if !cell_str(&range, r, 0).is_empty() {
            n += 1;
        }
    }
    n
}

fn open_xlsm(path: &Path) -> CoreResult<Xlsx<std::io::BufReader<std::fs::File>>> {
    if !path.exists() {
        return Err(CoreError::NotFound(format!(
            "Workbook not found: {}",
            path.display()
        )));
    }
    open_workbook(path).map_err(|e| CoreError::Import(format!("Failed to open workbook: {e}")))
}

fn get_sheet(
    wb: &mut Xlsx<std::io::BufReader<std::fs::File>>,
    name: &str,
) -> CoreResult<Range<Data>> {
    wb.worksheet_range(name)
        .map_err(|e| CoreError::Import(format!("Missing or unreadable sheet '{name}': {e}")))
}

fn to_minor(major: f64) -> i64 {
    (major * 100.0).round() as i64
}

pub fn preview_xlsm(path: &Path) -> CoreResult<ImportPreview> {
    let mut wb = open_xlsm(path)?;
    let admin = get_sheet(&mut wb, "Admin")?;
    let cal = get_sheet(&mut wb, "School Calendar")?;

    let school_name = cell_str(&admin, 5, 4); // E6
    let current_term = cell_str(&admin, 35, 15); // P36
    let sample_mode = cell_str(&admin, 37, 15).eq_ignore_ascii_case("yes"); // P38
    let sample_anchor = cell_date(&admin, 38, 15); // P39

    let mut terms = 0;
    for r in 7..11 {
        if !cell_str(&cal, r, 5).is_empty() {
            terms += 1;
        }
    }
    let mut holidays = 0;
    for r in 15..25 {
        if !cell_str(&cal, r, 5).is_empty() {
            holidays += 1;
        }
    }
    let mut key_dates = 0;
    for r in 7..27 {
        if !cell_str(&cal, r, 12).is_empty() {
            key_dates += 1;
        }
    }

    let mut warnings = Vec::new();
    if sample_mode {
        warnings.push("Workbook has Sample Mode enabled (fictional demo data).".to_string());
    }

    Ok(ImportPreview {
        path: path.display().to_string(),
        school_name,
        sample_mode,
        sample_anchor,
        current_term,
        learners: count_db_rows(&mut wb, "Students DB"),
        classes: count_db_rows(&mut wb, "Classes DB"),
        teachers: count_db_rows(&mut wb, "Teachers DB"),
        registers: count_db_rows(&mut wb, "Registers DB"),
        attendance_marks: count_db_rows(&mut wb, "Attendance DB"),
        assessments: count_db_rows(&mut wb, "Assessments DB"),
        marks: count_db_rows(&mut wb, "Marks DB"),
        comments: count_db_rows(&mut wb, "Comments DB"),
        payments: count_db_rows(&mut wb, "Payments DB"),
        payment_plans: count_db_rows(&mut wb, "Payment Plans DB"),
        terms,
        holidays,
        key_dates,
        warnings,
    })
}

pub fn import_xlsm(
    conn: &mut Connection,
    actor_user_id: Option<i64>,
    path: &Path,
    options: ImportOptions,
) -> CoreResult<ImportReport> {
    let mut wb = open_xlsm(path)?;

    let admin = get_sheet(&mut wb, "Admin")?;
    let cal = get_sheet(&mut wb, "School Calendar")?;
    let comms = get_sheet(&mut wb, "Communications")?;
    let teachers_r = get_sheet(&mut wb, "Teachers DB")?;
    let classes_r = get_sheet(&mut wb, "Classes DB")?;
    let students_r = get_sheet(&mut wb, "Students DB")?;
    let registers_r = get_sheet(&mut wb, "Registers DB")?;
    let attend_r = get_sheet(&mut wb, "Attendance DB")?;
    let assess_r = get_sheet(&mut wb, "Assessments DB")?;
    let marks_r = get_sheet(&mut wb, "Marks DB")?;
    let comments_r = get_sheet(&mut wb, "Comments DB")?;
    let payments_r = get_sheet(&mut wb, "Payments DB")?;
    let plans_r = get_sheet(&mut wb, "Payment Plans DB")?;

    let mut rejected: Vec<RejectedRow> = Vec::new();
    let tx = conn.transaction()?;

    // 1. Academic year 2026 (current)
    tx.execute("UPDATE academic_year SET is_current = 0", [])?;
    tx.execute(
        "INSERT INTO academic_year (name, start_date, end_date, is_current, status)
         VALUES ('2026', '2026-01-01', '2026-12-31', 1, 'active')
         ON CONFLICT(name) DO UPDATE SET is_current = 1, status = 'active'",
        [],
    )?;
    let ay_id: i64 = tx.query_row(
        "SELECT id FROM academic_year WHERE name = '2026'",
        [],
        |r| r.get(0),
    )?;

    // 2. Clear existing school data before clean import (settings/users preserved)
    tx.execute_batch(
        "DELETE FROM attendance_mark;
         DELETE FROM register;
         DELETE FROM mark;
         DELETE FROM assessment;
         DELETE FROM report_comment;
         DELETE FROM payment;
         DELETE FROM payment_plan;
         DELETE FROM learner_optional_fee;
         DELETE FROM enrolment;
         DELETE FROM learner_guardian;
         DELETE FROM guardian;
         DELETE FROM learner;
         DELETE FROM class_subject_teacher;
         DELETE FROM class;
         DELETE FROM teacher;
         DELETE FROM grade_fee;
         DELETE FROM optional_fee;
         DELETE FROM holiday;
         DELETE FROM key_date;
         DELETE FROM term;",
    )?;

    // 3. Settings from Admin
    let school_name = cell_str(&admin, 5, 4);
    let school_address = cell_str(&admin, 6, 4);
    let school_contact = cell_str(&admin, 7, 4);
    let currency_symbol = cell_str(&admin, 8, 4);
    let use_fees = !cell_str(&admin, 9, 4).eq_ignore_ascii_case("no");
    let late_counts_present = !cell_str(&admin, 10, 4).eq_ignore_ascii_case("no");
    let risk_att = cell_num(&admin, 11, 4)
        .map(|v| if v > 1.0 { v / 100.0 } else { v })
        .unwrap_or(0.9);
    let risk_drop = cell_num(&admin, 12, 4).unwrap_or(5.0);
    let principal = cell_str(&admin, 13, 4);
    let docs_folder = cell_str(&admin, 14, 4);
    let pics_folder = options
        .pictures_folder
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| cell_str(&admin, 15, 4));
    let current_term_name = cell_str(&admin, 35, 15);
    let currency_decimals = cell_i64(&admin, 36, 15).unwrap_or(0);
    let sample_anchor = cell_date(&admin, 38, 15);
    let demo_today = if options.as_demo_mode {
        sample_anchor.clone().or_else(|| Some("2026-11-04".to_string()))
    } else {
        None
    };

    let kv_settings = [
        ("school_name", school_name),
        ("school_address", school_address),
        ("school_contact", school_contact),
        ("currency_symbol", if currency_symbol.is_empty() { "$".into() } else { currency_symbol }),
        ("currency_decimals", currency_decimals.to_string()),
        ("use_fees", if use_fees { "true".into() } else { "false".into() }),
        ("late_counts_present", if late_counts_present { "true".into() } else { "false".into() }),
        ("risk_attendance", format!("{risk_att}")),
        ("risk_drop", format!("{risk_drop}")),
        ("principal_name", principal),
        ("documents_folder", if docs_folder.is_empty() { "Documents".into() } else { docs_folder }),
        ("pictures_folder", if pics_folder.is_empty() { "Pictures".into() } else { pics_folder }),
        ("demo_mode", if options.as_demo_mode { "true".into() } else { "false".into() }),
        ("demo_today", demo_today.clone().unwrap_or_default()),
    ];
    for (k, v) in kv_settings {
        tx.execute(
            "INSERT INTO setting (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![k, v],
        )?;
    }

    // 4. Grades & Grade Fees (Admin G6:I17, cols 6..8)
    let mut grade_id_by_name: HashMap<String, i64> = HashMap::new();
    for r in 5..17 {
        let gname = cell_str(&admin, r, 6);
        if gname.is_empty() {
            continue;
        }
        tx.execute(
            "INSERT INTO grade (name, sort_order, active) VALUES (?1, ?2, 1)
             ON CONFLICT(name) DO UPDATE SET sort_order = excluded.sort_order, active = 1",
            params![gname, (r - 4) as i64],
        )?;
        let gid: i64 =
            tx.query_row("SELECT id FROM grade WHERE name = ?1", params![gname], |row| {
                row.get(0)
            })?;
        grade_id_by_name.insert(gname, gid);

        let tuition = cell_num(&admin, r, 7).unwrap_or(0.0);
        let books = cell_num(&admin, r, 8).unwrap_or(0.0);
        tx.execute(
            "INSERT INTO grade_fee (academic_year_id, grade_id, label, amount_minor, sort_order)
             VALUES (?1, ?2, 'Tuition', ?3, 1)",
            params![ay_id, gid, to_minor(tuition)],
        )?;
        tx.execute(
            "INSERT INTO grade_fee (academic_year_id, grade_id, label, amount_minor, sort_order)
             VALUES (?1, ?2, 'Books & activities', ?3, 2)",
            params![ay_id, gid, to_minor(books)],
        )?;
    }

    // 5. Optional Fees (Admin G28:H37)
    let mut opt_fee_id_by_name: HashMap<String, i64> = HashMap::new();
    for r in 27..37 {
        let oname = cell_str(&admin, r, 6);
        if oname.is_empty() {
            continue;
        }
        let amt = cell_num(&admin, r, 7).unwrap_or(0.0);
        tx.execute(
            "INSERT INTO optional_fee (academic_year_id, name, amount_minor, active)
             VALUES (?1, ?2, ?3, 1)",
            params![ay_id, oname, to_minor(amt)],
        )?;
        let fid = tx.last_insert_rowid();
        opt_fee_id_by_name.insert(oname.to_lowercase(), fid);
    }

    // 6. Default Assessments (Admin K6:L10)
    tx.execute("DELETE FROM assessment_type", [])?;
    for r in 5..10 {
        let name = cell_str(&admin, r, 10);
        if name.is_empty() {
            continue;
        }
        let weight = cell_num(&admin, r, 11).unwrap_or(0.0);
        tx.execute(
            "INSERT INTO assessment_type (name, default_weight, sort_order, active)
             VALUES (?1, ?2, ?3, 1)",
            params![name, weight, (r - 4) as i64],
        )?;
    }

    // 7. Grading Scale (Admin G20:I25)
    tx.execute("DELETE FROM grade_band", [])?;
    for r in 19..25 {
        let letter = cell_str(&admin, r, 6);
        if letter.is_empty() {
            continue;
        }
        let from = cell_num(&admin, r, 7).unwrap_or(0.0);
        let meaning = cell_str(&admin, r, 8);
        tx.execute(
            "INSERT INTO grade_band (letter, min_mark, meaning, sort_order)
             VALUES (?1, ?2, ?3, ?4)",
            params![letter, from, meaning, (r - 18) as i64],
        )?;
    }

    // 8. Pay Methods (Admin K13:K17)
    let mut pay_method_id_by_name: HashMap<String, i64> = HashMap::new();
    for r in 12..17 {
        let name = cell_str(&admin, r, 10);
        if name.is_empty() {
            continue;
        }
        tx.execute(
            "INSERT INTO pay_method (name, sort_order, active) VALUES (?1, ?2, 1)
             ON CONFLICT(name) DO UPDATE SET sort_order = excluded.sort_order, active = 1",
            params![name, (r - 11) as i64],
        )?;
        let pid: i64 = tx.query_row(
            "SELECT id FROM pay_method WHERE name = ?1",
            params![name],
            |row| row.get(0),
        )?;
        pay_method_id_by_name.insert(name.to_lowercase(), pid);
    }

    // 9. Subjects (Admin K20:K28)
    let mut subject_id_by_name: HashMap<String, i64> = HashMap::new();
    for r in 19..28 {
        let name = cell_str(&admin, r, 10);
        if name.is_empty() {
            continue;
        }
        let short_label = match name.as_str() {
            "Social Studies" => "Soc. Studies",
            "2nd Language" => "2nd Lang.",
            "Life Skills" => "Life Skills",
            "Creative Arts" => "Creative Arts",
            "Phys. Ed." => "Phys. Ed.",
            other => other,
        };
        tx.execute(
            "INSERT INTO subject (name, short_label, sort_order, active) VALUES (?1, ?2, ?3, 1)
             ON CONFLICT(name) DO UPDATE SET short_label = excluded.short_label, sort_order = excluded.sort_order, active = 1",
            params![name, short_label, (r - 18) as i64],
        )?;
        let sid: i64 = tx.query_row(
            "SELECT id FROM subject WHERE name = ?1",
            params![name],
            |row| row.get(0),
        )?;
        subject_id_by_name.insert(name, sid);
    }

    // 10. Lookup items (Relationships D19:D26, Genders D29:D31, Streams D34:D37, Statuses O6:O8)
    let lookup_ranges: &[(&str, usize, usize, usize)] = &[
        ("relationship", 3, 18, 26),
        ("gender", 3, 28, 31),
        ("stream", 3, 33, 37),
        ("student_status", 14, 5, 8),
    ];
    for &(cat, col, start_r, end_r) in lookup_ranges {
        let mut order = 0i64;
        for r in start_r..end_r {
            let val = cell_str(&admin, r, col);
            if val.is_empty() {
                continue;
            }
            order += 1;
            tx.execute(
                "INSERT INTO lookup_item (category, value, sort_order, active)
                 VALUES (?1, ?2, ?3, 1)
                 ON CONFLICT(category, value) DO UPDATE SET sort_order = excluded.sort_order, active = 1",
                params![cat, val, order],
            )?;
        }
    }

    // 11. Calendar: Terms (F8:I11), Holidays (F16:I25), Key Dates (M8:N27)
    let mut term_id_by_name: HashMap<String, i64> = HashMap::new();
    let mut term_count = 0usize;
    for r in 7..11 {
        let tname = cell_str(&cal, r, 5);
        if tname.is_empty() {
            continue;
        }
        let Some(tstart) = cell_date(&cal, r, 6) else {
            rejected.push(RejectedRow {
                sheet: "School Calendar".into(),
                row_number: r + 1,
                reason: format!("Term '{tname}' missing start date"),
            });
            continue;
        };
        let Some(tend) = cell_date(&cal, r, 7) else {
            rejected.push(RejectedRow {
                sheet: "School Calendar".into(),
                row_number: r + 1,
                reason: format!("Term '{tname}' missing end date"),
            });
            continue;
        };
        let tdue = cell_date(&cal, r, 8);
        term_count += 1;
        tx.execute(
            "INSERT INTO term (academic_year_id, name, seq, start_date, end_date, fees_due_date)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![ay_id, tname, term_count as i64, tstart, tend, tdue],
        )?;
        term_id_by_name.insert(tname, tx.last_insert_rowid());
    }
    if let Some(&cur_tid) = term_id_by_name.get(&current_term_name) {
        tx.execute(
            "INSERT INTO setting (key, value) VALUES ('current_term_id', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![cur_tid.to_string()],
        )?;
    }

    let mut holiday_count = 0usize;
    for r in 15..25 {
        let hname = cell_str(&cal, r, 5);
        if hname.is_empty() {
            continue;
        }
        let htype = cell_str(&cal, r, 7); // col H
        let Some(hdate) = cell_date(&cal, r, 8) else {
            // col I
            rejected.push(RejectedRow {
                sheet: "School Calendar".into(),
                row_number: r + 1,
                reason: format!("Holiday '{hname}' missing date"),
            });
            continue;
        };
        tx.execute(
            "INSERT INTO holiday (academic_year_id, name, holiday_type, date) VALUES (?1, ?2, ?3, ?4)",
            params![
                ay_id,
                hname,
                if htype.is_empty() { "Public holiday".into() } else { htype },
                hdate
            ],
        )?;
        holiday_count += 1;
    }

    let mut key_date_count = 0usize;
    for r in 7..27 {
        let label = cell_str(&cal, r, 12); // col M
        if label.is_empty() {
            continue;
        }
        let Some(kdate) = cell_date(&cal, r, 13) else {
            // col N
            continue;
        };
        tx.execute(
            "INSERT INTO key_date (academic_year_id, label, date) VALUES (?1, ?2, ?3)",
            params![ay_id, label, kdate],
        )?;
        key_date_count += 1;
    }

    // 12. Communications templates (G7/G8 Absent, L7/L8 Risk, G22/G23 Report, L22/L23 Fees)
    let tpl_defs = [
        ("absent", "Absence alert", 6, 6, 7, 6),
        ("risk", "At-risk e-mail", 6, 11, 7, 11),
        ("report", "Report card e-mail", 21, 6, 22, 6),
        ("fees", "Fee reminder", 21, 11, 22, 11),
    ];
    for (key, label, sr, sc, br, bc) in tpl_defs {
        let subj = cell_str(&comms, sr, sc);
        let body = cell_str(&comms, br, bc);
        if !subj.is_empty() || !body.is_empty() {
            tx.execute(
                "INSERT INTO email_template (key, label, subject, body)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(key) DO UPDATE SET subject = excluded.subject, body = excluded.body",
                params![key, label, subj, body],
            )?;
        }
    }

    // 13. Teachers DB (row 4+)
    let mut teacher_id_by_name: HashMap<String, i64> = HashMap::new();
    let mut teacher_count = 0usize;
    for r in 3..range_end_row(&teachers_r) {
        let excel_id = cell_str(&teachers_r, r, 0);
        if excel_id.is_empty() {
            continue;
        }
        let name = cell_str(&teachers_r, r, 1);
        if name.is_empty() {
            rejected.push(RejectedRow {
                sheet: "Teachers DB".into(),
                row_number: r + 1,
                reason: "Missing teacher name".into(),
            });
            continue;
        }
        let phone = cell_str(&teachers_r, r, 2);
        let email = cell_str(&teachers_r, r, 3);
        let subjects_text = cell_str(&teachers_r, r, 4);
        let notes = cell_str(&teachers_r, r, 5);
        tx.execute(
            "INSERT INTO teacher (name, phone, email, subjects_text, notes)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![name, phone, email, subjects_text, notes],
        )?;
        let tid = tx.last_insert_rowid();
        teacher_id_by_name.insert(name, tid);
        teacher_count += 1;
    }

    // 14. Classes DB (row 4+)
    let mut class_id_by_code: HashMap<String, i64> = HashMap::new();
    let mut class_count = 0usize;
    for r in 3..range_end_row(&classes_r) {
        let excel_id = cell_str(&classes_r, r, 0);
        if excel_id.is_empty() {
            continue;
        }
        let code = cell_str(&classes_r, r, 1);
        let grade_name = cell_str(&classes_r, r, 2);
        let stream = cell_str(&classes_r, r, 3);
        let teacher_name = cell_str(&classes_r, r, 4);
        let room = cell_str(&classes_r, r, 5);
        let notes = cell_str(&classes_r, r, 6);

        let Some(&grade_id) = grade_id_by_name.get(&grade_name) else {
            rejected.push(RejectedRow {
                sheet: "Classes DB".into(),
                row_number: r + 1,
                reason: format!("Unknown grade '{grade_name}' for class '{code}'"),
            });
            continue;
        };
        let teacher_id = teacher_id_by_name.get(&teacher_name).copied();
        tx.execute(
            "INSERT INTO class (academic_year_id, code, grade_id, stream, class_teacher_id, room, notes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![ay_id, code, grade_id, stream, teacher_id, room, notes],
        )?;
        class_id_by_code.insert(code, tx.last_insert_rowid());
        class_count += 1;
    }

    // 15. Students DB (row 4+)
    let mut learner_id_by_excel_id: HashMap<i64, i64> = HashMap::new();
    let mut learner_count = 0usize;
    for r in 3..range_end_row(&students_r) {
        let Some(excel_id) = cell_i64(&students_r, r, 0) else {
            continue;
        };
        let learner_no = cell_str(&students_r, r, 1);
        let first_name = cell_str(&students_r, r, 2);
        let last_name = cell_str(&students_r, r, 3);
        let class_code = cell_str(&students_r, r, 4);
        let dob = cell_date(&students_r, r, 5);
        let gender = cell_str(&students_r, r, 6);
        let status = cell_str(&students_r, r, 7);
        let enrol_date = cell_date(&students_r, r, 8).unwrap_or_else(|| "2026-01-12".to_string());
        let opt_fees_raw = cell_str(&students_r, r, 9);
        let g_name = cell_str(&students_r, r, 10);
        let g_rel = cell_str(&students_r, r, 11);
        let g_phone = cell_str(&students_r, r, 12);
        let g_email = cell_str(&students_r, r, 13);
        let address = cell_str(&students_r, r, 14);
        let medical_note = cell_str(&students_r, r, 15);
        let photo = cell_str(&students_r, r, 16);
        let notes = cell_str(&students_r, r, 17);

        let Some(&class_id) = class_id_by_code.get(&class_code) else {
            rejected.push(RejectedRow {
                sheet: "Students DB".into(),
                row_number: r + 1,
                reason: format!("Unknown class '{class_code}' for learner '{learner_no}'"),
            });
            continue;
        };

        tx.execute(
            "INSERT INTO learner (learner_no, first_name, last_name, dob, gender, status, enrolment_date, medical_note, photo_filename, notes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                learner_no,
                first_name,
                last_name,
                dob,
                gender,
                if status.is_empty() { "Active".into() } else { status.clone() },
                enrol_date,
                medical_note,
                photo,
                notes
            ],
        )?;
        let lid = tx.last_insert_rowid();
        learner_id_by_excel_id.insert(excel_id, lid);

        if !g_name.is_empty() {
            tx.execute(
                "INSERT INTO guardian (name, relationship, phone, email, address)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![g_name, g_rel, g_phone, g_email, address],
            )?;
            let gid = tx.last_insert_rowid();
            tx.execute(
                "INSERT INTO learner_guardian (learner_id, guardian_id, is_primary) VALUES (?1, ?2, 1)",
                params![lid, gid],
            )?;
        }

        tx.execute(
            "INSERT INTO enrolment (learner_id, class_id, academic_year_id, from_date, to_date, status)
             VALUES (?1, ?2, ?3, ?4, NULL, ?5)",
            params![
                lid,
                class_id,
                ay_id,
                enrol_date,
                if status.is_empty() { "Active".into() } else { status }
            ],
        )?;

        if !opt_fees_raw.is_empty() {
            for item in opt_fees_raw.split(',') {
                let key = item.trim().to_lowercase();
                if let Some(&fid) = opt_fee_id_by_name.get(&key) {
                    tx.execute(
                        "INSERT OR IGNORE INTO learner_optional_fee (learner_id, academic_year_id, optional_fee_id)
                         VALUES (?1, ?2, ?3)",
                        params![lid, ay_id, fid],
                    )?;
                }
            }
        }
        learner_count += 1;
    }

    // 16. Registers DB (row 4+)
    let mut register_id_by_key: HashMap<(i64, String), i64> = HashMap::new();
    let mut register_count = 0usize;
    let now_ts = chrono::Utc::now().to_rfc3339();
    for r in 3..range_end_row(&registers_r) {
        if cell_str(&registers_r, r, 0).is_empty() {
            continue;
        }
        let Some(reg_date) = cell_date(&registers_r, r, 1) else {
            rejected.push(RejectedRow {
                sheet: "Registers DB".into(),
                row_number: r + 1,
                reason: "Missing register date".into(),
            });
            continue;
        };
        let class_code = cell_str(&registers_r, r, 2);
        let taken_by_name = cell_str(&registers_r, r, 3);
        let present = cell_i64(&registers_r, r, 4).unwrap_or(0);
        let enrolled = cell_i64(&registers_r, r, 5).unwrap_or(0);
        let Some(&class_id) = class_id_by_code.get(&class_code) else {
            rejected.push(RejectedRow {
                sheet: "Registers DB".into(),
                row_number: r + 1,
                reason: format!("Unknown class '{class_code}'"),
            });
            continue;
        };
        let teacher_id = teacher_id_by_name.get(&taken_by_name).copied();
        tx.execute(
            "INSERT INTO register (class_id, register_date, taken_by_teacher_id, taken_by_user_id, present_count, enrolled_count, updated_at)
             VALUES (?1, ?2, ?3, NULL, ?4, ?5, ?6)",
            params![class_id, reg_date, teacher_id, present, enrolled, now_ts],
        )?;
        register_id_by_key.insert((class_id, reg_date), tx.last_insert_rowid());
        register_count += 1;
    }

    // 17. Attendance DB (row 4+)
    let mut attend_count = 0usize;
    for r in 3..range_end_row(&attend_r) {
        if cell_str(&attend_r, r, 0).is_empty() {
            continue;
        }
        let Some(excel_lid) = cell_i64(&attend_r, r, 1) else {
            continue;
        };
        let Some(mdate) = cell_date(&attend_r, r, 2) else {
            rejected.push(RejectedRow {
                sheet: "Attendance DB".into(),
                row_number: r + 1,
                reason: "Missing mark date".into(),
            });
            continue;
        };
        let class_code = cell_str(&attend_r, r, 3);
        let mark = cell_str(&attend_r, r, 4);
        let note = cell_str(&attend_r, r, 5);
        if !matches!(mark.as_str(), "A" | "L" | "E") {
            rejected.push(RejectedRow {
                sheet: "Attendance DB".into(),
                row_number: r + 1,
                reason: format!("Invalid attendance mark '{mark}'"),
            });
            continue;
        }
        let (Some(&lid), Some(&cid)) = (
            learner_id_by_excel_id.get(&excel_lid),
            class_id_by_code.get(&class_code),
        ) else {
            rejected.push(RejectedRow {
                sheet: "Attendance DB".into(),
                row_number: r + 1,
                reason: format!("Unknown learner ({excel_lid}) or class '{class_code}'"),
            });
            continue;
        };
        let Some(&rid) = register_id_by_key.get(&(cid, mdate.clone())) else {
            rejected.push(RejectedRow {
                sheet: "Attendance DB".into(),
                row_number: r + 1,
                reason: format!("No register found for {class_code} on {mdate}"),
            });
            continue;
        };
        tx.execute(
            "INSERT INTO attendance_mark (register_id, learner_id, mark, note)
             VALUES (?1, ?2, ?3, ?4)",
            params![rid, lid, mark, note],
        )?;
        attend_count += 1;
    }

    // 18. Assessments DB (row 4+)
    let mut assess_id_by_excel_id: HashMap<i64, i64> = HashMap::new();
    let mut assess_count = 0usize;
    for r in 3..range_end_row(&assess_r) {
        let Some(excel_id) = cell_i64(&assess_r, r, 0) else {
            continue;
        };
        let term_name = cell_str(&assess_r, r, 1);
        let class_code = cell_str(&assess_r, r, 2);
        let subj_name = cell_str(&assess_r, r, 3);
        let aname = cell_str(&assess_r, r, 4);
        let weight = cell_num(&assess_r, r, 5).unwrap_or(0.0);
        let out_of = cell_num(&assess_r, r, 6).unwrap_or(100.0);
        let adate = cell_date(&assess_r, r, 7);

        let (Some(&tid), Some(&cid), Some(&sid)) = (
            term_id_by_name.get(&term_name),
            class_id_by_code.get(&class_code),
            subject_id_by_name.get(&subj_name),
        ) else {
            rejected.push(RejectedRow {
                sheet: "Assessments DB".into(),
                row_number: r + 1,
                reason: format!("Unknown term '{term_name}', class '{class_code}', or subject '{subj_name}'"),
            });
            continue;
        };
        tx.execute(
            "INSERT INTO assessment (term_id, class_id, subject_id, name, weight, out_of, assessment_date)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![tid, cid, sid, aname, weight, if out_of <= 0.0 { 100.0 } else { out_of }, adate],
        )?;
        assess_id_by_excel_id.insert(excel_id, tx.last_insert_rowid());
        assess_count += 1;
    }

    // 19. Marks DB (row 4+)
    let mut mark_count = 0usize;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO mark (assessment_id, learner_id, score, updated_at)
             VALUES (?1, ?2, ?3, ?4)",
        )?;
        for r in 3..range_end_row(&marks_r) {
            if cell_str(&marks_r, r, 0).is_empty() {
                continue;
            }
            let (Some(excel_aid), Some(excel_lid), Some(score)) = (
                cell_i64(&marks_r, r, 1),
                cell_i64(&marks_r, r, 2),
                cell_num(&marks_r, r, 3),
            ) else {
                continue;
            };
            let (Some(&aid), Some(&lid)) = (
                assess_id_by_excel_id.get(&excel_aid),
                learner_id_by_excel_id.get(&excel_lid),
            ) else {
                rejected.push(RejectedRow {
                    sheet: "Marks DB".into(),
                    row_number: r + 1,
                    reason: format!("Unknown assessment ({excel_aid}) or learner ({excel_lid})"),
                });
                continue;
            };
            stmt.execute(params![aid, lid, score, now_ts])?;
            mark_count += 1;
        }
    }

    // 20. Comments DB (row 4+)
    let mut comment_count = 0usize;
    for r in 3..range_end_row(&comments_r) {
        if cell_str(&comments_r, r, 0).is_empty() {
            continue;
        }
        let Some(excel_lid) = cell_i64(&comments_r, r, 1) else {
            continue;
        };
        let term_name = cell_str(&comments_r, r, 2);
        let tc = cell_str(&comments_r, r, 3);
        let pc = cell_str(&comments_r, r, 4);
        let (Some(&lid), Some(&tid)) = (
            learner_id_by_excel_id.get(&excel_lid),
            term_id_by_name.get(&term_name),
        ) else {
            continue;
        };
        tx.execute(
            "INSERT INTO report_comment (learner_id, term_id, teacher_comment, principal_comment, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![lid, tid, tc, pc, now_ts],
        )?;
        comment_count += 1;
    }

    // 21. Payments DB (row 4+)
    let default_pm_id = *pay_method_id_by_name
        .values()
        .next()
        .ok_or_else(|| CoreError::Import("No payment methods found in Admin".into()))?;
    let mut payment_count = 0usize;
    for r in 3..range_end_row(&payments_r) {
        if cell_str(&payments_r, r, 0).is_empty() {
            continue;
        }
        let Some(excel_lid) = cell_i64(&payments_r, r, 1) else {
            continue;
        };
        let receipt_no = cell_str(&payments_r, r, 2);
        let Some(pdate) = cell_date(&payments_r, r, 3) else {
            rejected.push(RejectedRow {
                sheet: "Payments DB".into(),
                row_number: r + 1,
                reason: format!("Missing payment date for '{receipt_no}'"),
            });
            continue;
        };
        let term_name = cell_str(&payments_r, r, 4);
        let amount = cell_num(&payments_r, r, 5).unwrap_or(0.0);
        let method_name = cell_str(&payments_r, r, 6);
        let reference = cell_str(&payments_r, r, 7);
        let paid_by = cell_str(&payments_r, r, 8);
        let note = cell_str(&payments_r, r, 9);

        let (Some(&lid), Some(&tid)) = (
            learner_id_by_excel_id.get(&excel_lid),
            term_id_by_name.get(&term_name),
        ) else {
            rejected.push(RejectedRow {
                sheet: "Payments DB".into(),
                row_number: r + 1,
                reason: format!("Unknown learner ({excel_lid}) or term '{term_name}'"),
            });
            continue;
        };
        let pm_id = pay_method_id_by_name
            .get(&method_name.to_lowercase())
            .copied()
            .unwrap_or(default_pm_id);

        tx.execute(
            "INSERT INTO payment (learner_id, term_id, receipt_no, payment_date, amount_minor, pay_method_id, reference, paid_by, note, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![lid, tid, receipt_no, pdate, to_minor(amount), pm_id, reference, paid_by, note, now_ts],
        )?;
        payment_count += 1;
    }

    // 22. Payment Plans DB (row 4+)
    let mut plan_count = 0usize;
    for r in 3..range_end_row(&plans_r) {
        if cell_str(&plans_r, r, 0).is_empty() {
            continue;
        }
        let Some(excel_lid) = cell_i64(&plans_r, r, 1) else {
            continue;
        };
        let term_name = cell_str(&plans_r, r, 2);
        let agreed_on = cell_date(&plans_r, r, 3).unwrap_or_else(|| "2026-10-01".to_string());
        let instalment = cell_num(&plans_r, r, 4).unwrap_or(0.0);
        let Some(next_due) = cell_date(&plans_r, r, 5) else {
            rejected.push(RejectedRow {
                sheet: "Payment Plans DB".into(),
                row_number: r + 1,
                reason: "Missing next due date".into(),
            });
            continue;
        };
        let note = cell_str(&plans_r, r, 6);
        let (Some(&lid), Some(&tid)) = (
            learner_id_by_excel_id.get(&excel_lid),
            term_id_by_name.get(&term_name),
        ) else {
            continue;
        };
        tx.execute(
            "INSERT INTO payment_plan (learner_id, term_id, agreed_on, instalment_minor, next_due_date, note, active)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1)",
            params![lid, tid, agreed_on, to_minor(instalment), next_due, note],
        )?;
        plan_count += 1;
    }

    write_audit(
        &tx,
        actor_user_id,
        "import_xlsm",
        "workbook",
        &path.file_name().and_then(|n| n.to_str()).unwrap_or("workbook.xlsm"),
        &format!(
            "Imported {learner_count} learners, {class_count} classes, {teacher_count} teachers, {register_count} registers, {mark_count} marks, {payment_count} payments"
        ),
        None,
        Some(&json!({ "demo_mode": options.as_demo_mode, "rejected_count": rejected.len() })),
    )?;

    tx.commit()?;

    Ok(ImportReport {
        academic_year: "2026".to_string(),
        demo_mode: options.as_demo_mode,
        demo_today,
        learners: learner_count,
        classes: class_count,
        teachers: teacher_count,
        registers: register_count,
        attendance_marks: attend_count,
        assessments: assess_count,
        marks: mark_count,
        comments: comment_count,
        payments: payment_count,
        payment_plans: plan_count,
        terms: term_count,
        holidays: holiday_count,
        key_dates: key_date_count,
        rejected_rows: rejected,
    })
}

/// Clears all transactional and people data while keeping Admin lists, templates, and users.
pub fn clear_sample_data(conn: &mut Connection, actor: &UserDto) -> CoreResult<()> {
    require_role(actor, &[Role::Admin])?;
    let tx = conn.transaction()?;
    tx.execute_batch(
        "DELETE FROM attendance_mark;
         DELETE FROM register;
         DELETE FROM mark;
         DELETE FROM assessment;
         DELETE FROM report_comment;
         DELETE FROM payment;
         DELETE FROM payment_plan;
         DELETE FROM learner_optional_fee;
         DELETE FROM enrolment;
         DELETE FROM learner_guardian;
         DELETE FROM guardian;
         DELETE FROM learner;
         DELETE FROM class_subject_teacher;
         DELETE FROM class;
         DELETE FROM teacher;
         DELETE FROM email_outbox;",
    )?;
    let resets = [
        ("school_name", "Your School Name"),
        ("school_address", "Street, Town"),
        ("school_contact", "Phone · E-mail"),
        ("demo_mode", "false"),
        ("demo_today", ""),
    ];
    for (k, v) in resets {
        tx.execute(
            "INSERT INTO setting (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![k, v],
        )?;
    }
    write_audit(
        &tx,
        Some(actor.id),
        "clear_sample_data",
        "workbook",
        "sample",
        "Cleared all sample data and disabled Demo Mode",
        None,
        None,
    )?;
    tx.commit()?;
    Ok(())
}
