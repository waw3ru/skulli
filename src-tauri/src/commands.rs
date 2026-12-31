use crate::db::{Db};
use crate::importer::run_import;
use crate::models::*;
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use rand::rngs::OsRng;
use rusqlite::{params, OptionalExtension, Result as SqlResult};
use serde_json::json;
use std::sync::{Arc, Mutex};
use tauri::State;

pub struct Session {
    pub user_id: Arc<Mutex<Option<i64>>>,
}

impl Clone for Session {
    fn clone(&self) -> Self {
        Session { user_id: Arc::clone(&self.user_id) }
    }
}

// ============================================================================
// Auth
// ============================================================================

#[tauri::command]
pub fn login(req: LoginRequest, db: State<'_, Db>, session: State<'_, Session>) -> LoginResponse {
    let conn = db.conn_lock();
    let row: Option<(i64, String, String, String)> = conn
        .query_row(
            "SELECT id, username, password_hash, role FROM user WHERE username = ?1 AND active = 1",
            [&req.username],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()
        .unwrap_or(None);

    let Some((id, username, hash, role)) = row else {
        return LoginResponse { ok: false, user: None, error: Some("Invalid username or password".into()) };
    };

    let ok = PasswordHash::new(&hash)
        .and_then(|parsed| Argon2::default().verify_password(req.password.as_bytes(), &parsed))
        .is_ok();

    if !ok {
        return LoginResponse { ok: false, user: None, error: Some("Invalid username or password".into()) };
    }

    *session.user_id.lock().expect("session lock") = Some(id);

    LoginResponse {
        ok: true,
        user: Some(UserDto { id, username, role }),
        error: None,
    }
}

#[tauri::command]
pub fn me(session: State<'_, Session>, db: State<'_, Db>) -> Result<UserDto, String> {
    let id = session.user_id.lock().expect("session lock").clone();
    let id = id.ok_or_else(|| "Not logged in".to_string())?;
    let conn = db.conn_lock();
    conn.query_row(
        "SELECT id, username, role FROM user WHERE id = ?1 AND active = 1",
        [id],
        |r| Ok(UserDto { id: r.get(0)?, username: r.get(1)?, role: r.get(2)? }),
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn logout(session: State<'_, Session>) {
    *session.user_id.lock().expect("session lock") = None;
}

#[tauri::command]
pub fn require_admin(session: State<'_, Session>, db: State<'_, Db>) -> Result<UserDto, String> {
    let u = me(session, db)?;
    if u.role != "Admin" {
        return Err("Admin only".into());
    }
    Ok(u)
}

// ============================================================================
// Clock (injectable "today")
// ============================================================================

fn today_setting(conn: &rusqlite::Connection) -> SqlResult<String> {
    match conn.query_row("SELECT value FROM setting WHERE key = 'app_today'", [], |r| r.get::<_, String>(0)).optional()? {
        Some(v) => Ok(v),
        None => {
            let today = chrono::Local::now().date_naive().format("%Y-%m-%d").to_string();
            Ok(today)
        }
    }
}

#[tauri::command]
pub fn get_today(db: State<'_, Db>) -> Result<TodayResponse, String> {
    let conn = db.conn_lock();
    let today = today_setting(&conn).map_err(|e| e.to_string())?;
    Ok(TodayResponse { today })
}

#[tauri::command]
pub fn set_today(req: SetTodayRequest, db: State<'_, Db>, _admin: State<'_, Session>) -> Result<(), String> {
    // Validate ISO date
    chrono::NaiveDate::parse_from_str(&req.date, "%Y-%m-%d")
        .map_err(|_| "date must be ISO YYYY-MM-DD".to_string())?;
    let conn = db.conn_lock();
    conn.execute(
        "INSERT INTO setting(key, value) VALUES ('app_today', ?1)
         ON CONFLICT(key) DO UPDATE SET value = ?1",
        [&req.date],
    ).map_err(|e| e.to_string())?;
    Ok(())
}

// ============================================================================
// Settings
// ============================================================================

#[tauri::command]
pub fn get_setting(req: SettingRequest, db: State<'_, Db>) -> Result<SettingResponse, String> {
    let conn = db.conn_lock();
    let v: Option<String> = conn.query_row(
        "SELECT value FROM setting WHERE key = ?1",
        [&req.key],
        OptionalExtension::optional,
    ).map_err(|e| e.to_string())?;
    match v {
        Some(value) => Ok(SettingResponse { key: req.key, value }),
        None => Err(format!("setting not found: {}", req.key)),
    }
}

#[tauri::command]
pub fn set_setting(req: SettingRequest, db: State<'_, Db>) -> Result<SettingResponse, String> {
    let conn = db.conn_lock();
    conn.execute(
        "INSERT INTO setting(key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = ?2",
        params![&req.key, &req.value],
    ).map_err(|e| e.to_string())?;
    Ok(SettingResponse { key: req.key, value: req.value })
}

#[tauri::command]
pub fn list_settings(db: State<'_, Db>) -> Result<ListSettingsResponse, String> {
    let conn = db.conn_lock();
    let mut stmt = conn.prepare("SELECT key, value FROM setting ORDER BY key").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok(SettingResponse { key: r.get(0)?, value: r.get(1)? })).map_err(|e| e.to_string())?;
    let mut settings = Vec::new();
    for r in rows { settings.push(r.map_err(|e| e.to_string())?); }
    Ok(ListSettingsResponse { settings })
}

// ============================================================================
// Reference lists
// ============================================================================

#[tauri::command]
pub fn list_terms(db: State<'_, Db>) -> Result<Vec<TermDto>, String> {
    let conn = db.conn_lock();
    let mut stmt = conn.prepare(
        "SELECT t.id, t.year_id, y.name, t.name, t.start_date, t.end_date, t.fees_due
         FROM term t JOIN academic_year y ON y.id = t.year_id ORDER BY y.name, t.name"
    ).map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok(TermDto {
        id: r.get(0)?, year_id: r.get(1)?, year_name: r.get(2)?, name: r.get(3)?,
        start_date: r.get(4)?, end_date: r.get(5)?, fees_due: r.get(6)?,
    })).map_err(|e| e.to_string())?;
    rows.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_grades(db: State<'_, Db>) -> Result<Vec<GradeDto>, String> {
    let conn = db.conn_lock();
    let mut stmt = conn.prepare("SELECT id, name, tuition_minor, books_activities_minor FROM grade ORDER BY name").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok(GradeDto {
        id: r.get(0)?, name: r.get(1)?, tuition_minor: r.get(2)?, books_activities_minor: r.get(3)?,
    })).map_err(|e| e.to_string())?;
    rows.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_subjects(db: State<'_, Db>) -> Result<Vec<SubjectDto>, String> {
    let conn = db.conn_lock();
    let mut stmt = conn.prepare("SELECT id, name FROM subject ORDER BY name").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok(SubjectDto { id: r.get(0)?, name: r.get(1)? })).map_err(|e| e.to_string())?;
    rows.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_teachers(db: State<'_, Db>) -> Result<Vec<TeacherDto>, String> {
    let conn = db.conn_lock();
    let mut stmt = conn.prepare("SELECT id, name, phone, email FROM teacher ORDER BY name").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok(TeacherDto {
        id: r.get(0)?, name: r.get(1)?, phone: r.get(2)?, email: r.get(3)?,
    })).map_err(|e| e.to_string())?;
    rows.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_classes(db: State<'_, Db>) -> Result<Vec<ClassDto>, String> {
    let conn = db.conn_lock();
    let mut stmt = conn.prepare(
        "SELECT c.id, c.label, c.grade_id, g.name, c.stream, c.teacher_id, t.name, c.room, c.notes
         FROM class c
         JOIN grade g ON g.id = c.grade_id
         LEFT JOIN teacher t ON t.id = c.teacher_id
         ORDER BY g.name, c.label"
    ).map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok(ClassDto {
        id: r.get(0)?, label: r.get(1)?, grade_id: r.get(2)?, grade_name: r.get(3)?,
        stream: r.get(4)?, teacher_id: r.get(5)?, teacher_name: r.get(6)?,
        room: r.get(7)?, notes: r.get(8)?,
    })).map_err(|e| e.to_string())?;
    rows.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_learners(db: State<'_, Db>) -> Result<Vec<LearnerDto>, String> {
    let conn = db.conn_lock();
    let mut stmt = conn.prepare(
        "SELECT id, learner_no, first_name, last_name, dob, gender, status, enrolment_date,
                address, medical_note, photo_path, notes, archived
         FROM learner ORDER BY last_name, first_name"
    ).map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok(LearnerDto {
        id: r.get(0)?, learner_no: r.get(1)?, first_name: r.get(2)?, last_name: r.get(3)?,
        dob: r.get(4)?, gender: r.get(5)?, status: r.get(6)?, enrolment_date: r.get(7)?,
        address: r.get(8)?, medical_note: r.get(9)?, photo_path: r.get(10)?,
        notes: r.get(11)?, archived: r.get::<_, i64>(12)? != 0,
    })).map_err(|e| e.to_string())?;
    rows.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_guardians(db: State<'_, Db>) -> Result<Vec<GuardianDto>, String> {
    let conn = db.conn_lock();
    let mut stmt = conn.prepare("SELECT id, learner_id, name, relationship, phone, email FROM guardian ORDER BY name").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok(GuardianDto {
        id: r.get(0)?, learner_id: r.get(1)?, name: r.get(2)?, relationship: r.get(3)?,
        phone: r.get(4)?, email: r.get(5)?,
    })).map_err(|e| e.to_string())?;
    rows.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())
}

// ============================================================================
// Import (Phase 1 skeleton - full implementation below)
// ============================================================================

#[tauri::command]
pub fn import_workbook(req: ImportRequest, db: State<'_, Db>) -> Result<ImportResponse, String> {
    let conn = db.conn_lock();
    Ok(run_import(&req.workbook_path, &req.pictures_dir, &*conn))
}

// ============================================================================
// Learners
// ============================================================================

#[tauri::command]
pub fn upsert_learner(req: UpsertLearnerRequest, db: State<'_, Db>, session: State<'_, Session>) -> Result<UpsertResponse, String> {
    let _admin = require_admin(session.clone(), db.clone())?;
    let conn = db.conn_lock();
    let tx = conn.transaction().map_err(|e| e.to_string())?;

    let status = req.status.unwrap_or_else(|| "Active".into());

    match req.id {
        Some(id) => {
            tx.execute(
                "UPDATE learner SET learner_no=?1, first_name=?2, last_name=?3, dob=?4, gender=?5, status=?6,
                 enrolment_date=?7, address=?8, medical_note=?9, notes=?10 WHERE id=?11",
                params![req.learner_no, req.first_name, req.last_name, req.dob, req.gender, status,
                        req.enrolment_date, req.address, req.medical_note, req.notes, id],
            ).map_err(|e| e.to_string())?;
            audit(&tx, "learner", &id.to_string(), "UPDATE", session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(UpsertResponse { id, ok: true, error: None })
        }
        None => {
            tx.execute(
                "INSERT INTO learner(learner_no, first_name, last_name, dob, gender, status, enrolment_date, address, medical_note, notes, archived)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,0)",
                params![req.learner_no, req.first_name, req.last_name, req.dob, req.gender, status,
                        req.enrolment_date, req.address, req.medical_note, req.notes],
            ).map_err(|e| e.to_string())?;
            let id: i64 = tx.last_insert_rowid();
            audit(&tx, "learner", &id.to_string(), "INSERT", session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(UpsertResponse { id, ok: true, error: None })
        }
    }
}

#[tauri::command]
pub fn archive_learner(req: ArchiveRequest, db: State<'_, Db>, session: State<'_, Session>) -> Result<VoidResponse, String> {
    let _admin = require_admin(session.clone(), db.clone())?;
    let conn = db.conn_lock();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute("UPDATE learner SET archived = 1 WHERE id = ?1", params![req.id]).map_err(|e| e.to_string())?;
    audit(&tx, "learner", &req.id.to_string(), "ARCHIVE", session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(VoidResponse { ok: true, error: None })
}

#[tauri::command]
pub fn get_learner_profile(id: i64, db: State<'_, Db>) -> Result<LearnerProfileDto, String> {
    let conn = db.conn_lock();
    let learner: LearnerDto = conn.query_row(
        "SELECT id, learner_no, first_name, last_name, dob, gender, status, enrolment_date, address, medical_note, photo_path, notes, archived
         FROM learner WHERE id = ?1",
        [id], |r| Ok(LearnerDto {
            id: r.get(0)?, learner_no: r.get(1)?, first_name: r.get(2)?, last_name: r.get(3)?,
            dob: r.get(4)?, gender: r.get(5)?, status: r.get(6)?, enrolment_date: r.get(7)?,
            address: r.get(8)?, medical_note: r.get(9)?, photo_path: r.get(10)?, notes: r.get(11)?,
            archived: r.get::<_, i64>(12)? != 0,
        })).map_err(|e| e.to_string())?;

    let mut stmt = conn.prepare(
        "SELECT id, learner_id, name, relationship, phone, email FROM guardian WHERE learner_id = ?1 ORDER BY name"
    ).map_err(|e| e.to_string())?;
    let guardians: Vec<GuardianDto> = stmt.query_map([id], |r| Ok(GuardianDto {
        id: r.get(0)?, learner_id: r.get(1)?, name: r.get(2)?, relationship: r.get(3)?,
        phone: r.get(4)?, email: r.get(5)?,
    })).map_err(|e| e.to_string())?.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())?;

    let class: Option<ClassDto> = conn.query_row(
        "SELECT c.id, c.label, c.grade_id, g.name, c.stream, c.teacher_id, t.name, c.room, c.notes
         FROM class c JOIN grade g ON g.id = c.grade_id
         JOIN enrolment e ON e.class_id = c.id
         LEFT JOIN teacher t ON t.id = c.teacher_id
         WHERE e.learner_id = ?1 AND (e.to_date IS NULL OR e.to_date = '')",
        [id], |r| Ok(ClassDto {
            id: r.get(0)?, label: r.get(1)?, grade_id: r.get(2)?, grade_name: r.get(3)?,
            stream: r.get(4)?, teacher_id: r.get(5)?, teacher_name: r.get(6)?,
            room: r.get(7)?, notes: r.get(8)?,
        })).optional().map_err(|e| e.to_string())?;

    let enrolment_id: Option<i64> = conn.query_row(
        "SELECT id FROM enrolment WHERE learner_id = ?1 AND (to_date IS NULL OR to_date = '')",
        [id], |r| r.get(0)).optional().map_err(|e| e.to_string())?;

    Ok(LearnerProfileDto { learner, guardians, class, enrolment_id })
}

// ============================================================================
// Classes
// ============================================================================

#[tauri::command]
pub fn upsert_class(req: UpsertClassRequest, db: State<'_, Db>, session: State<'_, Session>) -> Result<UpsertResponse, String> {
    let _admin = require_admin(session.clone(), db.clone())?;
    let conn = db.conn_lock();
    let tx = conn.transaction().map_err(|e| e.to_string())?;

    match req.id {
        Some(id) => {
            tx.execute(
                "UPDATE class SET label=?1, grade_id=?2, stream=?3, teacher_id=?4, room=?5, notes=?6 WHERE id=?7",
                params![req.label, req.grade_id, req.stream, req.teacher_id, req.room, req.notes, id],
            ).map_err(|e| e.to_string())?;
            audit(&tx, "class", &id.to_string(), "UPDATE", session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(UpsertResponse { id, ok: true, error: None })
        }
        None => {
            tx.execute(
                "INSERT INTO class(label, grade_id, stream, teacher_id, room, notes) VALUES(?1,?2,?3,?4,?5,?6)",
                params![req.label, req.grade_id, req.stream, req.teacher_id, req.room, req.notes],
            ).map_err(|e| e.to_string())?;
            let id: i64 = tx.last_insert_rowid();
            audit(&tx, "class", &id.to_string(), "INSERT", session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(UpsertResponse { id, ok: true, error: None })
        }
    }
}

// ============================================================================
// Teachers
// ============================================================================

#[tauri::command]
pub fn upsert_teacher(req: UpsertTeacherRequest, db: State<'_, Db>, session: State<'_, Session>) -> Result<UpsertResponse, String> {
    let _admin = require_admin(session.clone(), db.clone())?;
    let conn = db.conn_lock();
    let tx = conn.transaction().map_err(|e| e.to_string())?;

    match req.id {
        Some(id) => {
            tx.execute(
                "UPDATE teacher SET name=?1, phone=?2, email=?3 WHERE id=?4",
                params![req.name, req.phone, req.email, id],
            ).map_err(|e| e.to_string())?;
            audit(&tx, "teacher", &id.to_string(), "UPDATE", session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(UpsertResponse { id, ok: true, error: None })
        }
        None => {
            tx.execute(
                "INSERT INTO teacher(name, phone, email) VALUES(?1,?2,?3)",
                params![req.name, req.phone, req.email],
            ).map_err(|e| e.to_string())?;
            let id: i64 = tx.last_insert_rowid();
            audit(&tx, "teacher", &id.to_string(), "INSERT", session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(UpsertResponse { id, ok: true, error: None })
        }
    }
}

// ============================================================================
// Calendar
// ============================================================================

#[tauri::command]
pub fn list_holidays(db: State<'_, Db>) -> Result<Vec<HolidayDto>, String> {
    let conn = db.conn_lock();
    let mut stmt = conn.prepare("SELECT id, date, name, type FROM holiday ORDER BY date").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok(HolidayDto {
        id: r.get(0)?, date: r.get(1)?, name: r.get(2)?, ty: r.get(3)?,
    })).map_err(|e| e.to_string())?;
    rows.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn upsert_holiday(req: UpsertHolidayRequest, db: State<'_, Db>, session: State<'_, Session>) -> Result<UpsertResponse, String> {
    let _admin = require_admin(session.clone(), db.clone())?;
    let conn = db.conn_lock();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    match req.id {
        Some(id) => {
            tx.execute("UPDATE holiday SET date=?1, name=?2, type=?3 WHERE id=?4", params![req.date, req.name, req.ty, id]).map_err(|e| e.to_string())?;
            audit(&tx, "holiday", &id.to_string(), "UPDATE", session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(UpsertResponse { id, ok: true, error: None })
        }
        None => {
            tx.execute("INSERT INTO holiday(date, name, type) VALUES(?1,?2,?3)", params![req.date, req.name, req.ty]).map_err(|e| e.to_string())?;
            let id: i64 = tx.last_insert_rowid();
            audit(&tx, "holiday", &id.to_string(), "INSERT", session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(UpsertResponse { id, ok: true, error: None })
        }
    }
}

#[tauri::command]
pub fn list_key_dates(db: State<'_, Db>) -> Result<Vec<KeyDateDto>, String> {
    let conn = db.conn_lock();
    let mut stmt = conn.prepare(
        "SELECT k.id, k.term_id, t.name, k.title, k.date, k.kind
         FROM key_date k JOIN term t ON t.id = k.term_id ORDER BY k.date"
    ).map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok(KeyDateDto {
        id: r.get(0)?, term_id: r.get(1)?, term_name: r.get(2)?, title: r.get(3)?, date: r.get(4)?, kind: r.get(5)?,
    })).map_err(|e| e.to_string())?;
    rows.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn upsert_key_date(req: UpsertKeyDateRequest, db: State<'_, Db>, session: State<'_, Session>) -> Result<UpsertResponse, String> {
    let _admin = require_admin(session.clone(), db.clone())?;
    let conn = db.conn_lock();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    match req.id {
        Some(id) => {
            tx.execute("UPDATE key_date SET term_id=?1, title=?2, date=?3, kind=?4 WHERE id=?5", params![req.term_id, req.title, req.date, req.kind, id]).map_err(|e| e.to_string())?;
            audit(&tx, "key_date", &id.to_string(), "UPDATE", session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(UpsertResponse { id, ok: true, error: None })
        }
        None => {
            tx.execute("INSERT INTO key_date(term_id, title, date, kind) VALUES(?1,?2,?3,?4)", params![req.term_id, req.title, req.date, req.kind]).map_err(|e| e.to_string())?;
            let id: i64 = tx.last_insert_rowid();
            audit(&tx, "key_date", &id.to_string(), "INSERT", session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(UpsertResponse { id, ok: true, error: None })
        }
    }
}

#[tauri::command]
pub fn upsert_term(req: UpsertTermRequest, db: State<'_, Db>, session: State<'_, Session>) -> Result<UpsertResponse, String> {
    let _admin = require_admin(session.clone(), db.clone())?;
    let conn = db.conn_lock();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    match req.id {
        Some(id) => {
            tx.execute("UPDATE term SET year_id=?1, name=?2, start_date=?3, end_date=?4, fees_due=?5 WHERE id=?6",
                params![req.year_id, req.name, req.start_date, req.end_date, req.fees_due, id]).map_err(|e| e.to_string())?;
            audit(&tx, "term", &id.to_string(), "UPDATE", session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(UpsertResponse { id, ok: true, error: None })
        }
        None => {
            tx.execute("INSERT INTO term(year_id, name, start_date, end_date, fees_due) VALUES(?1,?2,?3,?4,?5)",
                params![req.year_id, req.name, req.start_date, req.end_date, req.fees_due]).map_err(|e| e.to_string())?;
            let id: i64 = tx.last_insert_rowid();
            audit(&tx, "term", &id.to_string(), "INSERT", session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(UpsertResponse { id, ok: true, error: None })
        }
    }
}

// ============================================================================
// Audit helper
// ============================================================================

fn audit(conn: &rusqlite::Connection, table_name: &str, record_id: &str, action: &str,
         changed_by: Option<String>, old_value: Option<String>, new_value: Option<String>) -> SqlResult<()> {
    conn.execute(
        "INSERT INTO audit_log(table_name, record_id, action, changed_by, old_value, new_value)
         VALUES(?1,?2,?3,?4,?5,?6)",
        params![table_name, record_id, action, changed_by, old_value, new_value],
    )
}

