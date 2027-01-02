use crate::audit::write_audit;
use crate::auth::{require_role, Role, UserDto};
use crate::error::{CoreError, CoreResult};
use base64::Engine as _;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GradeItem {
    pub id: i64,
    pub name: String,
    pub sort_order: i64,
    pub active: bool,
    pub fees: Vec<GradeFeeItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GradeFeeItem {
    pub id: i64,
    pub academic_year_id: i64,
    pub grade_id: i64,
    pub label: String,
    pub amount_minor: i64,
    pub sort_order: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptionalFeeItem {
    pub id: i64,
    pub academic_year_id: i64,
    pub name: String,
    pub amount_minor: i64,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubjectItem {
    pub id: i64,
    pub name: String,
    pub short_label: String,
    pub sort_order: i64,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssessmentTypeItem {
    pub id: i64,
    pub name: String,
    pub default_weight: f64,
    pub sort_order: i64,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GradeBandItem {
    pub id: i64,
    pub letter: String,
    pub min_mark: f64,
    pub meaning: String,
    pub sort_order: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PayMethodItem {
    pub id: i64,
    pub name: String,
    pub sort_order: i64,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LookupItem {
    pub id: i64,
    pub category: String,
    pub value: String,
    pub sort_order: i64,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeacherRef {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TermRef {
    pub id: i64,
    pub academic_year_id: i64,
    pub name: String,
    pub seq: i64,
    pub start_date: String,
    pub end_date: String,
    pub fees_due_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminLists {
    pub academic_year_id: Option<i64>,
    pub academic_year_name: Option<String>,
    pub terms: Vec<TermRef>,
    pub grades: Vec<GradeItem>,
    pub optional_fees: Vec<OptionalFeeItem>,
    pub subjects: Vec<SubjectItem>,
    pub assessment_types: Vec<AssessmentTypeItem>,
    pub grade_bands: Vec<GradeBandItem>,
    pub pay_methods: Vec<PayMethodItem>,
    pub lookup_items: Vec<LookupItem>,
    pub teachers: Vec<TeacherRef>,
}

pub fn get_setting(conn: &Connection, key: &str) -> CoreResult<Option<String>> {
    conn.query_row(
        "SELECT value FROM setting WHERE key = ?1",
        params![key],
        |row| row.get(0),
    )
    .optional()
    .map_err(CoreError::from)
}

pub fn get_all_settings(conn: &Connection) -> CoreResult<BTreeMap<String, String>> {
    let mut stmt = conn.prepare("SELECT key, value FROM setting ORDER BY key ASC")?;
    let mut map = BTreeMap::new();
    for row in stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (k, v) = row?;
        map.insert(k, v);
    }
    Ok(map)
}

pub fn update_settings(
    conn: &mut Connection,
    actor: &UserDto,
    patch: BTreeMap<String, String>,
) -> CoreResult<BTreeMap<String, String>> {
    require_role(actor, &[Role::Admin])?;

    for (k, v) in &patch {
        match k.as_str() {
            "currency_decimals" => {
                let d: i64 = v.trim().parse().map_err(|_| {
                    CoreError::Validation("Currency decimals must be an integer (0–4)".to_string())
                })?;
                if !(0..=4).contains(&d) {
                    return Err(CoreError::Validation(
                        "Currency decimals must be between 0 and 4".to_string(),
                    ));
                }
            }
            "risk_attendance" => {
                let r: f64 = v.trim().parse().map_err(|_| {
                    CoreError::Validation("Risk attendance threshold must be a number".to_string())
                })?;
                if !(0.0..=1.0).contains(&r) {
                    return Err(CoreError::Validation(
                        "Risk attendance threshold must be between 0 and 1 (e.g. 0.9 for 90%)"
                            .to_string(),
                    ));
                }
            }
            "risk_drop" => {
                let r: f64 = v.trim().parse().map_err(|_| {
                    CoreError::Validation("Risk drop threshold must be a number".to_string())
                })?;
                if r < 0.0 || r > 100.0 {
                    return Err(CoreError::Validation(
                        "Risk drop threshold must be between 0 and 100".to_string(),
                    ));
                }
            }
            _ => {}
        }
    }

    let before = get_all_settings(conn)?;
    let tx = conn.transaction()?;
    for (k, v) in &patch {
        tx.execute(
            "INSERT INTO setting (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![k, v],
        )?;
    }
    let before_subset: BTreeMap<&String, Option<&String>> =
        patch.keys().map(|k| (k, before.get(k))).collect();
    write_audit(
        &tx,
        Some(actor.id),
        "update_settings",
        "setting",
        "global",
        &format!("Updated {} setting(s)", patch.len()),
        Some(&Value::from(json!(before_subset))),
        Some(&Value::from(json!(patch))),
    )?;
    tx.commit()?;
    get_all_settings(conn)
}

pub fn set_school_logo(
    conn: &mut Connection,
    actor: &UserDto,
    source_path: &Path,
    data_dir: &Path,
) -> CoreResult<String> {
    require_role(actor, &[Role::Admin])?;
    if !source_path.exists() {
        return Err(CoreError::NotFound(format!(
            "Logo file not found: {}",
            source_path.display()
        )));
    }
    let ext = source_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_lowercase();
    let allowed = ["png", "jpg", "jpeg", "webp", "gif", "svg"];
    if !allowed.contains(&ext.as_str()) {
        return Err(CoreError::Validation(format!(
            "Unsupported logo format '.{ext}'"
        )));
    }

    let branding_dir = data_dir.join("branding");
    std::fs::create_dir_all(&branding_dir)?;
    let filename = format!("school_logo.{ext}");
    let dest = branding_dir.join(&filename);
    std::fs::copy(source_path, &dest)?;

    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO setting (key, value) VALUES ('school_logo', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![filename],
    )?;
    write_audit(
        &tx,
        Some(actor.id),
        "update_school_logo",
        "setting",
        "school_logo",
        &format!("Updated school logo to {filename}"),
        None,
        Some(&json!({ "school_logo": filename })),
    )?;
    tx.commit()?;
    Ok(filename)
}

pub fn get_school_logo_data_url(conn: &Connection, data_dir: &Path) -> CoreResult<Option<String>> {
    let Some(filename) = get_setting(conn, "school_logo")? else {
        return Ok(None);
    };
    if filename.trim().is_empty() {
        return Ok(None);
    }
    let path = data_dir.join("branding").join(&filename);
    if !path.exists() {
        return Ok(None);
    }
    let bytes = std::fs::read(&path)?;
    let mime = match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_lowercase()
        .as_str()
    {
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        _ => "image/png",
    };
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(Some(format!("data:{mime};base64,{b64}")))
}

pub fn get_current_academic_year(conn: &Connection) -> CoreResult<Option<(i64, String)>> {
    let res = conn
        .query_row(
            "SELECT id, name FROM academic_year ORDER BY is_current DESC, start_date DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    Ok(res)
}

pub fn get_admin_lists(conn: &Connection) -> CoreResult<AdminLists> {
    let cur_year = get_current_academic_year(conn)?;
    let (ay_id, ay_name) = match cur_year {
        Some((id, name)) => (Some(id), Some(name)),
        None => (None, None),
    };

    let mut terms = Vec::new();
    if let Some(year_id) = ay_id {
        let mut stmt = conn.prepare(
            "SELECT id, academic_year_id, name, seq, start_date, end_date, fees_due_date
             FROM term WHERE academic_year_id = ?1 ORDER BY seq ASC, start_date ASC",
        )?;
        terms = stmt
            .query_map(params![year_id], |r| {
                Ok(TermRef {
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
    }

    let mut grade_fees: Vec<GradeFeeItem> = Vec::new();
    if let Some(year_id) = ay_id {
        let mut stmt = conn.prepare(
            "SELECT id, academic_year_id, grade_id, label, amount_minor, sort_order
             FROM grade_fee WHERE academic_year_id = ?1 ORDER BY sort_order ASC, label ASC",
        )?;
        grade_fees = stmt
            .query_map(params![year_id], |r| {
                Ok(GradeFeeItem {
                    id: r.get(0)?,
                    academic_year_id: r.get(1)?,
                    grade_id: r.get(2)?,
                    label: r.get(3)?,
                    amount_minor: r.get(4)?,
                    sort_order: r.get(5)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
    }

    let mut g_stmt = conn.prepare(
        "SELECT id, name, sort_order, active FROM grade ORDER BY sort_order ASC, name ASC",
    )?;
    let grades = g_stmt
        .query_map([], |r| {
            let id: i64 = r.get(0)?;
            let active_i: i64 = r.get(3)?;
            Ok(GradeItem {
                id,
                name: r.get(1)?,
                sort_order: r.get(2)?,
                active: active_i != 0,
                fees: Vec::new(),
            })
        })?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(|mut g| {
            g.fees = grade_fees
                .iter()
                .filter(|f| f.grade_id == g.id)
                .cloned()
                .collect();
            g
        })
        .collect();

    let mut optional_fees = Vec::new();
    if let Some(year_id) = ay_id {
        let mut stmt = conn.prepare(
            "SELECT id, academic_year_id, name, amount_minor, active
             FROM optional_fee WHERE academic_year_id = ?1 ORDER BY name ASC",
        )?;
        optional_fees = stmt
            .query_map(params![year_id], |r| {
                let active_i: i64 = r.get(4)?;
                Ok(OptionalFeeItem {
                    id: r.get(0)?,
                    academic_year_id: r.get(1)?,
                    name: r.get(2)?,
                    amount_minor: r.get(3)?,
                    active: active_i != 0,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
    }

    let mut s_stmt = conn.prepare(
        "SELECT id, name, short_label, sort_order, active FROM subject ORDER BY sort_order ASC, name ASC",
    )?;
    let subjects = s_stmt
        .query_map([], |r| {
            let active_i: i64 = r.get(4)?;
            Ok(SubjectItem {
                id: r.get(0)?,
                name: r.get(1)?,
                short_label: r.get(2)?,
                sort_order: r.get(3)?,
                active: active_i != 0,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut at_stmt = conn.prepare(
        "SELECT id, name, default_weight, sort_order, active FROM assessment_type ORDER BY sort_order ASC, name ASC",
    )?;
    let assessment_types = at_stmt
        .query_map([], |r| {
            let active_i: i64 = r.get(4)?;
            Ok(AssessmentTypeItem {
                id: r.get(0)?,
                name: r.get(1)?,
                default_weight: r.get(2)?,
                sort_order: r.get(3)?,
                active: active_i != 0,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut gb_stmt = conn.prepare(
        "SELECT id, letter, min_mark, meaning, sort_order FROM grade_band ORDER BY min_mark DESC, sort_order ASC",
    )?;
    let grade_bands = gb_stmt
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

    let mut pm_stmt = conn.prepare(
        "SELECT id, name, sort_order, active FROM pay_method ORDER BY sort_order ASC, name ASC",
    )?;
    let pay_methods = pm_stmt
        .query_map([], |r| {
            let active_i: i64 = r.get(3)?;
            Ok(PayMethodItem {
                id: r.get(0)?,
                name: r.get(1)?,
                sort_order: r.get(2)?,
                active: active_i != 0,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut l_stmt = conn.prepare(
        "SELECT id, category, value, sort_order, active FROM lookup_item ORDER BY category ASC, sort_order ASC, value ASC",
    )?;
    let lookup_items = l_stmt
        .query_map([], |r| {
            let active_i: i64 = r.get(4)?;
            Ok(LookupItem {
                id: r.get(0)?,
                category: r.get(1)?,
                value: r.get(2)?,
                sort_order: r.get(3)?,
                active: active_i != 0,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut t_stmt =
        conn.prepare("SELECT id, name FROM teacher WHERE archived_at IS NULL ORDER BY name ASC")?;
    let teachers = t_stmt
        .query_map([], |r| {
            Ok(TeacherRef {
                id: r.get(0)?,
                name: r.get(1)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(AdminLists {
        academic_year_id: ay_id,
        academic_year_name: ay_name,
        terms,
        grades,
        optional_fees,
        subjects,
        assessment_types,
        grade_bands,
        pay_methods,
        lookup_items,
        teachers,
    })
}

pub fn save_grade(
    conn: &mut Connection,
    actor: &UserDto,
    id: Option<i64>,
    name: &str,
    sort_order: i64,
    active: bool,
) -> CoreResult<i64> {
    require_role(actor, &[Role::Admin])?;
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(CoreError::Validation("Grade name is required".to_string()));
    }
    let tx = conn.transaction()?;
    let gid = if let Some(id) = id {
        tx.execute(
            "UPDATE grade SET name = ?1, sort_order = ?2, active = ?3 WHERE id = ?4",
            params![trimmed, sort_order, active as i64, id],
        )?;
        id
    } else {
        tx.execute(
            "INSERT INTO grade (name, sort_order, active) VALUES (?1, ?2, ?3)",
            params![trimmed, sort_order, active as i64],
        )?;
        tx.last_insert_rowid()
    };
    write_audit(
        &tx,
        Some(actor.id),
        "save_grade",
        "grade",
        &gid.to_string(),
        &format!("Saved grade '{trimmed}'"),
        None,
        Some(&json!({ "name": trimmed, "active": active })),
    )?;
    tx.commit()?;
    Ok(gid)
}

pub fn save_grade_fee(
    conn: &mut Connection,
    actor: &UserDto,
    academic_year_id: i64,
    grade_id: i64,
    label: &str,
    amount_minor: i64,
    sort_order: i64,
) -> CoreResult<i64> {
    require_role(actor, &[Role::Admin])?;
    let trimmed = label.trim();
    if trimmed.is_empty() {
        return Err(CoreError::Validation("Fee label is required".to_string()));
    }
    if amount_minor < 0 {
        return Err(CoreError::Validation(
            "Fee amount cannot be negative".to_string(),
        ));
    }
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO grade_fee (academic_year_id, grade_id, label, amount_minor, sort_order)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(academic_year_id, grade_id, label)
         DO UPDATE SET amount_minor = excluded.amount_minor, sort_order = excluded.sort_order",
        params![academic_year_id, grade_id, trimmed, amount_minor, sort_order],
    )?;
    let id: i64 = tx.query_row(
        "SELECT id FROM grade_fee WHERE academic_year_id = ?1 AND grade_id = ?2 AND label = ?3",
        params![academic_year_id, grade_id, trimmed],
        |r| r.get(0),
    )?;
    write_audit(
        &tx,
        Some(actor.id),
        "save_grade_fee",
        "grade_fee",
        &id.to_string(),
        &format!("Saved grade fee '{trimmed}' = {amount_minor} minor"),
        None,
        Some(&json!({ "grade_id": grade_id, "label": trimmed, "amount_minor": amount_minor })),
    )?;
    tx.commit()?;
    Ok(id)
}

pub fn save_optional_fee(
    conn: &mut Connection,
    actor: &UserDto,
    id: Option<i64>,
    academic_year_id: i64,
    name: &str,
    amount_minor: i64,
    active: bool,
) -> CoreResult<i64> {
    require_role(actor, &[Role::Admin])?;
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(CoreError::Validation(
            "Optional fee name is required".to_string(),
        ));
    }
    if amount_minor < 0 {
        return Err(CoreError::Validation(
            "Fee amount cannot be negative".to_string(),
        ));
    }
    let tx = conn.transaction()?;
    let fid = if let Some(id) = id {
        tx.execute(
            "UPDATE optional_fee SET name = ?1, amount_minor = ?2, active = ?3 WHERE id = ?4",
            params![trimmed, amount_minor, active as i64, id],
        )?;
        id
    } else {
        tx.execute(
            "INSERT INTO optional_fee (academic_year_id, name, amount_minor, active) VALUES (?1, ?2, ?3, ?4)",
            params![academic_year_id, trimmed, amount_minor, active as i64],
        )?;
        tx.last_insert_rowid()
    };
    write_audit(
        &tx,
        Some(actor.id),
        "save_optional_fee",
        "optional_fee",
        &fid.to_string(),
        &format!("Saved optional fee '{trimmed}' = {amount_minor} minor"),
        None,
        Some(&json!({ "name": trimmed, "amount_minor": amount_minor, "active": active })),
    )?;
    tx.commit()?;
    Ok(fid)
}

pub fn save_subject(
    conn: &mut Connection,
    actor: &UserDto,
    id: Option<i64>,
    name: &str,
    short_label: &str,
    sort_order: i64,
    active: bool,
) -> CoreResult<i64> {
    require_role(actor, &[Role::Admin])?;
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(CoreError::Validation("Subject name is required".to_string()));
    }
    let tx = conn.transaction()?;
    let sid = if let Some(id) = id {
        tx.execute(
            "UPDATE subject SET name = ?1, short_label = ?2, sort_order = ?3, active = ?4 WHERE id = ?5",
            params![trimmed, short_label.trim(), sort_order, active as i64, id],
        )?;
        id
    } else {
        tx.execute(
            "INSERT INTO subject (name, short_label, sort_order, active) VALUES (?1, ?2, ?3, ?4)",
            params![trimmed, short_label.trim(), sort_order, active as i64],
        )?;
        tx.last_insert_rowid()
    };
    write_audit(
        &tx,
        Some(actor.id),
        "save_subject",
        "subject",
        &sid.to_string(),
        &format!("Saved subject '{trimmed}'"),
        None,
        Some(&json!({ "name": trimmed, "active": active })),
    )?;
    tx.commit()?;
    Ok(sid)
}

pub fn save_assessment_type(
    conn: &mut Connection,
    actor: &UserDto,
    id: Option<i64>,
    name: &str,
    default_weight: f64,
    sort_order: i64,
    active: bool,
) -> CoreResult<i64> {
    require_role(actor, &[Role::Admin])?;
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(CoreError::Validation(
            "Assessment type name is required".to_string(),
        ));
    }
    if default_weight < 0.0 {
        return Err(CoreError::Validation(
            "Weight cannot be negative".to_string(),
        ));
    }
    let tx = conn.transaction()?;
    let aid = if let Some(id) = id {
        tx.execute(
            "UPDATE assessment_type SET name = ?1, default_weight = ?2, sort_order = ?3, active = ?4 WHERE id = ?5",
            params![trimmed, default_weight, sort_order, active as i64, id],
        )?;
        id
    } else {
        tx.execute(
            "INSERT INTO assessment_type (name, default_weight, sort_order, active) VALUES (?1, ?2, ?3, ?4)",
            params![trimmed, default_weight, sort_order, active as i64],
        )?;
        tx.last_insert_rowid()
    };
    write_audit(
        &tx,
        Some(actor.id),
        "save_assessment_type",
        "assessment_type",
        &aid.to_string(),
        &format!("Saved assessment type '{trimmed}' (weight {default_weight})"),
        None,
        Some(&json!({ "name": trimmed, "default_weight": default_weight, "active": active })),
    )?;
    tx.commit()?;
    Ok(aid)
}

pub fn save_grade_band(
    conn: &mut Connection,
    actor: &UserDto,
    id: Option<i64>,
    letter: &str,
    min_mark: f64,
    meaning: &str,
    sort_order: i64,
) -> CoreResult<i64> {
    require_role(actor, &[Role::Admin])?;
    let trimmed = letter.trim();
    if trimmed.is_empty() {
        return Err(CoreError::Validation("Band letter is required".to_string()));
    }
    let tx = conn.transaction()?;
    let bid = if let Some(id) = id {
        tx.execute(
            "UPDATE grade_band SET letter = ?1, min_mark = ?2, meaning = ?3, sort_order = ?4 WHERE id = ?5",
            params![trimmed, min_mark, meaning.trim(), sort_order, id],
        )?;
        id
    } else {
        tx.execute(
            "INSERT INTO grade_band (letter, min_mark, meaning, sort_order) VALUES (?1, ?2, ?3, ?4)",
            params![trimmed, min_mark, meaning.trim(), sort_order],
        )?;
        tx.last_insert_rowid()
    };
    write_audit(
        &tx,
        Some(actor.id),
        "save_grade_band",
        "grade_band",
        &bid.to_string(),
        &format!("Saved grade band '{trimmed}' >= {min_mark}"),
        None,
        Some(&json!({ "letter": trimmed, "min_mark": min_mark, "meaning": meaning.trim() })),
    )?;
    tx.commit()?;
    Ok(bid)
}

pub fn save_pay_method(
    conn: &mut Connection,
    actor: &UserDto,
    id: Option<i64>,
    name: &str,
    sort_order: i64,
    active: bool,
) -> CoreResult<i64> {
    require_role(actor, &[Role::Admin])?;
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(CoreError::Validation(
            "Payment method name is required".to_string(),
        ));
    }
    let tx = conn.transaction()?;
    let pid = if let Some(id) = id {
        tx.execute(
            "UPDATE pay_method SET name = ?1, sort_order = ?2, active = ?3 WHERE id = ?4",
            params![trimmed, sort_order, active as i64, id],
        )?;
        id
    } else {
        tx.execute(
            "INSERT INTO pay_method (name, sort_order, active) VALUES (?1, ?2, ?3)",
            params![trimmed, sort_order, active as i64],
        )?;
        tx.last_insert_rowid()
    };
    write_audit(
        &tx,
        Some(actor.id),
        "save_pay_method",
        "pay_method",
        &pid.to_string(),
        &format!("Saved payment method '{trimmed}'"),
        None,
        Some(&json!({ "name": trimmed, "active": active })),
    )?;
    tx.commit()?;
    Ok(pid)
}

pub fn save_lookup_item(
    conn: &mut Connection,
    actor: &UserDto,
    id: Option<i64>,
    category: &str,
    value: &str,
    sort_order: i64,
    active: bool,
) -> CoreResult<i64> {
    require_role(actor, &[Role::Admin])?;
    let cat = category.trim();
    let val = value.trim();
    if cat.is_empty() || val.is_empty() {
        return Err(CoreError::Validation(
            "Category and value are required".to_string(),
        ));
    }
    let tx = conn.transaction()?;
    let lid = if let Some(id) = id {
        tx.execute(
            "UPDATE lookup_item SET value = ?1, sort_order = ?2, active = ?3 WHERE id = ?4",
            params![val, sort_order, active as i64, id],
        )?;
        id
    } else {
        tx.execute(
            "INSERT INTO lookup_item (category, value, sort_order, active) VALUES (?1, ?2, ?3, ?4)",
            params![cat, val, sort_order, active as i64],
        )?;
        tx.last_insert_rowid()
    };
    write_audit(
        &tx,
        Some(actor.id),
        "save_lookup_item",
        "lookup_item",
        &lid.to_string(),
        &format!("Saved {cat} item '{val}'"),
        None,
        Some(&json!({ "category": cat, "value": val, "active": active })),
    )?;
    tx.commit()?;
    Ok(lid)
}
