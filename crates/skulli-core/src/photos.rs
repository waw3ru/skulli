use crate::audit::write_audit;
use crate::auth::{require_role, Role, UserDto};
use crate::error::{CoreError, CoreResult};
use crate::settings::get_setting;
use base64::Engine as _;
use rusqlite::{params, Connection};
use serde_json::json;
use std::path::{Component, Path, PathBuf};

pub fn resolve_pictures_folder(conn: &Connection, data_dir: &Path) -> CoreResult<PathBuf> {
    let raw = get_setting(conn, "pictures_folder")?.unwrap_or_else(|| "Pictures".to_string());
    let trimmed = raw.trim();
    let p = PathBuf::from(if trimmed.is_empty() {
        "Pictures"
    } else {
        trimmed
    });
    if p.is_absolute() {
        Ok(p)
    } else {
        Ok(data_dir.join(p))
    }
}

fn is_safe_filename(filename: &str) -> bool {
    let p = Path::new(filename);
    let mut comps = p.components();
    matches!(comps.next(), Some(Component::Normal(_))) && comps.next().is_none()
}

pub fn read_photo_data_url(
    conn: &Connection,
    data_dir: &Path,
    filename: &str,
) -> CoreResult<Option<String>> {
    let trimmed = filename.trim();
    if trimmed.is_empty() || !is_safe_filename(trimmed) {
        return Ok(None);
    }
    let folder = resolve_pictures_folder(conn, data_dir)?;
    let path = folder.join(trimmed);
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
        _ => "image/png",
    };
    let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
    Ok(Some(format!("data:{mime};base64,{b64}")))
}

pub fn copy_learner_photo(
    conn: &mut Connection,
    actor: &UserDto,
    learner_id: i64,
    source_path: &Path,
    data_dir: &Path,
) -> CoreResult<String> {
    require_role(actor, &[Role::Admin, Role::Office])?;
    if !source_path.exists() {
        return Err(CoreError::NotFound(format!(
            "Photo file not found: {}",
            source_path.display()
        )));
    }
    let ext = source_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let allowed = ["png", "jpg", "jpeg", "webp", "gif"];
    if !allowed.contains(&ext.as_str()) {
        return Err(CoreError::Validation(format!(
            "Unsupported photo format '.{ext}'"
        )));
    }

    let folder = resolve_pictures_folder(conn, data_dir)?;
    std::fs::create_dir_all(&folder)?;

    let orig_name = source_path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| CoreError::Validation("Invalid photo filename".to_string()))?;
    let dest = folder.join(orig_name);
    if dest != source_path {
        std::fs::copy(source_path, &dest)?;
    }

    let tx = conn.transaction()?;
    let updated = tx.execute(
        "UPDATE learner SET photo_filename = ?1 WHERE id = ?2",
        params![orig_name, learner_id],
    )?;
    if updated == 0 {
        return Err(CoreError::NotFound(format!(
            "Learner #{learner_id} not found"
        )));
    }
    write_audit(
        &tx,
        Some(actor.id),
        "set_learner_photo",
        "learner",
        &learner_id.to_string(),
        &format!("Set photo '{orig_name}' for learner #{learner_id}"),
        None,
        Some(&json!({ "photo_filename": orig_name })),
    )?;
    tx.commit()?;
    Ok(orig_name.to_string())
}

pub fn remove_learner_photo(
    conn: &mut Connection,
    actor: &UserDto,
    learner_id: i64,
) -> CoreResult<()> {
    require_role(actor, &[Role::Admin, Role::Office])?;
    let tx = conn.transaction()?;
    let updated = tx.execute(
        "UPDATE learner SET photo_filename = '' WHERE id = ?1",
        params![learner_id],
    )?;
    if updated == 0 {
        return Err(CoreError::NotFound(format!(
            "Learner #{learner_id} not found"
        )));
    }
    write_audit(
        &tx,
        Some(actor.id),
        "remove_learner_photo",
        "learner",
        &learner_id.to_string(),
        &format!("Removed photo reference for learner #{learner_id}"),
        None,
        None,
    )?;
    tx.commit()?;
    Ok(())
}
