use crate::error::CoreResult;
use chrono::Utc;
use rusqlite::{params, Connection};
use serde_json::Value;

pub fn write_audit(
    conn: &Connection,
    user_id: Option<i64>,
    action: &str,
    entity_type: &str,
    entity_id: &str,
    summary: &str,
    before: Option<&Value>,
    after: Option<&Value>,
) -> CoreResult<()> {
    let now = Utc::now().to_rfc3339();
    let before_json = before.map(|v| serde_json::to_string(v)).transpose()?;
    let after_json = after.map(|v| serde_json::to_string(v)).transpose()?;

    conn.execute(
        "INSERT INTO audit_log (occurred_at, user_id, action, entity_type, entity_id, summary, before_json, after_json)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            now,
            user_id,
            action,
            entity_type,
            entity_id,
            summary,
            before_json,
            after_json
        ],
    )?;
    Ok(())
}
