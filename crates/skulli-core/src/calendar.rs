use crate::audit::write_audit;
use crate::auth::{require_role, Role, UserDto};
use crate::clock::parse_iso_date;
use crate::engine::compute_term_summary;
use crate::error::{CoreError, CoreResult};
use crate::settings::{get_current_academic_year, get_setting};
use chrono::{Datelike, Duration, NaiveDate, Weekday};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcademicYearDto {
    pub id: i64,
    pub name: String,
    pub start_date: String,
    pub end_date: String,
    pub is_current: bool,
    pub status: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaveAcademicYearInput {
    pub id: Option<i64>,
    pub name: String,
    pub start_date: String,
    pub end_date: String,
    pub is_current: bool,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TermDto {
    pub id: i64,
    pub academic_year_id: i64,
    pub name: String,
    pub seq: i64,
    pub start_date: String,
    pub end_date: String,
    pub fees_due_date: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaveTermInput {
    pub id: Option<i64>,
    pub academic_year_id: i64,
    pub name: String,
    pub seq: i64,
    pub start_date: String,
    pub end_date: String,
    pub fees_due_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HolidayDto {
    pub id: i64,
    pub academic_year_id: i64,
    pub name: String,
    pub holiday_type: String,
    pub date: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaveHolidayInput {
    pub id: Option<i64>,
    pub academic_year_id: i64,
    pub name: String,
    pub holiday_type: String,
    pub date: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyDateDto {
    pub id: i64,
    pub academic_year_id: i64,
    pub label: String,
    pub date: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaveKeyDateInput {
    pub id: Option<i64>,
    pub academic_year_id: i64,
    pub label: String,
    pub date: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarEvent {
    pub date: String,
    pub label: String,
    pub kind: String, // "term" | "holiday" | "key"
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarDayCell {
    pub date: String,
    pub day: u32,
    pub in_month: bool,
    pub is_today: bool,
    pub is_weekend: bool,
    pub in_term: bool,
    pub is_holiday: bool,
    pub events: Vec<CalendarEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalendarMonthView {
    pub academic_year_id: i64,
    pub academic_year_name: String,
    pub current_term_id: Option<i64>,
    pub year: i32,
    pub month: u32,
    pub school_days_in_month: usize,
    pub holidays_in_month: usize,
    pub cells: Vec<CalendarDayCell>,
    pub month_events: Vec<CalendarEvent>,
    pub terms: Vec<TermDto>,
    pub holidays: Vec<HolidayDto>,
    pub key_dates: Vec<KeyDateDto>,
}

pub fn list_academic_years(conn: &Connection) -> CoreResult<Vec<AcademicYearDto>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, start_date, end_date, is_current, status
         FROM academic_year ORDER BY start_date DESC, name DESC",
    )?;
    let rows = stmt
        .query_map([], |r| {
            let cur: i64 = r.get(4)?;
            Ok(AcademicYearDto {
                id: r.get(0)?,
                name: r.get(1)?,
                start_date: r.get(2)?,
                end_date: r.get(3)?,
                is_current: cur != 0,
                status: r.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn save_academic_year(
    conn: &mut Connection,
    actor: &UserDto,
    input: SaveAcademicYearInput,
) -> CoreResult<i64> {
    require_role(actor, &[Role::Admin])?;
    let name = input.name.trim();
    if name.is_empty() {
        return Err(CoreError::Validation(
            "Academic year name is required".to_string(),
        ));
    }
    let start = parse_iso_date(&input.start_date)
        .ok_or_else(|| CoreError::Validation("Invalid start date".to_string()))?;
    let end = parse_iso_date(&input.end_date)
        .ok_or_else(|| CoreError::Validation("Invalid end date".to_string()))?;
    if start > end {
        return Err(CoreError::Validation(
            "Start date must be on or before end date".to_string(),
        ));
    }

    let tx = conn.transaction()?;
    if input.is_current {
        tx.execute("UPDATE academic_year SET is_current = 0", [])?;
    }
    let id = if let Some(id) = input.id {
        tx.execute(
            "UPDATE academic_year SET name = ?1, start_date = ?2, end_date = ?3, is_current = ?4, status = ?5
             WHERE id = ?6",
            params![
                name,
                input.start_date,
                input.end_date,
                input.is_current as i64,
                input.status,
                id
            ],
        )?;
        id
    } else {
        tx.execute(
            "INSERT INTO academic_year (name, start_date, end_date, is_current, status)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                name,
                input.start_date,
                input.end_date,
                input.is_current as i64,
                input.status
            ],
        )?;
        tx.last_insert_rowid()
    };
    write_audit(
        &tx,
        Some(actor.id),
        "save_academic_year",
        "academic_year",
        &id.to_string(),
        &format!("Saved academic year '{name}'"),
        None,
        Some(&json!({ "name": name, "is_current": input.is_current })),
    )?;
    tx.commit()?;
    Ok(id)
}

pub fn get_calendar_month(
    conn: &Connection,
    today: NaiveDate,
    year: i32,
    month: u32,
    academic_year_id: Option<i64>,
) -> CoreResult<CalendarMonthView> {
    let (ay_id, ay_name) = if let Some(id) = academic_year_id {
        let name: String = conn.query_row(
            "SELECT name FROM academic_year WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )?;
        (id, name)
    } else {
        match get_current_academic_year(conn)? {
            Some(pair) => pair,
            None => {
                return Ok(CalendarMonthView {
                    academic_year_id: 0,
                    academic_year_name: String::new(),
                    current_term_id: None,
                    year,
                    month,
                    school_days_in_month: 0,
                    holidays_in_month: 0,
                    cells: Vec::new(),
                    month_events: Vec::new(),
                    terms: Vec::new(),
                    holidays: Vec::new(),
                    key_dates: Vec::new(),
                })
            }
        }
    };

    let current_term_id: Option<i64> =
        get_setting(conn, "current_term_id")?.and_then(|v| v.parse().ok());

    let overdue_count: usize = current_term_id
        .and_then(|tid| compute_term_summary(conn, tid, today).ok())
        .map(|s| s.overdue_learners)
        .unwrap_or(0);

    let terms: Vec<TermDto> = {
        let mut stmt = conn.prepare(
            "SELECT id, academic_year_id, name, seq, start_date, end_date, fees_due_date
             FROM term WHERE academic_year_id = ?1 ORDER BY seq ASC, start_date ASC",
        )?;
        let rows = stmt
            .query_map(params![ay_id], |r| {
                Ok(TermDto {
                    id: r.get(0)?,
                    academic_year_id: r.get(1)?,
                    name: r.get(2)?,
                    seq: r.get(3)?,
                    start_date: r.get(4)?,
                    end_date: r.get(5)?,
                    fees_due_date: r.get(6)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };

    let holidays: Vec<HolidayDto> = {
        let mut stmt = conn.prepare(
            "SELECT id, academic_year_id, name, holiday_type, date
             FROM holiday WHERE academic_year_id = ?1 ORDER BY date ASC, name ASC",
        )?;
        let rows = stmt
            .query_map(params![ay_id], |r| {
                Ok(HolidayDto {
                    id: r.get(0)?,
                    academic_year_id: r.get(1)?,
                    name: r.get(2)?,
                    holiday_type: r.get(3)?,
                    date: r.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };

    let key_dates: Vec<KeyDateDto> = {
        let mut stmt = conn.prepare(
            "SELECT id, academic_year_id, label, date
             FROM key_date WHERE academic_year_id = ?1 ORDER BY date ASC, label ASC",
        )?;
        let rows = stmt
            .query_map(params![ay_id], |r| {
                Ok(KeyDateDto {
                    id: r.get(0)?,
                    academic_year_id: r.get(1)?,
                    label: r.get(2)?,
                    date: r.get(3)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };

    let m_start = NaiveDate::from_ymd_opt(year, month, 1)
        .ok_or_else(|| CoreError::Validation(format!("Invalid month {year}-{month}")))?;
    let m_end = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    }
    .unwrap()
        - Duration::days(1);

    let g_start = m_start - Duration::days(m_start.weekday().num_days_from_monday() as i64);

    let term_ranges: Vec<(NaiveDate, NaiveDate)> = terms
        .iter()
        .filter_map(|t| Some((parse_iso_date(&t.start_date)?, parse_iso_date(&t.end_date)?)))
        .collect();
    let holiday_dates: HashSet<NaiveDate> = holidays
        .iter()
        .filter_map(|h| parse_iso_date(&h.date))
        .collect();

    let mut all_events: Vec<CalendarEvent> = Vec::new();
    for t in &terms {
        all_events.push(CalendarEvent {
            date: t.start_date.clone(),
            label: format!("{} starts", t.name),
            kind: "term".into(),
            detail: "term".into(),
        });
        all_events.push(CalendarEvent {
            date: t.end_date.clone(),
            label: format!("{} ends", t.name),
            kind: "term".into(),
            detail: "term".into(),
        });
        if let Some(due) = &t.fees_due_date {
            all_events.push(CalendarEvent {
                date: due.clone(),
                label: format!("{} fees due", t.name),
                kind: "term".into(),
                detail: "term".into(),
            });
        }
    }
    for k in &key_dates {
        all_events.push(CalendarEvent {
            date: k.date.clone(),
            label: k.label.replace("{overdue}", &overdue_count.to_string()),
            kind: "key".into(),
            detail: "key date".into(),
        });
    }
    for h in &holidays {
        all_events.push(CalendarEvent {
            date: h.date.clone(),
            label: h.name.clone(),
            kind: "holiday".into(),
            detail: h.holiday_type.to_lowercase(),
        });
    }
    all_events.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.kind.cmp(&b.kind)));

    let mut cells = Vec::with_capacity(42);
    let mut school_days_in_month = 0usize;
    let mut holidays_in_month = 0usize;

    for i in 0..42i64 {
        let d = g_start + Duration::days(i);
        let d_s = d.format("%Y-%m-%d").to_string();
        let in_month = d >= m_start && d <= m_end;
        let is_weekend = matches!(d.weekday(), Weekday::Sat | Weekday::Sun);
        let in_term = term_ranges.iter().any(|&(ts, te)| d >= ts && d <= te);
        let is_holiday = holiday_dates.contains(&d);

        if in_month {
            if is_holiday {
                holidays_in_month += 1;
            } else if !is_weekend && in_term {
                school_days_in_month += 1;
            }
        }

        let day_events: Vec<CalendarEvent> = all_events
            .iter()
            .filter(|e| e.date == d_s)
            .cloned()
            .collect();

        cells.push(CalendarDayCell {
            date: d_s,
            day: d.day(),
            in_month,
            is_today: d == today,
            is_weekend,
            in_term,
            is_holiday,
            events: day_events,
        });
    }

    let m_start_s = m_start.format("%Y-%m-%d").to_string();
    let m_end_s = m_end.format("%Y-%m-%d").to_string();
    let month_events: Vec<CalendarEvent> = all_events
        .into_iter()
        .filter(|e| e.date >= m_start_s && e.date <= m_end_s)
        .collect();

    Ok(CalendarMonthView {
        academic_year_id: ay_id,
        academic_year_name: ay_name,
        current_term_id,
        year,
        month,
        school_days_in_month,
        holidays_in_month,
        cells,
        month_events,
        terms,
        holidays,
        key_dates,
    })
}

pub fn save_term(
    conn: &mut Connection,
    actor: &UserDto,
    input: SaveTermInput,
) -> CoreResult<i64> {
    require_role(actor, &[Role::Admin, Role::Office])?;
    let name = input.name.trim();
    if name.is_empty() {
        return Err(CoreError::Validation("Term name is required".to_string()));
    }
    let start = parse_iso_date(&input.start_date)
        .ok_or_else(|| CoreError::Validation("Invalid start date".to_string()))?;
    let end = parse_iso_date(&input.end_date)
        .ok_or_else(|| CoreError::Validation("Invalid end date".to_string()))?;
    if start > end {
        return Err(CoreError::Validation(
            "Term start date must be on or before end date".to_string(),
        ));
    }
    let due = input
        .fees_due_date
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let tx = conn.transaction()?;
    let id = if let Some(id) = input.id {
        tx.execute(
            "UPDATE term SET name = ?1, seq = ?2, start_date = ?3, end_date = ?4, fees_due_date = ?5
             WHERE id = ?6",
            params![name, input.seq, input.start_date, input.end_date, due, id],
        )?;
        id
    } else {
        tx.execute(
            "INSERT INTO term (academic_year_id, name, seq, start_date, end_date, fees_due_date)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                input.academic_year_id,
                name,
                input.seq,
                input.start_date,
                input.end_date,
                due
            ],
        )?;
        tx.last_insert_rowid()
    };
    write_audit(
        &tx,
        Some(actor.id),
        "save_term",
        "term",
        &id.to_string(),
        &format!("Saved term '{name}' ({} to {})", input.start_date, input.end_date),
        None,
        Some(&json!({ "name": name, "start_date": input.start_date, "end_date": input.end_date, "fees_due_date": due })),
    )?;
    tx.commit()?;
    Ok(id)
}

pub fn set_current_term(conn: &mut Connection, actor: &UserDto, term_id: i64) -> CoreResult<()> {
    require_role(actor, &[Role::Admin, Role::Office])?;
    let name: String = conn.query_row(
        "SELECT name FROM term WHERE id = ?1",
        params![term_id],
        |r| r.get(0),
    )?;
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO setting (key, value) VALUES ('current_term_id', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![term_id.to_string()],
    )?;
    write_audit(
        &tx,
        Some(actor.id),
        "set_current_term",
        "setting",
        "current_term_id",
        &format!("Set current term to '{name}'"),
        None,
        Some(&json!({ "term_id": term_id, "term_name": name })),
    )?;
    tx.commit()?;
    Ok(())
}

pub fn save_holiday(
    conn: &mut Connection,
    actor: &UserDto,
    input: SaveHolidayInput,
) -> CoreResult<i64> {
    require_role(actor, &[Role::Admin, Role::Office])?;
    let name = input.name.trim();
    if name.is_empty() {
        return Err(CoreError::Validation("Holiday name is required".to_string()));
    }
    if parse_iso_date(&input.date).is_none() {
        return Err(CoreError::Validation("Invalid holiday date".to_string()));
    }
    let htype = if input.holiday_type.trim().is_empty() {
        "Public holiday"
    } else {
        input.holiday_type.trim()
    };
    let tx = conn.transaction()?;
    let id = if let Some(id) = input.id {
        tx.execute(
            "UPDATE holiday SET name = ?1, holiday_type = ?2, date = ?3 WHERE id = ?4",
            params![name, htype, input.date, id],
        )?;
        id
    } else {
        tx.execute(
            "INSERT INTO holiday (academic_year_id, name, holiday_type, date) VALUES (?1, ?2, ?3, ?4)",
            params![input.academic_year_id, name, htype, input.date],
        )?;
        tx.last_insert_rowid()
    };
    write_audit(
        &tx,
        Some(actor.id),
        "save_holiday",
        "holiday",
        &id.to_string(),
        &format!("Saved holiday '{name}' on {}", input.date),
        None,
        None,
    )?;
    tx.commit()?;
    Ok(id)
}

pub fn delete_holiday(conn: &mut Connection, actor: &UserDto, id: i64) -> CoreResult<()> {
    require_role(actor, &[Role::Admin, Role::Office])?;
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM holiday WHERE id = ?1", params![id])?;
    write_audit(
        &tx,
        Some(actor.id),
        "delete_holiday",
        "holiday",
        &id.to_string(),
        &format!("Deleted holiday #{id}"),
        None,
        None,
    )?;
    tx.commit()?;
    Ok(())
}

pub fn save_key_date(
    conn: &mut Connection,
    actor: &UserDto,
    input: SaveKeyDateInput,
) -> CoreResult<i64> {
    require_role(actor, &[Role::Admin, Role::Office])?;
    let label = input.label.trim();
    if label.is_empty() {
        return Err(CoreError::Validation(
            "Key date label is required".to_string(),
        ));
    }
    if parse_iso_date(&input.date).is_none() {
        return Err(CoreError::Validation("Invalid key date".to_string()));
    }
    let tx = conn.transaction()?;
    let id = if let Some(id) = input.id {
        tx.execute(
            "UPDATE key_date SET label = ?1, date = ?2 WHERE id = ?3",
            params![label, input.date, id],
        )?;
        id
    } else {
        tx.execute(
            "INSERT INTO key_date (academic_year_id, label, date) VALUES (?1, ?2, ?3)",
            params![input.academic_year_id, label, input.date],
        )?;
        tx.last_insert_rowid()
    };
    write_audit(
        &tx,
        Some(actor.id),
        "save_key_date",
        "key_date",
        &id.to_string(),
        &format!("Saved key date '{label}' on {}", input.date),
        None,
        None,
    )?;
    tx.commit()?;
    Ok(id)
}

pub fn delete_key_date(conn: &mut Connection, actor: &UserDto, id: i64) -> CoreResult<()> {
    require_role(actor, &[Role::Admin, Role::Office])?;
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM key_date WHERE id = ?1", params![id])?;
    write_audit(
        &tx,
        Some(actor.id),
        "delete_key_date",
        "key_date",
        &id.to_string(),
        &format!("Deleted key date #{id}"),
        None,
        None,
    )?;
    tx.commit()?;
    Ok(())
}
