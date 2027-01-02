use crate::clock::parse_iso_date;
use crate::error::{CoreError, CoreResult};
use crate::settings::{get_setting, GradeBandItem};
use chrono::{Datelike, NaiveDate, Weekday};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

pub const EPS: f64 = 1e-9;
pub const CMP_EPS: f64 = 1e-7;
pub const BAND_EPS: f64 = 1e-6;

/// Round half up to the nearest integer (matching VBA `Int(x + 0.5 + 1e-9)`).
pub fn round_half_up_int(x: f64) -> i64 {
    (x + 0.5 + EPS).floor() as i64
}

/// Round half up to 1 decimal place (matching VBA `Sch_R1`).
pub fn round_half_up_1dp(x: f64) -> f64 {
    (x * 10.0 + 0.5 + EPS).floor() / 10.0
}

/// True if `date` is Monday–Friday, inside `[term_start, term_end]`, and not a holiday.
pub fn is_school_day(
    date: NaiveDate,
    term_start: NaiveDate,
    term_end: NaiveDate,
    holidays: &HashSet<NaiveDate>,
) -> bool {
    let is_weekday = !matches!(date.weekday(), Weekday::Sat | Weekday::Sun);
    is_weekday && date >= term_start && date <= term_end && !holidays.contains(&date)
}

/// Weighted subject term mark from `(weight, score, out_of)` tuples.
/// Uses only items with `weight > 0` and `out_of > 0`. Returns `None` if no valid items.
pub fn subject_term_mark(items: &[(f64, f64, f64)]) -> Option<i64> {
    let mut sum_w = 0.0;
    let mut sum_wm = 0.0;
    for &(w, score, out_of) in items {
        if w > 0.0 {
            let denom = if out_of > 0.0 { out_of } else { 100.0 };
            sum_w += w;
            sum_wm += w * score / denom * 100.0;
        }
    }
    if sum_w > 0.0 {
        Some(round_half_up_int(sum_wm / sum_w))
    } else {
        None
    }
}

/// Validate a mark is between `0` and `out_of`.
pub fn validate_mark(score: f64, out_of: f64) -> CoreResult<()> {
    if !score.is_finite() {
        return Err(CoreError::Validation("Mark must be a valid number".to_string()));
    }
    if out_of <= 0.0 {
        return Err(CoreError::Validation(
            "Assessment 'out of' must be greater than 0".to_string(),
        ));
    }
    if score < 0.0 || score > out_of {
        return Err(CoreError::Validation(format!(
            "Mark must be between 0 and {out_of}"
        )));
    }
    Ok(())
}

/// Resolve a mark to its grade band letter. `bands` should be sorted descending by `min_mark`.
pub fn grade_band(mark: f64, bands: &[GradeBandItem]) -> Option<String> {
    if bands.is_empty() {
        return None;
    }
    for b in bands {
        if mark >= b.min_mark - BAND_EPS {
            return Some(b.letter.clone());
        }
    }
    bands.last().map(|b| b.letter.clone())
}

/// Competition ranking (ties share a place: 1, 2, 2, 4).
pub fn compute_positions(scores: &[(i64, f64)]) -> HashMap<i64, usize> {
    let mut result = HashMap::with_capacity(scores.len());
    for &(id, score) in scores {
        let mut rank = 1usize;
        for &(other_id, other_score) in scores {
            if other_id != id && other_score > score + CMP_EPS {
                rank += 1;
            }
        }
        result.insert(id, rank);
    }
    result
}

/// Count risk flags for a learner.
pub fn compute_flags(
    attendance: Option<f64>,
    avg_change: Option<f64>,
    overdue: bool,
    risk_att: f64,
    risk_drop: f64,
    use_fees: bool,
) -> u8 {
    let mut flags = 0u8;
    if let Some(att) = attendance {
        if att < risk_att - CMP_EPS {
            flags += 1;
        }
    }
    if let Some(chg) = avg_change {
        if chg <= -risk_drop + CMP_EPS {
            flags += 1;
        }
    }
    if use_fees && overdue {
        flags += 1;
    }
    flags
}

/// Generate the next unique receipt number `R-YYYY-0001` (scanning voided receipts too).
pub fn next_receipt_no(conn: &Connection, year: i32) -> CoreResult<String> {
    let prefix = format!("R-{year}-");
    let mut stmt = conn.prepare("SELECT receipt_no FROM payment WHERE receipt_no LIKE ?1")?;
    let pattern = format!("{prefix}%");
    let mut max_seq: i64 = 0;
    for row in stmt.query_map(params![pattern], |r| r.get::<_, String>(0))? {
        let rc = row?;
        if let Some(suffix) = rc.strip_prefix(&prefix) {
            if let Ok(num) = suffix.parse::<i64>() {
                if num > max_seq {
                    max_seq = num;
                }
            }
        }
    }
    Ok(format!("{prefix}{:04}", max_seq + 1))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LearnerTermRow {
    pub learner_id: i64,
    pub learner_no: String,
    pub first_name: String,
    pub last_name: String,
    pub class_id: i64,
    pub class_code: String,
    pub registers_taken: i64,
    pub days_present: i64,
    pub days_absent: i64,
    pub days_late: i64,
    pub attendance_pct: Option<f64>,
    pub term_average: Option<f64>,
    pub prev_term_average: Option<f64>,
    pub avg_change: Option<f64>,
    pub position_in_class: Option<usize>,
    pub billed_minor: i64,
    pub paid_minor: i64,
    pub balance_minor: i64,
    pub overdue_minor: i64,
    pub is_overdue: bool,
    pub has_payment_plan: bool,
    pub plan_next_due: Option<String>,
    pub flags: u8,
    pub is_at_risk: bool,
    pub is_watch_list: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassTermRow {
    pub class_id: i64,
    pub code: String,
    pub grade_name: String,
    pub stream: String,
    pub teacher_name: String,
    pub learner_count: usize,
    pub attendance_pct: Option<f64>,
    pub term_average: Option<f64>,
    pub billed_minor: i64,
    pub paid_minor: i64,
    pub balance_minor: i64,
    pub overdue_count: usize,
    pub plan_count: usize,
    pub taken_today: bool,
    pub today_present: i64,
    pub today_enrolled: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TermSummary {
    pub term_id: i64,
    pub term_name: String,
    pub prev_term_name: Option<String>,
    pub as_of_date: String,
    pub term_start: String,
    pub term_end: String,
    pub fees_due_date: Option<String>,
    pub active_learners: usize,
    pub total_classes: usize,
    pub at_risk_count: usize,
    pub watch_list_count: usize,
    pub registers_taken_today: usize,
    pub registers_not_taken_today: usize,
    pub present_today: i64,
    pub enrolled_today: i64,
    pub billed_minor: i64,
    pub paid_minor: i64,
    pub balance_minor: i64,
    pub overdue_learners: usize,
    pub overdue_minor: i64,
    pub plan_learners: usize,
    pub school_days_with_registers: usize,
    pub reports_ready: usize,
    pub learners: Vec<LearnerTermRow>,
    pub classes: Vec<ClassTermRow>,
    pub at_risk_ids: Vec<i64>,
    pub watch_list_ids: Vec<i64>,
}

/// Core recalculation engine — equivalent to `Sch_Engine.SMS_Recalc` with the approved fixes:
/// - `late_counts_present` applies consistently to term % and daily present counts
/// - Enrolment window (`enrolment.from_date <= reg_date <= COALESCE(enrolment.to_date, as_of_date)`) scopes attendance
/// - `present` is clamped to `>= 0`
/// - Non-voided payments with `payment_date <= as_of_date` count for the term
/// - `plan_learners` counts active plans with `balance > 0`
pub fn compute_term_summary(
    conn: &Connection,
    term_id: i64,
    as_of_date: NaiveDate,
) -> CoreResult<TermSummary> {
    let (ay_id, term_name, term_seq, term_start_s, term_end_s, fees_due_s): (
        i64,
        String,
        i64,
        String,
        String,
        Option<String>,
    ) = conn
        .query_row(
            "SELECT academic_year_id, name, seq, start_date, end_date, fees_due_date
             FROM term WHERE id = ?1",
            params![term_id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| CoreError::NotFound(format!("Term #{term_id} not found")))?;

    let term_start = parse_iso_date(&term_start_s)
        .ok_or_else(|| CoreError::Validation(format!("Invalid term start date: {term_start_s}")))?;
    let term_end = parse_iso_date(&term_end_s)
        .ok_or_else(|| CoreError::Validation(format!("Invalid term end date: {term_end_s}")))?;
    let fees_due = fees_due_s.as_deref().and_then(parse_iso_date);

    // Previous term in same academic year (highest seq < term_seq)
    let prev_term: Option<(i64, String)> = conn
        .query_row(
            "SELECT id, name FROM term
             WHERE academic_year_id = ?1 AND seq < ?2
             ORDER BY seq DESC LIMIT 1",
            params![ay_id, term_seq],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;

    // Settings
    let use_fees = get_setting(conn, "use_fees")?
        .map(|v| v != "false" && v != "No" && v != "0")
        .unwrap_or(true);
    let late_counts_present = get_setting(conn, "late_counts_present")?
        .map(|v| v != "false" && v != "No" && v != "0")
        .unwrap_or(true);
    let risk_att: f64 = get_setting(conn, "risk_attendance")?
        .and_then(|v| v.parse().ok())
        .map(|v: f64| if v > 1.0 { v / 100.0 } else { v })
        .unwrap_or(0.9);
    let risk_drop: f64 = get_setting(conn, "risk_drop")?
        .and_then(|v| v.parse().ok())
        .unwrap_or(5.0);

    // Holidays
    let mut holidays = HashSet::new();
    {
        let mut stmt =
            conn.prepare("SELECT date FROM holiday WHERE academic_year_id = ?1")?;
        for r in stmt.query_map(params![ay_id], |r| r.get::<_, String>(0))? {
            if let Some(d) = parse_iso_date(&r?) {
                holidays.insert(d);
            }
        }
    }

    // Classes in this academic year
    struct ClsInfo {
        id: i64,
        code: String,
        grade_id: i64,
        grade_name: String,
        stream: String,
        teacher_name: String,
    }
    let mut classes_vec: Vec<ClsInfo> = Vec::new();
    let mut class_idx: HashMap<i64, usize> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT c.id, c.code, c.grade_id, g.name, c.stream, COALESCE(t.name, '')
             FROM class c
             JOIN grade g ON g.id = c.grade_id
             LEFT JOIN teacher t ON t.id = c.class_teacher_id
             WHERE c.academic_year_id = ?1 AND c.archived_at IS NULL
             ORDER BY g.sort_order ASC, c.code ASC",
        )?;
        for row in stmt.query_map(params![ay_id], |r| {
            Ok(ClsInfo {
                id: r.get(0)?,
                code: r.get(1)?,
                grade_id: r.get(2)?,
                grade_name: r.get(3)?,
                stream: r.get(4)?,
                teacher_name: r.get(5)?,
            })
        })? {
            let c = row?;
            class_idx.insert(c.id, classes_vec.len());
            classes_vec.push(c);
        }
    }

    // Active learners enrolled in this academic year (latest active enrolment per learner)
    struct EnrLearner {
        learner_id: i64,
        learner_no: String,
        first_name: String,
        last_name: String,
        class_id: i64,
        from_date: NaiveDate,
        to_date: Option<NaiveDate>,
    }
    let mut learners_vec: Vec<EnrLearner> = Vec::new();
    let mut learner_idx: HashMap<i64, usize> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT l.id, l.learner_no, l.first_name, l.last_name, e.class_id, e.from_date, e.to_date
             FROM learner l
             JOIN enrolment e ON e.learner_id = l.id
             WHERE l.archived_at IS NULL
               AND (l.status = 'Active' OR l.status = '')
               AND e.academic_year_id = ?1
               AND (e.status = 'Active' OR e.status = '')
             ORDER BY l.id ASC, e.from_date DESC",
        )?;
        for row in stmt.query_map(params![ay_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, Option<String>>(6)?,
            ))
        })? {
            let (lid, lno, fname, lname, cid, from_s, to_s) = row?;
            if learner_idx.contains_key(&lid) {
                continue;
            }
            let from_date = parse_iso_date(&from_s).unwrap_or(term_start);
            let to_date = to_s.as_deref().and_then(parse_iso_date);
            learner_idx.insert(lid, learners_vec.len());
            learners_vec.push(EnrLearner {
                learner_id: lid,
                learner_no: lno,
                first_name: fname,
                last_name: lname,
                class_id: cid,
                from_date,
                to_date,
            });
        }
    }

    // Registers in this term up to as_of_date
    let as_of_s = as_of_date.format("%Y-%m-%d").to_string();
    let mut reg_dates_by_class: HashMap<i64, Vec<NaiveDate>> = HashMap::new();
    let mut distinct_reg_days: HashSet<NaiveDate> = HashSet::new();
    let mut today_reg_by_class: HashMap<i64, (i64, i64, i64)> = HashMap::new(); // (reg_id, present, enrolled)
    {
        let mut stmt = conn.prepare(
            "SELECT id, class_id, register_date, present_count, enrolled_count
             FROM register
             WHERE register_date >= ?1 AND register_date <= ?2 AND register_date <= ?3",
        )?;
        for row in stmt.query_map(params![term_start_s, term_end_s, as_of_s], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, i64>(4)?,
            ))
        })? {
            let (rid, cid, d_s, pres, enr) = row?;
            if !class_idx.contains_key(&cid) {
                continue;
            }
            let Some(d) = parse_iso_date(&d_s) else {
                continue;
            };
            reg_dates_by_class.entry(cid).or_default().push(d);
            distinct_reg_days.insert(d);
            if d == as_of_date {
                today_reg_by_class.insert(cid, (rid, pres, enr));
            }
        }
    }

    // Attendance marks in this term up to as_of_date, scoped to learner's class and enrolment window
    let mut abs_by_learner: HashMap<i64, i64> = HashMap::new();
    let mut late_by_learner: HashMap<i64, i64> = HashMap::new();
    let mut late_today_by_class: HashMap<i64, i64> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT r.class_id, r.register_date, am.learner_id, am.mark
             FROM attendance_mark am
             JOIN register r ON r.id = am.register_id
             WHERE r.register_date >= ?1 AND r.register_date <= ?2 AND r.register_date <= ?3",
        )?;
        for row in stmt.query_map(params![term_start_s, term_end_s, as_of_s], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
            ))
        })? {
            let (cid, d_s, lid, mark) = row?;
            let Some(d) = parse_iso_date(&d_s) else {
                continue;
            };
            if d == as_of_date && mark == "L" {
                *late_today_by_class.entry(cid).or_default() += 1;
            }
            if let Some(&li) = learner_idx.get(&lid) {
                let l = &learners_vec[li];
                let end_d = l.to_date.unwrap_or(as_of_date);
                if l.class_id == cid && d >= l.from_date && d <= end_d {
                    match mark.as_str() {
                        "A" | "E" => *abs_by_learner.entry(lid).or_default() += 1,
                        "L" => *late_by_learner.entry(lid).or_default() += 1,
                        _ => {}
                    }
                }
            }
        }
    }

    // Subject term marks helper
    let calc_term_averages = |tid: i64| -> CoreResult<HashMap<i64, f64>> {
        let mut stmt = conn.prepare(
            "SELECT m.learner_id, a.subject_id, a.weight, m.score, a.out_of
             FROM mark m
             JOIN assessment a ON a.id = m.assessment_id
             WHERE a.term_id = ?1 AND a.archived_at IS NULL AND a.weight > 0",
        )?;
        let mut grouped: HashMap<(i64, i64), Vec<(f64, f64, f64)>> = HashMap::new();
        for row in stmt.query_map(params![tid], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, f64>(2)?,
                r.get::<_, f64>(3)?,
                r.get::<_, f64>(4)?,
            ))
        })? {
            let (lid, sid, w, score, out_of) = row?;
            if learner_idx.contains_key(&lid) {
                grouped.entry((lid, sid)).or_default().push((w, score, out_of));
            }
        }
        let mut subj_sum: HashMap<i64, (f64, usize)> = HashMap::new();
        for ((lid, _sid), items) in grouped {
            if let Some(tm) = subject_term_mark(&items) {
                let entry = subj_sum.entry(lid).or_insert((0.0, 0));
                entry.0 += tm as f64;
                entry.1 += 1;
            }
        }
        Ok(subj_sum
            .into_iter()
            .filter(|(_, (_, n))| *n > 0)
            .map(|(lid, (s, n))| (lid, s / n as f64))
            .collect())
    };

    let cur_avgs = calc_term_averages(term_id)?;
    let prev_avgs = if let Some((ptid, _)) = &prev_term {
        calc_term_averages(*ptid)?
    } else {
        HashMap::new()
    };

    // Grade fees sum per grade_id for this academic year
    let mut grade_fee_totals: HashMap<i64, i64> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT grade_id, SUM(amount_minor) FROM grade_fee
             WHERE academic_year_id = ?1 GROUP BY grade_id",
        )?;
        for row in stmt.query_map(params![ay_id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
            let (gid, total) = row?;
            grade_fee_totals.insert(gid, total);
        }
    }

    // Learner optional fees sum for this academic year
    let mut opt_fee_totals: HashMap<i64, i64> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT lof.learner_id, SUM(ofee.amount_minor)
             FROM learner_optional_fee lof
             JOIN optional_fee ofee ON ofee.id = lof.optional_fee_id
             WHERE lof.academic_year_id = ?1 AND ofee.active = 1
             GROUP BY lof.learner_id",
        )?;
        for row in stmt.query_map(params![ay_id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
            let (lid, total) = row?;
            opt_fee_totals.insert(lid, total);
        }
    }

    // Non-voided payments for this term up to as_of_date
    let mut paid_by_learner: HashMap<i64, i64> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT learner_id, SUM(amount_minor) FROM payment
             WHERE term_id = ?1 AND voided_at IS NULL AND payment_date <= ?2
             GROUP BY learner_id",
        )?;
        for row in stmt.query_map(params![term_id, as_of_s], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
        })? {
            let (lid, sum) = row?;
            paid_by_learner.insert(lid, sum);
        }
    }

    // Active payment plans for this term (latest next_due_date per learner)
    let mut plan_by_learner: HashMap<i64, NaiveDate> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT learner_id, next_due_date FROM payment_plan
             WHERE term_id = ?1 AND active = 1",
        )?;
        for row in stmt.query_map(params![term_id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })? {
            let (lid, d_s) = row?;
            if let Some(d) = parse_iso_date(&d_s) {
                plan_by_learner
                    .entry(lid)
                    .and_modify(|cur| {
                        if d > *cur {
                            *cur = d;
                        }
                    })
                    .or_insert(d);
            }
        }
    }

    // Build learner rows
    let mut learner_rows: Vec<LearnerTermRow> = Vec::with_capacity(learners_vec.len());
    let mut scores_by_class: HashMap<i64, Vec<(i64, f64)>> = HashMap::new();
    for l in &learners_vec {
        let Some(&ci) = class_idx.get(&l.class_id) else {
            continue;
        };
        let cls = &classes_vec[ci];

        let end_d = l.to_date.unwrap_or(as_of_date);
        let taken = reg_dates_by_class
            .get(&cls.id)
            .map(|dates| {
                dates
                    .iter()
                    .filter(|&&d| d >= l.from_date && d <= end_d)
                    .count() as i64
            })
            .unwrap_or(0);
        let abs = abs_by_learner.get(&l.learner_id).copied().unwrap_or(0);
        let late = late_by_learner.get(&l.learner_id).copied().unwrap_or(0);
        let pres = (taken - abs - if late_counts_present { 0 } else { late }).max(0);
        let att = if taken > 0 {
            Some(pres as f64 / taken as f64)
        } else {
            None
        };

        let avg = cur_avgs.get(&l.learner_id).copied();
        let prev = prev_avgs.get(&l.learner_id).copied();
        let chg = match (avg, prev) {
            (Some(a), Some(p)) => Some(a - p),
            _ => None,
        };
        if let Some(a) = avg {
            scores_by_class
                .entry(cls.id)
                .or_default()
                .push((l.learner_id, a));
        }

        let billed = if use_fees {
            grade_fee_totals.get(&cls.grade_id).copied().unwrap_or(0)
                + opt_fee_totals.get(&l.learner_id).copied().unwrap_or(0)
        } else {
            0
        };
        let paid = if use_fees {
            paid_by_learner.get(&l.learner_id).copied().unwrap_or(0)
        } else {
            0
        };
        let balance = billed - paid;
        let plan_next = plan_by_learner.get(&l.learner_id).copied();
        let has_plan = plan_next.is_some();
        let is_overdue = if use_fees && balance > 0 {
            if let Some(due) = fees_due {
                as_of_date > due && plan_next.map(|nd| nd < as_of_date).unwrap_or(true)
            } else {
                false
            }
        } else {
            false
        };
        let overdue_minor = if is_overdue { balance } else { 0 };

        let flags = compute_flags(att, chg, is_overdue, risk_att, risk_drop, use_fees);
        let is_at_risk = flags >= 2;
        let is_watch_list = flags == 1;

        learner_rows.push(LearnerTermRow {
            learner_id: l.learner_id,
            learner_no: l.learner_no.clone(),
            first_name: l.first_name.clone(),
            last_name: l.last_name.clone(),
            class_id: cls.id,
            class_code: cls.code.clone(),
            registers_taken: taken,
            days_present: pres,
            days_absent: abs,
            days_late: late,
            attendance_pct: att,
            term_average: avg,
            prev_term_average: prev,
            avg_change: chg,
            position_in_class: None,
            billed_minor: billed,
            paid_minor: paid,
            balance_minor: balance,
            overdue_minor,
            is_overdue,
            has_payment_plan: has_plan,
            plan_next_due: plan_next.map(|d| d.format("%Y-%m-%d").to_string()),
            flags,
            is_at_risk,
            is_watch_list,
        });
    }

    // Assign positions in class
    let mut pos_maps: HashMap<i64, HashMap<i64, usize>> = HashMap::new();
    for (cid, scores) in scores_by_class {
        pos_maps.insert(cid, compute_positions(&scores));
    }
    for row in &mut learner_rows {
        if let Some(pm) = pos_maps.get(&row.class_id) {
            row.position_in_class = pm.get(&row.learner_id).copied();
        }
    }

    // Aggregate per class and school totals
    let mut class_att_sum: BTreeMap<i64, (f64, usize)> = BTreeMap::new();
    let mut class_avg_sum: BTreeMap<i64, (f64, usize)> = BTreeMap::new();
    let mut class_counts: HashMap<i64, usize> = HashMap::new();
    let mut class_billed: HashMap<i64, i64> = HashMap::new();
    let mut class_paid: HashMap<i64, i64> = HashMap::new();
    let mut class_overdue: HashMap<i64, usize> = HashMap::new();
    let mut class_plans: HashMap<i64, usize> = HashMap::new();

    let mut total_billed = 0i64;
    let mut total_paid = 0i64;
    let mut total_overdue_learners = 0usize;
    let mut total_overdue_minor = 0i64;
    let mut total_plan_learners = 0usize;
    let mut reports_ready = 0usize;
    let mut at_risk_rows: Vec<&LearnerTermRow> = Vec::new();
    let mut watch_ids: Vec<i64> = Vec::new();

    for row in &learner_rows {
        *class_counts.entry(row.class_id).or_default() += 1;
        if let Some(att) = row.attendance_pct {
            let e = class_att_sum.entry(row.class_id).or_insert((0.0, 0));
            e.0 += att;
            e.1 += 1;
        }
        if let Some(avg) = row.term_average {
            reports_ready += 1;
            let e = class_avg_sum.entry(row.class_id).or_insert((0.0, 0));
            e.0 += avg;
            e.1 += 1;
        }
        *class_billed.entry(row.class_id).or_default() += row.billed_minor;
        *class_paid.entry(row.class_id).or_default() += row.paid_minor;
        total_billed += row.billed_minor;
        total_paid += row.paid_minor;
        if row.is_overdue {
            *class_overdue.entry(row.class_id).or_default() += 1;
            total_overdue_learners += 1;
            total_overdue_minor += row.overdue_minor;
        }
        if row.has_payment_plan && row.balance_minor > 0 {
            *class_plans.entry(row.class_id).or_default() += 1;
            total_plan_learners += 1;
        }
        if row.is_at_risk {
            at_risk_rows.push(row);
        } else if row.is_watch_list {
            watch_ids.push(row.learner_id);
        }
    }

    // At-risk order: most flags DESC, lowest attendance ASC (None treated as 2.0), first_name ASC
    at_risk_rows.sort_by(|a, b| {
        b.flags
            .cmp(&a.flags)
            .then_with(|| {
                let a_att = a.attendance_pct.unwrap_or(2.0);
                let b_att = b.attendance_pct.unwrap_or(2.0);
                a_att
                    .partial_cmp(&b_att)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| a.first_name.cmp(&b.first_name))
    });
    let at_risk_ids: Vec<i64> = at_risk_rows.iter().map(|r| r.learner_id).collect();

    let today_is_school_day = is_school_day(as_of_date, term_start, term_end, &holidays);
    let mut registers_taken_today = 0usize;
    let mut registers_not_taken_today = 0usize;
    let mut present_today = 0i64;
    let mut enrolled_today = 0i64;

    let mut class_rows: Vec<ClassTermRow> = Vec::with_capacity(classes_vec.len());
    for cls in &classes_vec {
        let learner_count = class_counts.get(&cls.id).copied().unwrap_or(0);
        let (taken_today, t_pres, t_enr) = if let Some(&(_rid, pres, enr)) = today_reg_by_class.get(&cls.id) {
            let late_today = late_today_by_class.get(&cls.id).copied().unwrap_or(0);
            let adj_pres = (pres - if late_counts_present { 0 } else { late_today }).max(0);
            registers_taken_today += 1;
            present_today += adj_pres;
            enrolled_today += enr;
            (true, adj_pres, enr)
        } else {
            if learner_count > 0 && today_is_school_day {
                registers_not_taken_today += 1;
            }
            (false, 0, 0)
        };

        let att_pct = class_att_sum
            .get(&cls.id)
            .filter(|(_, n)| *n > 0)
            .map(|(s, n)| s / *n as f64);
        let avg_pct = class_avg_sum
            .get(&cls.id)
            .filter(|(_, n)| *n > 0)
            .map(|(s, n)| s / *n as f64);
        let b = class_billed.get(&cls.id).copied().unwrap_or(0);
        let p = class_paid.get(&cls.id).copied().unwrap_or(0);

        class_rows.push(ClassTermRow {
            class_id: cls.id,
            code: cls.code.clone(),
            grade_name: cls.grade_name.clone(),
            stream: cls.stream.clone(),
            teacher_name: cls.teacher_name.clone(),
            learner_count,
            attendance_pct: att_pct,
            term_average: avg_pct,
            billed_minor: b,
            paid_minor: p,
            balance_minor: b - p,
            overdue_count: class_overdue.get(&cls.id).copied().unwrap_or(0),
            plan_count: class_plans.get(&cls.id).copied().unwrap_or(0),
            taken_today,
            today_present: t_pres,
            today_enrolled: t_enr,
        });
    }

    Ok(TermSummary {
        term_id,
        term_name,
        prev_term_name: prev_term.map(|(_, n)| n),
        as_of_date: as_of_s,
        term_start: term_start_s,
        term_end: term_end_s,
        fees_due_date: fees_due_s,
        active_learners: learner_rows.len(),
        total_classes: classes_vec.len(),
        at_risk_count: at_risk_ids.len(),
        watch_list_count: watch_ids.len(),
        registers_taken_today,
        registers_not_taken_today,
        present_today,
        enrolled_today,
        billed_minor: total_billed,
        paid_minor: total_paid,
        balance_minor: total_billed - total_paid,
        overdue_learners: total_overdue_learners,
        overdue_minor: total_overdue_minor,
        plan_learners: total_plan_learners,
        school_days_with_registers: distinct_reg_days.len(),
        reports_ready,
        learners: learner_rows,
        classes: class_rows,
        at_risk_ids,
        watch_list_ids: watch_ids,
    })
}
