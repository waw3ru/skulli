use crate::auth::{require_role, Role, UserDto};
use crate::clock::parse_iso_date;
use crate::engine::{compute_term_summary, grade_band, is_school_day, subject_term_mark, LearnerTermRow};
use crate::error::{CoreError, CoreResult};
use crate::fees::TermOption;
use crate::settings::{get_setting, GradeBandItem};
use chrono::{Datelike, Duration, NaiveDate};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeacherOption {
    pub id: i64,
    pub name: String,
    pub homeroom_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeatmapCell {
    pub class_idx: usize,
    pub date_idx: usize,
    pub status: String, // "taken" | "not_taken" | "holiday"
    pub pct: Option<f64>,
    pub present: i64,
    pub enrolled: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeeklyPoint {
    pub label: String,
    pub pct: f64,
    pub registers_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardClassRow {
    pub class_id: i64,
    pub code: String,
    pub grade_name: String,
    pub teacher_name: String,
    pub learner_count: usize,
    pub attendance_pct: Option<f64>,
    pub term_average: Option<f64>,
    pub at_risk_count: usize,
    pub watch_list_count: usize,
    pub billed_minor: i64,
    pub paid_minor: i64,
    pub balance_minor: i64,
    pub overdue_count: usize,
    pub plan_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GradeBandCount {
    pub letter: String,
    pub meaning: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoverRow {
    pub learner_id: i64,
    pub learner_no: String,
    pub full_name: String,
    pub class_code: String,
    pub prev_avg: f64,
    pub current_avg: f64,
    pub change: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminDashboardView {
    pub term_id: i64,
    pub term_name: String,
    pub prev_term_name: Option<String>,
    pub as_of_date: String,
    pub currency_symbol: String,
    pub currency_decimals: usize,
    pub use_fees: bool,
    pub risk_attendance: f64,
    pub risk_drop: f64,
    pub terms: Vec<TermOption>,
    pub teachers: Vec<TeacherOption>,
    pub active_learners: usize,
    pub total_classes: usize,
    pub school_attendance_pct: Option<f64>,
    pub school_term_average: Option<f64>,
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
    pub heatmap_dates: Vec<String>,
    pub heatmap_classes: Vec<String>,
    pub heatmap_cells: Vec<HeatmapCell>,
    pub weekly_attendance: Vec<WeeklyPoint>,
    pub class_leaderboard: Vec<DashboardClassRow>,
    pub grade_spread: Vec<GradeBandCount>,
    pub top_improvers: Vec<MoverRow>,
    pub top_decliners: Vec<MoverRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubjectPerfRow {
    pub subject_id: i64,
    pub subject_name: String,
    pub my_avg: Option<f64>,
    pub school_avg: Option<f64>,
    pub learners_graded: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassWeeklySeries {
    pub class_code: String,
    pub points: Vec<Option<f64>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttentionLearnerRow {
    pub learner_id: i64,
    pub learner_no: String,
    pub full_name: String,
    pub class_code: String,
    pub attendance_pct: Option<f64>,
    pub term_average: Option<f64>,
    pub avg_change: Option<f64>,
    pub flags: u8,
    pub is_at_risk: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeacherDashboardView {
    pub term_id: i64,
    pub term_name: String,
    pub prev_term_name: Option<String>,
    pub as_of_date: String,
    pub terms: Vec<TermOption>,
    pub teachers: Vec<TeacherOption>,
    pub teacher_id: i64,
    pub teacher_name: String,
    pub homeroom_classes: Vec<String>,
    pub taught_subjects: Vec<String>,
    pub register_compliance_pct: Option<f64>,
    pub registers_taken_count: usize,
    pub registers_expected_count: usize,
    pub marking_completion_pct: Option<f64>,
    pub marks_entered_count: usize,
    pub marks_expected_count: usize,
    pub my_attendance_pct: Option<f64>,
    pub school_attendance_pct: Option<f64>,
    pub my_term_average: Option<f64>,
    pub school_term_average: Option<f64>,
    pub my_learner_count: usize,
    pub my_at_risk_count: usize,
    pub my_watch_list_count: usize,
    pub my_classes: Vec<DashboardClassRow>,
    pub subject_performance: Vec<SubjectPerfRow>,
    pub week_labels: Vec<String>,
    pub weekly_attendance_by_class: Vec<ClassWeeklySeries>,
    pub grade_spread: Vec<GradeBandCount>,
    pub heatmap_dates: Vec<String>,
    pub heatmap_classes: Vec<String>,
    pub heatmap_cells: Vec<HeatmapCell>,
    pub attention_learners: Vec<AttentionLearnerRow>,
    pub top_improvers: Vec<MoverRow>,
    pub top_decliners: Vec<MoverRow>,
}

fn list_terms(conn: &Connection) -> CoreResult<Vec<TermOption>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, start_date, end_date, fees_due_date
         FROM term ORDER BY start_date DESC, seq DESC",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok(TermOption {
                id: r.get(0)?,
                name: r.get(1)?,
                start_date: r.get(2)?,
                end_date: r.get(3)?,
                fees_due_date: r.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

fn list_teacher_options(conn: &Connection, ay_id: i64) -> CoreResult<Vec<TeacherOption>> {
    let mut stmt = conn.prepare(
        "SELECT t.id, t.name,
                (SELECT COUNT(*) FROM class c WHERE c.class_teacher_id = t.id AND c.academic_year_id = ?1 AND c.archived_at IS NULL)
         FROM teacher t
         WHERE t.archived_at IS NULL
         ORDER BY t.name ASC",
    )?;
    let rows = stmt
        .query_map(params![ay_id], |r| {
            Ok(TeacherOption {
                id: r.get(0)?,
                name: r.get(1)?,
                homeroom_count: r.get::<_, i64>(2)? as usize,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

fn resolve_term_id(conn: &Connection, term_id: Option<i64>, terms: &[TermOption]) -> CoreResult<i64> {
    if let Some(tid) = term_id {
        return Ok(tid);
    }
    if let Some(cur) = get_setting(conn, "current_term_id")?.and_then(|v| v.parse::<i64>().ok()) {
        return Ok(cur);
    }
    terms
        .first()
        .map(|t| t.id)
        .ok_or_else(|| CoreError::NotFound("No terms configured yet".into()))
}

fn load_grade_bands(conn: &Connection) -> CoreResult<Vec<GradeBandItem>> {
    let mut stmt = conn.prepare(
        "SELECT id, letter, min_mark, meaning, sort_order FROM grade_band ORDER BY min_mark DESC",
    )?;
    let bands = stmt
        .query_map([], |r| {
            Ok(GradeBandItem {
                id: r.get(0)?,
                letter: r.get(1)?,
                min_mark: r.get(2)?,
                meaning: r.get(3)?,
                sort_order: r.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(bands)
}

fn compute_grade_spread(learners: &[&LearnerTermRow], bands: &[GradeBandItem]) -> Vec<GradeBandCount> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for l in learners {
        if let Some(avg) = l.term_average {
            if let Some(letter) = grade_band(avg, bands) {
                *counts.entry(letter).or_default() += 1;
            }
        }
    }
    bands
        .iter()
        .map(|b| GradeBandCount {
            letter: b.letter.clone(),
            meaning: b.meaning.clone(),
            count: counts.get(&b.letter).copied().unwrap_or(0),
        })
        .collect()
}

fn compute_movers(learners: &[&LearnerTermRow], limit: usize) -> (Vec<MoverRow>, Vec<MoverRow>) {
    let mut with_chg: Vec<MoverRow> = learners
        .iter()
        .filter_map(|l| {
            let (curr, prev, chg) = (l.term_average?, l.prev_term_average?, l.avg_change?);
            Some(MoverRow {
                learner_id: l.learner_id,
                learner_no: l.learner_no.clone(),
                full_name: format!("{} {}", l.first_name, l.last_name).trim().to_string(),
                class_code: l.class_code.clone(),
                prev_avg: (prev * 10.0).round() / 10.0,
                current_avg: (curr * 10.0).round() / 10.0,
                change: (chg * 10.0).round() / 10.0,
            })
        })
        .collect();

    with_chg.sort_by(|a, b| {
        b.change
            .partial_cmp(&a.change)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.full_name.cmp(&b.full_name))
    });
    let improvers: Vec<MoverRow> = with_chg
        .iter()
        .filter(|m| m.change > 0.0)
        .take(limit)
        .cloned()
        .collect();

    with_chg.sort_by(|a, b| {
        a.change
            .partial_cmp(&b.change)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.full_name.cmp(&b.full_name))
    });
    let decliners: Vec<MoverRow> = with_chg
        .iter()
        .filter(|m| m.change < 0.0)
        .take(limit)
        .cloned()
        .collect();

    (improvers, decliners)
}

fn build_heatmap(
    conn: &Connection,
    term_start: NaiveDate,
    end_cap: NaiveDate,
    holidays: &HashSet<NaiveDate>,
    late_counts_present: bool,
    classes: &[(i64, String)],
    max_days: usize,
) -> CoreResult<(Vec<String>, Vec<String>, Vec<HeatmapCell>)> {
    // Gather last `max_days` weekdays (including holidays inside term so user sees them)
    let mut dates = Vec::new();
    let mut cur = end_cap;
    while cur >= term_start && dates.len() < max_days {
        if !matches!(cur.weekday(), chrono::Weekday::Sat | chrono::Weekday::Sun) {
            dates.push(cur);
        }
        if let Some(prev) = cur.pred_opt() {
            cur = prev;
        } else {
            break;
        }
    }
    dates.reverse();

    if dates.is_empty() || classes.is_empty() {
        return Ok((vec![], classes.iter().map(|(_, c)| c.clone()).collect(), vec![]));
    }

    let first_s = dates.first().unwrap().format("%Y-%m-%d").to_string();
    let last_s = dates.last().unwrap().format("%Y-%m-%d").to_string();

    let mut late_map: HashMap<(i64, String), i64> = HashMap::new();
    if !late_counts_present {
        let mut stmt = conn.prepare(
            "SELECT r.class_id, r.register_date, COUNT(*)
             FROM attendance_mark am
             JOIN register r ON r.id = am.register_id
             WHERE am.mark = 'L' AND r.register_date >= ?1 AND r.register_date <= ?2
             GROUP BY r.class_id, r.register_date",
        )?;
        for row in stmt.query_map(params![first_s, last_s], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?))
        })? {
            let (cid, ds, cnt) = row?;
            late_map.insert((cid, ds), cnt);
        }
    }

    let mut reg_map: HashMap<(i64, String), (i64, i64)> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT class_id, register_date, present_count, enrolled_count
             FROM register
             WHERE register_date >= ?1 AND register_date <= ?2",
        )?;
        for row in stmt.query_map(params![first_s, last_s], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })? {
            let (cid, ds, pres, enr) = row?;
            let adj_pres = if late_counts_present {
                pres
            } else {
                (pres - late_map.get(&(cid, ds.clone())).copied().unwrap_or(0)).max(0)
            };
            reg_map.insert((cid, ds), (adj_pres, enr));
        }
    }

    let date_labels: Vec<String> = dates.iter().map(|d| d.format("%d %b").to_string()).collect();
    let class_labels: Vec<String> = classes.iter().map(|(_, code)| code.clone()).collect();
    let mut cells = Vec::with_capacity(classes.len() * dates.len());

    for (ci, (cid, _)) in classes.iter().enumerate() {
        for (di, d) in dates.iter().enumerate() {
            let ds = d.format("%Y-%m-%d").to_string();
            if holidays.contains(d) {
                cells.push(HeatmapCell {
                    class_idx: ci,
                    date_idx: di,
                    status: "holiday".into(),
                    pct: None,
                    present: 0,
                    enrolled: 0,
                });
            } else if let Some(&(pres, enr)) = reg_map.get(&(*cid, ds)) {
                let pct = if enr > 0 {
                    Some((pres as f64 / enr as f64) * 100.0)
                } else {
                    None
                };
                cells.push(HeatmapCell {
                    class_idx: ci,
                    date_idx: di,
                    status: "taken".into(),
                    pct,
                    present: pres,
                    enrolled: enr,
                });
            } else {
                cells.push(HeatmapCell {
                    class_idx: ci,
                    date_idx: di,
                    status: "not_taken".into(),
                    pct: None,
                    present: 0,
                    enrolled: 0,
                });
            }
        }
    }

    Ok((date_labels, class_labels, cells))
}

fn week_monday(d: NaiveDate) -> NaiveDate {
    d - Duration::days(d.weekday().num_days_from_monday() as i64)
}

pub fn get_admin_dashboard(
    conn: &Connection,
    actor: &UserDto,
    today: NaiveDate,
    term_id: Option<i64>,
) -> CoreResult<AdminDashboardView> {
    require_role(actor, &[Role::Admin, Role::Office])?;

    let terms = list_terms(conn)?;
    let resolved_term_id = resolve_term_id(conn, term_id, &terms)?;
    let ay_id: i64 = conn.query_row(
        "SELECT academic_year_id FROM term WHERE id = ?1",
        params![resolved_term_id],
        |r| r.get(0),
    )?;
    let teachers = list_teacher_options(conn, ay_id)?;
    let summary = compute_term_summary(conn, resolved_term_id, today)?;

    let sym = get_setting(conn, "currency_symbol")?.unwrap_or_else(|| "KES ".into());
    let dec: usize = get_setting(conn, "currency_decimals")?
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let use_fees = get_setting(conn, "use_fees")?
        .map(|v| v != "false" && v != "No" && v != "0")
        .unwrap_or(true);
    let late_counts_present = get_setting(conn, "late_counts_present")?
        .map(|v| v != "false" && v != "No" && v != "0")
        .unwrap_or(true);
    let risk_attendance: f64 = get_setting(conn, "risk_attendance")?
        .and_then(|v| v.parse().ok())
        .map(|v: f64| if v > 1.0 { v / 100.0 } else { v })
        .unwrap_or(0.9);
    let risk_drop: f64 = get_setting(conn, "risk_drop")?
        .and_then(|v| v.parse().ok())
        .unwrap_or(5.0);

    let term_start = parse_iso_date(&summary.term_start).unwrap_or(today);
    let term_end = parse_iso_date(&summary.term_end).unwrap_or(today);
    let end_cap = today.min(term_end);

    let mut holidays = HashSet::new();
    {
        let mut stmt = conn.prepare("SELECT date FROM holiday WHERE academic_year_id = ?1")?;
        for r in stmt.query_map(params![ay_id], |r| r.get::<_, String>(0))? {
            if let Some(d) = parse_iso_date(&r?) {
                holidays.insert(d);
            }
        }
    }

    // Aggregate per-class risk counts
    let mut class_risk: HashMap<i64, usize> = HashMap::new();
    let mut class_watch: HashMap<i64, usize> = HashMap::new();
    for l in &summary.learners {
        if l.is_at_risk {
            *class_risk.entry(l.class_id).or_default() += 1;
        } else if l.is_watch_list {
            *class_watch.entry(l.class_id).or_default() += 1;
        }
    }

    let mut class_leaderboard: Vec<DashboardClassRow> = summary
        .classes
        .iter()
        .map(|c| DashboardClassRow {
            class_id: c.class_id,
            code: c.code.clone(),
            grade_name: c.grade_name.clone(),
            teacher_name: c.teacher_name.clone(),
            learner_count: c.learner_count,
            attendance_pct: c.attendance_pct,
            term_average: c.term_average,
            at_risk_count: class_risk.get(&c.class_id).copied().unwrap_or(0),
            watch_list_count: class_watch.get(&c.class_id).copied().unwrap_or(0),
            billed_minor: c.billed_minor,
            paid_minor: c.paid_minor,
            balance_minor: c.balance_minor,
            overdue_count: c.overdue_count,
            plan_count: c.plan_count,
        })
        .collect();
    class_leaderboard.sort_by(|a, b| {
        b.term_average
            .unwrap_or(-1.0)
            .partial_cmp(&a.term_average.unwrap_or(-1.0))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.code.cmp(&b.code))
    });

    // School-wide attendance & term average
    let att_vals: Vec<f64> = summary.learners.iter().filter_map(|l| l.attendance_pct).collect();
    let school_attendance_pct = if att_vals.is_empty() {
        None
    } else {
        Some(att_vals.iter().sum::<f64>() / att_vals.len() as f64)
    };
    let avg_vals: Vec<f64> = summary.learners.iter().filter_map(|l| l.term_average).collect();
    let school_term_average = if avg_vals.is_empty() {
        None
    } else {
        Some(avg_vals.iter().sum::<f64>() / avg_vals.len() as f64)
    };

    // Heatmap for all classes
    let class_pairs: Vec<(i64, String)> = summary
        .classes
        .iter()
        .map(|c| (c.class_id, c.code.clone()))
        .collect();
    let (heatmap_dates, heatmap_classes, heatmap_cells) = build_heatmap(
        conn,
        term_start,
        end_cap,
        &holidays,
        late_counts_present,
        &class_pairs,
        20,
    )?;

    // Weekly attendance trend across term
    let mut weekly_buckets: BTreeMap<NaiveDate, (i64, i64, usize)> = BTreeMap::new();
    {
        let mut late_by_reg: HashMap<i64, i64> = HashMap::new();
        if !late_counts_present {
            let mut stmt = conn.prepare(
                "SELECT register_id, COUNT(*) FROM attendance_mark WHERE mark = 'L' GROUP BY register_id",
            )?;
            for row in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
                let (rid, cnt) = row?;
                late_by_reg.insert(rid, cnt);
            }
        }
        let mut stmt = conn.prepare(
            "SELECT id, register_date, present_count, enrolled_count
             FROM register
             WHERE register_date >= ?1 AND register_date <= ?2",
        )?;
        let cap_s = end_cap.format("%Y-%m-%d").to_string();
        for row in stmt.query_map(params![summary.term_start, cap_s], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })? {
            let (rid, ds, pres, enr) = row?;
            let Some(d) = parse_iso_date(&ds) else { continue };
            let adj_pres = if late_counts_present {
                pres
            } else {
                (pres - late_by_reg.get(&rid).copied().unwrap_or(0)).max(0)
            };
            let entry = weekly_buckets.entry(week_monday(d)).or_insert((0, 0, 0));
            entry.0 += adj_pres;
            entry.1 += enr;
            entry.2 += 1;
        }
    }
    let weekly_attendance: Vec<WeeklyPoint> = weekly_buckets
        .into_iter()
        .map(|(wk, (pres, enr, cnt))| WeeklyPoint {
            label: wk.format("%d %b").to_string(),
            pct: if enr > 0 {
                ((pres as f64 / enr as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            },
            registers_count: cnt,
        })
        .collect();

    let bands = load_grade_bands(conn)?;
    let learner_refs: Vec<&LearnerTermRow> = summary.learners.iter().collect();
    let grade_spread = compute_grade_spread(&learner_refs, &bands);
    let (top_improvers, top_decliners) = compute_movers(&learner_refs, 8);

    Ok(AdminDashboardView {
        term_id: resolved_term_id,
        term_name: summary.term_name,
        prev_term_name: summary.prev_term_name,
        as_of_date: summary.as_of_date,
        currency_symbol: sym,
        currency_decimals: dec,
        use_fees,
        risk_attendance,
        risk_drop,
        terms,
        teachers,
        active_learners: summary.active_learners,
        total_classes: summary.total_classes,
        school_attendance_pct,
        school_term_average,
        at_risk_count: summary.at_risk_count,
        watch_list_count: summary.watch_list_count,
        registers_taken_today: summary.registers_taken_today,
        registers_not_taken_today: summary.registers_not_taken_today,
        present_today: summary.present_today,
        enrolled_today: summary.enrolled_today,
        billed_minor: summary.billed_minor,
        paid_minor: summary.paid_minor,
        balance_minor: summary.balance_minor,
        overdue_learners: summary.overdue_learners,
        overdue_minor: summary.overdue_minor,
        plan_learners: summary.plan_learners,
        heatmap_dates,
        heatmap_classes,
        heatmap_cells,
        weekly_attendance,
        class_leaderboard,
        grade_spread,
        top_improvers,
        top_decliners,
    })
}

pub fn get_teacher_dashboard(
    conn: &Connection,
    actor: &UserDto,
    today: NaiveDate,
    term_id: Option<i64>,
    teacher_id_override: Option<i64>,
) -> CoreResult<TeacherDashboardView> {
    let terms = list_terms(conn)?;
    let resolved_term_id = resolve_term_id(conn, term_id, &terms)?;
    let ay_id: i64 = conn.query_row(
        "SELECT academic_year_id FROM term WHERE id = ?1",
        params![resolved_term_id],
        |r| r.get(0),
    )?;
    let teachers = list_teacher_options(conn, ay_id)?;

    let teacher_id = match actor.role {
        Role::Teacher => actor.teacher_id.ok_or_else(|| {
            CoreError::Forbidden("Your user account is not linked to a teacher record".into())
        })?,
        Role::Admin | Role::Office => teacher_id_override
            .or_else(|| teachers.iter().find(|t| t.homeroom_count > 0).map(|t| t.id))
            .or_else(|| teachers.first().map(|t| t.id))
            .ok_or_else(|| CoreError::NotFound("No active teachers found".into()))?,
    };

    let teacher_name: String = conn.query_row(
        "SELECT name FROM teacher WHERE id = ?1",
        params![teacher_id],
        |r| r.get(0),
    )?;

    let summary = compute_term_summary(conn, resolved_term_id, today)?;
    let late_counts_present = get_setting(conn, "late_counts_present")?
        .map(|v| v != "false" && v != "No" && v != "0")
        .unwrap_or(true);
    let term_start = parse_iso_date(&summary.term_start).unwrap_or(today);
    let term_end = parse_iso_date(&summary.term_end).unwrap_or(today);
    let end_cap = today.min(term_end);

    let mut holidays = HashSet::new();
    {
        let mut stmt = conn.prepare("SELECT date FROM holiday WHERE academic_year_id = ?1")?;
        for r in stmt.query_map(params![ay_id], |r| r.get::<_, String>(0))? {
            if let Some(d) = parse_iso_date(&r?) {
                holidays.insert(d);
            }
        }
    }

    // Classes where teacher is homeroom or subject teacher
    let mut homeroom_ids: HashSet<i64> = HashSet::new();
    let mut homeroom_classes: Vec<String> = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, code FROM class
             WHERE class_teacher_id = ?1 AND academic_year_id = ?2 AND archived_at IS NULL
             ORDER BY code ASC",
        )?;
        for row in stmt.query_map(params![teacher_id, ay_id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })? {
            let (cid, code) = row?;
            homeroom_ids.insert(cid);
            homeroom_classes.push(code);
        }
    }

    let mut allowed_ids: HashSet<i64> = homeroom_ids.clone();
    let mut taught_subjects_set: BTreeMap<i64, String> = BTreeMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT DISTINCT cst.class_id, s.id, s.name
             FROM class_subject_teacher cst
             JOIN class c ON c.id = cst.class_id
             JOIN subject s ON s.id = cst.subject_id
             WHERE cst.teacher_id = ?1 AND c.academic_year_id = ?2 AND c.archived_at IS NULL",
        )?;
        for row in stmt.query_map(params![teacher_id, ay_id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?))
        })? {
            let (cid, sid, sname) = row?;
            allowed_ids.insert(cid);
            taught_subjects_set.insert(sid, sname);
        }
    }
    let taught_subjects: Vec<String> = taught_subjects_set.values().cloned().collect();

    // School averages for comparison
    let school_att_vals: Vec<f64> = summary.learners.iter().filter_map(|l| l.attendance_pct).collect();
    let school_attendance_pct = if school_att_vals.is_empty() {
        None
    } else {
        Some(school_att_vals.iter().sum::<f64>() / school_att_vals.len() as f64)
    };
    let school_avg_vals: Vec<f64> = summary.learners.iter().filter_map(|l| l.term_average).collect();
    let school_term_average = if school_avg_vals.is_empty() {
        None
    } else {
        Some(school_avg_vals.iter().sum::<f64>() / school_avg_vals.len() as f64)
    };

    // Scoped learners & classes
    let my_learners: Vec<&LearnerTermRow> = summary
        .learners
        .iter()
        .filter(|l| allowed_ids.contains(&l.class_id))
        .collect();
    let my_att_vals: Vec<f64> = my_learners.iter().filter_map(|l| l.attendance_pct).collect();
    let my_attendance_pct = if my_att_vals.is_empty() {
        None
    } else {
        Some(my_att_vals.iter().sum::<f64>() / my_att_vals.len() as f64)
    };
    let my_avg_vals: Vec<f64> = my_learners.iter().filter_map(|l| l.term_average).collect();
    let my_term_average = if my_avg_vals.is_empty() {
        None
    } else {
        Some(my_avg_vals.iter().sum::<f64>() / my_avg_vals.len() as f64)
    };

    let mut class_risk: HashMap<i64, usize> = HashMap::new();
    let mut class_watch: HashMap<i64, usize> = HashMap::new();
    let mut my_at_risk_count = 0usize;
    let mut my_watch_list_count = 0usize;
    for l in &my_learners {
        if l.is_at_risk {
            my_at_risk_count += 1;
            *class_risk.entry(l.class_id).or_default() += 1;
        } else if l.is_watch_list {
            my_watch_list_count += 1;
            *class_watch.entry(l.class_id).or_default() += 1;
        }
    }

    let my_classes: Vec<DashboardClassRow> = summary
        .classes
        .iter()
        .filter(|c| allowed_ids.contains(&c.class_id))
        .map(|c| DashboardClassRow {
            class_id: c.class_id,
            code: c.code.clone(),
            grade_name: c.grade_name.clone(),
            teacher_name: c.teacher_name.clone(),
            learner_count: c.learner_count,
            attendance_pct: c.attendance_pct,
            term_average: c.term_average,
            at_risk_count: class_risk.get(&c.class_id).copied().unwrap_or(0),
            watch_list_count: class_watch.get(&c.class_id).copied().unwrap_or(0),
            billed_minor: 0,
            paid_minor: 0,
            balance_minor: 0,
            overdue_count: 0,
            plan_count: 0,
        })
        .collect();

    // Register compliance (homeroom classes)
    let mut school_days_elapsed = 0usize;
    let mut d = term_start;
    while d <= end_cap {
        if is_school_day(d, term_start, term_end, &holidays) {
            school_days_elapsed += 1;
        }
        if let Some(next) = d.succ_opt() {
            d = next;
        } else {
            break;
        }
    }
    let compliance_class_ids: &HashSet<i64> = if !homeroom_ids.is_empty() {
        &homeroom_ids
    } else {
        &allowed_ids
    };
    let registers_expected_count = compliance_class_ids.len() * school_days_elapsed;
    let mut registers_taken_count = 0usize;
    let cap_s = end_cap.format("%Y-%m-%d").to_string();
    for &cid in compliance_class_ids {
        let cnt: i64 = conn.query_row(
            "SELECT COUNT(*) FROM register
             WHERE class_id = ?1 AND register_date >= ?2 AND register_date <= ?3",
            params![cid, summary.term_start, cap_s],
            |r| r.get(0),
        )?;
        registers_taken_count += cnt as usize;
    }
    let register_compliance_pct = if registers_expected_count > 0 {
        Some((registers_taken_count as f64 / registers_expected_count as f64).min(1.0))
    } else {
        None
    };

    // Marking completion for teacher's classes
    let mut marks_expected_count = 0usize;
    let mut marks_entered_count = 0usize;
    let learner_count_by_class: HashMap<i64, usize> = my_classes
        .iter()
        .map(|c| (c.class_id, c.learner_count))
        .collect();
    {
        let mut stmt = conn.prepare(
            "SELECT a.id, a.class_id, a.subject_id,
                    (SELECT COUNT(*) FROM mark m WHERE m.assessment_id = a.id)
             FROM assessment a
             WHERE a.term_id = ?1 AND a.archived_at IS NULL",
        )?;
        for row in stmt.query_map(params![resolved_term_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })? {
            let (_aid, cid, sid, mcnt) = row?;
            if !allowed_ids.contains(&cid) {
                continue;
            }
            if !taught_subjects_set.is_empty()
                && !homeroom_ids.contains(&cid)
                && !taught_subjects_set.contains_key(&sid)
            {
                continue;
            }
            marks_expected_count += learner_count_by_class.get(&cid).copied().unwrap_or(0);
            marks_entered_count += mcnt as usize;
        }
    }
    let marking_completion_pct = if marks_expected_count > 0 {
        Some((marks_entered_count as f64 / marks_expected_count as f64).min(1.0))
    } else {
        None
    };

    // Subject performance: my classes vs school average
    let mut subj_school_items: HashMap<(i64, i64, i64), Vec<(f64, f64, f64)>> = HashMap::new(); // (subj_id, class_id, learner_id)
    let mut subject_names: BTreeMap<i64, String> = BTreeMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT a.subject_id, s.name, a.class_id, m.learner_id, a.weight, m.score, a.out_of
             FROM mark m
             JOIN assessment a ON a.id = m.assessment_id
             JOIN subject s ON s.id = a.subject_id
             WHERE a.term_id = ?1 AND a.archived_at IS NULL AND a.weight > 0",
        )?;
        for row in stmt.query_map(params![resolved_term_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, f64>(4)?,
                r.get::<_, f64>(5)?,
                r.get::<_, f64>(6)?,
            ))
        })? {
            let (sid, sname, cid, lid, w, score, out_of) = row?;
            subject_names.insert(sid, sname);
            subj_school_items
                .entry((sid, cid, lid))
                .or_default()
                .push((w, score, out_of));
        }
    }
    let mut school_subj_sum: HashMap<i64, (f64, usize)> = HashMap::new();
    let mut my_subj_sum: HashMap<i64, (f64, usize)> = HashMap::new();
    for ((sid, cid, _lid), items) in subj_school_items {
        if let Some(tm) = subject_term_mark(&items) {
            let se = school_subj_sum.entry(sid).or_insert((0.0, 0));
            se.0 += tm as f64;
            se.1 += 1;
            if allowed_ids.contains(&cid) {
                let me = my_subj_sum.entry(sid).or_insert((0.0, 0));
                me.0 += tm as f64;
                me.1 += 1;
            }
        }
    }
    let subject_performance: Vec<SubjectPerfRow> = subject_names
        .into_iter()
        .filter(|(sid, _)| my_subj_sum.contains_key(sid))
        .map(|(sid, sname)| {
            let my = my_subj_sum.get(&sid).copied().unwrap_or((0.0, 0));
            let sc = school_subj_sum.get(&sid).copied().unwrap_or((0.0, 0));
            SubjectPerfRow {
                subject_id: sid,
                subject_name: sname,
                my_avg: if my.1 > 0 { Some(((my.0 / my.1 as f64) * 10.0).round() / 10.0) } else { None },
                school_avg: if sc.1 > 0 { Some(((sc.0 / sc.1 as f64) * 10.0).round() / 10.0) } else { None },
                learners_graded: my.1,
            }
        })
        .collect();

    // Weekly attendance series per class
    let mut all_weeks: HashSet<NaiveDate> = HashSet::new();
    let mut class_week_map: HashMap<(i64, NaiveDate), (i64, i64)> = HashMap::new();
    {
        let mut late_by_reg: HashMap<i64, i64> = HashMap::new();
        if !late_counts_present {
            let mut stmt = conn.prepare(
                "SELECT register_id, COUNT(*) FROM attendance_mark WHERE mark = 'L' GROUP BY register_id",
            )?;
            for row in stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
                let (rid, cnt) = row?;
                late_by_reg.insert(rid, cnt);
            }
        }
        let mut stmt = conn.prepare(
            "SELECT id, class_id, register_date, present_count, enrolled_count
             FROM register
             WHERE register_date >= ?1 AND register_date <= ?2",
        )?;
        for row in stmt.query_map(params![summary.term_start, cap_s], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, i64>(4)?,
            ))
        })? {
            let (rid, cid, ds, pres, enr) = row?;
            if !allowed_ids.contains(&cid) {
                continue;
            }
            let Some(date) = parse_iso_date(&ds) else { continue };
            let adj_pres = if late_counts_present {
                pres
            } else {
                (pres - late_by_reg.get(&rid).copied().unwrap_or(0)).max(0)
            };
            let wk = week_monday(date);
            all_weeks.insert(wk);
            let e = class_week_map.entry((cid, wk)).or_insert((0, 0));
            e.0 += adj_pres;
            e.1 += enr;
        }
    }
    let mut sorted_weeks: Vec<NaiveDate> = all_weeks.into_iter().collect();
    sorted_weeks.sort();
    let week_labels: Vec<String> = sorted_weeks.iter().map(|w| w.format("%d %b").to_string()).collect();
    let weekly_attendance_by_class: Vec<ClassWeeklySeries> = my_classes
        .iter()
        .map(|c| ClassWeeklySeries {
            class_code: c.code.clone(),
            points: sorted_weeks
                .iter()
                .map(|w| {
                    class_week_map.get(&(c.class_id, *w)).and_then(|&(p, e)| {
                        if e > 0 {
                            Some(((p as f64 / e as f64) * 1000.0).round() / 10.0)
                        } else {
                            None
                        }
                    })
                })
                .collect(),
        })
        .collect();

    // Heatmap for teacher's classes
    let class_pairs: Vec<(i64, String)> = my_classes
        .iter()
        .map(|c| (c.class_id, c.code.clone()))
        .collect();
    let (heatmap_dates, heatmap_classes, heatmap_cells) = build_heatmap(
        conn,
        term_start,
        end_cap,
        &holidays,
        late_counts_present,
        &class_pairs,
        20,
    )?;

    let bands = load_grade_bands(conn)?;
    let grade_spread = compute_grade_spread(&my_learners, &bands);
    let (top_improvers, top_decliners) = compute_movers(&my_learners, 6);

    let mut attention_learners: Vec<AttentionLearnerRow> = my_learners
        .iter()
        .filter(|l| l.flags > 0)
        .map(|l| AttentionLearnerRow {
            learner_id: l.learner_id,
            learner_no: l.learner_no.clone(),
            full_name: format!("{} {}", l.first_name, l.last_name).trim().to_string(),
            class_code: l.class_code.clone(),
            attendance_pct: l.attendance_pct,
            term_average: l.term_average,
            avg_change: l.avg_change,
            flags: l.flags,
            is_at_risk: l.is_at_risk,
        })
        .collect();
    attention_learners.sort_by(|a, b| {
        b.flags
            .cmp(&a.flags)
            .then_with(|| {
                a.attendance_pct
                    .unwrap_or(2.0)
                    .partial_cmp(&b.attendance_pct.unwrap_or(2.0))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| a.full_name.cmp(&b.full_name))
    });

    Ok(TeacherDashboardView {
        term_id: resolved_term_id,
        term_name: summary.term_name,
        prev_term_name: summary.prev_term_name,
        as_of_date: summary.as_of_date,
        terms,
        teachers,
        teacher_id,
        teacher_name,
        homeroom_classes,
        taught_subjects,
        register_compliance_pct,
        registers_taken_count,
        registers_expected_count,
        marking_completion_pct,
        marks_entered_count,
        marks_expected_count,
        my_attendance_pct,
        school_attendance_pct,
        my_term_average,
        school_term_average,
        my_learner_count: my_learners.len(),
        my_at_risk_count,
        my_watch_list_count,
        my_classes,
        subject_performance,
        week_labels,
        weekly_attendance_by_class,
        grade_spread,
        heatmap_dates,
        heatmap_classes,
        heatmap_cells,
        attention_learners,
        top_improvers,
        top_decliners,
    })
}
