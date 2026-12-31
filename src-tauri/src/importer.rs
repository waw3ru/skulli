use crate::models::{ImportCount, ImportRejectedRow, ImportResponse};
use calamine::{DataType, Reader, Xlsx};
use chrono::NaiveDate;
use std::collections::HashMap;
use std::io::Cursor;
use std::path::Path;

use rusqlite::{params, Connection};

// ---------------------------------------------------------------------------
// small value objects
// ---------------------------------------------------------------------------

struct TermRow { name: String, start: String, end: String, due: String }
struct HolidayRow { date: String, name: String, ty: String }
struct KeyDateRow { term: String, title: String, date: String, kind: String }
struct GradeRow { name: String, tuition: f64, books: f64 }
struct OptionalFeeRow { name: String, amount: f64 }
struct TeacherRow { name: String, phone: Option<String>, email: Option<String> }
struct ClassRow { label: String, grade: String, stream: String, teacher: String, room: Option<String>, notes: Option<String> }
struct LearnerRow {
    id: String, learner_no: String, first: String, last: String, class: String,
    dob: Option<String>, gender: Option<String>, status: String, enrolment: Option<String>,
    optional_fees: Option<String>, guardian: Option<String>, relationship: Option<String>,
    phone: Option<String>, email: Option<String>, address: Option<String>, medical: Option<String>,
    photo: Option<String>, notes: Option<String>,
}
struct PaymentRow {
    receipt: String, student_id: String, date: String, term: String, amount: f64,
    method: Option<String>, reference: Option<String>, paid_by: Option<String>, note: Option<String>,
}
struct PlanRow { student_id: String, term: String, agreed_on: String, instalment: f64, next_due: String, note: Option<String> }
struct CommentRow { learner_id: String, term: String, teacher: Option<String>, principal: Option<String> }
struct RegisterRow { id: String, date: String, class: String, taken_by: String, present: i64, enrolled: i64 }
struct AttendanceRow { learner_id: String, date: String, class: String, mark: String, note: Option<String> }
struct AssessmentRow { id: String, term: String, class: String, subject: String, name: String, weight: i64, out_of: i64, date: Option<String> }
struct MarkRow { id: String, assessment_id: String, learner_id: String, mark: i64 }

// ---------------------------------------------------------------------------
// cell helpers
// ---------------------------------------------------------------------------

fn cell_str(row: &[DataType], col: usize) -> Option<String> {
    match row.get(col) {
        Some(DataType::String(s)) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Some(DataType::Int(i)) => Some(i.to_string()),
        Some(DataType::Float(f)) => {
            if (f - f.round()).abs() < f64::EPSILON { Some(f.round().to_string()) }
            else { Some(f.to_string()) }
        }
        Some(DataType::DateTime(dt)) => Some(dt.format("%Y-%m-%d").to_string()),
        _ => None,
    }
}

fn cell_opt_str(row: &[DataType], col: usize) -> Option<String> {
    match row.get(col) {
        Some(DataType::String(s)) => { let t = s.trim(); if t.is_empty() { None } else { Some(t.to_string()) } }
        Some(DataType::Int(i)) => Some(i.to_string()),
        Some(DataType::Float(f)) => Some(f.to_string()),
        Some(DataType::DateTime(dt)) => Some(dt.format("%Y-%m-%d").to_string()),
        _ => None,
    }
}

fn cell_f64(row: &[DataType], col: usize) -> Option<f64> {
    match row.get(col) {
        Some(DataType::Int(i)) => Some(*i as f64),
        Some(DataType::Float(f)) => Some(*f),
        Some(DataType::String(s)) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

fn cell_i64(row: &[DataType], col: usize) -> Option<i64> {
    match row.get(col) {
        Some(DataType::Int(i)) => Some(*i),
        Some(DataType::Float(f)) => Some(*f as i64),
        Some(DataType::String(s)) => s.trim().parse::<i64>().ok(),
        _ => None,
    }
}

fn serial_to_date(serial: f64) -> Option<String> {
    let base = NaiveDate::from_ymd_opt(1899, 12, 30)?;
    let days = serial.round() as i64;
    base.checked_add_days(chrono::Days::new(days as u64)).map(|d| d.format("%Y-%m-%d").to_string())
}

fn parse_date(cell: Option<String>) -> Option<String> {
    let s = cell?;
    if NaiveDate::parse_from_str(&s, "%Y-%m-%d").is_ok() { return Some(s); }
    if let Ok(f) = s.parse::<f64>() { return serial_to_date(f); }
    for fmt in &["%d/%m/%Y", "%m/%d/%Y", "%Y/%m/%d", "%d-%m-%Y", "%m-%d-%Y"] {
        if let Ok(d) = NaiveDate::parse_from_str(&s, fmt) { return Some(d.format("%Y-%m-%d").to_string()); }
    }
    None
}

fn to_minor(dollars: f64) -> i64 { (dollars.round() * 100.0) as i64 }

// ---------------------------------------------------------------------------
// open workbook (.xlsm is zip-based xlsx)
// ---------------------------------------------------------------------------

fn open_workbook(path: &str) -> Result<Xlsx<Cursor<Vec<u8>>>, String> {
    if let Ok(f) = std::fs::File::open(path) {
        if let Ok(x) = Xlsx::new(f) { return Ok(x); }
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    Xlsx::new(Cursor::new(bytes)).map_err(|e| e.to_string())
}

fn sheet<'a>(xlsx: &'a mut Xlsx<Cursor<Vec<u8>>>, name: &str) -> Result<&'a calamine::Range<DataType>, String> {
    xlsx.worksheet_range(name).map_err(|e| format!("sheet '{name}': {e}"))
}

fn cell_at(xlsx: &mut Xlsx<Cursor<Vec<u8>>>, sheet: &str, addr: &str) -> Option<String> {
    let (col, row) = parse_addr(addr);
    let range = match sheet(xlsx, sheet) { Ok(r) => r, Err(_) => return None };
    cell_opt_str(range.get(row).unwrap_or(&[]), col)
}

fn parse_addr(addr: &str) -> (usize, usize) {
    let mut col = 0usize; let mut row = 0usize; let mut in_num = false;
    for ch in addr.chars() {
        if ch.is_ascii_digit() { in_num = true; row = row * 10 + (ch as u64 - b'0' as u64) as usize; }
        else { col = col * 26 + (ch.to_ascii_uppercase() as u8 - b'A' + 1) as usize; }
    }
    (col - 1, row - 1)
}

fn read_list_col(xlsx: &mut Xlsx<Cursor<Vec<u8>>>, sheet: &str, col_letter: &str, start: usize, end: usize) -> Vec<String> {
    let (col, _) = parse_addr(col_letter);
    let mut out = Vec::new();
    if let Ok(range) = sheet(xlsx, sheet) {
        for r in (start - 1)..=(end - 1) {
            if let Some(v) = cell_opt_str(range.get(r).unwrap_or(&[]), col) { out.push(v); }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Admin settings readers
// ---------------------------------------------------------------------------

struct AdminSettings {
    school_name: Option<String>, school_address: Option<String>, school_contact: Option<String>,
    currency_symbol: Option<String>, use_fees: Option<String>, count_late: Option<String>,
    risk_attendance: Option<String>, risk_drop: Option<String>, principal: Option<String>,
    picture_folder: Option<String>, current_term: Option<String>, currency_decimals: Option<String>,
    sample_mode: Option<String>, sample_anchor: Option<String>,
    grades: Vec<GradeRow>, optional_fees: Vec<OptionalFeeRow>, subjects: Vec<String>,
    pay_methods: Vec<String>, grade_bands: Vec<(String, i64, String)>,
    relationships: Vec<String>, genders: Vec<String>, streams: Vec<String>, student_statuses: Vec<String>,
}

fn read_admin_settings(xlsx: &mut Xlsx<Cursor<Vec<u8>>>, _rejected: &mut Vec<ImportRejectedRow>) -> AdminSettings {
    AdminSettings {
        school_name: cell_at(xlsx, "Admin", "E6"),
        school_address: cell_at(xlsx, "Admin", "E7"),
        school_contact: cell_at(xlsx, "Admin", "E8"),
        currency_symbol: cell_at(xlsx, "Admin", "E9"),
        use_fees: cell_at(xlsx, "Admin", "E10"),
        count_late: cell_at(xlsx, "Admin", "E11"),
        risk_attendance: cell_at(xlsx, "Admin", "E12"),
        risk_drop: cell_at(xlsx, "Admin", "E13"),
        principal: cell_at(xlsx, "Admin", "E14"),
        picture_folder: cell_at(xlsx, "Admin", "E16"),
        current_term: cell_at(xlsx, "Admin", "P36"),
        currency_decimals: cell_at(xlsx, "Admin", "P37"),
        sample_mode: cell_at(xlsx, "Admin", "P38"),
        sample_anchor: cell_at(xlsx, "Admin", "P39"),
        grades: read_grade_list(xlsx),
        optional_fees: read_optional_fee_list(xlsx),
        subjects: read_subject_list(xlsx),
        pay_methods: read_pay_method_list(xlsx),
        grade_bands: read_grade_band_list(xlsx),
        relationships: read_list_col(xlsx, "Admin", "D", 19, 26),
        genders: read_list_col(xlsx, "Admin", "D", 29, 31),
        streams: read_list_col(xlsx, "Admin", "D", 34, 37),
        student_statuses: read_list_col(xlsx, "Admin", "O", 6, 8),
    }
}

fn read_grade_list(xlsx: &mut Xlsx<Cursor<Vec<u8>>>) -> Vec<GradeRow> {
    let mut out = Vec::new();
    if let Ok(range) = sheet(xlsx, "Admin") {
        for r in 5..=16 {
            let row = match range.get(r) { Some(r) => r, None => continue };
            let name = cell_opt_str(row, 6);
            if name.is_none() { continue; }
            let tuition = cell_f64(row, 7).unwrap_or(0.0);
            let books = cell_f64(row, 8).unwrap_or(0.0);
            out.push(GradeRow { name: name.unwrap(), tuition, books });
        }
    }
    out
}

fn read_optional_fee_list(xlsx: &mut Xlsx<Cursor<Vec<u8>>>) -> Vec<OptionalFeeRow> {
    let mut out = Vec::new();
    if let Ok(range) = sheet(xlsx, "Admin") {
        for r in 27..=36 {
            let row = match range.get(r) { Some(r) => r, None => continue };
            let name = cell_opt_str(row, 6);
            if name.is_none() { continue; }
            let amount = cell_f64(row, 7).unwrap_or(0.0);
            out.push(OptionalFeeRow { name: name.unwrap(), amount });
        }
    }
    out
}

fn read_subject_list(xlsx: &mut Xlsx<Cursor<Vec<u8>>>) -> Vec<String> {
    read_list_col(xlsx, "Admin", "K", 20, 28)
}

fn read_pay_method_list(xlsx: &mut Xlsx<Cursor<Vec<u8>>>) -> Vec<String> {
    read_list_col(xlsx, "Admin", "K", 13, 17)
}

fn read_grade_band_list(xlsx: &mut Xlsx<Cursor<Vec<u8>>>) -> Vec<(String, i64, String)> {
    let mut out = Vec::new();
    if let Ok(range) = sheet(xlsx, "Admin") {
        for r in 19..=24 {
            let row = match range.get(r) { Some(r) => r, None => continue };
            let grade = cell_opt_str(row, 6);
            if grade.is_none() { continue; }
            let from = cell_i64(row, 7).unwrap_or(0);
            let meaning = cell_opt_str(row, 8).unwrap_or_default();
            out.push((grade.unwrap(), from, meaning));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// School Calendar readers
// ---------------------------------------------------------------------------

fn read_terms(xlsx: &mut Xlsx<Cursor<Vec<u8>>>, rejected: &mut Vec<ImportRejectedRow>) -> Vec<TermRow> {
    let mut out = Vec::new();
    if let Ok(range) = sheet(xlsx, "School Calendar") {
        for r in 7..=9 {
            let row = match range.get(r) { Some(r) => r, None => continue };
            let name = cell_opt_str(row, 5);
            if name.is_none() { continue; }
            let start = parse_date(cell_opt_str(row, 6));
            let end = parse_date(cell_opt_str(row, 7));
            let due = parse_date(cell_opt_str(row, 8));
            match (&start, &end, &due) {
                (Some(s), Some(e), Some(d)) => out.push(TermRow { name: name.unwrap(), start: s.clone(), end: e.clone(), due: d.clone() }),
                _ => rejected.push(ImportRejectedRow { table: "term".into(), row: r + 1, reason: "missing/invalid dates".into() }),
            }
        }
    }
    out
}

fn read_holidays(xlsx: &mut Xlsx<Cursor<Vec<u8>>>, rejected: &mut Vec<ImportRejectedRow>) -> Vec<HolidayRow> {
    let mut out = Vec::new();
    if let Ok(range) = sheet(xlsx, "School Calendar") {
        for r in 15..=17 {
            let row = match range.get(r) { Some(r) => r, None => continue };
            let name = cell_opt_str(row, 5).unwrap_or_else(|| format!("holiday {}", r + 1));
            let ty = cell_opt_str(row, 7).unwrap_or_else(|| "holiday".into());
            let date = parse_date(cell_opt_str(row, 8));
            match date {
                Some(d) => out.push(HolidayRow { date: d, name, ty }),
                None => rejected.push(ImportRejectedRow { table: "holiday".into(), row: r + 1, reason: "invalid date".into() }),
            }
        }
    }
    out
}

fn read_key_dates(xlsx: &mut Xlsx<Cursor<Vec<u8>>>, term_ids: &HashMap<String, i64>, rejected: &mut Vec<ImportRejectedRow>) -> Vec<KeyDateRow> {
    let mut out = Vec::new();
    if let Ok(range) = sheet(xlsx, "School Calendar") {
        for r in 7..=11 {
            let row = match range.get(r) { Some(r) => r, None => continue };
            let title = cell_opt_str(row, 12);
            let date = parse_date(cell_opt_str(row, 13));
            match (title, date) {
                (Some(t), Some(d)) => out.push(KeyDateRow { term: "Term 3".into(), title: t, date: d, kind: "event".into() }),
                (Some(_), None) | (None, Some(_)) => rejected.push(ImportRejectedRow { table: "key_date".into(), row: r + 1, reason: "missing title or date".into() }),
                _ => {}
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// DB sheet readers
// ---------------------------------------------------------------------------

fn read_students(xlsx: &mut Xlsx<Cursor<Vec<u8>>>, rejected: &mut Vec<ImportRejectedRow>) -> Vec<LearnerRow> {
    let mut out = Vec::new();
    if let Ok(range) = sheet(xlsx, "Students DB") {
        for r in 3..range.rows().len() {
            let row = match range.get(r) { Some(r) => r, None => continue };
            let id = cell_str(row, 0);
            if id.is_none() { continue; }
            let learner_no = cell_opt_str(row, 1);
            let first = cell_opt_str(row, 2);
            let last = cell_opt_str(row, 3);
            let class = cell_opt_str(row, 4);
            if first.is_none() || last.is_none() || class.is_none() {
                rejected.push(ImportRejectedRow { table: "learner".into(), row: r + 1, reason: "missing name/class".into() });
                continue;
            }
            out.push(LearnerRow {
                id: id.unwrap(),
                learner_no: learner_no.unwrap_or_default(),
                first: first.unwrap(), last: last.unwrap(), class: class.unwrap(),
                dob: parse_date(cell_opt_str(row, 5)),
                gender: cell_opt_str(row, 6),
                status: cell_opt_str(row, 7).unwrap_or_else(|| "Active".into()),
                enrolment: parse_date(cell_opt_str(row, 8)),
                optional_fees: cell_opt_str(row, 9),
                guardian: cell_opt_str(row, 10),
                relationship: cell_opt_str(row, 11),
                phone: cell_opt_str(row, 12),
                email: cell_opt_str(row, 13),
                address: cell_opt_str(row, 14),
                medical: cell_opt_str(row, 15),
                photo: cell_opt_str(row, 16),
                notes: cell_opt_str(row, 17),
            });
        }
    }
    out
}

fn read_classes(xlsx: &mut Xlsx<Cursor<Vec<u8>>>, _rejected: &mut Vec<ImportRejectedRow>) -> Vec<ClassRow> {
    let mut out = Vec::new();
    if let Ok(range) = sheet(xlsx, "Classes DB") {
        for r in 3..range.rows().len() {
            let row = match range.get(r) { Some(r) => r, None => continue };
            let label = cell_opt_str(row, 1);
            if label.is_none() { continue; }
            out.push(ClassRow {
                label: label.unwrap(),
                grade: cell_opt_str(row, 2).unwrap_or_default(),
                stream: cell_opt_str(row, 3).unwrap_or_default(),
                teacher: cell_opt_str(row, 4).unwrap_or_default(),
                room: cell_opt_str(row, 5),
                notes: cell_opt_str(row, 6),
            });
        }
    }
    out
}

fn read_teachers(xlsx: &mut Xlsx<Cursor<Vec<u8>>>, _rejected: &mut Vec<ImportRejectedRow>) -> Vec<TeacherRow> {
    let mut out = Vec::new();
    if let Ok(range) = sheet(xlsx, "Teachers DB") {
        for r in 3..range.rows().len() {
            let row = match range.get(r) { Some(r) => r, None => continue };
            let name = cell_opt_str(row, 1);
            if name.is_none() { continue; }
            out.push(TeacherRow { name: name.unwrap(), phone: cell_opt_str(row, 2), email: cell_opt_str(row, 3) });
        }
    }
    out
}

fn read_registers(xlsx: &mut Xlsx<Cursor<Vec<u8>>>, rejected: &mut Vec<ImportRejectedRow>) -> Vec<RegisterRow> {
    let mut out = Vec::new();
    if let Ok(range) = sheet(xlsx, "Registers DB") {
        for r in 3..range.rows().len() {
            let row = match range.get(r) { Some(r) => r, None => continue };
            let id = cell_str(row, 0);
            if id.is_none() { continue; }
            let date = parse_date(cell_opt_str(row, 1));
            let class = cell_opt_str(row, 2);
            match (date, class) {
                (Some(d), Some(c)) => out.push(RegisterRow { id: id.unwrap(), date: d, class: c, taken_by: cell_opt_str(row, 3).unwrap_or_default(), present: cell_i64(row, 4).unwrap_or(0), enrolled: cell_i64(row, 5).unwrap_or(0) }),
                _ => rejected.push(ImportRejectedRow { table: "register".into(), row: r + 1, reason: "invalid date/class".into() }),
            }
        }
    }
    out
}

fn read_attendance(xlsx: &mut Xlsx<Cursor<Vec<u8>>>, rejected: &mut Vec<ImportRejectedRow>) -> Vec<AttendanceRow> {
    let mut out = Vec::new();
    if let Ok(range) = sheet(xlsx, "Attendance DB") {
        for r in 3..range.rows().len() {
            let row = match range.get(r) { Some(r) => r, None => continue };
            let lid = cell_str(row, 1);
            if lid.is_none() { continue; }
            let date = parse_date(cell_opt_str(row, 2));
            let class = cell_opt_str(row, 3);
            let mark = cell_opt_str(row, 4);
            match (date, class, mark) {
                (Some(d), Some(c), Some(m)) => out.push(AttendanceRow { learner_id: lid.unwrap(), date: d, class: c, mark: m, note: cell_opt_str(row, 5) }),
                _ => rejected.push(ImportRejectedRow { table: "attendance_mark".into(), row: r + 1, reason: "invalid date/class/mark".into() }),
            }
        }
    }
    out
}

fn read_assessments(xlsx: &mut Xlsx<Cursor<Vec<u8>>>, rejected: &mut Vec<ImportRejectedRow>) -> Vec<AssessmentRow> {
    let mut out = Vec::new();
    if let Ok(range) = sheet(xlsx, "Assessments DB") {
        for r in 3..range.rows().len() {
            let row = match range.get(r) { Some(r) => r, None => continue };
            let id = cell_str(row, 0);
            if id.is_none() { continue; }
            let term = cell_opt_str(row, 1);
            let class = cell_opt_str(row, 2);
            let subject = cell_opt_str(row, 3);
            let name = cell_opt_str(row, 4);
            if term.is_none() || class.is_none() || subject.is_none() || name.is_none() {
                rejected.push(ImportRejectedRow { table: "assessment".into(), row: r + 1, reason: "missing required field".into() });
                continue;
            }
            out.push(AssessmentRow {
                id: id.unwrap(), term: term.unwrap(), class: class.unwrap(), subject: subject.unwrap(),
                name: name.unwrap(), weight: cell_i64(row, 5).unwrap_or(0), out_of: cell_i64(row, 6).unwrap_or(100),
                date: parse_date(cell_opt_str(row, 7)),
            });
        }
    }
    out
}

fn read_marks(xlsx: &mut Xlsx<Cursor<Vec<u8>>>, rejected: &mut Vec<ImportRejectedRow>) -> Vec<MarkRow> {
    let mut out = Vec::new();
    if let Ok(range) = sheet(xlsx, "Marks DB") {
        for r in 3..range.rows().len() {
            let row = match range.get(r) { Some(r) => r, None => continue };
            let id = cell_str(row, 0);
            if id.is_none() { continue; }
            let aid = cell_str(row, 1);
            let lid = cell_str(row, 2);
            let mark = cell_i64(row, 3);
            if aid.is_none() || lid.is_none() || mark.is_none() {
                rejected.push(ImportRejectedRow { table: "mark".into(), row: r + 1, reason: "missing assessment/learner/mark".into() });
                continue;
            }
            out.push(MarkRow { id: id.unwrap(), assessment_id: aid.unwrap(), learner_id: lid.unwrap(), mark: mark.unwrap() });
        }
    }
    out
}

fn read_payments(xlsx: &mut Xlsx<Cursor<Vec<u8>>>, rejected: &mut Vec<ImportRejectedRow>) -> Vec<PaymentRow> {
    let mut out = Vec::new();
    if let Ok(range) = sheet(xlsx, "Payments DB") {
        for r in 3..range.rows().len() {
            let row = match range.get(r) { Some(r) => r, None => continue };
            let receipt = cell_opt_str(row, 2);
            let student_id = cell_str(row, 1);
            let date = parse_date(cell_opt_str(row, 3));
            let term = cell_opt_str(row, 4);
            if receipt.is_none() || student_id.is_none() || date.is_none() || term.is_none() {
                rejected.push(ImportRejectedRow { table: "payment".into(), row: r + 1, reason: "missing required field".into() });
                continue;
            }
            out.push(PaymentRow { receipt: receipt.unwrap(), student_id: student_id.unwrap(), date: date.unwrap(), term: term.unwrap(), amount: cell_f64(row, 5).unwrap_or(0.0), method: cell_opt_str(row, 6), reference: cell_opt_str(row, 7), paid_by: cell_opt_str(row, 8), note: cell_opt_str(row, 9) });
        }
    }
    out
}

fn read_plans(xlsx: &mut Xlsx<Cursor<Vec<u8>>>, rejected: &mut Vec<ImportRejectedRow>) -> Vec<PlanRow> {
    let mut out = Vec::new();
    if let Ok(range) = sheet(xlsx, "Payment Plans DB") {
        for r in 3..range.rows().len() {
            let row = match range.get(r) { Some(r) => r, None => continue };
            let student_id = cell_str(row, 1);
            let term = cell_opt_str(row, 2);
            let agreed_on = parse_date(cell_opt_str(row, 3));
            let next_due = parse_date(cell_opt_str(row, 5));
            if student_id.is_none() || term.is_none() || agreed_on.is_none() || next_due.is_none() {
                rejected.push(ImportRejectedRow { table: "payment_plan".into(), row: r + 1, reason: "missing required field".into() });
                continue;
            }
            out.push(PlanRow { student_id: student_id.unwrap(), term: term.unwrap(), agreed_on: agreed_on.unwrap(), instalment: cell_f64(row, 4).unwrap_or(0.0), next_due: next_due.unwrap(), note: cell_opt_str(row, 6) });
        }
    }
    out
}

fn read_comments(xlsx: &mut Xlsx<Cursor<Vec<u8>>>, _rejected: &mut Vec<ImportRejectedRow>) -> Vec<CommentRow> {
    let mut out = Vec::new();
    if let Ok(range) = sheet(xlsx, "Comments DB") {
        for r in 3..range.rows().len() {
            let row = match range.get(r) { Some(r) => r, None => continue };
            let lid = cell_str(row, 1);
            if lid.is_none() { continue; }
            out.push(CommentRow { learner_id: lid.unwrap(), term: cell_opt_str(row, 2).unwrap_or_default(), teacher: cell_opt_str(row, 3), principal: cell_opt_str(row, 4) });
        }
    }
    out
}

fn read_email_templates(xlsx: &mut Xlsx<Cursor<Vec<u8>>>, _rejected: &mut Vec<ImportRejectedRow>) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    if let Ok(range) = sheet(xlsx, "Communications") {
        macro_rules! tpl { ($kind:expr, $r:expr, $c:expr) => { if let Some(s) = cell_opt_str(range.get($r).unwrap_or(&[]), $c) { if let Some(m) = cell_opt_str(range.get($r + 1).unwrap_or(&[]), $c) { out.push(($kind.into(), s, m)); } } }; }
        tpl!("absence", 6, 6);
        tpl!("at_risk", 6, 10);
        tpl!("report_card", 21, 6);
        tpl!("fee_reminder", 21, 10);
    }
    out
}

// ---------------------------------------------------------------------------
// DB inserts
// ---------------------------------------------------------------------------

fn insert_setting(conn: &Connection, key: &str, val: &str) {
    let _ = conn.execute("INSERT INTO setting(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=?2", params![key, val]);
}

fn insert_year(conn: &Connection, name: &str, start: &str, end: &str, current: bool) -> i64 {
    let _ = conn.execute("INSERT INTO academic_year(name,start_date,end_date,is_current) VALUES(?1,?2,?3,?4) ON CONFLICT(name) DO UPDATE SET start_date=?2,end_date=?3,is_current=?4", params![name,start,end,current as i64]);
    conn.query_row("SELECT id FROM academic_year WHERE name = ?1", [name], |r| r.get(0)).unwrap_or(1)
}

fn insert_term(conn: &Connection, year_id: i64, name: &str, start: &str, end: &str, due: &str) -> i64 {
    let _ = conn.execute("INSERT INTO term(year_id,name,start_date,end_date,fees_due) VALUES(?1,?2,?3,?4,?5) ON CONFLICT(year_id,name) DO UPDATE SET start_date=?3,end_date=?4,fees_due=?5", params![year_id,name,start,end,due]);
    conn.query_row("SELECT id FROM term WHERE year_id=?1 AND name=?2", params![year_id,name], |r| r.get(0)).unwrap_or(0)
}

fn insert_grade(conn: &Connection, name: &str, tuition: i64, books: i64) -> i64 {
    let _ = conn.execute("INSERT INTO grade(name,tuition_minor,books_activities_minor) VALUES(?1,?2,?3) ON CONFLICT(name) DO UPDATE SET tuition_minor=?2,books_activities_minor=?3", params![name,tuition,books]);
    conn.query_row("SELECT id FROM grade WHERE name=?1", [name], |r| r.get(0)).unwrap_or(0)
}

fn insert_subject(conn: &Connection, name: &str) -> i64 {
    let _ = conn.execute("INSERT INTO subject(name) VALUES(?1) ON CONFLICT(name) DO NOTHING", [name]);
    conn.query_row("SELECT id FROM subject WHERE name=?1", [name], |r| r.get(0)).unwrap_or(0)
}

fn insert_teacher(conn: &Connection, name: &str, phone: &str, email: &str) -> i64 {
    let _ = conn.execute("INSERT INTO teacher(name,phone,email) VALUES(?1,?2,?3) ON CONFLICT(name) DO UPDATE SET phone=?2,email=?3", params![name,phone,email]);
    conn.query_row("SELECT id FROM teacher WHERE name=?1", [name], |r| r.get(0)).unwrap_or(0)
}

fn insert_class(conn: &Connection, label: &str, grade_id: i64, stream: &str, teacher_id: Option<i64>, room: &str, notes: &str) -> i64 {
    let _ = conn.execute("INSERT INTO class(label,grade_id,stream,teacher_id,room,notes) VALUES(?1,?2,?3,?4,?5,?6) ON CONFLICT(grade_id,stream,label) DO UPDATE SET teacher_id=?4,room=?5,notes=?6", params![label,grade_id,stream,teacher_id,room,notes]);
    conn.query_row("SELECT id FROM class WHERE label=?1 AND grade_id=?2", params![label,grade_id], |r| r.get(0)).unwrap_or(0)
}

fn insert_learner(conn: &Connection, lr: &LearnerRow, pictures_dir: &str) -> i64 {
    let photo = lr.photo.as_ref().map(|p| {
        if Path::new(p).is_absolute() { p.clone() } else { format!("{}/{}", pictures_dir, p) }
    });
    let _ = conn.execute("INSERT INTO learner(learner_no,first_name,last_name,dob,gender,status,enrolment_date,address,medical_note,photo_path,notes,archived) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,0) ON CONFLICT(learner_no) DO UPDATE SET first_name=excluded.first_name,last_name=excluded.last_name,dob=excluded.dob,gender=excluded.gender,status=excluded.status,enrolment_date=excluded.enrolment_date,address=excluded.address,medical_note=excluded.medical_note,photo_path=excluded.photo_path,notes=excluded.notes", params![lr.learner_no,lr.first,lr.last,lr.dob,lr.gender,lr.status,lr.enrolment,lr.address,lr.medical,photo,lr.notes]);
    conn.query_row("SELECT id FROM learner WHERE learner_no=?1", [&lr.learner_no], |r| r.get(0)).unwrap_or(0)
}

fn insert_guardian(conn: &Connection, learner_id: i64, g: &LearnerRow) {
    if g.guardian.is_none() { return; }
    let _ = conn.execute("INSERT INTO guardian(learner_id,name,relationship,phone,email) VALUES(?1,?2,?3,?4,?5)", params![learner_id,g.guardian,g.relationship,g.phone,g.email]);
}

fn insert_enrolment(conn: &Connection, learner_id: i64, class_id: i64, year_id: i64, from: &str, status: &str) {
    let _ = conn.execute("INSERT INTO enrolment(learner_id,class_id,year_id,from_date,to_date,status) VALUES(?1,?2,?3,?4,NULL,?5)", params![learner_id,class_id,year_id,from,status]);
}

fn insert_optional_fee(conn: &Connection, name: &str, amount: i64) -> i64 {
    let _ = conn.execute("INSERT INTO optional_fee(name,amount_minor) VALUES(?1,?2) ON CONFLICT(name) DO UPDATE SET amount_minor=?2", params![name,amount]);
    conn.query_row("SELECT id FROM optional_fee WHERE name=?1", [name], |r| r.get(0)).unwrap_or(0)
}

fn insert_register(conn: &Connection, class_id: i64, reg: &RegisterRow) -> i64 {
    let _ = conn.execute("INSERT INTO register(id,class_id,date,taken_by,present_count,enrolled_count,taken_at) VALUES(?1,?2,?3,?4,?5,?6,datetime('now')) ON CONFLICT(id) DO UPDATE SET class_id=?2,date=?3,taken_by=?4,present_count=?5,enrolled_count=?6", params![reg.id,class_id,reg.date,reg.taken_by,reg.present,reg.enrolled]);
    reg.id.parse::<i64>().unwrap_or(0)
}

fn insert_attendance_mark(conn: &Connection, register_id: i64, am: &AttendanceRow) {
    let _ = conn.execute("INSERT INTO attendance_mark(register_id,learner_id,mark,note) VALUES(?1,?2,?3,?4)", params![register_id, am.learner_id.parse::<i64>().unwrap_or(0), am.mark, am.note]);
}

fn insert_assessment_type(conn: &Connection, name: &str) -> i64 {
    let _ = conn.execute("INSERT INTO assessment_type(name) VALUES(?1) ON CONFLICT(name) DO NOTHING", [name]);
    conn.query_row("SELECT id FROM assessment_type WHERE name=?1", [name], |r| r.get(0)).unwrap_or(0)
}

fn insert_assessment(conn: &Connection, term_id: i64, class_id: i64, subject_id: i64, type_id: Option<i64>, a: &AssessmentRow) -> i64 {
    let _ = conn.execute("INSERT INTO assessment(id,term_id,class_id,subject_id,type_id,name,weight,out_of,date) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9) ON CONFLICT(id) DO UPDATE SET name=?6,weight=?7,out_of=?8,date=?9", params![a.id,term_id,class_id,subject_id,type_id,a.name,a.weight,a.out_of,a.date]);
    a.id.parse::<i64>().unwrap_or(0)
}

fn insert_mark(conn: &Connection, assessment_id: i64, learner_id: i64, mark: i64) {
    let _ = conn.execute("INSERT INTO mark(assessment_id,learner_id,mark) VALUES(?1,?2,?3) ON CONFLICT(assessment_id,learner_id) DO UPDATE SET mark=?3", params![assessment_id,learner_id,mark]);
}

fn insert_payment(conn: &Connection, learner_id: i64, term_id: i64, p: &PaymentRow) {
    let _ = conn.execute("INSERT INTO payment(receipt_no,learner_id,term_id,date,amount_minor,method_id,reference,paid_by,note) VALUES(?1,?2,?3,?4,?5,NULL,?6,?7,?8)", params![p.receipt,learner_id,term_id,p.date,to_minor(p.amount),p.reference,p.paid_by,p.note]);
}

fn insert_plan(conn: &Connection, learner_id: i64, term_id: i64, pl: &PlanRow) {
    let _ = conn.execute("INSERT INTO payment_plan(learner_id,term_id,agreed_on,instalment_minor,next_due,note) VALUES(?1,?2,?3,?4,?5,?6)", params![learner_id,term_id,pl.agreed_on,to_minor(pl.instalment),pl.next_due,pl.note]);
}

fn insert_comment(conn: &Connection, learner_id: i64, term_id: i64, c: &CommentRow) {
    let _ = conn.execute("INSERT INTO report_comment(learner_id,term_id,teacher_comment,principal_comment) VALUES(?1,?2,?3,?4)", params![learner_id,term_id,c.teacher,c.principal]);
}

fn insert_pay_method(conn: &Connection, name: &str) {
    let _ = conn.execute("INSERT INTO pay_method(name) VALUES(?1) ON CONFLICT(name) DO NOTHING", [name]);
}

fn insert_email_template(conn: &Connection, kind: &str, subject: &str, body: &str) {
    let _ = conn.execute("INSERT INTO email_template(kind,subject,body) VALUES(?1,?2,?3)", params![kind,subject,body]);
}

// ---------------------------------------------------------------------------
// main import entry
// ---------------------------------------------------------------------------

pub fn run_import(
    workbook_path: &str,
    pictures_dir: &str,
    conn: &Connection,
) -> ImportResponse {
    let mut rejected: Vec<ImportRejectedRow> = Vec::new();
    let mut counts: Vec<ImportCount> = Vec::new();
    let mut add_count = |table: &str, n: i64| { counts.push(ImportCount { table: table.into(), imported: n, rejected: 0 }); };

    let mut xlsx = match open_workbook(workbook_path) {
        Ok(x) => x,
        Err(e) => return ImportResponse { ok: false, counts: vec![], rejected: vec![], error: Some(e) },
    };

    conn.execute_batch("BEGIN").unwrap();
    let result = run_import_inner("", pictures_dir, conn, &mut xlsx, &mut rejected, &mut counts, &mut add_count);
    if result.ok {
        conn.execute_batch("COMMIT").unwrap();
    } else {
        let _ = conn.execute_batch("ROLLBACK");
    }
    result
}

fn run_import_inner(
    _workbook_path: &str,
    pictures_dir: &str,
    conn: &Connection,
    xlsx: &mut Xlsx<Cursor<Vec<u8>>>,
    rejected: &mut Vec<ImportRejectedRow>,
    counts: &mut Vec<ImportCount>,
    add_count: &mut impl FnMut(&str, i64),
) -> ImportResponse {
    let settings = read_admin_settings(xlsx, rejected);

    for (k, v) in [
        ("school_name", &settings.school_name),
        ("school_address", &settings.school_address),
        ("school_contact", &settings.school_contact),
        ("currency_symbol", &settings.currency_symbol),
        ("use_fees", &settings.use_fees),
        ("count_late_as_present", &settings.count_late),
        ("risk_attendance", &settings.risk_attendance),
        ("risk_drop", &settings.risk_drop),
        ("principal", &settings.principal),
        ("picture_folder", &settings.picture_folder),
        ("current_term", &settings.current_term),
        ("currency_decimals", &settings.currency_decimals),
        ("demo_mode", &settings.sample_mode),
        ("app_today", &settings.sample_anchor),
    ] {
        if let Some(v) = v { insert_setting(conn, k, v); }
    }
    for (g, f, m) in &settings.grade_bands {
        let _ = conn.execute("INSERT INTO grade_band(grade,from_score,meaning) VALUES(?1,?2,?3) ON CONFLICT(grade) DO UPDATE SET from_score=?2,meaning=?3", params![g,f,m]);
    }
    for m in &settings.pay_methods { insert_pay_method(conn, m); }

    let year_id = insert_year(conn, "2026", "2026-01-01", "2026-12-31", true);

    let terms = read_terms(xlsx, rejected);
    let mut term_ids: HashMap<String, i64> = HashMap::new();
    for t in &terms {
        let id = insert_term(conn, year_id, &t.name, &t.start, &t.end, &t.due);
        term_ids.insert(t.name.clone(), id);
    }
    add_count("term", terms.len() as i64);

    let mut hcount = 0;
    for h in read_holidays(xlsx, rejected) {
        let _ = conn.execute("INSERT INTO holiday(date,name,type) VALUES(?1,?2,?3) ON CONFLICT(date) DO NOTHING", params![&h.date,&h.name,&h.ty]);
        hcount += 1;
    }
    add_count("holiday", hcount);

    let kds = read_key_dates(xlsx, &term_ids, rejected);
    let mut kcount = 0;
    for k in &kds {
        let tid = term_ids.get(&k.term).copied().unwrap_or(0);
        if tid != 0 {
            let _ = conn.execute("INSERT INTO key_date(term_id,title,date,kind) VALUES(?1,?2,?3,?4)", params![tid,&k.title,&k.date,&k.kind]);
            kcount += 1;
        }
    }
    add_count("key_date", kcount as i64);

    let mut gcount = 0;
    for g in &settings.grades {
        insert_grade(conn, &g.name, to_minor(g.tuition), to_minor(g.books));
        gcount += 1;
    }
    add_count("grade", gcount);

    let mut ofeecount = 0;
    for f in &settings.optional_fees {
        insert_optional_fee(conn, &f.name, to_minor(f.amount));
        ofeecount += 1;
    }
    add_count("optional_fee", ofeecount);

    let mut scount = 0;
    for s in &settings.subjects { insert_subject(conn, s); scount += 1; }
    add_count("subject", scount);

    let teachers = read_teachers(xlsx, rejected);
    let mut teacher_ids: HashMap<String, i64> = HashMap::new();
    for t in &teachers {
        let id = insert_teacher(conn, &t.name, t.phone.as_deref().unwrap_or(""), t.email.as_deref().unwrap_or(""));
        teacher_ids.insert(t.name.clone(), id);
    }
    add_count("teacher", teachers.len() as i64);

    let classes = read_classes(xlsx, rejected);
    let grade_ids: HashMap<String, i64> = settings.grades.iter().map(|g| {
        let id = conn.query_row("SELECT id FROM grade WHERE name=?1", [&g.name], |r| r.get::<_,i64>(0)).unwrap_or(0);
        (g.name.clone(), id)
    }).collect();
    let mut class_ids: HashMap<String, i64> = HashMap::new();
    for c in &classes {
        let gid = grade_ids.get(&c.grade).copied().unwrap_or(0);
        let tid = teacher_ids.get(&c.teacher).copied();
        let id = insert_class(conn, &c.label, gid, &c.stream, tid, c.room.as_deref().unwrap_or(""), c.notes.as_deref().unwrap_or(""));
        class_ids.insert(c.label.clone(), id);
    }
    add_count("class", classes.len() as i64);

    let subject_ids: HashMap<String, i64> = settings.subjects.iter().map(|s| {
        let id = conn.query_row("SELECT id FROM subject WHERE name=?1", [s], |r| r.get::<_,i64>(0)).unwrap_or(0);
        (s.clone(), id)
    }).collect();

    let learners = read_students(xlsx, rejected);
    let mut learner_ids: HashMap<String, i64> = HashMap::new();
    for l in &learners {
        let cid = class_ids.get(&l.class).copied().unwrap_or(0);
        let id = insert_learner(conn, l, pictures_dir);
        learner_ids.insert(l.id.clone(), id);
        insert_guardian(conn, id, l);
        let from = l.enrolment.as_deref().unwrap_or("2026-01-01");
        insert_enrolment(conn, id, cid, year_id, from, &l.status);
        if let Some(of) = &l.optional_fees {
            for item in of.split(',') {
                let item = item.trim();
                if item.is_empty() { continue; }
                let oid: Option<i64> = conn.query_row("SELECT id FROM optional_fee WHERE name=?1", [item], |r| r.get(0)).ok();
                if let Some(oid) = oid {
                    let _ = conn.execute("INSERT INTO learner_optional_fee(learner_id,optional_fee_id) VALUES(?1,?2) ON CONFLICT DO NOTHING", params![id, oid]);
                } else {
                    rejected.push(ImportRejectedRow { table: "learner_optional_fee".into(), row: 0, reason: format!("unknown optional fee '{item}'") });
                }
            }
        }
    }
    add_count("learner", learners.len() as i64);
    add_count("guardian", learners.iter().filter(|l| l.guardian.is_some()).count() as i64);
    add_count("enrolment", learners.len() as i64);

    let registers = read_registers(xlsx, rejected);
    let mut register_ids: HashMap<(String,String), i64> = HashMap::new();
    for reg in &registers {
        let cid = class_ids.get(&reg.class).copied().unwrap_or(0);
        let id = insert_register(conn, cid, reg);
        register_ids.insert((reg.class.clone(), reg.date.clone()), id);
    }
    add_count("register", registers.len() as i64);

    let atts = read_attendance(xlsx, rejected);
    let mut acount = 0i64;
    for a in &atts {
        let lid = learner_ids.get(&a.learner_id).copied().unwrap_or(0);
        let rid = register_ids.get(&(a.class.clone(), a.date.clone())).copied().unwrap_or(0);
        if lid != 0 && rid != 0 {
            insert_attendance_mark(conn, rid, &AttendanceRow { learner_id: lid.to_string(), ..a.clone() });
            acount += 1;
        } else {
            rejected.push(ImportRejectedRow { table: "attendance_mark".into(), row: 0, reason: "learner/register not found".into() });
        }
    }
    add_count("attendance_mark", acount);

    let assessments = read_assessments(xlsx, rejected);
    let mut type_ids: HashMap<String, i64> = HashMap::new();
    for dt in &["Test 1","Assignment","Project","Term exam"] { let id = insert_assessment_type(conn, dt); type_ids.insert(dt.to_string(), id); }
    let mut assessment_ids: HashMap<String, i64> = HashMap::new();
    for a in &assessments {
        let tid = term_ids.get(&a.term).copied().unwrap_or(0);
        let cid = class_ids.get(&a.class).copied().unwrap_or(0);
        let sid = subject_ids.get(&a.subject).copied().unwrap_or(0);
        let typ = type_ids.get(&a.name).copied();
        if tid != 0 && cid != 0 && sid != 0 {
            let id = insert_assessment(conn, tid, cid, sid, typ, a);
            assessment_ids.insert(a.id.clone(), id);
        } else {
            rejected.push(ImportRejectedRow { table: "assessment".into(), row: 0, reason: "term/class/subject not found".into() });
        }
    }
    add_count("assessment", assessment_ids.len() as i64);
    add_count("assessment_type", type_ids.len() as i64);

    let marks = read_marks(xlsx, rejected);
    let mut mcount = 0i64;
    for m in &marks {
        let aid = assessment_ids.get(&m.assessment_id).copied().unwrap_or(0);
        let lid = learner_ids.get(&m.learner_id).copied().unwrap_or(0);
        if aid != 0 && lid != 0 {
            insert_mark(conn, aid, lid, m.mark);
            mcount += 1;
        } else {
            rejected.push(ImportRejectedRow { table: "mark".into(), row: 0, reason: "assessment/learner not found".into() });
        }
    }
    add_count("mark", mcount);

    let payments = read_payments(xlsx, rejected);
    let mut pcount = 0i64;
    for p in &payments {
        let lid = learner_ids.get(&p.student_id).copied().unwrap_or(0);
        let tid = term_ids.get(&p.term).copied().unwrap_or(0);
        if lid != 0 && tid != 0 {
            insert_payment(conn, lid, tid, p);
            pcount += 1;
        } else {
            rejected.push(ImportRejectedRow { table: "payment".into(), row: 0, reason: "learner/term not found".into() });
        }
    }
    add_count("payment", pcount);

    let plans = read_plans(xlsx, rejected);
    let mut plcount = 0i64;
    for pl in &plans {
        let lid = learner_ids.get(&pl.student_id).copied().unwrap_or(0);
        let tid = term_ids.get(&pl.term).copied().unwrap_or(0);
        if lid != 0 && tid != 0 {
            insert_plan(conn, lid, tid, pl);
            plcount += 1;
        } else {
            rejected.push(ImportRejectedRow { table: "payment_plan".into(), row: 0, reason: "learner/term not found".into() });
        }
    }
    add_count("payment_plan", plcount);

    let comments = read_comments(xlsx, rejected);
    let mut ccount = 0i64;
    for c in &comments {
        let lid = learner_ids.get(&c.learner_id).copied().unwrap_or(0);
        let tid = term_ids.get(&c.term).copied().unwrap_or(0);
        if lid != 0 && tid != 0 {
            insert_comment(conn, lid, tid, c);
            ccount += 1;
        }
    }
    add_count("report_comment", ccount);

    let templates = read_email_templates(xlsx, rejected);
    for (kind, subj, body) in &templates { insert_email_template(conn, kind, subj, body); }
    add_count("email_template", templates.len() as i64);

    ImportResponse { ok: true, counts: counts.clone(), rejected: rejected.clone(), error: None }
}
