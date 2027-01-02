use crate::audit::write_audit;
use crate::auth::{require_role, Role, UserDto};
use crate::error::{CoreError, CoreResult};
use crate::settings::get_current_academic_year;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YearEndLearnerPlan {
    pub learner_id: i64,
    pub learner_no: String,
    pub full_name: String,
    pub current_class_id: i64,
    pub current_class_code: String,
    pub current_grade_id: i64,
    pub current_grade_name: String,
    pub stream: String,
    pub suggested_action: String, // "promote" | "retain" | "graduate"
    pub target_grade_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YearEndPreview {
    pub source_year_id: i64,
    pub source_year_name: String,
    pub learner_count: usize,
    pub promote_count: usize,
    pub graduate_count: usize,
    pub suggested_new_year_name: String,
    pub suggested_start_date: String,
    pub suggested_end_date: String,
    pub learners: Vec<YearEndLearnerPlan>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LearnerRolloverDecision {
    pub learner_id: i64,
    pub action: String, // "promote" | "retain" | "graduate"
}

#[derive(Debug, Clone, Deserialize)]
pub struct ExecuteYearEndInput {
    pub source_year_id: i64,
    pub new_year_name: String,
    pub new_start_date: String,
    pub new_end_date: String,
    pub term1_name: String,
    pub term1_start: String,
    pub term1_end: String,
    pub term1_fees_due: Option<String>,
    pub decisions: Vec<LearnerRolloverDecision>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YearEndReport {
    pub new_year_id: i64,
    pub new_year_name: String,
    pub new_term1_id: i64,
    pub classes_created: usize,
    pub promoted: usize,
    pub retained: usize,
    pub graduated: usize,
}

pub fn preview_year_end(
    conn: &Connection,
    actor: &UserDto,
    source_year_id: Option<i64>,
) -> CoreResult<YearEndPreview> {
    require_role(actor, &[Role::Admin])?;

    let (ay_id, ay_name) = if let Some(id) = source_year_id {
        let name: String = conn
            .query_row("SELECT name FROM academic_year WHERE id = ?1", params![id], |r| r.get(0))
            .optional()?
            .ok_or_else(|| CoreError::NotFound(format!("Academic year #{id} not found")))?;
        (id, name)
    } else {
        get_current_academic_year(conn)?
            .ok_or_else(|| CoreError::NotFound("No current academic year found".into()))?
    };

    let mut grades: Vec<(i64, String)> = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, name FROM grade WHERE active = 1 ORDER BY sort_order ASC, id ASC",
        )?;
        for row in stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))? {
            grades.push(row?);
        }
    }
    let grade_pos: HashMap<i64, usize> = grades
        .iter()
        .enumerate()
        .map(|(i, (gid, _))| (*gid, i))
        .collect();

    let mut learners = Vec::new();
    let mut promote_count = 0usize;
    let mut graduate_count = 0usize;
    {
        let mut stmt = conn.prepare(
            "SELECT l.id, l.learner_no, TRIM(l.first_name || ' ' || l.last_name),
                    c.id, c.code, g.id, g.name, c.stream
             FROM enrolment e
             JOIN learner l ON l.id = e.learner_id
             JOIN class c ON c.id = e.class_id
             JOIN grade g ON g.id = c.grade_id
             WHERE e.academic_year_id = ?1
               AND e.status = 'Active'
               AND l.archived_at IS NULL
               AND l.status = 'Active'
             ORDER BY g.sort_order ASC, c.code ASC, l.first_name ASC",
        )?;
        for row in stmt.query_map(params![ay_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
            ))
        })? {
            let (lid, lno, name, cid, ccode, gid, gname, stream) = row?;
            let next_grade = grade_pos
                .get(&gid)
                .and_then(|&idx| grades.get(idx + 1))
                .map(|(_, gn)| gn.clone());
            let action = if next_grade.is_some() {
                promote_count += 1;
                "promote".to_string()
            } else {
                graduate_count += 1;
                "graduate".to_string()
            };
            learners.push(YearEndLearnerPlan {
                learner_id: lid,
                learner_no: lno,
                full_name: name,
                current_class_id: cid,
                current_class_code: ccode,
                current_grade_id: gid,
                current_grade_name: gname,
                stream,
                suggested_action: action,
                target_grade_name: next_grade,
            });
        }
    }

    let next_num = ay_name
        .trim()
        .parse::<i32>()
        .map(|y| y + 1)
        .unwrap_or(2027);
    let suggested_new_year_name = next_num.to_string();

    Ok(YearEndPreview {
        source_year_id: ay_id,
        source_year_name: ay_name,
        learner_count: learners.len(),
        promote_count,
        graduate_count,
        suggested_start_date: format!("{next_num}-01-01"),
        suggested_end_date: format!("{next_num}-12-31"),
        suggested_new_year_name,
        learners,
    })
}

pub fn execute_year_end(
    conn: &mut Connection,
    actor: &UserDto,
    input: ExecuteYearEndInput,
) -> CoreResult<YearEndReport> {
    require_role(actor, &[Role::Admin])?;
    if input.new_year_name.trim().is_empty() {
        return Err(CoreError::Validation("New academic year name is required".into()));
    }

    let tx = conn.transaction()?;

    // Verify source year exists
    let src_end: String = tx
        .query_row(
            "SELECT end_date FROM academic_year WHERE id = ?1",
            params![input.source_year_id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| CoreError::NotFound("Source academic year not found".into()))?;

    // Ordered active grades
    let grades: Vec<(i64, String)> = {
        let mut stmt = tx.prepare(
            "SELECT id, name FROM grade WHERE active = 1 ORDER BY sort_order ASC, id ASC",
        )?;
        let rows = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };
    let grade_pos: HashMap<i64, usize> = grades
        .iter()
        .enumerate()
        .map(|(i, (gid, _))| (*gid, i))
        .collect();

    // Close source year and create new active year
    tx.execute(
        "UPDATE academic_year SET is_current = 0, status = 'closed' WHERE id = ?1",
        params![input.source_year_id],
    )?;
    tx.execute(
        "INSERT INTO academic_year (name, start_date, end_date, is_current, status)
         VALUES (?1, ?2, ?3, 1, 'active')",
        params![input.new_year_name.trim(), input.new_start_date, input.new_end_date],
    )?;
    let new_year_id = tx.last_insert_rowid();

    // Create Term 1 in new year and set as current
    tx.execute(
        "INSERT INTO term (academic_year_id, name, seq, start_date, end_date, fees_due_date)
         VALUES (?1, ?2, 1, ?3, ?4, ?5)",
        params![
            new_year_id,
            input.term1_name.trim(),
            input.term1_start,
            input.term1_end,
            input.term1_fees_due
        ],
    )?;
    let new_term1_id = tx.last_insert_rowid();
    tx.execute(
        "INSERT INTO setting (key, value) VALUES ('current_term_id', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![new_term1_id.to_string()],
    )?;

    // Copy grade_fee and optional_fee structures to new year
    tx.execute(
        "INSERT INTO grade_fee (academic_year_id, grade_id, label, amount_minor, sort_order)
         SELECT ?1, grade_id, label, amount_minor, sort_order
         FROM grade_fee WHERE academic_year_id = ?2",
        params![new_year_id, input.source_year_id],
    )?;
    tx.execute(
        "INSERT INTO optional_fee (academic_year_id, name, amount_minor, active)
         SELECT ?1, name, amount_minor, active
         FROM optional_fee WHERE academic_year_id = ?2",
        params![new_year_id, input.source_year_id],
    )?;

    // Clone classes into new year
    let old_classes: Vec<(i64, String, i64, String, Option<i64>, String, String)> = {
        let mut stmt = tx.prepare(
            "SELECT id, code, grade_id, stream, class_teacher_id, room, notes
             FROM class WHERE academic_year_id = ?1 AND archived_at IS NULL",
        )?;
        let rows = stmt
            .query_map(params![input.source_year_id], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };

    let mut new_class_by_old: HashMap<i64, i64> = HashMap::new();
    let mut new_class_by_grade_stream: HashMap<(i64, String), i64> = HashMap::new();
    let mut new_class_by_grade_any: HashMap<i64, i64> = HashMap::new();
    for (old_cid, code, gid, stream, tid, room, notes) in &old_classes {
        tx.execute(
            "INSERT INTO class (academic_year_id, code, grade_id, stream, class_teacher_id, room, notes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![new_year_id, code, gid, stream, tid, room, notes],
        )?;
        let new_cid = tx.last_insert_rowid();
        new_class_by_old.insert(*old_cid, new_cid);
        new_class_by_grade_stream.insert((*gid, stream.clone()), new_cid);
        new_class_by_grade_any.entry(*gid).or_insert(new_cid);
    }

    let decision_map: HashMap<i64, String> = input
        .decisions
        .into_iter()
        .map(|d| (d.learner_id, d.action.trim().to_lowercase()))
        .collect();

    // Load active enrolments from source year
    let enrs: Vec<(i64, i64, i64, i64, String)> = {
        let mut stmt = tx.prepare(
            "SELECT e.id, e.learner_id, e.class_id, c.grade_id, c.stream
             FROM enrolment e
             JOIN learner l ON l.id = e.learner_id
             JOIN class c ON c.id = e.class_id
             WHERE e.academic_year_id = ?1 AND e.status = 'Active'
               AND l.archived_at IS NULL AND l.status = 'Active'",
        )?;
        let rows = stmt
            .query_map(params![input.source_year_id], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };

    let mut promoted = 0usize;
    let mut retained = 0usize;
    let mut graduated = 0usize;

    for (enr_id, lid, old_cid, gid, stream) in enrs {
        let next_gid = grade_pos
            .get(&gid)
            .and_then(|&idx| grades.get(idx + 1))
            .map(|(ng, _)| *ng);

        let action = decision_map
            .get(&lid)
            .map(String::as_str)
            .unwrap_or(if next_gid.is_some() { "promote" } else { "graduate" });

        // Close previous enrolment while preserving all historical attendance/marks/payments
        tx.execute(
            "UPDATE enrolment SET to_date = ?1, status = 'Closed' WHERE id = ?2",
            params![src_end, enr_id],
        )?;

        match action {
            "graduate" => {
                tx.execute(
                    "UPDATE learner SET status = 'Graduated' WHERE id = ?1",
                    params![lid],
                )?;
                graduated += 1;
            }
            "retain" => {
                let target_cid = new_class_by_old[&old_cid];
                tx.execute(
                    "INSERT INTO enrolment (learner_id, class_id, academic_year_id, from_date, status)
                     VALUES (?1, ?2, ?3, ?4, 'Active')",
                    params![lid, target_cid, new_year_id, input.term1_start],
                )?;
                retained += 1;
            }
            _ => {
                if let Some(ngid) = next_gid {
                    let target_cid = new_class_by_grade_stream
                        .get(&(ngid, stream.clone()))
                        .or_else(|| new_class_by_grade_any.get(&ngid))
                        .copied()
                        .unwrap_or(new_class_by_old[&old_cid]);
                    tx.execute(
                        "INSERT INTO enrolment (learner_id, class_id, academic_year_id, from_date, status)
                         VALUES (?1, ?2, ?3, ?4, 'Active')",
                        params![lid, target_cid, new_year_id, input.term1_start],
                    )?;
                    promoted += 1;
                } else {
                    tx.execute(
                        "UPDATE learner SET status = 'Graduated' WHERE id = ?1",
                        params![lid],
                    )?;
                    graduated += 1;
                }
            }
        }
    }

    write_audit(
        &tx,
        Some(actor.id),
        "year_end_rollover",
        "academic_year",
        &new_year_id.to_string(),
        &format!(
            "Year-end rollover to {}: {promoted} promoted, {retained} retained, {graduated} graduated",
            input.new_year_name.trim()
        ),
        None,
        Some(&json!({
            "source_year_id": input.source_year_id,
            "new_year_id": new_year_id,
            "promoted": promoted,
            "retained": retained,
            "graduated": graduated
        })),
    )?;

    tx.commit()?;

    Ok(YearEndReport {
        new_year_id,
        new_year_name: input.new_year_name.trim().to_string(),
        new_term1_id,
        classes_created: old_classes.len(),
        promoted,
        retained,
        graduated,
    })
}
