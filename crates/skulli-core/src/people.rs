use crate::audit::write_audit;
use crate::auth::{require_role, teacher_allowed_class_ids, Role, UserDto};
use crate::clock::parse_iso_date;
use crate::engine::{compute_term_summary, grade_band, round_half_up_1dp, subject_term_mark};
use crate::error::{CoreError, CoreResult};
use crate::settings::{get_current_academic_year, get_setting, GradeBandItem};
use chrono::{Datelike, Duration, NaiveDate, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, HashMap};

// ---------------------------------------------------------------------------
// DTOs
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Deserialize)]
pub struct LearnerFilter {
    pub search: Option<String>,
    pub search_by: Option<String>,
    pub class_id: Option<i64>,
    #[serde(default)]
    pub include_archived: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LearnerListItem {
    pub id: i64,
    pub learner_no: String,
    pub first_name: String,
    pub last_name: String,
    pub class_id: Option<i64>,
    pub class_code: String,
    pub status: String,
    pub guardian_name: String,
    pub guardian_phone: String,
    pub attendance_pct: Option<f64>,
    pub term_average: Option<f64>,
    pub balance_minor: i64,
    pub flags: u8,
    pub is_at_risk: bool,
    pub is_watch_list: bool,
    pub archived: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LearnerPaymentItem {
    pub id: i64,
    pub receipt_no: String,
    pub payment_date: String,
    pub term_id: i64,
    pub term_name: String,
    pub amount_minor: i64,
    pub pay_method_name: String,
    pub reference: String,
    pub paid_by: String,
    pub note: String,
    pub voided: bool,
    pub void_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LearnerPaymentPlanItem {
    pub id: i64,
    pub learner_id: i64,
    pub term_id: i64,
    pub term_name: String,
    pub agreed_on: String,
    pub instalment_minor: i64,
    pub next_due_date: String,
    pub note: String,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LearnerDetail {
    pub id: i64,
    pub learner_no: String,
    pub first_name: String,
    pub last_name: String,
    pub dob: Option<String>,
    pub gender: String,
    pub status: String,
    pub enrolment_date: Option<String>,
    pub medical_note: String,
    pub photo_filename: String,
    pub notes: String,
    pub archived_at: Option<String>,
    pub class_id: Option<i64>,
    pub class_code: String,
    pub grade_name: String,
    pub guardian_id: Option<i64>,
    pub guardian_name: String,
    pub guardian_relationship: String,
    pub guardian_phone: String,
    pub guardian_email: String,
    pub guardian_address: String,
    pub optional_fee_ids: Vec<i64>,
    pub attendance_pct: Option<f64>,
    pub term_average: Option<f64>,
    pub balance_minor: i64,
    pub flags: u8,
    pub is_at_risk: bool,
    pub is_watch_list: bool,
    pub payments: Vec<LearnerPaymentItem>,
    pub payment_plans: Vec<LearnerPaymentPlanItem>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaveLearnerInput {
    pub id: Option<i64>,
    pub learner_no: String,
    pub first_name: String,
    pub last_name: String,
    pub class_id: i64,
    pub dob: Option<String>,
    pub gender: String,
    pub status: String,
    pub enrolment_date: Option<String>,
    pub medical_note: String,
    pub notes: String,
    pub guardian_name: String,
    pub guardian_relationship: String,
    pub guardian_phone: String,
    pub guardian_email: String,
    pub guardian_address: String,
    pub optional_fee_ids: Vec<i64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SavePaymentPlanInput {
    pub id: Option<i64>,
    pub learner_id: i64,
    pub term_id: i64,
    pub agreed_on: String,
    pub instalment_minor: i64,
    pub next_due_date: String,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubjectGlanceBar {
    pub subject_id: i64,
    pub subject_name: String,
    pub mark: Option<i64>,
    pub band: Option<String>,
    pub class_average: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeeklyAttendanceBar {
    pub label: String,
    pub pct: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentDayChip {
    pub date: String,
    pub mark: String, // "P" | "A" | "L" | "E"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LearnerTermGlance {
    pub learner_id: i64,
    pub term_name: String,
    pub attendance_pct: Option<f64>,
    pub subject_bars: Vec<SubjectGlanceBar>,
    pub weekly_attendance: Vec<WeeklyAttendanceBar>,
    pub last_10_days: Vec<RecentDayChip>,
    pub use_fees: bool,
    pub billed_minor: i64,
    pub paid_minor: i64,
    pub balance_minor: i64,
    pub overdue_minor: i64,
    pub fee_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassListItem {
    pub id: i64,
    pub academic_year_id: i64,
    pub code: String,
    pub grade_id: i64,
    pub grade_name: String,
    pub stream: String,
    pub class_teacher_id: Option<i64>,
    pub teacher_name: String,
    pub room: String,
    pub notes: String,
    pub learner_count: usize,
    pub attendance_pct: Option<f64>,
    pub term_average: Option<f64>,
    pub archived: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassLearnerSummary {
    pub id: i64,
    pub learner_no: String,
    pub first_name: String,
    pub last_name: String,
    pub guardian_name: String,
    pub guardian_phone: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassDetail {
    pub class: ClassListItem,
    pub learners: Vec<ClassLearnerSummary>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaveClassInput {
    pub id: Option<i64>,
    pub code: String,
    pub grade_id: i64,
    pub stream: String,
    pub class_teacher_id: Option<i64>,
    pub room: String,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeacherSubjectAssignment {
    pub class_id: i64,
    pub class_code: String,
    pub subject_id: i64,
    pub subject_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeacherListItem {
    pub id: i64,
    pub name: String,
    pub phone: String,
    pub email: String,
    pub subjects_text: String,
    pub notes: String,
    pub class_count: usize,
    pub archived: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeacherClassRef {
    pub id: i64,
    pub code: String,
    pub grade_name: String,
    pub room: String,
    pub role_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeacherDetail {
    pub teacher: TeacherListItem,
    pub homeroom_classes: Vec<TeacherClassRef>,
    pub subject_assignments: Vec<TeacherSubjectAssignment>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SubjectAssignmentInput {
    pub class_id: i64,
    pub subject_id: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaveTeacherInput {
    pub id: Option<i64>,
    pub name: String,
    pub phone: String,
    pub email: String,
    pub subjects_text: String,
    pub notes: String,
    #[serde(default)]
    pub subject_assignments: Vec<SubjectAssignmentInput>,
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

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

fn require_teacher_class_access(
    conn: &Connection,
    actor: &UserDto,
    class_id: Option<i64>,
) -> CoreResult<()> {
    if actor.role != Role::Teacher {
        return Ok(());
    }
    let Some(tid) = actor.teacher_id else {
        return Err(CoreError::Forbidden(
            "Teacher account is not linked to a teacher record".into(),
        ));
    };
    let allowed = teacher_allowed_class_ids(conn, tid)?;
    match class_id {
        Some(cid) if allowed.contains(&cid) => Ok(()),
        _ => Err(CoreError::Forbidden(
            "You can only access your own assigned classes".into(),
        )),
    }
}

// ---------------------------------------------------------------------------
// Learners
// ---------------------------------------------------------------------------

pub fn list_learners(
    conn: &Connection,
    actor: &UserDto,
    today: NaiveDate,
    filter: LearnerFilter,
) -> CoreResult<Vec<LearnerListItem>> {
    let allowed_classes = if actor.role == Role::Teacher {
        let Some(tid) = actor.teacher_id else {
            return Ok(Vec::new());
        };
        Some(teacher_allowed_class_ids(conn, tid)?)
    } else {
        None
    };

    let ay_id = get_current_academic_year(conn)?.map(|(id, _)| id).unwrap_or(0);
    let summary_map: HashMap<i64, crate::engine::LearnerTermRow> = current_term_id(conn)?
        .and_then(|tid| compute_term_summary(conn, tid, today).ok())
        .map(|s| s.learners.into_iter().map(|l| (l.learner_id, l)).collect())
        .unwrap_or_default();

    let mut stmt = conn.prepare(
        "SELECT l.id, l.learner_no, l.first_name, l.last_name, l.status, l.notes, l.archived_at,
                e.class_id, COALESCE(c.code, ''),
                COALESCE(g.name, ''), COALESCE(g.phone, '')
         FROM learner l
         LEFT JOIN enrolment e ON e.id = (
             SELECT e2.id FROM enrolment e2
             WHERE e2.learner_id = l.id AND e2.academic_year_id = ?1
             ORDER BY e2.from_date DESC, e2.id DESC LIMIT 1
         )
         LEFT JOIN class c ON c.id = e.class_id
         LEFT JOIN learner_guardian lg ON lg.learner_id = l.id AND lg.is_primary = 1
         LEFT JOIN guardian g ON g.id = lg.guardian_id
         WHERE (?2 = 1 OR l.archived_at IS NULL)
         ORDER BY l.first_name ASC, l.last_name ASC",
    )?;

    let q = filter
        .search
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_lowercase();
    let by = filter
        .search_by
        .as_deref()
        .unwrap_or("all")
        .trim()
        .to_lowercase();

    let mut out = Vec::new();
    let rows = stmt.query_map(params![ay_id, filter.include_archived as i64], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, String>(5)?,
            r.get::<_, Option<String>>(6)?,
            r.get::<_, Option<i64>>(7)?,
            r.get::<_, String>(8)?,
            r.get::<_, String>(9)?,
            r.get::<_, String>(10)?,
        ))
    })?;

    for row in rows {
        let (id, learner_no, first_name, last_name, status, notes, archived_at, class_id, class_code, g_name, g_phone) = row?;

        if let Some(ref allowed) = allowed_classes {
            match class_id {
                Some(cid) if allowed.contains(&cid) => {}
                _ => continue,
            }
        }
        if let Some(fcid) = filter.class_id {
            if class_id != Some(fcid) {
                continue;
            }
        }
        if !q.is_empty() {
            let matches = match by.as_str() {
                "first_name" => first_name.to_lowercase().contains(&q),
                "last_name" => last_name.to_lowercase().contains(&q),
                "learner_no" => learner_no.to_lowercase().contains(&q),
                "class" => class_code.to_lowercase().contains(&q),
                "guardian_name" => g_name.to_lowercase().contains(&q),
                "guardian_phone" => g_phone.to_lowercase().contains(&q),
                "notes" => notes.to_lowercase().contains(&q),
                _ => {
                    first_name.to_lowercase().contains(&q)
                        || last_name.to_lowercase().contains(&q)
                        || learner_no.to_lowercase().contains(&q)
                        || class_code.to_lowercase().contains(&q)
                        || g_name.to_lowercase().contains(&q)
                        || g_phone.to_lowercase().contains(&q)
                        || notes.to_lowercase().contains(&q)
                }
            };
            if !matches {
                continue;
            }
        }

        let calc = summary_map.get(&id);
        out.push(LearnerListItem {
            id,
            learner_no,
            first_name,
            last_name,
            class_id,
            class_code,
            status,
            guardian_name: g_name,
            guardian_phone: g_phone,
            attendance_pct: calc.and_then(|c| c.attendance_pct),
            term_average: calc.and_then(|c| c.term_average),
            balance_minor: calc.map(|c| c.balance_minor).unwrap_or(0),
            flags: calc.map(|c| c.flags).unwrap_or(0),
            is_at_risk: calc.map(|c| c.is_at_risk).unwrap_or(false),
            is_watch_list: calc.map(|c| c.is_watch_list).unwrap_or(false),
            archived: archived_at.is_some(),
        });
    }

    Ok(out)
}

pub fn get_learner_detail(
    conn: &Connection,
    actor: &UserDto,
    today: NaiveDate,
    learner_id: i64,
) -> CoreResult<LearnerDetail> {
    let ay_id = get_current_academic_year(conn)?.map(|(id, _)| id).unwrap_or(0);

    let row = conn
        .query_row(
            "SELECT l.id, l.learner_no, l.first_name, l.last_name, l.dob, l.gender, l.status,
                    l.enrolment_date, l.medical_note, l.photo_filename, l.notes, l.archived_at,
                    e.class_id, COALESCE(c.code, ''), COALESCE(gr.name, ''),
                    g.id, COALESCE(g.name, ''), COALESCE(g.relationship, ''),
                    COALESCE(g.phone, ''), COALESCE(g.email, ''), COALESCE(g.address, '')
             FROM learner l
             LEFT JOIN enrolment e ON e.id = (
                 SELECT e2.id FROM enrolment e2
                 WHERE e2.learner_id = l.id AND e2.academic_year_id = ?2
                 ORDER BY e2.from_date DESC, e2.id DESC LIMIT 1
             )
             LEFT JOIN class c ON c.id = e.class_id
             LEFT JOIN grade gr ON gr.id = c.grade_id
             LEFT JOIN learner_guardian lg ON lg.learner_id = l.id AND lg.is_primary = 1
             LEFT JOIN guardian g ON g.id = lg.guardian_id
             WHERE l.id = ?1",
            params![learner_id, ay_id],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, Option<String>>(7)?,
                    r.get::<_, String>(8)?,
                    r.get::<_, String>(9)?,
                    r.get::<_, String>(10)?,
                    r.get::<_, Option<String>>(11)?,
                    r.get::<_, Option<i64>>(12)?,
                    r.get::<_, String>(13)?,
                    r.get::<_, String>(14)?,
                    r.get::<_, Option<i64>>(15)?,
                    r.get::<_, String>(16)?,
                    r.get::<_, String>(17)?,
                    r.get::<_, String>(18)?,
                    r.get::<_, String>(19)?,
                    r.get::<_, String>(20)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| CoreError::NotFound(format!("Learner #{learner_id} not found")))?;

    require_teacher_class_access(conn, actor, row.12)?;

    let mut opt_stmt = conn.prepare(
        "SELECT optional_fee_id FROM learner_optional_fee
         WHERE learner_id = ?1 AND academic_year_id = ?2",
    )?;
    let optional_fee_ids = opt_stmt
        .query_map(params![learner_id, ay_id], |r| r.get::<_, i64>(0))?
        .collect::<Result<Vec<_>, _>>()?;

    let mut pay_stmt = conn.prepare(
        "SELECT p.id, p.receipt_no, p.payment_date, p.term_id, t.name, p.amount_minor,
                pm.name, p.reference, p.paid_by, p.note, p.voided_at, p.void_reason
         FROM payment p
         JOIN term t ON t.id = p.term_id
         JOIN pay_method pm ON pm.id = p.pay_method_id
         WHERE p.learner_id = ?1
         ORDER BY p.payment_date DESC, p.id DESC",
    )?;
    let payments = pay_stmt
        .query_map(params![learner_id], |r| {
            let voided_at: Option<String> = r.get(10)?;
            Ok(LearnerPaymentItem {
                id: r.get(0)?,
                receipt_no: r.get(1)?,
                payment_date: r.get(2)?,
                term_id: r.get(3)?,
                term_name: r.get(4)?,
                amount_minor: r.get(5)?,
                pay_method_name: r.get(6)?,
                reference: r.get(7)?,
                paid_by: r.get(8)?,
                note: r.get(9)?,
                voided: voided_at.is_some(),
                void_reason: r.get(11)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut plan_stmt = conn.prepare(
        "SELECT pp.id, pp.learner_id, pp.term_id, t.name, pp.agreed_on, pp.instalment_minor,
                pp.next_due_date, pp.note, pp.active
         FROM payment_plan pp
         JOIN term t ON t.id = pp.term_id
         WHERE pp.learner_id = ?1
         ORDER BY pp.active DESC, pp.next_due_date DESC, pp.id DESC",
    )?;
    let payment_plans = plan_stmt
        .query_map(params![learner_id], |r| {
            let active_i: i64 = r.get(8)?;
            Ok(LearnerPaymentPlanItem {
                id: r.get(0)?,
                learner_id: r.get(1)?,
                term_id: r.get(2)?,
                term_name: r.get(3)?,
                agreed_on: r.get(4)?,
                instalment_minor: r.get(5)?,
                next_due_date: r.get(6)?,
                note: r.get(7)?,
                active: active_i != 0,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let calc = current_term_id(conn)?
        .and_then(|tid| compute_term_summary(conn, tid, today).ok())
        .and_then(|s| s.learners.into_iter().find(|l| l.learner_id == learner_id));

    Ok(LearnerDetail {
        id: row.0,
        learner_no: row.1,
        first_name: row.2,
        last_name: row.3,
        dob: row.4,
        gender: row.5,
        status: row.6,
        enrolment_date: row.7,
        medical_note: row.8,
        photo_filename: row.9,
        notes: row.10,
        archived_at: row.11,
        class_id: row.12,
        class_code: row.13,
        grade_name: row.14,
        guardian_id: row.15,
        guardian_name: row.16,
        guardian_relationship: row.17,
        guardian_phone: row.18,
        guardian_email: row.19,
        guardian_address: row.20,
        optional_fee_ids,
        attendance_pct: calc.as_ref().and_then(|c| c.attendance_pct),
        term_average: calc.as_ref().and_then(|c| c.term_average),
        balance_minor: calc.as_ref().map(|c| c.balance_minor).unwrap_or(0),
        flags: calc.as_ref().map(|c| c.flags).unwrap_or(0),
        is_at_risk: calc.as_ref().map(|c| c.is_at_risk).unwrap_or(false),
        is_watch_list: calc.as_ref().map(|c| c.is_watch_list).unwrap_or(false),
        payments,
        payment_plans,
    })
}

pub fn get_learner_term_glance(
    conn: &Connection,
    actor: &UserDto,
    today: NaiveDate,
    learner_id: i64,
) -> CoreResult<LearnerTermGlance> {
    let ay_id = get_current_academic_year(conn)?
        .map(|(id, _)| id)
        .ok_or_else(|| CoreError::NotFound("No academic year configured".into()))?;
    let term_id = current_term_id(conn)?
        .ok_or_else(|| CoreError::NotFound("No current term configured".into()))?;

    let (term_name, term_start_s, term_end_s): (String, String, String) = conn.query_row(
        "SELECT name, start_date, end_date FROM term WHERE id = ?1",
        params![term_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let term_start = parse_iso_date(&term_start_s)
        .ok_or_else(|| CoreError::Validation("Invalid term start date".into()))?;
    let ts_mon = term_start - Duration::days(term_start.weekday().num_days_from_monday() as i64);

    let (class_id, from_s, to_s): (i64, String, Option<String>) = conn
        .query_row(
            "SELECT class_id, from_date, to_date FROM enrolment
             WHERE learner_id = ?1 AND academic_year_id = ?2
             ORDER BY from_date DESC, id DESC LIMIT 1",
            params![learner_id, ay_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
        .ok_or_else(|| CoreError::NotFound("Learner has no enrolment in current year".into()))?;

    require_teacher_class_access(conn, actor, Some(class_id))?;

    let from_date = parse_iso_date(&from_s).unwrap_or(term_start);
    let to_date = to_s.as_deref().and_then(parse_iso_date).unwrap_or(today);
    let as_of_s = today.format("%Y-%m-%d").to_string();
    let late_counts_present = get_setting(conn, "late_counts_present")?
        .map(|v| v != "false" && v != "No" && v != "0")
        .unwrap_or(true);
    let use_fees = get_setting(conn, "use_fees")?
        .map(|v| v != "false" && v != "No" && v != "0")
        .unwrap_or(true);

    // Grade bands
    let bands: Vec<GradeBandItem> = {
        let mut stmt = conn.prepare(
            "SELECT id, letter, min_mark, meaning, sort_order FROM grade_band ORDER BY min_mark DESC",
        )?;
        let rows = stmt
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
        rows
    };

    // Subjects
    let subjects: Vec<(i64, String)> = {
        let mut stmt = conn.prepare(
            "SELECT id, name FROM subject WHERE active = 1 ORDER BY sort_order ASC, name ASC",
        )?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };

    // Marks for all active learners in this class & term
    let mut grouped_marks: HashMap<(i64, i64), Vec<(f64, f64, f64)>> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT m.learner_id, a.subject_id, a.weight, m.score, a.out_of
             FROM mark m
             JOIN assessment a ON a.id = m.assessment_id
             WHERE a.term_id = ?1 AND a.class_id = ?2 AND a.archived_at IS NULL AND a.weight > 0",
        )?;
        for row in stmt.query_map(params![term_id, class_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, f64>(2)?,
                r.get::<_, f64>(3)?,
                r.get::<_, f64>(4)?,
            ))
        })? {
            let (lid, sid, w, score, out_of) = row?;
            grouped_marks
                .entry((lid, sid))
                .or_default()
                .push((w, score, out_of));
        }
    }

    let mut subj_class_sums: HashMap<i64, (f64, usize)> = HashMap::new();
    let mut learner_subj_marks: HashMap<i64, i64> = HashMap::new();
    for ((lid, sid), items) in grouped_marks {
        if let Some(tm) = subject_term_mark(&items) {
            if lid == learner_id {
                learner_subj_marks.insert(sid, tm);
            }
            let e = subj_class_sums.entry(sid).or_insert((0.0, 0));
            e.0 += tm as f64;
            e.1 += 1;
        }
    }

    let subject_bars: Vec<SubjectGlanceBar> = subjects
        .into_iter()
        .map(|(sid, sname)| {
            let mark = learner_subj_marks.get(&sid).copied();
            let band = mark.and_then(|m| grade_band(m as f64, &bands));
            let class_average = subj_class_sums
                .get(&sid)
                .filter(|(_, n)| *n > 0)
                .map(|(s, n)| round_half_up_1dp(s / *n as f64));
            SubjectGlanceBar {
                subject_id: sid,
                subject_name: sname,
                mark,
                band,
                class_average,
            }
        })
        .collect();

    // Registers & marks for this learner's class in current term up to today (scoped to enrolment)
    let mut reg_days: Vec<(i64, NaiveDate)> = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, register_date FROM register
             WHERE class_id = ?1 AND register_date >= ?2 AND register_date <= ?3 AND register_date <= ?4
             ORDER BY register_date ASC",
        )?;
        for row in stmt.query_map(params![class_id, term_start_s, term_end_s, as_of_s], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })? {
            let (rid, ds) = row?;
            if let Some(d) = parse_iso_date(&ds) {
                if d >= from_date && d <= to_date {
                    reg_days.push((rid, d));
                }
            }
        }
    }

    let mut marks_by_reg: HashMap<i64, String> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT am.register_id, am.mark
             FROM attendance_mark am
             WHERE am.learner_id = ?1",
        )?;
        for row in stmt.query_map(params![learner_id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })? {
            let (rid, m) = row?;
            marks_by_reg.insert(rid, m);
        }
    }

    let mut week_totals: BTreeMap<i64, (i64, i64)> = BTreeMap::new();
    for (rid, d) in &reg_days {
        let wk = ((d.signed_duration_since(ts_mon)).num_days() / 7) + 1;
        if (1..=30).contains(&wk) {
            let entry = week_totals.entry(wk).or_insert((0, 0));
            entry.0 += 1;
            let mk = marks_by_reg.get(rid).map(String::as_str).unwrap_or("P");
            if mk == "A" || mk == "E" || (mk == "L" && !late_counts_present) {
                entry.1 += 1;
            }
        }
    }
    let weekly_attendance: Vec<WeeklyAttendanceBar> = week_totals
        .into_iter()
        .take(14)
        .map(|(wk, (tot, abs))| WeeklyAttendanceBar {
            label: format!("W{wk}"),
            pct: if tot > 0 {
                (tot - abs) as f64 / tot as f64
            } else {
                0.0
            },
        })
        .collect();

    let start_idx = reg_days.len().saturating_sub(10);
    let last_10_days: Vec<RecentDayChip> = reg_days[start_idx..]
        .iter()
        .map(|(rid, d)| RecentDayChip {
            date: d.format("%m/%d").to_string(),
            mark: marks_by_reg
                .get(rid)
                .cloned()
                .unwrap_or_else(|| "P".to_string()),
        })
        .collect();

    let sum = compute_term_summary(conn, term_id, today)?;
    let lrow = sum.learners.into_iter().find(|l| l.learner_id == learner_id);

    let (att, billed, paid, bal, ov) = if let Some(l) = lrow {
        (
            l.attendance_pct,
            l.billed_minor,
            l.paid_minor,
            l.balance_minor,
            l.overdue_minor,
        )
    } else {
        (None, 0, 0, 0, 0)
    };
    let fee_status = if !use_fees {
        "Fees switched off".to_string()
    } else if billed <= 0 {
        "No fees billed".to_string()
    } else if bal <= 0 {
        "Paid in full".to_string()
    } else if ov > 0 {
        "Overdue".to_string()
    } else {
        "Due".to_string()
    };

    Ok(LearnerTermGlance {
        learner_id,
        term_name,
        attendance_pct: att,
        subject_bars,
        weekly_attendance,
        last_10_days,
        use_fees,
        billed_minor: billed,
        paid_minor: paid,
        balance_minor: bal,
        overdue_minor: ov,
        fee_status,
    })
}

pub fn save_learner(
    conn: &mut Connection,
    actor: &UserDto,
    today: NaiveDate,
    input: SaveLearnerInput,
) -> CoreResult<i64> {
    require_role(actor, &[Role::Admin, Role::Office])?;
    let lno = input.learner_no.trim();
    let fname = input.first_name.trim();
    let lname = input.last_name.trim();
    if lno.is_empty() {
        return Err(CoreError::Validation("Learner No is required".into()));
    }
    if fname.is_empty() {
        return Err(CoreError::Validation("First Name is required".into()));
    }
    let ay_id = get_current_academic_year(conn)?
        .map(|(id, _)| id)
        .ok_or_else(|| CoreError::Validation("No current academic year configured".into()))?;
    let today_s = today.format("%Y-%m-%d").to_string();
    let enrol_date = input
        .enrolment_date
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&today_s)
        .to_string();
    let status = if input.status.trim().is_empty() {
        "Active".to_string()
    } else {
        input.status.trim().to_string()
    };

    let tx = conn.transaction()?;
    let lid = if let Some(id) = input.id {
        tx.execute(
            "UPDATE learner
             SET learner_no = ?1, first_name = ?2, last_name = ?3, dob = ?4, gender = ?5,
                 status = ?6, enrolment_date = ?7, medical_note = ?8, notes = ?9
             WHERE id = ?10",
            params![
                lno,
                fname,
                lname,
                input.dob.as_deref().filter(|s| !s.trim().is_empty()),
                input.gender.trim(),
                status,
                enrol_date,
                input.medical_note.trim(),
                input.notes.trim(),
                id
            ],
        )?;

        // Update enrolment if class changed
        let cur_enr: Option<(i64, i64, String)> = tx
            .query_row(
                "SELECT id, class_id, from_date FROM enrolment
                 WHERE learner_id = ?1 AND academic_year_id = ?2 AND to_date IS NULL
                 ORDER BY from_date DESC, id DESC LIMIT 1",
                params![id, ay_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        match cur_enr {
            Some((eid, cur_cid, cur_from)) if cur_cid != input.class_id => {
                if cur_from == today_s {
                    tx.execute(
                        "UPDATE enrolment SET class_id = ?1, status = ?2 WHERE id = ?3",
                        params![input.class_id, status, eid],
                    )?;
                } else {
                    let prev_day = (today - Duration::days(1)).format("%Y-%m-%d").to_string();
                    tx.execute(
                        "UPDATE enrolment SET to_date = ?1 WHERE id = ?2",
                        params![prev_day, eid],
                    )?;
                    tx.execute(
                        "INSERT INTO enrolment (learner_id, class_id, academic_year_id, from_date, to_date, status)
                         VALUES (?1, ?2, ?3, ?4, NULL, ?5)",
                        params![id, input.class_id, ay_id, today_s, status],
                    )?;
                }
            }
            Some((eid, _, _)) => {
                tx.execute(
                    "UPDATE enrolment SET status = ?1 WHERE id = ?2",
                    params![status, eid],
                )?;
            }
            None => {
                tx.execute(
                    "INSERT INTO enrolment (learner_id, class_id, academic_year_id, from_date, to_date, status)
                     VALUES (?1, ?2, ?3, ?4, NULL, ?5)",
                    params![id, input.class_id, ay_id, enrol_date, status],
                )?;
            }
        }
        id
    } else {
        tx.execute(
            "INSERT INTO learner (learner_no, first_name, last_name, dob, gender, status, enrolment_date, medical_note, notes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                lno,
                fname,
                lname,
                input.dob.as_deref().filter(|s| !s.trim().is_empty()),
                input.gender.trim(),
                status,
                enrol_date,
                input.medical_note.trim(),
                input.notes.trim()
            ],
        )?;
        let new_id = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO enrolment (learner_id, class_id, academic_year_id, from_date, to_date, status)
             VALUES (?1, ?2, ?3, ?4, NULL, ?5)",
            params![new_id, input.class_id, ay_id, enrol_date, status],
        )?;
        new_id
    };

    // Upsert primary guardian
    let gname = input.guardian_name.trim();
    if !gname.is_empty() {
        let existing_gid: Option<i64> = tx
            .query_row(
                "SELECT guardian_id FROM learner_guardian WHERE learner_id = ?1 AND is_primary = 1 LIMIT 1",
                params![lid],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(gid) = existing_gid {
            tx.execute(
                "UPDATE guardian SET name = ?1, relationship = ?2, phone = ?3, email = ?4, address = ?5 WHERE id = ?6",
                params![
                    gname,
                    input.guardian_relationship.trim(),
                    input.guardian_phone.trim(),
                    input.guardian_email.trim(),
                    input.guardian_address.trim(),
                    gid
                ],
            )?;
        } else {
            tx.execute(
                "INSERT INTO guardian (name, relationship, phone, email, address) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    gname,
                    input.guardian_relationship.trim(),
                    input.guardian_phone.trim(),
                    input.guardian_email.trim(),
                    input.guardian_address.trim()
                ],
            )?;
            let gid = tx.last_insert_rowid();
            tx.execute(
                "INSERT INTO learner_guardian (learner_id, guardian_id, is_primary) VALUES (?1, ?2, 1)",
                params![lid, gid],
            )?;
        }
    }

    // Sync optional fees
    tx.execute(
        "DELETE FROM learner_optional_fee WHERE learner_id = ?1 AND academic_year_id = ?2",
        params![lid, ay_id],
    )?;
    for fid in &input.optional_fee_ids {
        tx.execute(
            "INSERT OR IGNORE INTO learner_optional_fee (learner_id, academic_year_id, optional_fee_id)
             VALUES (?1, ?2, ?3)",
            params![lid, ay_id, fid],
        )?;
    }

    write_audit(
        &tx,
        Some(actor.id),
        if input.id.is_some() {
            "update_learner"
        } else {
            "create_learner"
        },
        "learner",
        &lid.to_string(),
        &format!("Saved learner '{fname} {lname}' ({lno})"),
        None,
        Some(&json!({ "learner_no": lno, "class_id": input.class_id, "status": status })),
    )?;

    tx.commit()?;
    Ok(lid)
}

pub fn archive_learner(
    conn: &mut Connection,
    actor: &UserDto,
    today: NaiveDate,
    learner_id: i64,
    reason: Option<String>,
) -> CoreResult<()> {
    require_role(actor, &[Role::Admin, Role::Office])?;
    let now = Utc::now().to_rfc3339();
    let today_s = today.format("%Y-%m-%d").to_string();
    let tx = conn.transaction()?;
    let updated = tx.execute(
        "UPDATE learner SET archived_at = ?1, status = 'Left' WHERE id = ?2",
        params![now, learner_id],
    )?;
    if updated == 0 {
        return Err(CoreError::NotFound(format!(
            "Learner #{learner_id} not found"
        )));
    }
    tx.execute(
        "UPDATE enrolment SET to_date = COALESCE(to_date, ?1), status = 'Left' WHERE learner_id = ?2",
        params![today_s, learner_id],
    )?;
    write_audit(
        &tx,
        Some(actor.id),
        "archive_learner",
        "learner",
        &learner_id.to_string(),
        &format!(
            "Archived learner #{learner_id}{}",
            reason
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .map(|r| format!(" ({r})"))
                .unwrap_or_default()
        ),
        None,
        Some(&json!({ "reason": reason })),
    )?;
    tx.commit()?;
    Ok(())
}

pub fn save_payment_plan(
    conn: &mut Connection,
    actor: &UserDto,
    input: SavePaymentPlanInput,
) -> CoreResult<i64> {
    require_role(actor, &[Role::Admin, Role::Office])?;
    if parse_iso_date(&input.agreed_on).is_none() {
        return Err(CoreError::Validation("Invalid 'Agreed On' date".into()));
    }
    if parse_iso_date(&input.next_due_date).is_none() {
        return Err(CoreError::Validation("Invalid 'Next Due' date".into()));
    }
    if input.instalment_minor < 0 {
        return Err(CoreError::Validation(
            "Instalment amount cannot be negative".into(),
        ));
    }
    let tx = conn.transaction()?;
    let pid = if let Some(id) = input.id {
        tx.execute(
            "UPDATE payment_plan
             SET term_id = ?1, agreed_on = ?2, instalment_minor = ?3, next_due_date = ?4, note = ?5, active = 1
             WHERE id = ?6",
            params![
                input.term_id,
                input.agreed_on,
                input.instalment_minor,
                input.next_due_date,
                input.note.trim(),
                id
            ],
        )?;
        id
    } else {
        tx.execute(
            "INSERT INTO payment_plan (learner_id, term_id, agreed_on, instalment_minor, next_due_date, note, active)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1)",
            params![
                input.learner_id,
                input.term_id,
                input.agreed_on,
                input.instalment_minor,
                input.next_due_date,
                input.note.trim()
            ],
        )?;
        tx.last_insert_rowid()
    };
    write_audit(
        &tx,
        Some(actor.id),
        "save_payment_plan",
        "payment_plan",
        &pid.to_string(),
        &format!(
            "Saved payment plan for learner #{} (next due {})",
            input.learner_id, input.next_due_date
        ),
        None,
        Some(&json!({ "instalment_minor": input.instalment_minor, "next_due_date": input.next_due_date })),
    )?;
    tx.commit()?;
    Ok(pid)
}

pub fn close_payment_plan(
    conn: &mut Connection,
    actor: &UserDto,
    plan_id: i64,
) -> CoreResult<()> {
    require_role(actor, &[Role::Admin, Role::Office])?;
    let tx = conn.transaction()?;
    let updated = tx.execute(
        "UPDATE payment_plan SET active = 0 WHERE id = ?1",
        params![plan_id],
    )?;
    if updated == 0 {
        return Err(CoreError::NotFound(format!(
            "Payment plan #{plan_id} not found"
        )));
    }
    write_audit(
        &tx,
        Some(actor.id),
        "close_payment_plan",
        "payment_plan",
        &plan_id.to_string(),
        &format!("Closed payment plan #{plan_id}"),
        None,
        None,
    )?;
    tx.commit()?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Classes
// ---------------------------------------------------------------------------

pub fn list_classes(
    conn: &Connection,
    actor: &UserDto,
    today: NaiveDate,
    search: Option<String>,
    include_archived: bool,
) -> CoreResult<Vec<ClassListItem>> {
    let allowed = if actor.role == Role::Teacher {
        let Some(tid) = actor.teacher_id else {
            return Ok(Vec::new());
        };
        Some(teacher_allowed_class_ids(conn, tid)?)
    } else {
        None
    };

    let ay_id = get_current_academic_year(conn)?.map(|(id, _)| id).unwrap_or(0);
    let summary_map: HashMap<i64, crate::engine::ClassTermRow> = current_term_id(conn)?
        .and_then(|tid| compute_term_summary(conn, tid, today).ok())
        .map(|s| s.classes.into_iter().map(|c| (c.class_id, c)).collect())
        .unwrap_or_default();

    let mut stmt = conn.prepare(
        "SELECT c.id, c.academic_year_id, c.code, c.grade_id, g.name, c.stream,
                c.class_teacher_id, COALESCE(t.name, ''), c.room, c.notes, c.archived_at
         FROM class c
         JOIN grade g ON g.id = c.grade_id
         LEFT JOIN teacher t ON t.id = c.class_teacher_id
         WHERE c.academic_year_id = ?1 AND (?2 = 1 OR c.archived_at IS NULL)
         ORDER BY g.sort_order ASC, c.code ASC",
    )?;
    let q = search.unwrap_or_default().trim().to_lowercase();
    let mut out = Vec::new();
    for row in stmt.query_map(params![ay_id, include_archived as i64], |r| {
        let archived_at: Option<String> = r.get(10)?;
        Ok(ClassListItem {
            id: r.get(0)?,
            academic_year_id: r.get(1)?,
            code: r.get(2)?,
            grade_id: r.get(3)?,
            grade_name: r.get(4)?,
            stream: r.get(5)?,
            class_teacher_id: r.get(6)?,
            teacher_name: r.get(7)?,
            room: r.get(8)?,
            notes: r.get(9)?,
            learner_count: 0,
            attendance_pct: None,
            term_average: None,
            archived: archived_at.is_some(),
        })
    })? {
        let mut c = row?;
        if let Some(ref allowed_set) = allowed {
            if !allowed_set.contains(&c.id) {
                continue;
            }
        }
        if !q.is_empty()
            && !c.code.to_lowercase().contains(&q)
            && !c.grade_name.to_lowercase().contains(&q)
            && !c.teacher_name.to_lowercase().contains(&q)
            && !c.room.to_lowercase().contains(&q)
        {
            continue;
        }
        if let Some(s) = summary_map.get(&c.id) {
            c.learner_count = s.learner_count;
            c.attendance_pct = s.attendance_pct;
            c.term_average = s.term_average;
        }
        out.push(c);
    }
    Ok(out)
}

pub fn get_class_detail(
    conn: &Connection,
    actor: &UserDto,
    today: NaiveDate,
    class_id: i64,
) -> CoreResult<ClassDetail> {
    require_teacher_class_access(conn, actor, Some(class_id))?;
    let class = list_classes(conn, actor, today, None, true)?
        .into_iter()
        .find(|c| c.id == class_id)
        .ok_or_else(|| CoreError::NotFound(format!("Class #{class_id} not found")))?;

    let mut stmt = conn.prepare(
        "SELECT l.id, l.learner_no, l.first_name, l.last_name,
                COALESCE(g.name, ''), COALESCE(g.phone, ''), l.status
         FROM enrolment e
         JOIN learner l ON l.id = e.learner_id
         LEFT JOIN learner_guardian lg ON lg.learner_id = l.id AND lg.is_primary = 1
         LEFT JOIN guardian g ON g.id = lg.guardian_id
         WHERE e.class_id = ?1 AND e.to_date IS NULL AND l.archived_at IS NULL
         ORDER BY l.first_name ASC, l.last_name ASC",
    )?;
    let learners = stmt
        .query_map(params![class_id], |r| {
            Ok(ClassLearnerSummary {
                id: r.get(0)?,
                learner_no: r.get(1)?,
                first_name: r.get(2)?,
                last_name: r.get(3)?,
                guardian_name: r.get(4)?,
                guardian_phone: r.get(5)?,
                status: r.get(6)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(ClassDetail { class, learners })
}

pub fn save_class(
    conn: &mut Connection,
    actor: &UserDto,
    input: SaveClassInput,
) -> CoreResult<i64> {
    require_role(actor, &[Role::Admin, Role::Office])?;
    let code = input.code.trim();
    if code.is_empty() {
        return Err(CoreError::Validation("Class code is required".into()));
    }
    let ay_id = get_current_academic_year(conn)?
        .map(|(id, _)| id)
        .ok_or_else(|| CoreError::Validation("No current academic year configured".into()))?;
    let tx = conn.transaction()?;
    let cid = if let Some(id) = input.id {
        tx.execute(
            "UPDATE class SET code = ?1, grade_id = ?2, stream = ?3, class_teacher_id = ?4, room = ?5, notes = ?6
             WHERE id = ?7",
            params![
                code,
                input.grade_id,
                input.stream.trim(),
                input.class_teacher_id,
                input.room.trim(),
                input.notes.trim(),
                id
            ],
        )?;
        id
    } else {
        tx.execute(
            "INSERT INTO class (academic_year_id, code, grade_id, stream, class_teacher_id, room, notes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                ay_id,
                code,
                input.grade_id,
                input.stream.trim(),
                input.class_teacher_id,
                input.room.trim(),
                input.notes.trim()
            ],
        )?;
        tx.last_insert_rowid()
    };
    write_audit(
        &tx,
        Some(actor.id),
        "save_class",
        "class",
        &cid.to_string(),
        &format!("Saved class '{code}'"),
        None,
        Some(&json!({ "code": code, "grade_id": input.grade_id })),
    )?;
    tx.commit()?;
    Ok(cid)
}

pub fn archive_class(conn: &mut Connection, actor: &UserDto, class_id: i64) -> CoreResult<()> {
    require_role(actor, &[Role::Admin, Role::Office])?;
    let active_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM enrolment e
         JOIN learner l ON l.id = e.learner_id
         WHERE e.class_id = ?1 AND e.to_date IS NULL AND l.archived_at IS NULL",
        params![class_id],
        |r| r.get(0),
    )?;
    if active_count > 0 {
        return Err(CoreError::Validation(format!(
            "Cannot archive class while {active_count} active learner(s) are enrolled"
        )));
    }
    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE class SET archived_at = ?1 WHERE id = ?2",
        params![Utc::now().to_rfc3339(), class_id],
    )?;
    write_audit(
        &tx,
        Some(actor.id),
        "archive_class",
        "class",
        &class_id.to_string(),
        &format!("Archived class #{class_id}"),
        None,
        None,
    )?;
    tx.commit()?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Teachers
// ---------------------------------------------------------------------------

pub fn list_teachers(
    conn: &Connection,
    _actor: &UserDto,
    search: Option<String>,
    include_archived: bool,
) -> CoreResult<Vec<TeacherListItem>> {
    let mut stmt = conn.prepare(
        "SELECT t.id, t.name, t.phone, t.email, t.subjects_text, t.notes, t.archived_at,
                (SELECT COUNT(*) FROM class c WHERE c.class_teacher_id = t.id AND c.archived_at IS NULL)
         FROM teacher t
         WHERE (?1 = 1 OR t.archived_at IS NULL)
         ORDER BY t.name ASC",
    )?;
    let q = search.unwrap_or_default().trim().to_lowercase();
    let mut out = Vec::new();
    for row in stmt.query_map(params![include_archived as i64], |r| {
        let archived_at: Option<String> = r.get(6)?;
        let cnt: i64 = r.get(7)?;
        Ok(TeacherListItem {
            id: r.get(0)?,
            name: r.get(1)?,
            phone: r.get(2)?,
            email: r.get(3)?,
            subjects_text: r.get(4)?,
            notes: r.get(5)?,
            class_count: cnt as usize,
            archived: archived_at.is_some(),
        })
    })? {
        let t = row?;
        if !q.is_empty()
            && !t.name.to_lowercase().contains(&q)
            && !t.subjects_text.to_lowercase().contains(&q)
            && !t.phone.to_lowercase().contains(&q)
            && !t.email.to_lowercase().contains(&q)
        {
            continue;
        }
        out.push(t);
    }
    Ok(out)
}

pub fn get_teacher_detail(
    conn: &Connection,
    actor: &UserDto,
    teacher_id: i64,
) -> CoreResult<TeacherDetail> {
    let teacher = list_teachers(conn, actor, None, true)?
        .into_iter()
        .find(|t| t.id == teacher_id)
        .ok_or_else(|| CoreError::NotFound(format!("Teacher #{teacher_id} not found")))?;

    let mut hr_stmt = conn.prepare(
        "SELECT c.id, c.code, g.name, c.room
         FROM class c
         JOIN grade g ON g.id = c.grade_id
         WHERE c.class_teacher_id = ?1 AND c.archived_at IS NULL
         ORDER BY g.sort_order ASC, c.code ASC",
    )?;
    let homeroom_classes = hr_stmt
        .query_map(params![teacher_id], |r| {
            Ok(TeacherClassRef {
                id: r.get(0)?,
                code: r.get(1)?,
                grade_name: r.get(2)?,
                room: r.get(3)?,
                role_label: "Class teacher".to_string(),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut sa_stmt = conn.prepare(
        "SELECT cst.class_id, c.code, cst.subject_id, s.name
         FROM class_subject_teacher cst
         JOIN class c ON c.id = cst.class_id
         JOIN subject s ON s.id = cst.subject_id
         WHERE cst.teacher_id = ?1 AND c.archived_at IS NULL
         ORDER BY c.code ASC, s.name ASC",
    )?;
    let subject_assignments = sa_stmt
        .query_map(params![teacher_id], |r| {
            Ok(TeacherSubjectAssignment {
                class_id: r.get(0)?,
                class_code: r.get(1)?,
                subject_id: r.get(2)?,
                subject_name: r.get(3)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(TeacherDetail {
        teacher,
        homeroom_classes,
        subject_assignments,
    })
}

pub fn save_teacher(
    conn: &mut Connection,
    actor: &UserDto,
    input: SaveTeacherInput,
) -> CoreResult<i64> {
    require_role(actor, &[Role::Admin, Role::Office])?;
    let name = input.name.trim();
    if name.is_empty() {
        return Err(CoreError::Validation("Teacher name is required".into()));
    }
    let tx = conn.transaction()?;
    let tid = if let Some(id) = input.id {
        tx.execute(
            "UPDATE teacher SET name = ?1, phone = ?2, email = ?3, subjects_text = ?4, notes = ?5 WHERE id = ?6",
            params![
                name,
                input.phone.trim(),
                input.email.trim(),
                input.subjects_text.trim(),
                input.notes.trim(),
                id
            ],
        )?;
        id
    } else {
        tx.execute(
            "INSERT INTO teacher (name, phone, email, subjects_text, notes) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                name,
                input.phone.trim(),
                input.email.trim(),
                input.subjects_text.trim(),
                input.notes.trim()
            ],
        )?;
        tx.last_insert_rowid()
    };

    // Sync specialist subject assignments
    tx.execute(
        "DELETE FROM class_subject_teacher WHERE teacher_id = ?1",
        params![tid],
    )?;
    for sa in &input.subject_assignments {
        tx.execute(
            "INSERT OR IGNORE INTO class_subject_teacher (class_id, subject_id, teacher_id) VALUES (?1, ?2, ?3)",
            params![sa.class_id, sa.subject_id, tid],
        )?;
    }

    write_audit(
        &tx,
        Some(actor.id),
        "save_teacher",
        "teacher",
        &tid.to_string(),
        &format!("Saved teacher '{name}'"),
        None,
        Some(&json!({ "name": name })),
    )?;
    tx.commit()?;
    Ok(tid)
}

pub fn archive_teacher(
    conn: &mut Connection,
    actor: &UserDto,
    teacher_id: i64,
) -> CoreResult<()> {
    require_role(actor, &[Role::Admin, Role::Office])?;
    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE teacher SET archived_at = ?1 WHERE id = ?2",
        params![Utc::now().to_rfc3339(), teacher_id],
    )?;
    write_audit(
        &tx,
        Some(actor.id),
        "archive_teacher",
        "teacher",
        &teacher_id.to_string(),
        &format!("Archived teacher #{teacher_id}"),
        None,
        None,
    )?;
    tx.commit()?;
    Ok(())
}
