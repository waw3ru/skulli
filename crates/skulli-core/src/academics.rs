use crate::audit::write_audit;
use crate::auth::{require_role, teacher_allowed_class_ids, Role, UserDto};
use crate::clock::parse_iso_date;
use crate::engine::{
    compute_positions, compute_term_summary, grade_band, round_half_up_1dp, subject_term_mark,
    validate_mark,
};
use crate::error::{CoreError, CoreResult};
use crate::settings::{get_setting, GradeBandItem};
use chrono::{Duration, NaiveDate, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubjectCol {
    pub id: i64,
    pub name: String,
    pub short_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TermMarkLearnerRow {
    pub learner_id: i64,
    pub learner_no: String,
    pub first_name: String,
    pub full_name: String,
    pub subject_marks: Vec<Option<i64>>,
    pub term_average: Option<f64>,
    pub prev_term_average: Option<f64>,
    pub avg_change: Option<f64>,
    pub position: Option<usize>,
    pub attendance_pct: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GradebookTermMarksView {
    pub class_id: i64,
    pub class_code: String,
    pub class_label: String,
    pub term_id: i64,
    pub term_name: String,
    pub prev_term_name: Option<String>,
    pub subjects: Vec<SubjectCol>,
    pub rows: Vec<TermMarkLearnerRow>,
    pub subject_class_averages: Vec<Option<f64>>,
    pub class_term_average: Option<f64>,
    pub class_attendance_pct: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssessmentCol {
    pub id: i64,
    pub name: String,
    pub weight: f64,
    pub out_of: f64,
    pub assessment_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssessmentLearnerRow {
    pub learner_id: i64,
    pub learner_no: String,
    pub first_name: String,
    pub full_name: String,
    pub scores: Vec<Option<f64>>,
    pub term_mark: Option<i64>,
    pub grade_band: Option<String>,
    pub position: Option<usize>,
    pub attendance_pct: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GradebookAssessmentsView {
    pub class_id: i64,
    pub class_code: String,
    pub class_label: String,
    pub term_id: i64,
    pub term_name: String,
    pub subject_id: i64,
    pub subject_name: String,
    pub assessments: Vec<AssessmentCol>,
    pub weight_total: f64,
    pub weight_warning: bool,
    pub rows: Vec<AssessmentLearnerRow>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaveMarkEntry {
    pub assessment_id: i64,
    pub learner_id: i64,
    pub score: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaveMarksInput {
    pub class_id: i64,
    pub term_id: i64,
    pub subject_id: i64,
    pub entries: Vec<SaveMarkEntry>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AssessmentEditItem {
    pub id: Option<i64>,
    pub original_name: Option<String>,
    pub name: String,
    pub weight: f64,
    pub out_of: f64,
    pub assessment_date: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaveAssessmentsInput {
    pub class_id: i64,
    pub term_id: i64,
    pub subject_id: i64,
    pub apply_to_grade: bool,
    pub items: Vec<AssessmentEditItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveAssessmentsResult {
    pub classes_updated: usize,
    pub archived_count: usize,
    pub weight_total: f64,
    pub weight_warning: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportCardSubjectRow {
    pub subject_id: i64,
    pub subject_name: String,
    pub mark: Option<i64>,
    pub grade_band: Option<String>,
    pub class_average: Option<f64>,
    pub prev_mark: Option<i64>,
    pub change: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportCardView {
    pub school_name: String,
    pub school_address: String,
    pub school_contact: String,
    pub principal_name: String,
    pub demo_mode: bool,
    pub term_id: i64,
    pub term_name: String,
    pub year_label: String,
    pub prev_term_name: Option<String>,
    pub learner_id: i64,
    pub learner_no: String,
    pub full_name: String,
    pub class_id: i64,
    pub class_code: String,
    pub class_label: String,
    pub teacher_name: String,
    pub guardian_name: String,
    pub guardian_phone: String,
    pub guardian_email: String,
    pub subjects: Vec<ReportCardSubjectRow>,
    pub term_average: Option<f64>,
    pub prev_term_average: Option<f64>,
    pub position: Option<usize>,
    pub class_size: usize,
    pub days_present: i64,
    pub registers_taken: i64,
    pub days_absent: i64,
    pub days_late: i64,
    pub attendance_pct: Option<f64>,
    pub use_fees: bool,
    pub billed_minor: i64,
    pub paid_minor: i64,
    pub balance_minor: i64,
    pub currency_symbol: String,
    pub currency_decimals: usize,
    pub teacher_comment: String,
    pub principal_comment: String,
    pub as_of_date: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportCardListItem {
    pub learner_id: i64,
    pub learner_no: String,
    pub full_name: String,
    pub term_average: Option<f64>,
    pub position: Option<usize>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaveReportCommentInput {
    pub learner_id: i64,
    pub term_id: i64,
    pub teacher_comment: String,
    pub principal_comment: String,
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
    if teacher_allowed_class_ids(conn, tid)?.contains(&class_id) {
        Ok(())
    } else {
        Err(CoreError::Forbidden(
            "You can only access your own assigned classes".into(),
        ))
    }
}

fn load_grade_bands(conn: &Connection) -> CoreResult<Vec<GradeBandItem>> {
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
    Ok(rows)
}

fn load_class_meta(conn: &Connection, class_id: i64) -> CoreResult<(i64, i64, String, String, String)> {
    conn.query_row(
        "SELECT c.academic_year_id, c.grade_id, c.code, g.name, c.stream
         FROM class c
         JOIN grade g ON g.id = c.grade_id
         WHERE c.id = ?1",
        params![class_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
    )
    .optional()?
    .ok_or_else(|| CoreError::NotFound(format!("Class #{class_id} not found")))
}

fn load_term_meta(conn: &Connection, term_id: i64) -> CoreResult<(i64, String, i64, String, String)> {
    conn.query_row(
        "SELECT academic_year_id, name, seq, start_date, end_date FROM term WHERE id = ?1",
        params![term_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
    )
    .optional()?
    .ok_or_else(|| CoreError::NotFound(format!("Term #{term_id} not found")))
}

fn class_subject_term_marks(
    conn: &Connection,
    term_id: i64,
    class_id: i64,
) -> CoreResult<HashMap<(i64, i64), i64>> {
    let mut stmt = conn.prepare(
        "SELECT m.learner_id, a.subject_id, a.weight, m.score, a.out_of
         FROM mark m
         JOIN assessment a ON a.id = m.assessment_id
         WHERE a.term_id = ?1 AND a.class_id = ?2 AND a.archived_at IS NULL AND a.weight > 0",
    )?;
    let mut grouped: HashMap<(i64, i64), Vec<(f64, f64, f64)>> = HashMap::new();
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
        grouped.entry((lid, sid)).or_default().push((w, score, out_of));
    }
    let mut out = HashMap::new();
    for (k, items) in grouped {
        if let Some(tm) = subject_term_mark(&items) {
            out.insert(k, tm);
        }
    }
    Ok(out)
}

pub fn get_gradebook_term_marks(
    conn: &Connection,
    actor: &UserDto,
    today: NaiveDate,
    class_id: i64,
    term_id: i64,
) -> CoreResult<GradebookTermMarksView> {
    require_class_access(conn, actor, class_id)?;
    let (ay_id, _grade_id, code, grade_name, stream) = load_class_meta(conn, class_id)?;
    let (t_ay_id, term_name, term_seq, _tstart, _tend) = load_term_meta(conn, term_id)?;
    let prev_term: Option<(i64, String)> = conn
        .query_row(
            "SELECT id, name FROM term WHERE academic_year_id = ?1 AND seq < ?2 ORDER BY seq DESC LIMIT 1",
            params![t_ay_id, term_seq],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;

    let subjects: Vec<SubjectCol> = {
        let mut stmt = conn.prepare(
            "SELECT id, name, short_label FROM subject WHERE active = 1 ORDER BY sort_order ASC, name ASC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(SubjectCol {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    short_label: r.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };

    let learners: Vec<(i64, String, String, String)> = {
        let mut stmt = conn.prepare(
            "SELECT l.id, l.learner_no, l.first_name, l.last_name
             FROM learner l
             JOIN enrolment e ON e.learner_id = l.id
             WHERE e.class_id = ?1 AND e.academic_year_id = ?2 AND e.to_date IS NULL
               AND l.archived_at IS NULL AND (l.status = 'Active' OR l.status = '')
             ORDER BY l.first_name ASC, l.last_name ASC",
        )?;
        let rows = stmt
            .query_map(params![class_id, ay_id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };

    let cur_tm = class_subject_term_marks(conn, term_id, class_id)?;
    let prev_tm = if let Some((ptid, _)) = &prev_term {
        class_subject_term_marks(conn, *ptid, class_id)?
    } else {
        HashMap::new()
    };

    let att_map: HashMap<i64, Option<f64>> = compute_term_summary(conn, term_id, today)
        .ok()
        .map(|s| {
            s.learners
                .into_iter()
                .map(|l| (l.learner_id, l.attendance_pct))
                .collect()
        })
        .unwrap_or_default();

    let mut subj_sums = vec![(0.0f64, 0usize); subjects.len()];
    let mut avg_scores = Vec::new();
    let mut rows = Vec::with_capacity(learners.len());

    for (lid, lno, fname, lname) in learners {
        let mut smarks = Vec::with_capacity(subjects.len());
        let mut cur_s = 0.0;
        let mut cur_n = 0usize;
        let mut prev_s = 0.0;
        let mut prev_n = 0usize;
        for (idx, subj) in subjects.iter().enumerate() {
            let m = cur_tm.get(&(lid, subj.id)).copied();
            if let Some(val) = m {
                subj_sums[idx].0 += val as f64;
                subj_sums[idx].1 += 1;
                cur_s += val as f64;
                cur_n += 1;
            }
            if let Some(pval) = prev_tm.get(&(lid, subj.id)).copied() {
                prev_s += pval as f64;
                prev_n += 1;
            }
            smarks.push(m);
        }
        let term_avg = if cur_n > 0 { Some(cur_s / cur_n as f64) } else { None };
        let prev_avg = if prev_n > 0 { Some(prev_s / prev_n as f64) } else { None };
        let chg = match (term_avg, prev_avg) {
            (Some(a), Some(p)) => Some(a - p),
            _ => None,
        };
        if let Some(a) = term_avg {
            avg_scores.push((lid, a));
        }
        rows.push(TermMarkLearnerRow {
            learner_id: lid,
            learner_no: lno,
            first_name: fname.clone(),
            full_name: format!("{fname} {lname}").trim().to_string(),
            subject_marks: smarks,
            term_average: term_avg,
            prev_term_average: prev_avg,
            avg_change: chg,
            position: None,
            attendance_pct: att_map.get(&lid).copied().flatten(),
        });
    }

    let pos_map = compute_positions(&avg_scores);
    let mut cls_avg_s = 0.0;
    let mut cls_avg_n = 0usize;
    let mut cls_att_s = 0.0;
    let mut cls_att_n = 0usize;
    for r in &mut rows {
        r.position = pos_map.get(&r.learner_id).copied();
        if let Some(a) = r.term_average {
            cls_avg_s += a;
            cls_avg_n += 1;
        }
        if let Some(at) = r.attendance_pct {
            cls_att_s += at;
            cls_att_n += 1;
        }
    }

    let subject_class_averages = subj_sums
        .into_iter()
        .map(|(s, n)| if n > 0 { Some(round_half_up_1dp(s / n as f64)) } else { None })
        .collect();

    Ok(GradebookTermMarksView {
        class_id,
        class_code: code.clone(),
        class_label: if grade_name.is_empty() {
            code
        } else {
            format!("{grade_name}{stream}")
        },
        term_id,
        term_name,
        prev_term_name: prev_term.map(|(_, n)| n),
        subjects,
        rows,
        subject_class_averages,
        class_term_average: if cls_avg_n > 0 {
            Some(cls_avg_s / cls_avg_n as f64)
        } else {
            None
        },
        class_attendance_pct: if cls_att_n > 0 {
            Some(cls_att_s / cls_att_n as f64)
        } else {
            None
        },
    })
}

pub fn get_gradebook_assessments(
    conn: &Connection,
    actor: &UserDto,
    today: NaiveDate,
    class_id: i64,
    term_id: i64,
    subject_id: i64,
) -> CoreResult<GradebookAssessmentsView> {
    require_class_access(conn, actor, class_id)?;
    let (ay_id, _gid, code, grade_name, stream) = load_class_meta(conn, class_id)?;
    let (_t_ay_id, term_name, _seq, _ts, _te) = load_term_meta(conn, term_id)?;
    let subject_name: String = conn.query_row(
        "SELECT name FROM subject WHERE id = ?1",
        params![subject_id],
        |r| r.get(0),
    )?;
    let bands = load_grade_bands(conn)?;

    let assessments: Vec<AssessmentCol> = {
        let mut stmt = conn.prepare(
            "SELECT id, name, weight, out_of, assessment_date
             FROM assessment
             WHERE term_id = ?1 AND class_id = ?2 AND subject_id = ?3 AND archived_at IS NULL
             ORDER BY COALESCE(assessment_date, '9999-12-31') ASC, id ASC",
        )?;
        let rows = stmt
            .query_map(params![term_id, class_id, subject_id], |r| {
                Ok(AssessmentCol {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    weight: r.get(2)?,
                    out_of: r.get(3)?,
                    assessment_date: r.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };

    let weight_total: f64 = assessments.iter().map(|a| a.weight).sum();
    let weight_warning = !assessments.is_empty() && (weight_total - 100.0).abs() > 0.001;

    let mut marks_map: HashMap<(i64, i64), f64> = HashMap::new();
    for a in &assessments {
        let mut stmt = conn.prepare("SELECT learner_id, score FROM mark WHERE assessment_id = ?1")?;
        for row in stmt.query_map(params![a.id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?)))? {
            let (lid, score) = row?;
            marks_map.insert((a.id, lid), score);
        }
    }

    let att_map: HashMap<i64, Option<f64>> = compute_term_summary(conn, term_id, today)
        .ok()
        .map(|s| {
            s.learners
                .into_iter()
                .map(|l| (l.learner_id, l.attendance_pct))
                .collect()
        })
        .unwrap_or_default();

    let learners: Vec<(i64, String, String, String)> = {
        let mut stmt = conn.prepare(
            "SELECT l.id, l.learner_no, l.first_name, l.last_name
             FROM learner l
             JOIN enrolment e ON e.learner_id = l.id
             WHERE e.class_id = ?1 AND e.academic_year_id = ?2 AND e.to_date IS NULL
               AND l.archived_at IS NULL AND (l.status = 'Active' OR l.status = '')
             ORDER BY l.first_name ASC, l.last_name ASC",
        )?;
        let rows = stmt
            .query_map(params![class_id, ay_id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };

    let mut rows = Vec::with_capacity(learners.len());
    let mut pos_inputs = Vec::new();
    for (lid, lno, fname, lname) in learners {
        let mut scores = Vec::with_capacity(assessments.len());
        let mut weighted_items = Vec::new();
        for a in &assessments {
            let sc = marks_map.get(&(a.id, lid)).copied();
            if let Some(s) = sc {
                weighted_items.push((a.weight, s, a.out_of));
            }
            scores.push(sc);
        }
        let tm = subject_term_mark(&weighted_items);
        let band = tm.and_then(|m| grade_band(m as f64, &bands));
        if let Some(m) = tm {
            pos_inputs.push((lid, m as f64));
        }
        rows.push(AssessmentLearnerRow {
            learner_id: lid,
            learner_no: lno,
            first_name: fname.clone(),
            full_name: format!("{fname} {lname}").trim().to_string(),
            scores,
            term_mark: tm,
            grade_band: band,
            position: None,
            attendance_pct: att_map.get(&lid).copied().flatten(),
        });
    }

    let pos_map = compute_positions(&pos_inputs);
    for r in &mut rows {
        r.position = pos_map.get(&r.learner_id).copied();
    }

    Ok(GradebookAssessmentsView {
        class_id,
        class_code: code.clone(),
        class_label: if grade_name.is_empty() {
            code
        } else {
            format!("{grade_name}{stream}")
        },
        term_id,
        term_name,
        subject_id,
        subject_name,
        assessments,
        weight_total,
        weight_warning,
        rows,
    })
}

pub fn save_gradebook_marks(
    conn: &mut Connection,
    actor: &UserDto,
    today: NaiveDate,
    input: SaveMarksInput,
) -> CoreResult<GradebookAssessmentsView> {
    require_class_access(conn, actor, input.class_id)?;

    // Fetch out_of for each referenced assessment
    let mut out_of_map: HashMap<i64, f64> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, out_of FROM assessment WHERE term_id = ?1 AND class_id = ?2 AND subject_id = ?3 AND archived_at IS NULL",
        )?;
        for row in stmt.query_map(params![input.term_id, input.class_id, input.subject_id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?))
        })? {
            let (aid, oo) = row?;
            out_of_map.insert(aid, oo);
        }
    }

    for entry in &input.entries {
        let Some(&out_of) = out_of_map.get(&entry.assessment_id) else {
            return Err(CoreError::NotFound(format!(
                "Assessment #{} not found in this class/term/subject",
                entry.assessment_id
            )));
        };
        if let Some(score) = entry.score {
            validate_mark(score, out_of)?;
        }
    }

    let now = Utc::now().to_rfc3339();
    let tx = conn.transaction()?;
    let mut changed = 0usize;
    for entry in &input.entries {
        if let Some(score) = entry.score {
            tx.execute(
                "INSERT INTO mark (assessment_id, learner_id, score, updated_at)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(assessment_id, learner_id) DO UPDATE SET
                   score = excluded.score,
                   updated_at = excluded.updated_at",
                params![entry.assessment_id, entry.learner_id, score, now],
            )?;
            changed += 1;
        } else {
            changed += tx.execute(
                "DELETE FROM mark WHERE assessment_id = ?1 AND learner_id = ?2",
                params![entry.assessment_id, entry.learner_id],
            )?;
        }
    }
    write_audit(
        &tx,
        Some(actor.id),
        "save_marks",
        "gradebook",
        &format!("c{}-t{}-s{}", input.class_id, input.term_id, input.subject_id),
        &format!("Saved {changed} mark change(s)"),
        None,
        Some(&json!({ "class_id": input.class_id, "term_id": input.term_id, "subject_id": input.subject_id, "changed": changed })),
    )?;
    tx.commit()?;

    get_gradebook_assessments(conn, actor, today, input.class_id, input.term_id, input.subject_id)
}

pub fn save_assessments(
    conn: &mut Connection,
    actor: &UserDto,
    _today: NaiveDate,
    input: SaveAssessmentsInput,
) -> CoreResult<SaveAssessmentsResult> {
    require_class_access(conn, actor, input.class_id)?;
    let (ay_id, grade_id, _code, _gname, _stream) = load_class_meta(conn, input.class_id)?;

    let mut seen_names = HashSet::new();
    let mut weight_total = 0.0f64;
    for item in &input.items {
        let name = item.name.trim();
        if name.is_empty() {
            return Err(CoreError::Validation(
                "Assessment name cannot be empty".into(),
            ));
        }
        if !seen_names.insert(name.to_lowercase()) {
            return Err(CoreError::Validation(format!(
                "Duplicate assessment name '{name}'"
            )));
        }
        if item.weight < 0.0 {
            return Err(CoreError::Validation(format!(
                "Weight for '{name}' cannot be negative"
            )));
        }
        if item.out_of <= 0.0 {
            return Err(CoreError::Validation(format!(
                "'Out of' for '{name}' must be greater than 0"
            )));
        }
        weight_total += item.weight;
    }

    let target_classes: Vec<i64> = if input.apply_to_grade {
        let mut stmt = conn.prepare(
            "SELECT id FROM class WHERE academic_year_id = ?1 AND grade_id = ?2 AND archived_at IS NULL",
        )?;
        let rows = stmt
            .query_map(params![ay_id, grade_id], |r| r.get::<_, i64>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    } else {
        vec![input.class_id]
    };

    let now = Utc::now().to_rfc3339();
    let tx = conn.transaction()?;
    let mut archived_count = 0usize;

    for cid in &target_classes {
        let existing: Vec<(i64, String)> = {
            let mut stmt = tx.prepare(
                "SELECT id, name FROM assessment
                 WHERE term_id = ?1 AND class_id = ?2 AND subject_id = ?3 AND archived_at IS NULL",
            )?;
            let rows = stmt
                .query_map(params![input.term_id, cid, input.subject_id], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            rows
        };

        let mut kept_ids = HashSet::new();
        for item in &input.items {
            let name = item.name.trim();
            let date_val = item.assessment_date.as_deref().filter(|s| !s.trim().is_empty());

            let match_id = if *cid == input.class_id {
                item.id
                    .filter(|id| existing.iter().any(|(eid, _)| eid == id))
            } else {
                existing
                    .iter()
                    .find(|(_, ename)| {
                        if let Some(orig) = item.original_name.as_deref() {
                            ename.eq_ignore_ascii_case(orig.trim())
                        } else {
                            ename.eq_ignore_ascii_case(name)
                        }
                    })
                    .map(|(eid, _)| *eid)
            };

            if let Some(eid) = match_id {
                tx.execute(
                    "UPDATE assessment SET name = ?1, weight = ?2, out_of = ?3, assessment_date = ?4 WHERE id = ?5",
                    params![name, item.weight, item.out_of, date_val, eid],
                )?;
                kept_ids.insert(eid);
            } else {
                tx.execute(
                    "INSERT INTO assessment (term_id, class_id, subject_id, name, weight, out_of, assessment_date)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![input.term_id, cid, input.subject_id, name, item.weight, item.out_of, date_val],
                )?;
            }
        }

        // Soft-archive removed assessments (never hard-delete marks history)
        for (eid, _ename) in existing {
            if !kept_ids.contains(&eid) {
                tx.execute(
                    "UPDATE assessment SET archived_at = ?1 WHERE id = ?2",
                    params![now, eid],
                )?;
                archived_count += 1;
            }
        }
    }

    write_audit(
        &tx,
        Some(actor.id),
        "save_assessments",
        "assessment",
        &format!("t{}-s{}", input.term_id, input.subject_id),
        &format!(
            "Saved {} assessment(s) across {} class(es), archived {archived_count}",
            input.items.len(),
            target_classes.len()
        ),
        None,
        Some(&json!({ "apply_to_grade": input.apply_to_grade, "weight_total": weight_total })),
    )?;
    tx.commit()?;

    Ok(SaveAssessmentsResult {
        classes_updated: target_classes.len(),
        archived_count,
        weight_total,
        weight_warning: !input.items.is_empty() && (weight_total - 100.0).abs() > 0.001,
    })
}

pub fn setup_term_assessments(
    conn: &mut Connection,
    actor: &UserDto,
    term_id: i64,
) -> CoreResult<usize> {
    require_role(actor, &[Role::Admin, Role::Office])?;
    let (ay_id, term_name, _seq, tstart_s, _tend_s) = load_term_meta(conn, term_id)?;
    let tstart = parse_iso_date(&tstart_s);

    let types: Vec<(String, f64)> = {
        let mut stmt = conn.prepare(
            "SELECT name, default_weight FROM assessment_type WHERE active = 1 ORDER BY sort_order ASC, id ASC",
        )?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };
    if types.is_empty() {
        return Err(CoreError::Validation(
            "No default assessment types configured in Settings".into(),
        ));
    }

    let class_ids: Vec<i64> = {
        let mut stmt = conn.prepare(
            "SELECT id FROM class WHERE academic_year_id = ?1 AND archived_at IS NULL",
        )?;
        let rows = stmt
            .query_map(params![ay_id], |r| r.get(0))?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };
    let subject_ids: Vec<i64> = {
        let mut stmt = conn.prepare("SELECT id FROM subject WHERE active = 1")?;
        let rows = stmt
            .query_map([], |r| r.get(0))?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };

    let mut existing: HashSet<(i64, i64)> = HashSet::new();
    {
        let mut stmt = conn.prepare(
            "SELECT DISTINCT class_id, subject_id FROM assessment WHERE term_id = ?1 AND archived_at IS NULL",
        )?;
        for row in stmt.query_map(params![term_id], |r| Ok((r.get(0)?, r.get(1)?)))? {
            existing.insert(row?);
        }
    }

    let tx = conn.transaction()?;
    let mut created = 0usize;
    for cid in &class_ids {
        for sid in &subject_ids {
            if existing.contains(&(*cid, *sid)) {
                continue;
            }
            for (idx, (name, weight)) in types.iter().enumerate() {
                let adate = tstart.map(|d| (d + Duration::days(14 * (idx as i64 + 1))).format("%Y-%m-%d").to_string());
                tx.execute(
                    "INSERT INTO assessment (term_id, class_id, subject_id, name, weight, out_of, assessment_date)
                     VALUES (?1, ?2, ?3, ?4, ?5, 100.0, ?6)",
                    params![term_id, cid, sid, name, weight, adate],
                )?;
                created += 1;
            }
        }
    }

    write_audit(
        &tx,
        Some(actor.id),
        "setup_term_assessments",
        "term",
        &term_id.to_string(),
        &format!("Set up {created} default assessment(s) for {term_name}"),
        None,
        None,
    )?;
    tx.commit()?;
    Ok(created)
}

// ---------------------------------------------------------------------------
// Report Cards
// ---------------------------------------------------------------------------

pub fn get_report_card(
    conn: &Connection,
    actor: &UserDto,
    today: NaiveDate,
    learner_id: i64,
    term_id: i64,
) -> CoreResult<ReportCardView> {
    let (ay_id, term_name, term_seq, _ts, _te) = load_term_meta(conn, term_id)?;
    let year_label: String = conn
        .query_row(
            "SELECT name FROM academic_year WHERE id = ?1",
            params![ay_id],
            |r| r.get(0),
        )
        .unwrap_or_default();

    let prev_term: Option<(i64, String)> = conn
        .query_row(
            "SELECT id, name FROM term WHERE academic_year_id = ?1 AND seq < ?2 ORDER BY seq DESC LIMIT 1",
            params![ay_id, term_seq],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;

    let (lno, fname, lname, class_id, code, grade_name, stream, teacher_name, gname, gphone, gemail): (
        String, String, String, i64, String, String, String, String, String, String, String,
    ) = conn
        .query_row(
            "SELECT l.learner_no, l.first_name, l.last_name,
                    e.class_id, c.code, g.name, c.stream, COALESCE(t.name, ''),
                    COALESCE(gd.name, ''), COALESCE(gd.phone, ''), COALESCE(gd.email, '')
             FROM learner l
             JOIN enrolment e ON e.id = (
                 SELECT e2.id FROM enrolment e2
                 WHERE e2.learner_id = l.id AND e2.academic_year_id = ?2
                 ORDER BY e2.from_date DESC, e2.id DESC LIMIT 1
             )
             JOIN class c ON c.id = e.class_id
             JOIN grade g ON g.id = c.grade_id
             LEFT JOIN teacher t ON t.id = c.class_teacher_id
             LEFT JOIN learner_guardian lg ON lg.learner_id = l.id AND lg.is_primary = 1
             LEFT JOIN guardian gd ON gd.id = lg.guardian_id
             WHERE l.id = ?1",
            params![learner_id, ay_id],
            |r| {
                Ok((
                    r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?,
                    r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| CoreError::NotFound(format!("Learner #{learner_id} not found")))?;

    require_class_access(conn, actor, class_id)?;

    let bands = load_grade_bands(conn)?;
    let gb = get_gradebook_term_marks(conn, actor, today, class_id, term_id)?;
    let prev_tm = if let Some((ptid, _)) = &prev_term {
        class_subject_term_marks(conn, *ptid, class_id)?
    } else {
        HashMap::new()
    };

    let l_gb_row = gb.rows.iter().find(|r| r.learner_id == learner_id);
    let mut subjects = Vec::with_capacity(gb.subjects.len());
    for (idx, subj) in gb.subjects.iter().enumerate() {
        let mark = l_gb_row.and_then(|r| r.subject_marks[idx]);
        let prev_mark = prev_tm.get(&(learner_id, subj.id)).copied();
        let change = match (mark, prev_mark) {
            (Some(m), Some(p)) => Some(m - p),
            _ => None,
        };
        subjects.push(ReportCardSubjectRow {
            subject_id: subj.id,
            subject_name: subj.name.clone(),
            mark,
            grade_band: mark.and_then(|m| grade_band(m as f64, &bands)),
            class_average: gb.subject_class_averages[idx],
            prev_mark,
            change,
        });
    }

    let (days_present, registers_taken, days_absent, days_late, attendance_pct, billed, paid, balance) =
        compute_term_summary(conn, term_id, today)
            .ok()
            .and_then(|s| s.learners.into_iter().find(|l| l.learner_id == learner_id))
            .map(|l| {
                (
                    l.days_present,
                    l.registers_taken,
                    l.days_absent,
                    l.days_late,
                    l.attendance_pct,
                    l.billed_minor,
                    l.paid_minor,
                    l.balance_minor,
                )
            })
            .unwrap_or((0, 0, 0, 0, None, 0, 0, 0));

    let (teacher_comment, principal_comment): (String, String) = conn
        .query_row(
            "SELECT teacher_comment, principal_comment FROM report_comment
             WHERE learner_id = ?1 AND term_id = ?2",
            params![learner_id, term_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap_or_default();

    let use_fees = get_setting(conn, "use_fees")?
        .map(|v| v != "false" && v != "No" && v != "0")
        .unwrap_or(true);
    let demo_mode = get_setting(conn, "demo_mode")?
        .map(|v| v == "true" || v == "Yes" || v == "1")
        .unwrap_or(false);
    let currency_symbol = get_setting(conn, "currency_symbol")?.unwrap_or_else(|| "$".into());
    let currency_decimals: usize = get_setting(conn, "currency_decimals")?
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);

    Ok(ReportCardView {
        school_name: get_setting(conn, "school_name")?.unwrap_or_default(),
        school_address: get_setting(conn, "school_address")?.unwrap_or_default(),
        school_contact: get_setting(conn, "school_contact")?.unwrap_or_default(),
        principal_name: get_setting(conn, "principal_name")?.unwrap_or_default(),
        demo_mode,
        term_id,
        term_name,
        year_label,
        prev_term_name: prev_term.map(|(_, n)| n),
        learner_id,
        learner_no: lno,
        full_name: format!("{fname} {lname}").trim().to_string(),
        class_id,
        class_code: code.clone(),
        class_label: if grade_name.is_empty() {
            code
        } else {
            format!("{grade_name}{stream}")
        },
        teacher_name,
        guardian_name: gname,
        guardian_phone: gphone,
        guardian_email: gemail,
        subjects,
        term_average: l_gb_row.and_then(|r| r.term_average),
        prev_term_average: l_gb_row.and_then(|r| r.prev_term_average),
        position: l_gb_row.and_then(|r| r.position),
        class_size: gb.rows.len(),
        days_present,
        registers_taken,
        days_absent,
        days_late,
        attendance_pct,
        use_fees,
        billed_minor: billed,
        paid_minor: paid,
        balance_minor: balance,
        currency_symbol,
        currency_decimals,
        teacher_comment,
        principal_comment,
        as_of_date: today.format("%Y-%m-%d").to_string(),
    })
}

pub fn list_report_cards_for_class(
    conn: &Connection,
    actor: &UserDto,
    today: NaiveDate,
    class_id: i64,
    term_id: i64,
) -> CoreResult<Vec<ReportCardListItem>> {
    let gb = get_gradebook_term_marks(conn, actor, today, class_id, term_id)?;
    Ok(gb
        .rows
        .into_iter()
        .map(|r| ReportCardListItem {
            learner_id: r.learner_id,
            learner_no: r.learner_no,
            full_name: r.full_name,
            term_average: r.term_average,
            position: r.position,
        })
        .collect())
}

pub fn save_report_comment(
    conn: &mut Connection,
    actor: &UserDto,
    input: SaveReportCommentInput,
) -> CoreResult<()> {
    let now = Utc::now().to_rfc3339();
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO report_comment (learner_id, term_id, teacher_comment, principal_comment, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(learner_id, term_id) DO UPDATE SET
           teacher_comment = excluded.teacher_comment,
           principal_comment = excluded.principal_comment,
           updated_at = excluded.updated_at",
        params![
            input.learner_id,
            input.term_id,
            input.teacher_comment.trim(),
            input.principal_comment.trim(),
            now
        ],
    )?;
    write_audit(
        &tx,
        Some(actor.id),
        "save_report_comment",
        "report_comment",
        &format!("l{}-t{}", input.learner_id, input.term_id),
        &format!(
            "Saved report comment for learner #{} (term #{})",
            input.learner_id, input.term_id
        ),
        None,
        None,
    )?;
    tx.commit()?;
    Ok(())
}
