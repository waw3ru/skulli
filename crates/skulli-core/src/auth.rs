use crate::audit::write_audit;
use crate::error::{CoreError, CoreResult};
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use rand_core::OsRng;
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Admin,
    Office,
    Teacher,
}

impl Role {
    pub fn as_str(&self) -> &'static str {
        match self {
            Role::Admin => "admin",
            Role::Office => "office",
            Role::Teacher => "teacher",
        }
    }

    pub fn from_str(s: &str) -> CoreResult<Self> {
        match s.trim().to_lowercase().as_str() {
            "admin" => Ok(Role::Admin),
            "office" | "bursar" => Ok(Role::Office),
            "teacher" => Ok(Role::Teacher),
            other => Err(CoreError::Validation(format!("Invalid role: {other}"))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserDto {
    pub id: i64,
    pub username: String,
    pub display_name: String,
    pub role: Role,
    pub teacher_id: Option<i64>,
    pub teacher_name: Option<String>,
    pub active: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthStatus {
    pub needs_bootstrap: bool,
    pub user: Option<UserDto>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaveUserInput {
    pub id: Option<i64>,
    pub username: String,
    pub display_name: String,
    pub role: Role,
    pub teacher_id: Option<i64>,
    pub password: Option<String>,
    pub active: Option<bool>,
}

pub fn hash_password(password: &str) -> CoreResult<String> {
    if password.len() < 8 {
        return Err(CoreError::Validation(
            "Password must be at least 8 characters long".to_string(),
        ));
    }
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    argon2
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| CoreError::Auth(format!("Failed to hash password: {e}")))
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

pub fn user_count(conn: &Connection) -> CoreResult<i64> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM user", [], |row| row.get(0))?;
    Ok(count)
}

pub fn get_user_by_id(conn: &Connection, id: i64) -> CoreResult<Option<UserDto>> {
    conn.query_row(
        "SELECT u.id, u.username, u.display_name, u.role, u.teacher_id, t.name, u.active, u.created_at
         FROM user u
         LEFT JOIN teacher t ON t.id = u.teacher_id
         WHERE u.id = ?1",
        params![id],
        |row| {
            let role_str: String = row.get(3)?;
            let role = Role::from_str(&role_str).unwrap_or(Role::Teacher);
            let active_i: i64 = row.get(6)?;
            Ok(UserDto {
                id: row.get(0)?,
                username: row.get(1)?,
                display_name: row.get(2)?,
                role,
                teacher_id: row.get(4)?,
                teacher_name: row.get(5)?,
                active: active_i != 0,
                created_at: row.get(7)?,
            })
        },
    )
    .optional()
    .map_err(CoreError::from)
}

pub fn auth_status(conn: &Connection, current_user_id: Option<i64>) -> CoreResult<AuthStatus> {
    let needs_bootstrap = user_count(conn)? == 0;
    let user = if let Some(uid) = current_user_id {
        get_user_by_id(conn, uid)?.filter(|u| u.active)
    } else {
        None
    };
    Ok(AuthStatus {
        needs_bootstrap,
        user,
    })
}

pub fn bootstrap_admin(
    conn: &mut Connection,
    username: &str,
    display_name: &str,
    password: &str,
) -> CoreResult<UserDto> {
    if user_count(conn)? > 0 {
        return Err(CoreError::Forbidden(
            "Initial admin account has already been created".to_string(),
        ));
    }
    let uname = username.trim();
    let dname = display_name.trim();
    if uname.is_empty() {
        return Err(CoreError::Validation("Username is required".to_string()));
    }
    if dname.is_empty() {
        return Err(CoreError::Validation(
            "Display name is required".to_string(),
        ));
    }
    let pw_hash = hash_password(password)?;
    let now = Utc::now().to_rfc3339();

    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO user (username, display_name, password_hash, role, teacher_id, active, created_at)
         VALUES (?1, ?2, ?3, 'admin', NULL, 1, ?4)",
        params![uname, dname, pw_hash, now],
    )?;
    let uid = tx.last_insert_rowid();
    write_audit(
        &tx,
        Some(uid),
        "bootstrap_admin",
        "user",
        &uid.to_string(),
        &format!("Created initial admin user '{uname}'"),
        None,
        Some(&json!({ "username": uname, "role": "admin" })),
    )?;
    tx.commit()?;

    get_user_by_id(conn, uid)?
        .ok_or_else(|| CoreError::NotFound("Created user not found".to_string()))
}

pub fn login(conn: &Connection, username: &str, password: &str) -> CoreResult<UserDto> {
    let uname = username.trim();
    if uname.is_empty() || password.is_empty() {
        return Err(CoreError::Auth(
            "Username and password are required".to_string(),
        ));
    }

    let row: Option<(i64, String, i64)> = conn
        .query_row(
            "SELECT id, password_hash, active FROM user WHERE lower(username) = lower(?1)",
            params![uname],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;

    let Some((uid, hash, active)) = row else {
        return Err(CoreError::Auth("Invalid username or password".to_string()));
    };
    if active == 0 {
        return Err(CoreError::Auth("This account has been deactivated".to_string()));
    }
    if !verify_password(password, &hash) {
        return Err(CoreError::Auth("Invalid username or password".to_string()));
    }
    get_user_by_id(conn, uid)?.ok_or_else(|| CoreError::Auth("User not found".to_string()))
}

pub fn require_role(user: &UserDto, allowed: &[Role]) -> CoreResult<()> {
    if allowed.contains(&user.role) {
        Ok(())
    } else {
        Err(CoreError::Forbidden(format!(
            "Role '{}' does not have permission for this action",
            user.role.as_str()
        )))
    }
}

pub fn list_users(conn: &Connection, actor: &UserDto) -> CoreResult<Vec<UserDto>> {
    require_role(actor, &[Role::Admin])?;
    let mut stmt = conn.prepare(
        "SELECT u.id, u.username, u.display_name, u.role, u.teacher_id, t.name, u.active, u.created_at
         FROM user u
         LEFT JOIN teacher t ON t.id = u.teacher_id
         ORDER BY u.active DESC, u.username ASC",
    )?;
    let rows = stmt
        .query_map([], |row| {
            let role_str: String = row.get(3)?;
            let role = Role::from_str(&role_str).unwrap_or(Role::Teacher);
            let active_i: i64 = row.get(6)?;
            Ok(UserDto {
                id: row.get(0)?,
                username: row.get(1)?,
                display_name: row.get(2)?,
                role,
                teacher_id: row.get(4)?,
                teacher_name: row.get(5)?,
                active: active_i != 0,
                created_at: row.get(7)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn save_user(
    conn: &mut Connection,
    actor: &UserDto,
    input: SaveUserInput,
) -> CoreResult<UserDto> {
    require_role(actor, &[Role::Admin])?;
    let uname = input.username.trim();
    let dname = input.display_name.trim();
    if uname.is_empty() {
        return Err(CoreError::Validation("Username is required".to_string()));
    }
    if dname.is_empty() {
        return Err(CoreError::Validation(
            "Display name is required".to_string(),
        ));
    }

    let uid = if let Some(id) = input.id {
        let tx = conn.transaction()?;
        let active_val = input.active.unwrap_or(true) as i64;
        tx.execute(
            "UPDATE user SET username = ?1, display_name = ?2, role = ?3, teacher_id = ?4, active = ?5
             WHERE id = ?6",
            params![uname, dname, input.role.as_str(), input.teacher_id, active_val, id],
        )?;
        if let Some(pw) = input.password.as_deref() {
            if !pw.is_empty() {
                let hash = hash_password(pw)?;
                tx.execute(
                    "UPDATE user SET password_hash = ?1 WHERE id = ?2",
                    params![hash, id],
                )?;
            }
        }
        write_audit(
            &tx,
            Some(actor.id),
            "update_user",
            "user",
            &id.to_string(),
            &format!("Updated user '{uname}' ({})", input.role.as_str()),
            None,
            Some(&json!({ "username": uname, "display_name": dname, "role": input.role.as_str(), "active": active_val != 0 })),
        )?;
        tx.commit()?;
        id
    } else {
        let pw = input
            .password
            .as_deref()
            .ok_or_else(|| CoreError::Validation("Password is required for new users".to_string()))?;
        let hash = hash_password(pw)?;
        let now = Utc::now().to_rfc3339();
        let active_val = input.active.unwrap_or(true) as i64;

        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO user (username, display_name, password_hash, role, teacher_id, active, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![uname, dname, hash, input.role.as_str(), input.teacher_id, active_val, now],
        )?;
        let new_id = tx.last_insert_rowid();
        write_audit(
            &tx,
            Some(actor.id),
            "create_user",
            "user",
            &new_id.to_string(),
            &format!("Created user '{uname}' ({})", input.role.as_str()),
            None,
            Some(&json!({ "username": uname, "display_name": dname, "role": input.role.as_str() })),
        )?;
        tx.commit()?;
        new_id
    };

    get_user_by_id(conn, uid)?.ok_or_else(|| CoreError::NotFound("User not found".to_string()))
}

pub fn reset_password(
    conn: &mut Connection,
    actor: &UserDto,
    target_user_id: i64,
    new_password: &str,
) -> CoreResult<()> {
    require_role(actor, &[Role::Admin])?;
    let hash = hash_password(new_password)?;
    let tx = conn.transaction()?;
    let updated = tx.execute(
        "UPDATE user SET password_hash = ?1 WHERE id = ?2",
        params![hash, target_user_id],
    )?;
    if updated == 0 {
        return Err(CoreError::NotFound("User not found".to_string()));
    }
    write_audit(
        &tx,
        Some(actor.id),
        "reset_password",
        "user",
        &target_user_id.to_string(),
        &format!("Reset password for user #{target_user_id}"),
        None,
        None,
    )?;
    tx.commit()?;
    Ok(())
}

pub fn set_user_active(
    conn: &mut Connection,
    actor: &UserDto,
    target_user_id: i64,
    active: bool,
) -> CoreResult<UserDto> {
    require_role(actor, &[Role::Admin])?;
    if target_user_id == actor.id && !active {
        return Err(CoreError::Validation(
            "You cannot deactivate your own account".to_string(),
        ));
    }
    let tx = conn.transaction()?;
    let updated = tx.execute(
        "UPDATE user SET active = ?1 WHERE id = ?2",
        params![active as i64, target_user_id],
    )?;
    if updated == 0 {
        return Err(CoreError::NotFound("User not found".to_string()));
    }
    write_audit(
        &tx,
        Some(actor.id),
        if active {
            "activate_user"
        } else {
            "deactivate_user"
        },
        "user",
        &target_user_id.to_string(),
        &format!(
            "{} user #{target_user_id}",
            if active { "Activated" } else { "Deactivated" }
        ),
        None,
        Some(&json!({ "active": active })),
    )?;
    tx.commit()?;
    get_user_by_id(conn, target_user_id)?
        .ok_or_else(|| CoreError::NotFound("User not found".to_string()))
}

/// Returns the set of class IDs a teacher is allowed to access (homeroom + specialist subject links).
pub fn teacher_allowed_class_ids(conn: &Connection, teacher_id: i64) -> CoreResult<HashSet<i64>> {
    let mut set = HashSet::new();
    let mut stmt1 = conn.prepare(
        "SELECT id FROM class WHERE class_teacher_id = ?1 AND archived_at IS NULL",
    )?;
    for row in stmt1.query_map(params![teacher_id], |r| r.get::<_, i64>(0))? {
        set.insert(row?);
    }
    let mut stmt2 = conn.prepare(
        "SELECT DISTINCT class_id FROM class_subject_teacher WHERE teacher_id = ?1",
    )?;
    for row in stmt2.query_map(params![teacher_id], |r| r.get::<_, i64>(0))? {
        set.insert(row?);
    }
    Ok(set)
}
