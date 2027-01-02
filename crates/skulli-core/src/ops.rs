use crate::audit::write_audit;
use crate::auth::{require_role, Role, UserDto};
use crate::clock::eat_now;
use crate::error::{CoreError, CoreResult};
use crate::settings::get_setting;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupInfo {
    pub filename: String,
    pub path: String,
    pub size_bytes: u64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupVerifyInfo {
    pub path: String,
    pub integrity_ok: bool,
    pub schema_version: i64,
    pub learner_count: i64,
    pub payment_count: i64,
    pub message: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct AuditFilter {
    pub action: Option<String>,
    pub entity_type: Option<String>,
    pub search: Option<String>,
    pub from_date: Option<String>,
    pub to_date: Option<String>,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLogEntry {
    pub id: i64,
    pub occurred_at: String,
    pub user_id: Option<i64>,
    pub username: Option<String>,
    pub action: String,
    pub entity_type: String,
    pub entity_id: String,
    pub summary: String,
}

pub fn backups_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("backups")
}

fn sql_escape_path(path: &Path) -> String {
    path.display().to_string().replace('\'', "''")
}

pub fn prune_old_backups(data_dir: &Path, keep: usize) -> CoreResult<usize> {
    let dir = backups_dir(data_dir);
    if !dir.exists() {
        return Ok(0);
    }
    let mut entries: Vec<(String, PathBuf)> = Vec::new();
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let fname = entry.file_name().to_string_lossy().to_string();
        if fname.starts_with("skulli-") && fname.ends_with(".db") {
            entries.push((fname, entry.path()));
        }
    }
    entries.sort_by(|a, b| b.0.cmp(&a.0)); // newest first by filename timestamp
    let mut removed = 0usize;
    if entries.len() > keep {
        for (_, p) in entries.into_iter().skip(keep) {
            if fs::remove_file(p).is_ok() {
                removed += 1;
            }
        }
    }
    Ok(removed)
}

pub fn create_backup(
    conn: &Connection,
    actor: Option<&UserDto>,
    data_dir: &Path,
    custom_dest: Option<&Path>,
) -> CoreResult<BackupInfo> {
    if let Some(a) = actor {
        require_role(a, &[Role::Admin])?;
    }

    let now_eat = eat_now();
    let stamp = now_eat.format("%Y%m%d-%H%M%S").to_string();
    let dest = if let Some(p) = custom_dest {
        if let Some(parent) = p.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        p.to_path_buf()
    } else {
        let dir = backups_dir(data_dir);
        fs::create_dir_all(&dir)?;
        dir.join(format!("skulli-{stamp}.db"))
    };

    // VACUUM INTO fails if the destination file already exists.
    if dest.exists() {
        let _ = fs::remove_file(&dest);
    }
    let sql = format!("VACUUM INTO '{}'", sql_escape_path(&dest));
    conn.execute_batch(&sql)?;

    if custom_dest.is_none() {
        let retention: usize = get_setting(conn, "backup_retention_count")?
            .and_then(|v| v.parse().ok())
            .unwrap_or(30)
            .max(1);
        let _ = prune_old_backups(data_dir, retention);
    }

    let meta = fs::metadata(&dest)?;
    let filename = dest
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("backup.db")
        .to_string();

    write_audit(
        conn,
        actor.map(|a| a.id),
        "create_backup",
        "backup",
        &filename,
        &format!("Created database backup {filename} ({} bytes)", meta.len()),
        None,
        Some(&json!({ "path": dest.display().to_string(), "size_bytes": meta.len() })),
    )?;

    Ok(BackupInfo {
        filename,
        path: dest.display().to_string(),
        size_bytes: meta.len(),
        created_at: now_eat.to_rfc3339(),
    })
}

pub fn list_backups(data_dir: &Path) -> CoreResult<Vec<BackupInfo>> {
    let dir = backups_dir(data_dir);
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut items = Vec::new();
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("db") {
            continue;
        }
        let meta = entry.metadata()?;
        let filename = entry.file_name().to_string_lossy().to_string();
        let created_at = meta
            .modified()
            .ok()
            .map(|st| chrono::DateTime::<chrono::Utc>::from(st).to_rfc3339())
            .unwrap_or_default();
        items.push(BackupInfo {
            filename,
            path: path.display().to_string(),
            size_bytes: meta.len(),
            created_at,
        });
    }
    items.sort_by(|a, b| b.filename.cmp(&a.filename));
    Ok(items)
}

pub fn verify_backup(path: &Path) -> CoreResult<BackupVerifyInfo> {
    if !path.exists() {
        return Err(CoreError::NotFound(format!(
            "Backup file not found: {}",
            path.display()
        )));
    }
    let conn = Connection::open(path)?;
    let integrity: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    let integrity_ok = integrity.eq_ignore_ascii_case("ok");

    let schema_version: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let learner_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM learner", [], |r| r.get(0))
        .unwrap_or(0);
    let payment_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM payment", [], |r| r.get(0))
        .unwrap_or(0);

    let message = if integrity_ok {
        format!("Backup OK (schema v{schema_version}, {learner_count} learners, {payment_count} payments)")
    } else {
        format!("Integrity check failed: {integrity}")
    };

    Ok(BackupVerifyInfo {
        path: path.display().to_string(),
        integrity_ok,
        schema_version,
        learner_count,
        payment_count,
        message,
    })
}

pub fn restore_backup_file(
    db_path: &Path,
    backup_path: &Path,
    data_dir: &Path,
) -> CoreResult<BackupVerifyInfo> {
    let check = verify_backup(backup_path)?;
    if !check.integrity_ok {
        return Err(CoreError::Validation(check.message));
    }

    let dir = backups_dir(data_dir);
    fs::create_dir_all(&dir)?;
    if db_path.exists() {
        let stamp = eat_now().format("%Y%m%d-%H%M%S").to_string();
        let safety_copy = dir.join(format!("pre-restore-{stamp}.db"));
        fs::copy(db_path, &safety_copy)?;
    }

    // Clean WAL/SHM sidecars so SQLite opens the restored snapshot cleanly.
    let wal = db_path.with_extension("db-wal");
    let shm = db_path.with_extension("db-shm");
    if wal.exists() {
        let _ = fs::remove_file(wal);
    }
    if shm.exists() {
        let _ = fs::remove_file(shm);
    }

    fs::copy(backup_path, db_path)?;
    verify_backup(db_path)
}

pub fn query_audit_log(
    conn: &Connection,
    actor: &UserDto,
    filter: AuditFilter,
) -> CoreResult<Vec<AuditLogEntry>> {
    require_role(actor, &[Role::Admin])?;

    let limit = filter.limit.unwrap_or(200).clamp(1, 2000) as i64;
    let action_f = filter.action.unwrap_or_default().trim().to_string();
    let entity_f = filter.entity_type.unwrap_or_default().trim().to_string();
    let search_f = filter.search.unwrap_or_default().trim().to_lowercase();
    let from_f = filter.from_date.unwrap_or_default().trim().to_string();
    let to_f = filter.to_date.unwrap_or_default().trim().to_string();

    let mut stmt = conn.prepare(
        "SELECT a.id, a.occurred_at, a.user_id, u.username, a.action, a.entity_type, a.entity_id, a.summary
         FROM audit_log a
         LEFT JOIN user u ON u.id = a.user_id
         ORDER BY a.id DESC
         LIMIT 2000",
    )?;

    let mut results = Vec::new();
    let rows = stmt.query_map([], |r| {
        Ok(AuditLogEntry {
            id: r.get(0)?,
            occurred_at: r.get(1)?,
            user_id: r.get(2)?,
            username: r.get(3)?,
            action: r.get(4)?,
            entity_type: r.get(5)?,
            entity_id: r.get(6)?,
            summary: r.get(7)?,
        })
    })?;

    for row in rows {
        let entry = row?;
        if !action_f.is_empty() && entry.action != action_f {
            continue;
        }
        if !entity_f.is_empty() && entry.entity_type != entity_f {
            continue;
        }
        let date_part = entry.occurred_at.get(0..10).unwrap_or("");
        if !from_f.is_empty() && date_part < from_f.as_str() {
            continue;
        }
        if !to_f.is_empty() && date_part > to_f.as_str() {
            continue;
        }
        if !search_f.is_empty() {
            let hay = format!(
                "{} {} {} {} {}",
                entry.action,
                entry.entity_type,
                entry.entity_id,
                entry.summary,
                entry.username.as_deref().unwrap_or("")
            )
            .to_lowercase();
            if !hay.contains(&search_f) {
                continue;
            }
        }
        results.push(entry);
        if results.len() as i64 >= limit {
            break;
        }
    }

    Ok(results)
}
