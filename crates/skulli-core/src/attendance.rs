use crate::audit::write_audit;
use crate::auth::{teacher_allowed_class_ids, Role, UserDto};
use crate::clock::parse_iso_date;
use crate::engine::{compute_term_summary, round_half_up_1dp};
use crate::error::{CoreError, CoreResult};
use crate::settings::{get_current_academic_year, get_setting};
use chrono::{Datelike, Duration, NaiveDate, Utc, Weekday};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterLearnerRow {
    pub learner_id: i64,
    pub learner_no: String,
    pub full_name: String,
    pub mark: String, // "P" | "A" | "L" | "E"
    pub note: String,
    pub last_5: Vec<String>,
    pub term_attendance_pct: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterView {
    pub class_id: i64,
    pub class_code: String,
    pub class_label: String,
    pub teacher_name: String,
    pub date: String,
    pub taken: bool,
    pub holiday_name: Option<String>,
    pub is_weekend: bool,
    pub is_future: bool,
    pub present_count: i64,
    pub enrolled_count: i64,
    pub late_counts_present: bool,
    pub last_5_dates: Vec<String>,
    pub rows: Vec<RegisterLearnerRow>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaveRegisterMarkInput {
    pub learner_id: i64,
    pub mark: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaveRegisterInput {
    pub class_id: i64,
    pub date: String,
    pub marks: Vec<SaveRegisterMarkInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DateClassRegisterStatus {
    pub class_id: i64,
    pub class_code: String,
    pub class_label: String,
    pub teacher_name: String,
    pub status: String, // "taken" | "holiday" | "not_taken" | "weekend"
    pub present_count: i64,
    pub enrolled_count: i64,
    pub pct: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DateRegisterStatusList {
    pub date: String,
    pub holiday_name: Option<String>,
    pub is_weekend: bool,
    pub taken_count: usize,
    pub total_classes: usize,
    pub classes: Vec<DateClassRegisterStatus>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TodayClassCard {
    pub class_id: i64,
    pub class_code: String,
    pub class_label: String,
    pub teacher_name: String,
    pub taken_today: bool,
    pub present_count: i64,
    pub enrolled_count: i64,
    pub pct: Option<f64>,
    pub below_risk: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeeklyAttendancePoint {
    pub label: String,
    pub pct: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AtRiskLearnerRow {
    pub learner_id: i64,
    pub first_name: String,
    pub last_name: String,
    pub class_code: String,
    pub attendance_pct: Option<f64>,
    pub avg_change: Option<f64>,
    pub overdue_minor: i64,
    pub balance_minor: i64,
    pub flags: u8,
    pub flag_max: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TodayLearnerCard {
    pub learner_id: i64,
    pub full_name: String,
    pub class_label: String,
    pub learner_no: String,
    pub guardian_name: String,
    pub guardian_relationship: String,
    pub guardian_phone: String,
    pub guardian_email: String,
    pub days_present: i64,
    pub registers_taken: i64,
    pub attendance_pct: Option<f64>,
    pub absent_today: bool,
    pub term_average: Option<f64>,
    pub prev_term_average: Option<f64>,
    pub avg_change: Option<f64>,
    pub overdue_minor: i64,
    pub balance_minor: i64,
    pub has_payment_plan: bool,
    pub fee_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComingUpItem {
    pub date: String,
    pub label: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TodayOverview {
    pub today: String,
    pub term_name: String,
    pub school_day_number: usize,
    pub holiday_name: Option<String>,
    pub registers_taken_today: usize,
    pub total_classes: usize,
    pub present_today: i64,
    pub enrolled_today: i64,
    pub risk_attendance: f64,
    pub risk_drop: f64,
    pub use_fees: bool,
    pub class_cards: Vec<TodayClassCard>,
    pub weekly_attendance: Vec<WeeklyAttendancePoint>,
    pub at_risk_count: usize,
    pub watch_list_count: usize,
    pub watch_in_selected_class: usize,
    pub at_risk_learners: Vec<AtRiskLearnerRow>,
    pub selected_learner_card: Option<TodayLearnerCard>,
    pub coming_up: Vec<ComingUpItem>,
    pub register: Option<RegisterView>,
}

fn current_term_id(conn: &Connection) -> CoreResult<Option<i64>> {
    let tid = get_setting(conn, "current_term_id")?.and_then(|v| v.parse().ok());
    if tid.is_some() {
        return Ok(tid);
    }
    conn.query_row(
        "SELECT id FROM term ORDER BY start_date DESC LIMIT 1",
        [],
        |r| r.get(0),
    )
    .optional()
    .map_err(CoreError::from)
}

fn class_label(grade_name: &str, stream: &str, code: &str) -> String {
    if grade_name.trim().is_empty() {
        code.to_string()
    } else {
        format!("{grade_name}{stream}")
    }
}

fn late_counts_present_setting(conn: &Connection) -> CoreResult<bool> {
    Ok(get_setting(conn, "late_counts_present")?
        .map(|v| v != "false" && v != "No" && v != "0")
        .unwrap_or(true))
}

fn holiday_name_on(conn: &Connection, ay_id: i64, date_s: &str) -> CoreResult<Option<String>> {
    let row: Option<(String, String)> = conn
        .query_row(
            "SELECT name, holiday_type FROM holiday WHERE academic_year_id = ?1 AND date = ?2 LIMIT 1",
            params![ay_id, date_s],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    Ok(row.map(|(name, htype)| {
        if htype.trim().is_empty() {
            name
        } else {
            format!("{name} ({})", htype.to_lowercase())
        }
    }))
}

fn require_class_access(conn: &Connection, actor: &UserDto, class_id: i64) -> CoreResult<()> {
    if actor.role != Role::Teacher {
        return Ok(());
    }
    let Some(tid) = actor.teacher_id else {
        return Err(CoreError::Forbidden(
            "Teacher account is not linked to a teacher record".into(),
        ));
    };
    let allowed = teacher_allowed_class_ids(conn, tid)?;
    if allowed.contains(&class_id) {
        Ok(())
    } else {
        Err(CoreError::Forbidden(
            "You can only access registers for your own assigned classes".into(),
        ))
    }
}

pub fn load_register(
    conn: &Connection,
    actor: &UserDto,
    today: NaiveDate,
    class_id: i64,
    date_s: &str,
) -> CoreResult<RegisterView> {
    let date = parse_iso_date(date_s)
        .ok_or_else(|| CoreError::Validation(format!("Invalid ISO date: {date_s}")))?;
    let date_iso = date.format("%Y-%m-%d").to_string();

    require_class_access(conn, actor, class_id)?;

    let (ay_id, code, grade_name, stream, teacher_name): (i64, String, String, String, String) = conn
        .query_row(
            "SELECT c.academic_year_id, c.code, g.name, c.stream, COALESCE(t.name, '')
             FROM class c
             JOIN grade g ON g.id = c.grade_id
             LEFT JOIN teacher t ON t.id = c.class_teacher_id
             WHERE c.id = ?1",
            params![class_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .optional()?
        .ok_or_else(|| CoreError::NotFound(format!("Class #{class_id} not found")))?;

    let late_in = late_counts_present_setting(conn)?;
    let holiday_name = holiday_name_on(conn, ay_id, &date_iso)?;
    let is_weekend = matches!(date.weekday(), Weekday::Sat | Weekday::Sun);
    let is_future = date > today;

    let current_reg_id: Option<i64> = conn
        .query_row(
            "SELECT id FROM register WHERE class_id = ?1 AND register_date = ?2",
            params![class_id, date_iso],
            |r| r.get(0),
        )
        .optional()?;
    let taken = current_reg_id.is_some();

    // Up to 5 latest register dates for this class <= date (oldest -> newest)
    let mut last_5_regs: Vec<(i64, String)> = {
        let mut stmt = conn.prepare(
            "SELECT id, register_date FROM register
             WHERE class_id = ?1 AND register_date <= ?2
             ORDER BY register_date DESC LIMIT 5",
        )?;
        let rows = stmt
            .query_map(params![class_id, date_iso], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };
    last_5_regs.reverse();
    let last_5_dates: Vec<String> = last_5_regs.iter().map(|(_, d)| d.clone()).collect();

    // Marks for those last 5 registers
    let mut marks_by_reg_learner: HashMap<(i64, i64), (String, String)> = HashMap::new();
    for (rid, _) in &last_5_regs {
        let mut stmt = conn.prepare(
            "SELECT learner_id, mark, note FROM attendance_mark WHERE register_id = ?1",
        )?;
        for row in stmt.query_map(params![rid], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })? {
            let (lid, mk, nt) = row?;
            marks_by_reg_learner.insert((*rid, lid), (mk, nt));
        }
    }

    // Current term attendance % lookup
    let term_att_map: HashMap<i64, Option<f64>> = current_term_id(conn)?
        .and_then(|tid| compute_term_summary(conn, tid, today).ok())
        .map(|s| {
            s.learners
                .into_iter()
                .map(|l| (l.learner_id, l.attendance_pct))
                .collect()
        })
        .unwrap_or_default();

    // Active learners enrolled in this class for current academic year
    let mut stmt = conn.prepare(
        "SELECT l.id, l.learner_no, l.first_name, l.last_name
         FROM learner l
         JOIN enrolment e ON e.learner_id = l.id
         WHERE e.class_id = ?1 AND e.academic_year_id = ?2
           AND l.archived_at IS NULL
           AND (l.status = 'Active' OR l.status = '')
           AND e.from_date <= ?3
           AND (e.to_date IS NULL OR e.to_date >= ?3)
         ORDER BY l.first_name ASC, l.last_name ASC",
    )?;
    let learners_raw: Vec<(i64, String, String, String)> = stmt
        .query_map(params![class_id, ay_id, date_iso], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut rows = Vec::with_capacity(learners_raw.len());
    let mut present_count = 0i64;
    for (lid, lno, fname, lname) in learners_raw {
        let (mark, note) = if let Some(rid) = current_reg_id {
            marks_by_reg_learner
                .get(&(rid, lid))
                .cloned()
                .unwrap_or_else(|| ("P".to_string(), String::new()))
        } else {
            ("P".to_string(), String::new())
        };
        if mark == "P" || (mark == "L" && late_in) {
            present_count += 1;
        }
        let last_5: Vec<String> = last_5_regs
            .iter()
            .map(|(rid, _)| {
                marks_by_reg_learner
                    .get(&(*rid, lid))
                    .map(|(m, _)| m.clone())
                    .unwrap_or_else(|| "P".to_string())
            })
            .collect();
        rows.push(RegisterLearnerRow {
            learner_id: lid,
            learner_no: lno,
            full_name: format!("{fname} {lname}").trim().to_string(),
            mark,
            note,
            last_5,
            term_attendance_pct: term_att_map.get(&lid).copied().flatten(),
        });
    }

    let enrolled_count = rows.len() as i64;
    Ok(RegisterView {
        class_id,
        class_code: code.clone(),
        class_label: class_label(&grade_name, &stream, &code),
        teacher_name,
        date: date_iso,
        taken,
        holiday_name,
        is_weekend,
        is_future,
        present_count,
        enrolled_count,
        late_counts_present: late_in,
        last_5_dates,
        rows,
    })
}

pub fn save_register(
    conn: &mut Connection,
    actor: &UserDto,
    today: NaiveDate,
    input: SaveRegisterInput,
) -> CoreResult<RegisterView> {
    let date = parse_iso_date(&input.date)
        .ok_or_else(|| CoreError::Validation(format!("Invalid ISO date: {}", input.date)))?;
    let date_iso = date.format("%Y-%m-%d").to_string();

    require_class_access(conn, actor, input.class_id)?;

    for m in &input.marks {
        if !matches!(m.mark.as_str(), "P" | "A" | "L" | "E") {
            return Err(CoreError::Validation(format!(
                "Invalid attendance mark '{}' (expected P, A, L, or E)",
                m.mark
            )));
        }
    }

    let late_in = late_counts_present_setting(conn)?;
    let enrolled_count = input.marks.len() as i64;
    let present_count = input
        .marks
        .iter()
        .filter(|m| m.mark == "P" || (m.mark == "L" && late_in))
        .count() as i64;

    let class_teacher_id: Option<i64> = conn
        .query_row(
            "SELECT class_teacher_id FROM class WHERE id = ?1",
            params![input.class_id],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    let taken_by_teacher_id = actor.teacher_id.or(class_teacher_id);
    let now = Utc::now().to_rfc3339();

    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO register (class_id, register_date, taken_by_teacher_id, taken_by_user_id, present_count, enrolled_count, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(class_id, register_date) DO UPDATE SET
           taken_by_teacher_id = excluded.taken_by_teacher_id,
           taken_by_user_id = excluded.taken_by_user_id,
           present_count = excluded.present_count,
           enrolled_count = excluded.enrolled_count,
           updated_at = excluded.updated_at",
        params![
            input.class_id,
            date_iso,
            taken_by_teacher_id,
            actor.id,
            present_count,
            enrolled_count,
            now
        ],
    )?;
    let reg_id: i64 = tx.query_row(
        "SELECT id FROM register WHERE class_id = ?1 AND register_date = ?2",
        params![input.class_id, date_iso],
        |r| r.get(0),
    )?;

    // Only A, L, E are stored (P is implicit)
    tx.execute(
        "DELETE FROM attendance_mark WHERE register_id = ?1",
        params![reg_id],
    )?;
    let mut non_present = 0usize;
    for m in &input.marks {
        if m.mark != "P" {
            tx.execute(
                "INSERT INTO attendance_mark (register_id, learner_id, mark, note) VALUES (?1, ?2, ?3, ?4)",
                params![reg_id, m.learner_id, m.mark, m.note.trim()],
            )?;
            non_present += 1;
        }
    }

    write_audit(
        &tx,
        Some(actor.id),
        "save_register",
        "register",
        &reg_id.to_string(),
        &format!(
            "Saved register for class #{} on {date_iso}: {present_count}/{enrolled_count} present ({non_present} A/L/E marks)",
            input.class_id
        ),
        None,
        Some(&json!({ "class_id": input.class_id, "date": date_iso, "present": present_count, "enrolled": enrolled_count })),
    )?;
    tx.commit()?;

    load_register(conn, actor, today, input.class_id, &date_iso)
}

pub fn mark_single_today(
    conn: &mut Connection,
    actor: &UserDto,
    today: NaiveDate,
    class_id: i64,
    learner_id: i64,
    mark: &str,
) -> CoreResult<RegisterView> {
    if !matches!(mark, "P" | "A" | "L" | "E") {
        return Err(CoreError::Validation(format!("Invalid mark '{mark}'")));
    }
    let today_s = today.format("%Y-%m-%d").to_string();
    let current = load_register(conn, actor, today, class_id, &today_s)?;
    let marks = current
        .rows
        .into_iter()
        .map(|r| SaveRegisterMarkInput {
            learner_id: r.learner_id,
            mark: if r.learner_id == learner_id {
                mark.to_string()
            } else {
                r.mark
            },
            note: r.note,
        })
        .collect();
    save_register(
        conn,
        actor,
        today,
        SaveRegisterInput {
            class_id,
            date: today_s,
            marks,
        },
    )
}

pub fn class_statuses_for_date(
    conn: &Connection,
    actor: &UserDto,
    date_s: &str,
) -> CoreResult<DateRegisterStatusList> {
    let date = parse_iso_date(date_s)
        .ok_or_else(|| CoreError::Validation(format!("Invalid ISO date: {date_s}")))?;
    let date_iso = date.format("%Y-%m-%d").to_string();
    let ay_id = get_current_academic_year(conn)?.map(|(id, _)| id).unwrap_or(0);
    let holiday_name = holiday_name_on(conn, ay_id, &date_iso)?;
    let is_weekend = matches!(date.weekday(), Weekday::Sat | Weekday::Sun);
    let late_in = late_counts_present_setting(conn)?;

    let allowed = if actor.role == Role::Teacher {
        let Some(tid) = actor.teacher_id else {
            return Ok(DateRegisterStatusList {
                date: date_iso,
                holiday_name,
                is_weekend,
                taken_count: 0,
                total_classes: 0,
                classes: Vec::new(),
            });
        };
        Some(teacher_allowed_class_ids(conn, tid)?)
    } else {
        None
    };

    let mut late_by_class: HashMap<i64, i64> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT r.class_id, COUNT(*) FROM attendance_mark am
             JOIN register r ON r.id = am.register_id
             WHERE r.register_date = ?1 AND am.mark = 'L'
             GROUP BY r.class_id",
        )?;
        for row in stmt.query_map(params![date_iso], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
        })? {
            let (cid, cnt) = row?;
            late_by_class.insert(cid, cnt);
        }
    }

    let mut reg_map: HashMap<i64, (i64, i64)> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT class_id, present_count, enrolled_count FROM register WHERE register_date = ?1",
        )?;
        for row in stmt.query_map(params![date_iso], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?))
        })? {
            let (cid, p, e) = row?;
            reg_map.insert(cid, (p, e));
        }
    }

    let mut stmt = conn.prepare(
        "SELECT c.id, c.code, g.name, c.stream, COALESCE(t.name, '')
         FROM class c
         JOIN grade g ON g.id = c.grade_id
         LEFT JOIN teacher t ON t.id = c.class_teacher_id
         WHERE c.academic_year_id = ?1 AND c.archived_at IS NULL
         ORDER BY g.sort_order ASC, c.code ASC",
    )?;
    let mut classes = Vec::new();
    let mut taken_count = 0usize;
    for row in stmt.query_map(params![ay_id], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
        ))
    })? {
        let (cid, code, gname, stream, tname) = row?;
        if let Some(ref allowed_set) = allowed {
            if !allowed_set.contains(&cid) {
                continue;
            }
        }
        let (status, pres, enr, pct) = if let Some(&(p, e)) = reg_map.get(&cid) {
            let late_c = late_by_class.get(&cid).copied().unwrap_or(0);
            let adj_p = (p - if late_in { 0 } else { late_c }).max(0);
            taken_count += 1;
            let pct = if e > 0 {
                Some(adj_p as f64 / e as f64)
            } else {
                None
            };
            ("taken".to_string(), adj_p, e, pct)
        } else if holiday_name.is_some() {
            ("holiday".to_string(), 0, 0, None)
        } else if is_weekend {
            ("weekend".to_string(), 0, 0, None)
        } else {
            ("not_taken".to_string(), 0, 0, None)
        };
        classes.push(DateClassRegisterStatus {
            class_id: cid,
            class_code: code.clone(),
            class_label: class_label(&gname, &stream, &code),
            teacher_name: tname,
            status,
            present_count: pres,
            enrolled_count: enr,
            pct,
        });
    }

    let total_classes = classes.len();
    Ok(DateRegisterStatusList {
        date: date_iso,
        holiday_name,
        is_weekend,
        taken_count,
        total_classes,
        classes,
    })
}

pub fn step_school_day(
    conn: &Connection,
    current_date: NaiveDate,
    direction: i32,
) -> CoreResult<String> {
    let step = if direction < 0 { -1i64 } else { 1i64 };
    let mut holidays: HashSet<NaiveDate> = HashSet::new();
    let mut stmt = conn.prepare("SELECT date FROM holiday")?;
    for r in stmt.query_map([], |r| r.get::<_, String>(0))? {
        if let Some(d) = parse_iso_date(&r?) {
            holidays.insert(d);
        }
    }

    let mut d = current_date + Duration::days(step);
    for _ in 0..60 {
        let is_weekend = matches!(d.weekday(), Weekday::Sat | Weekday::Sun);
        if !is_weekend && !holidays.contains(&d) {
            break;
        }
        d += Duration::days(step);
    }
    Ok(d.format("%Y-%m-%d").to_string())
}

pub fn get_today_overview(
    conn: &Connection,
    actor: &UserDto,
    today: NaiveDate,
    selected_class_id: Option<i64>,
    selected_learner_id: Option<i64>,
) -> CoreResult<TodayOverview> {
    let today_s = today.format("%Y-%m-%d").to_string();
    let ay_id = get_current_academic_year(conn)?.map(|(id, _)| id).unwrap_or(0);
    let holiday_name = holiday_name_on(conn, ay_id, &today_s)?;
    let risk_att: f64 = get_setting(conn, "risk_attendance")?
        .and_then(|v| v.parse().ok())
        .map(|v: f64| if v > 1.0 { v / 100.0 } else { v })
        .unwrap_or(0.9);
    let risk_drop: f64 = get_setting(conn, "risk_drop")?
        .and_then(|v| v.parse().ok())
        .unwrap_or(5.0);
    let use_fees = get_setting(conn, "use_fees")?
        .map(|v| v != "false" && v != "No" && v != "0")
        .unwrap_or(true);
    let late_in = late_counts_present_setting(conn)?;
    let flag_max: u8 = if use_fees { 3 } else { 2 };

    let allowed = if actor.role == Role::Teacher {
        let Some(tid) = actor.teacher_id else {
            return Ok(TodayOverview {
                today: today_s,
                term_name: String::new(),
                school_day_number: 0,
                holiday_name,
                registers_taken_today: 0,
                total_classes: 0,
                present_today: 0,
                enrolled_today: 0,
                risk_attendance: risk_att,
                risk_drop,
                use_fees,
                class_cards: Vec::new(),
                weekly_attendance: Vec::new(),
                at_risk_count: 0,
                watch_list_count: 0,
                watch_in_selected_class: 0,
                at_risk_learners: Vec::new(),
                selected_learner_card: None,
                coming_up: Vec::new(),
                register: None,
            });
        };
        Some(teacher_allowed_class_ids(conn, tid)?)
    } else {
        None
    };

    let Some(tid) = current_term_id(conn)? else {
        return Ok(TodayOverview {
            today: today_s,
            term_name: String::new(),
            school_day_number: 0,
            holiday_name,
            registers_taken_today: 0,
            total_classes: 0,
            present_today: 0,
            enrolled_today: 0,
            risk_attendance: risk_att,
            risk_drop,
            use_fees,
            class_cards: Vec::new(),
            weekly_attendance: Vec::new(),
            at_risk_count: 0,
            watch_list_count: 0,
            watch_in_selected_class: 0,
            at_risk_learners: Vec::new(),
            selected_learner_card: None,
            coming_up: Vec::new(),
            register: None,
        });
    };

    let sum = compute_term_summary(conn, tid, today)?;
    let learner_map: HashMap<i64, &crate::engine::LearnerTermRow> =
        sum.learners.iter().map(|l| (l.learner_id, l)).collect();

    // Class cards (unlimited)
    let mut class_cards = Vec::new();
    for c in &sum.classes {
        if let Some(ref allowed_set) = allowed {
            if !allowed_set.contains(&c.class_id) {
                continue;
            }
        }
        let pct = if c.taken_today && c.today_enrolled > 0 {
            Some(c.today_present as f64 / c.today_enrolled as f64)
        } else {
            None
        };
        class_cards.push(TodayClassCard {
            class_id: c.class_id,
            class_code: c.code.clone(),
            class_label: class_label(&c.grade_name, &c.stream, &c.code),
            teacher_name: c.teacher_name.clone(),
            taken_today: c.taken_today,
            present_count: c.today_present,
            enrolled_count: c.today_enrolled,
            pct,
            below_risk: pct.map(|p| p < risk_att - 1e-7).unwrap_or(false),
        });
    }

    // Weekly attendance chart (school-wide)
    let term_start = parse_iso_date(&sum.term_start).unwrap_or(today);
    let ts_mon = term_start - Duration::days(term_start.weekday().num_days_from_monday() as i64);
    let mut late_by_reg: HashMap<i64, i64> = HashMap::new();
    if !late_in {
        let mut stmt = conn.prepare(
            "SELECT register_id, COUNT(*) FROM attendance_mark WHERE mark = 'L' GROUP BY register_id",
        )?;
        for row in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
            let (rid, cnt) = row?;
            late_by_reg.insert(rid, cnt);
        }
    }
    let mut week_totals: BTreeMap<i64, (i64, i64)> = BTreeMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, register_date, present_count, enrolled_count
             FROM register
             WHERE register_date >= ?1 AND register_date <= ?2 AND register_date <= ?3",
        )?;
        for row in stmt.query_map(params![sum.term_start, sum.term_end, today_s], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })? {
            let (rid, ds, pres, enr) = row?;
            if let Some(d) = parse_iso_date(&ds) {
                let wk = (d.signed_duration_since(ts_mon).num_days() / 7) + 1;
                if (1..=30).contains(&wk) {
                    let late_c = if late_in {
                        0
                    } else {
                        late_by_reg.get(&rid).copied().unwrap_or(0)
                    };
                    let adj_p = (pres - late_c).max(0);
                    let e = week_totals.entry(wk).or_insert((0, 0));
                    e.0 += adj_p;
                    e.1 += enr;
                }
            }
        }
    }
    let weekly_attendance: Vec<WeeklyAttendancePoint> = week_totals
        .into_iter()
        .filter(|(_, (_, enr))| *enr > 0)
        .take(14)
        .map(|(wk, (p, e))| WeeklyAttendancePoint {
            label: format!("W{wk}"),
            pct: round_half_up_1dp(p as f64 / e as f64 * 100.0),
        })
        .collect();

    // At-risk learners (respect Teacher scope)
    let mut at_risk_learners = Vec::new();
    for lid in &sum.at_risk_ids {
        if let Some(l) = learner_map.get(lid) {
            if let Some(ref allowed_set) = allowed {
                if !allowed_set.contains(&l.class_id) {
                    continue;
                }
            }
            at_risk_learners.push(AtRiskLearnerRow {
                learner_id: l.learner_id,
                first_name: l.first_name.clone(),
                last_name: l.last_name.clone(),
                class_code: l.class_code.clone(),
                attendance_pct: l.attendance_pct,
                avg_change: l.avg_change,
                overdue_minor: l.overdue_minor,
                balance_minor: l.balance_minor,
                flags: l.flags,
                flag_max,
            });
        }
    }

    // Selected class register (default: first untaken class today, or first class)
    let target_class_id = selected_class_id
        .filter(|cid| class_cards.iter().any(|c| c.class_id == *cid))
        .or_else(|| class_cards.iter().find(|c| !c.taken_today).map(|c| c.class_id))
        .or_else(|| class_cards.first().map(|c| c.class_id));

    let register = match target_class_id {
        Some(cid) => Some(load_register(conn, actor, today, cid, &today_s)?),
        None => None,
    };

    let watch_in_selected_class = if let Some(cid) = target_class_id {
        sum.watch_list_ids
            .iter()
            .filter(|lid| learner_map.get(lid).map(|l| l.class_id == cid).unwrap_or(false))
            .count()
    } else {
        0
    };

    // Selected learner card (default: first at-risk learner)
    let target_learner_id = selected_learner_id
        .filter(|lid| learner_map.contains_key(lid))
        .or_else(|| at_risk_learners.first().map(|r| r.learner_id));

    let selected_learner_card = if let Some(lid) = target_learner_id {
        if let Some(l) = learner_map.get(&lid) {
            let (gname, grel, gphone, gemail): (String, String, String, String) = conn
                .query_row(
                    "SELECT COALESCE(g.name,''), COALESCE(g.relationship,''), COALESCE(g.phone,''), COALESCE(g.email,'')
                     FROM learner l
                     LEFT JOIN learner_guardian lg ON lg.learner_id = l.id AND lg.is_primary = 1
                     LEFT JOIN guardian g ON g.id = lg.guardian_id
                     WHERE l.id = ?1",
                    params![lid],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .unwrap_or_default();
            let absent_today: bool = conn
                .query_row(
                    "SELECT COUNT(*) FROM attendance_mark am
                     JOIN register r ON r.id = am.register_id
                     WHERE am.learner_id = ?1 AND r.register_date = ?2 AND am.mark IN ('A','E')",
                    params![lid, today_s],
                    |r| r.get::<_, i64>(0),
                )
                .unwrap_or(0)
                > 0;
            let cls_label = class_cards
                .iter()
                .find(|c| c.class_id == l.class_id)
                .map(|c| c.class_label.clone())
                .unwrap_or_else(|| l.class_code.clone());
            let fee_status = if !use_fees {
                "Fees off".to_string()
            } else if l.billed_minor <= 0 {
                "No fees".to_string()
            } else if l.balance_minor <= 0 {
                "Paid".to_string()
            } else if l.is_overdue {
                let days_late = sum
                    .fees_due_date
                    .as_deref()
                    .and_then(parse_iso_date)
                    .map(|due| (today - due).num_days())
                    .unwrap_or(0);
                format!("{days_late} days overdue")
            } else if l.has_payment_plan {
                format!("Plan · next {}", l.plan_next_due.as_deref().unwrap_or(""))
            } else {
                format!("Due {}", sum.fees_due_date.as_deref().unwrap_or(""))
            };
            Some(TodayLearnerCard {
                learner_id: lid,
                full_name: format!("{} {}", l.first_name, l.last_name).trim().to_string(),
                class_label: cls_label,
                learner_no: l.learner_no.clone(),
                guardian_name: gname,
                guardian_relationship: grel,
                guardian_phone: gphone,
                guardian_email: gemail,
                days_present: l.days_present,
                registers_taken: l.registers_taken,
                attendance_pct: l.attendance_pct,
                absent_today,
                term_average: l.term_average,
                prev_term_average: l.prev_term_average,
                avg_change: l.avg_change,
                overdue_minor: l.overdue_minor,
                balance_minor: l.balance_minor,
                has_payment_plan: l.has_payment_plan,
                fee_status,
            })
        } else {
            None
        }
    } else {
        None
    };

    // Coming up: next 3 key dates (with {overdue} replaced) & holidays >= today
    let mut coming_all: Vec<ComingUpItem> = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT date, label FROM key_date WHERE academic_year_id = ?1 AND date >= ?2",
        )?;
        for row in stmt.query_map(params![ay_id, today_s], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })? {
            let (date, label) = row?;
            coming_all.push(ComingUpItem {
                date,
                label: label.replace("{overdue}", &sum.overdue_learners.to_string()),
                kind: "key".into(),
            });
        }
    }
    {
        let mut stmt = conn.prepare(
            "SELECT date, name, holiday_type FROM holiday WHERE academic_year_id = ?1 AND date >= ?2",
        )?;
        for row in stmt.query_map(params![ay_id, today_s], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })? {
            let (date, name, htype) = row?;
            coming_all.push(ComingUpItem {
                date,
                label: format!("{name} · {}", htype.to_lowercase()),
                kind: "holiday".into(),
            });
        }
    }
    coming_all.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.label.cmp(&b.label)));
    coming_all.truncate(3);

    Ok(TodayOverview {
        today: today_s,
        term_name: sum.term_name,
        school_day_number: sum.school_days_with_registers,
        holiday_name,
        registers_taken_today: class_cards.iter().filter(|c| c.taken_today).count(),
        total_classes: class_cards.len(),
        present_today: class_cards.iter().filter(|c| c.taken_today).map(|c| c.present_count).sum(),
        enrolled_today: class_cards.iter().filter(|c| c.taken_today).map(|c| c.enrolled_count).sum(),
        risk_attendance: risk_att,
        risk_drop,
        use_fees,
        class_cards,
        weekly_attendance,
        at_risk_count: at_risk_learners.len(),
        watch_list_count: sum.watch_list_count,
        watch_in_selected_class,
        at_risk_learners,
        selected_learner_card,
        coming_up: coming_all,
        register,
    })
}
