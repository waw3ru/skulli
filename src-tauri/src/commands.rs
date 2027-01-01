use crate::db::{Db};
use crate::importer::run_import;
use crate::models::*;
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use chrono::{Datelike, NaiveDate, Weekday};
use rand::rngs::OsRng;
use rusqlite::{params, OptionalExtension, Result as SqlResult};
use std::collections::HashMap;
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
    NaiveDate::parse_from_str(&req.date, "%Y-%m-%d")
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
// Import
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

// ============================================================================
// Phase 3: Attendance
// ============================================================================

#[tauri::command]
pub fn list_registers(class_id: Option<i64>, from: Option<String>, to: Option<String>,
                      db: State<'_, Db>) -> Result<Vec<RegisterDto>, String> {
    let conn = db.conn_lock();
    let mut sql = String::from(
        "SELECT r.id, r.class_id, c.label, r.date, r.taken_by, r.taken_at, r.present_count, r.enrolled_count
         FROM register r JOIN class c ON c.id = r.class_id WHERE 1=1"
    );
    if let Some(cid) = class_id {
        sql.push_str(&format!(" AND r.class_id = {}", cid));
    }
    if let Some(ref f) = from {
        if NaiveDate::parse_from_str(f, "%Y-%m-%d").is_ok() {
            sql.push_str(&format!(" AND r.date >= '{}'", f));
        }
    }
    if let Some(ref t) = to {
        if NaiveDate::parse_from_str(t, "%Y-%m-%d").is_ok() {
            sql.push_str(&format!(" AND r.date <= '{}'", t));
        }
    }
    sql.push_str(" ORDER BY r.date DESC, c.label");
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok(RegisterDto {
        id: r.get(0)?, class_id: r.get(1)?, class_label: r.get(2)?, date: r.get(3)?,
        taken_by: r.get(4)?, taken_at: r.get(5)?, present_count: r.get(6)?, enrolled_count: r.get(7)?,
    })).map_err(|e| e.to_string())?;
    rows.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_attendance_marks(register_id: i64, db: State<'_, Db>) -> Result<Vec<AttendanceMarkDto>, String> {
    let conn = db.conn_lock();
    let mut stmt = conn.prepare(
        "SELECT m.id, m.register_id, m.learner_id, l.first_name || ' ' || l.last_name, m.mark, m.note
         FROM attendance_mark m JOIN learner l ON l.id = m.learner_id
         WHERE m.register_id = ?1 ORDER BY l.last_name, l.first_name"
    ).map_err(|e| e.to_string())?;
    let rows = stmt.query_map([register_id], |r| Ok(AttendanceMarkDto {
        id: r.get(0)?, register_id: r.get(1)?, learner_id: r.get(2)?,
        learner_name: r.get(3)?, mark: r.get(4)?, note: r.get(5)?,
    })).map_err(|e| e.to_string())?;
    rows.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn take_register(req: TakeRegisterRequest, db: State<'_, Db>, session: State<'_, Session>) -> Result<UpsertResponse, String> {
    let _admin = require_admin(session.clone(), db.clone())?;
    let conn = db.conn_lock();
    let tx = conn.transaction().map_err(|e| e.to_string())?;

    let existing: Option<i64> = tx.query_row(
        "SELECT id FROM register WHERE class_id = ?1 AND date = ?2",
        params![req.class_id, req.date], OptionalExtension::optional,
    ).map_err(|e| e.to_string())?;

    let register_id = match existing {
        Some(id) => {
            tx.execute("UPDATE register SET taken_by=?1, taken_at=datetime('now') WHERE id=?2",
                params![req.taken_by, id]).map_err(|e| e.to_string())?;
            tx.execute("DELETE FROM attendance_mark WHERE register_id = ?1", [id]).map_err(|e| e.to_string())?;
            id
        }
        None => {
            tx.execute("INSERT INTO register(class_id, date, taken_by, taken_at, present_count, enrolled_count)
                        VALUES(?1,?2,?3,datetime('now'),0,0)", params![req.class_id, req.date, req.taken_by])
                .map_err(|e| e.to_string())?;
            tx.last_insert_rowid()
        }
    };

    let mut present = 0i64;
    let mut enrolled = 0i64;
    for m in &req.marks {
        enrolled += 1;
        if m.mark == "P" { present += 1; }
        tx.execute(
            "INSERT INTO attendance_mark(register_id, learner_id, mark, note) VALUES(?1,?2,?3,?4)",
            params![register_id, m.learner_id, m.mark, m.note],
        ).map_err(|e| e.to_string())?;
    }
    tx.execute("UPDATE register SET present_count=?1, enrolled_count=?2 WHERE id=?3",
        params![present, enrolled, register_id]).map_err(|e| e.to_string())?;

    audit(&tx, "register", &register_id.to_string(), "UPDATE",
        session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(UpsertResponse { id: register_id, ok: true, error: None })
}

#[tauri::command]
pub fn save_mark(req: SaveMarkRequest, db: State<'_, Db>, session: State<'_, Session>) -> Result<UpsertResponse, String> {
    let _admin = require_admin(session.clone(), db.clone())?;
    let conn = db.conn_lock();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO attendance_mark(register_id, learner_id, mark, note) VALUES(?1,?2,?3,?4)
         ON CONFLICT(register_id, learner_id) DO UPDATE SET mark=excluded.mark, note=excluded.note",
        params![req.register_id, req.learner_id, req.mark, req.note],
    ).map_err(|e| e.to_string())?;
    audit(&tx, "attendance_mark", &req.learner_id.to_string(), "UPDATE",
        session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(UpsertResponse { id: req.register_id, ok: true, error: None })
}

#[tauri::command]
pub fn school_day_info(date: String, db: State<'_, Db>) -> Result<SchoolDayInfo, String> {
    let d = NaiveDate::parse_from_str(&date, "%Y-%m-%d")
        .map_err(|_| "date must be ISO YYYY-MM-DD".to_string())?;
    let conn = db.conn_lock();
    let weekday = d.weekday();
    let is_weekday = matches!(weekday, Weekday::Mon | Weekday::Tue | Weekday::Wed | Weekday::Thu | Weekday::Fri);
    let holiday: Option<String> = conn.query_row(
        "SELECT name FROM holiday WHERE date = ?1", [&date], OptionalExtension::optional,
    ).map_err(|e| e.to_string())?;
    let current_term: Option<String> = conn.query_row(
        "SELECT value FROM setting WHERE key = 'current_term'", [], OptionalExtension::optional,
    ).map_err(|e| e.to_string())?;
    let term = match current_term {
        Some(t) => t,
        None => return Ok(SchoolDayInfo { is_school_day: false, prev_school_day: None, next_school_day: None }),
    };
    let (tstart, tend): (Option<String>, Option<String>) = conn.query_row(
        "SELECT start_date, end_date FROM term WHERE name = ?1", [&term],
        |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, Option<String>>(1)?))
    ).map_err(|e| e.to_string())?;
    let in_term = match (&tstart, &tend) {
        (Some(s), Some(e)) => d >= NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap_or(d)
            && d <= NaiveDate::parse_from_str(e, "%Y-%m-%d").unwrap_or(d),
        _ => false,
    };
    let is_school_day = is_weekday && in_term && holiday.is_none();

    let mut prev = None;
    let mut cursor = d.pred_opt().unwrap_or(d);
    for _ in 0..40 {
        let wd = cursor.weekday();
        let wday = matches!(wd, Weekday::Mon | Weekday::Tue | Weekday::Wed | Weekday::Thu | Weekday::Fri);
        let h: Option<String> = conn.query_row("SELECT 1 FROM holiday WHERE date = ?1", [cursor.format("%Y-%m-%d").to_string()], OptionalExtension::optional).ok().flatten();
        let in_t = match (&tstart, &tend) {
            (Some(s), Some(e)) => cursor >= NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap_or(cursor)
                && cursor <= NaiveDate::parse_from_str(e, "%Y-%m-%d").unwrap_or(cursor),
            _ => false,
        };
        if wday && in_t && h.is_none() { prev = Some(cursor.format("%Y-%m-%d").to_string()); break; }
        cursor = cursor.pred_opt().unwrap_or(cursor);
    }
    let mut next = None;
    let mut cursor = d.succ_opt().unwrap_or(d);
    for _ in 0..40 {
        let wd = cursor.weekday();
        let wday = matches!(wd, Weekday::Mon | Weekday::Tue | Weekday::Wed | Weekday::Thu | Weekday::Fri);
        let h: Option<String> = conn.query_row("SELECT 1 FROM holiday WHERE date = ?1", [cursor.format("%Y-%m-%d").to_string()], OptionalExtension::optional).ok().flatten();
        let in_t = match (&tstart, &tend) {
            (Some(s), Some(e)) => cursor >= NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap_or(cursor)
                && cursor <= NaiveDate::parse_from_str(e, "%Y-%m-%d").unwrap_or(cursor),
            _ => false,
        };
        if wday && in_t && h.is_none() { next = Some(cursor.format("%Y-%m-%d").to_string()); break; }
        cursor = cursor.succ_opt().unwrap_or(cursor);
    }

    Ok(SchoolDayInfo { is_school_day, prev_school_day: prev, next_school_day: next })
}

// ---------- Today screen ----------

#[tauri::command]
pub fn today(db: State<'_, Db>) -> Result<TodayResponse, String> {
    let conn = db.conn_lock();
    let today: String = conn.query_row(
        "SELECT value FROM setting WHERE key = 'app_today'", [], |r| r.get::<_, String>(0)
    ).optional().map_err(|e| e.to_string())?
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(2026, 11, 4).unwrap().format("%Y-%m-%d").to_string());

    let term_name: Option<String> = conn.query_row(
        "SELECT value FROM setting WHERE key = 'current_term'", [], OptionalExtension::optional,
    ).map_err(|e| e.to_string())?;
    let term = term_name.clone();

    let (tstart, tend): (Option<String>, Option<String>) = match &term {
        Some(t) => conn.query_row("SELECT start_date, end_date FROM term WHERE name = ?1", [t],
            |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, Option<String>>(1)?))).optional().map_err(|e| e.to_string())?
            .unwrap_or((None, None)),
        None => (None, None),
    };

    let mut taken_today: Vec<(i64, i64, i64)> = Vec::new();
    if let Some(ref d) = &today {
        let mut stmt = conn.prepare(
            "SELECT class_id, present_count, enrolled_count FROM register WHERE date = ?1"
        ).map_err(|e| e.to_string())?;
        let rows = stmt.query_map([d], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?)))
            .map_err(|e| e.to_string())?;
        for r in rows {
            let (cid, p, e) = r.map_err(|e| e.to_string())?;
            taken_today.push((cid, p, e));
        }
    }
    let taken_today_set: HashMap<i64, (i64, i64)> = taken_today.iter().map(|(c, p, e)| (*c, (*p, *e))).collect();

    let classes: Vec<(i64, String, String, Option<String>)> = conn.prepare(
        "SELECT c.id, c.label, g.name, t.name FROM class c JOIN grade g ON g.id=c.grade_id LEFT JOIN teacher t ON t.id=c.teacher_id ORDER BY g.name, c.label"
    ).map_err(|e| e.to_string())?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .map_err(|e| e.to_string())?.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())?;

    let mut class_cards: Vec<TodayClassCard> = Vec::new();
    let mut registers_taken = 0i64;
    let mut registers_expected = 0i64;
    let mut present_today = 0i64;
    let mut enrolled_today = 0i64;

    let d = NaiveDate::parse_from_str(&today, "%Y-%m-%d").unwrap_or(NaiveDate::from_ymd_opt(2026, 11, 4).unwrap());
    let weekday = d.weekday();
    let is_weekday = matches!(weekday, Weekday::Mon | Weekday::Tue | Weekday::Wed | Weekday::Thu | Weekday::Fri);
    let holiday_today: Option<String> = conn.query_row("SELECT name FROM holiday WHERE date = ?1", [&today], OptionalExtension::optional).map_err(|e| e.to_string())?;
    let in_term_today = match (&tstart, &tend) {
        (Some(s), Some(e)) => d >= NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap_or(d)
            && d <= NaiveDate::parse_from_str(e, "%Y-%m-%d").unwrap_or(d),
        _ => false,
    };
    let school_day_today = is_weekday && in_term_today && holiday_today.is_none();

    let tstart_n = tstart.as_ref().and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()).unwrap_or(d);
    let today_n = d;
    let late_counts_present: Option<String> = conn.query_row("SELECT value FROM setting WHERE key='count_late_as_present'", [], OptionalExtension::optional).map_err(|e| e.to_string())?.unwrap_or_else(|| "Yes".into());
    let late_in = late_counts_present != "No";

    for (cid, label, gname, tname) in &classes {
        let taken = taken_today_set.contains_key(cid);
        let (p, e) = taken_today_set.get(cid).copied().unwrap_or((0, 0));
        if taken { registers_taken += 1; }
        if school_day_today { registers_expected += 1; }
        present_today += p;
        enrolled_today += e;

        let mut learner_pcts: Vec<f64> = Vec::new();
        let learners: Vec<(i64, String)> = conn.prepare(
            "SELECT l.id, l.first_name || ' ' || l.last_name FROM learner l
             JOIN enrolment e ON e.learner_id = l.id
             WHERE e.class_id = ?1 AND l.archived = 0 AND l.status = 'Active'
             AND (e.to_date IS NULL OR e.to_date = '')"
        ).map_err(|e| e.to_string())?.query_map([cid], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| e.to_string())?.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())?;

        for (lid, _lname) in &learners {
            let taken_count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM register r WHERE r.class_id = ?1 AND r.date >= ?2 AND r.date <= ?3",
                params![cid, tstart_n.format("%Y-%m-%d").to_string(), today_n.format("%Y-%m-%d").to_string()],
                |r| r.get(0)
            ).unwrap_or(0);
            if taken_count == 0 { continue; }
            let absent_count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM attendance_mark m
                 JOIN register r ON r.id = m.register_id
                 WHERE m.learner_id = ?1 AND r.class_id = ?2 AND r.date >= ?3 AND r.date <= ?4
                 AND m.mark IN ('A','E')",
                params![lid, cid, tstart_n.format("%Y-%m-%d").to_string(), today_n.format("%Y-%m-%d").to_string()],
                |r| r.get(0)
            ).unwrap_or(0);
            let late_count: i64 = if late_in { 0 } else {
                conn.query_row(
                    "SELECT COUNT(*) FROM attendance_mark m
                     JOIN register r ON r.id = m.register_id
                     WHERE m.learner_id = ?1 AND r.class_id = ?2 AND r.date >= ?3 AND r.date <= ?4
                     AND m.mark = 'L'",
                    params![lid, cid, tstart_n.format("%Y-%m-%d").to_string(), today_n.format("%Y-%m-%d").to_string()],
                    |r| r.get(0)
                ).unwrap_or(0)
            };
            let present_count = taken_count - absent_count - late_count;
            let pct = present_count as f64 / taken_count as f64;
            learner_pcts.push(pct);
        }
        let term_att = if learner_pcts.is_empty() { None } else {
            Some(learner_pcts.iter().sum::<f64>() / learner_pcts.len() as f64)
        };

        class_cards.push(TodayClassCard {
            id: *cid, label: label.clone(), grade_name: gname.clone(), teacher_name: tname.clone(),
            taken, present_today: Some(p), enrolled_today: Some(e), term_attendance: term_att,
        });
    }

    let risk_att: f64 = conn.query_row("SELECT value FROM setting WHERE key='risk_attendance'", [], |r| r.get::<_, f64>(0))
        .unwrap_or(0.9);
    let risk_att = if risk_att > 1.0 { risk_att / 100.0 } else { risk_att };
    let use_fees: Option<String> = conn.query_row("SELECT value FROM setting WHERE key='use_fees'", [], OptionalExtension::optional).map_err(|e| e.to_string())?.unwrap_or_else(|| "Yes".into());
    let use_fees = use_fees != "No";

    let mut at_risk: Vec<AtRiskLearner> = Vec::new();
    let learners_all: Vec<(i64, String, String, i64)> = conn.prepare(
        "SELECT l.id, l.first_name, l.last_name, c.id FROM learner l
         JOIN enrolment e ON e.learner_id = l.id
         JOIN class c ON c.id = e.class_id
         WHERE l.archived = 0 AND l.status = 'Active' AND (e.to_date IS NULL OR e.to_date = '')"
    ).map_err(|e| e.to_string())?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .map_err(|e| e.to_string())?.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())?;

    for (lid, fname, lname, cid) in &learners_all {
        let taken_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM register r WHERE r.class_id = ?1 AND r.date >= ?2 AND r.date <= ?3",
            params![cid, tstart_n.format("%Y-%m-%d").to_string(), today_n.format("%Y-%m-%d").to_string()],
            |r| r.get(0)
        ).unwrap_or(0);
        if taken_count == 0 { continue; }
        let absent_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM attendance_mark m
             JOIN register r ON r.id = m.register_id
             WHERE m.learner_id = ?1 AND r.class_id = ?2 AND r.date >= ?3 AND r.date <= ?4
             AND m.mark IN ('A','E')",
            params![lid, cid, tstart_n.format("%Y-%m-%d").to_string(), today_n.format("%Y-%m-%d").to_string()],
            |r| r.get(0)
        ).unwrap_or(0);
        let pct = (taken_count - absent_count) as f64 / taken_count as f64;
        let att_flag = pct < risk_att - 0.0000001;

        let class_label: String = conn.query_row("SELECT label FROM class WHERE id = ?1", [cid], |r| r.get(0)).unwrap_or_else(|_| "".into());

        if att_flag {
            at_risk.push(AtRiskLearner { id: *lid, first_name: fname.clone(), last_name: lname.clone(),
                class_label, flags: 1, attendance: Some(pct) });
        }
    }

    at_risk.sort_by(|a, b| {
        b.flags.cmp(&a.flags)
            .then_with(|| a.attendance.partial_cmp(&b.attendance).unwrap_or(std::cmp::Ordering::Equal))
            .then_with(|| a.first_name.cmp(&b.first_name))
    });
    let at_risk_count = at_risk.len() as i64;
    let watch_list = at_risk.iter().filter(|x| x.flags == 1).count() as i64;

    let mut key_dates: Vec<KeyDateDto> = Vec::new();
    if let Some(ref tn) = term {
        let tid: Option<i64> = conn.query_row("SELECT id FROM term WHERE name = ?1", [tn], |r| r.get(0)).optional().map_err(|e| e.to_string())?;
        if let Some(tid) = tid {
            let mut stmt = conn.prepare(
                "SELECT k.id, k.term_id, t.name, k.title, k.date, k.kind FROM key_date k JOIN term t ON t.id=k.term_id
                 WHERE k.term_id = ?1 AND k.date >= ?2 ORDER BY k.date LIMIT 3"
            ).map_err(|e| e.to_string())?;
            let rows = stmt.query_map(params![tid, &today], |r| Ok(KeyDateDto {
                id: r.get(0)?, term_id: r.get(1)?, term_name: r.get(2)?, title: r.get(3)?, date: r.get(4)?, kind: r.get(5)?,
            })).map_err(|e| e.to_string())?;
            key_dates = rows.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())?;
        }
    }

    let mut holidays: Vec<HolidayDto> = Vec::new();
    let later = d.succ_opt().unwrap_or(d).checked_add_days(chrono::Days::new(30)).unwrap_or(d);
    let mut stmt = conn.prepare(
        "SELECT id, date, name, type FROM holiday WHERE date >= ?1 AND date <= ?2 ORDER BY date LIMIT 6"
    ).map_err(|e| e.to_string())?;
    let rows = stmt.query_map(params![&today, later.format("%Y-%m-%d").to_string()], |r| Ok(HolidayDto {
        id: r.get(0)?, date: r.get(1)?, name: r.get(2)?, ty: r.get(3)?,
    })).map_err(|e| e.to_string())?;
    holidays = rows.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())?;

    let stats = TodayStats {
        registers_taken, registers_expected, present_today, enrolled_today,
        at_risk: at_risk_count, watch_list,
    };

    Ok(TodayResponse { today, term, stats, classes: class_cards, at_risk, key_dates, holidays })
}

// ============================================================================
// Phase 4: Gradebook & report cards (inner functions take &Connection)
// ============================================================================

fn list_assessments_inner(conn: &rusqlite::Connection, term_id: Option<i64>, class_id: Option<i64>) -> Result<Vec<AssessmentDto>, String> {
    let mut sql = String::from(
        "SELECT a.id, a.term_id, t.name, a.class_id, c.label, a.subject_id, s.name,
                a.type_id, ty.name, a.name, a.weight, a.out_of, a.date
         FROM assessment a
         JOIN term t ON t.id = a.term_id
         JOIN class c ON c.id = a.class_id
         JOIN subject s ON s.id = a.subject_id
         LEFT JOIN assessment_type ty ON ty.id = a.type_id
         WHERE 1=1"
    );
    if let Some(tid) = term_id { sql.push_str(&format!(" AND a.term_id = {}", tid)); }
    if let Some(cid) = class_id { sql.push_str(&format!(" AND a.class_id = {}", cid)); }
    sql.push_str(" ORDER BY t.name, c.label, s.name, a.name");
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok(AssessmentDto {
        id: r.get(0)?, term_id: r.get(1)?, term_name: r.get(2)?, class_id: r.get(3)?,
        class_label: r.get(4)?, subject_id: r.get(5)?, subject_name: r.get(6)?,
        type_id: r.get(7)?, type_name: r.get(8)?, name: r.get(9)?,
        weight: r.get(10)?, out_of: r.get(11)?, date: r.get(12)?,
    })).map_err(|e| e.to_string())?;
    rows.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_assessments(term_id: Option<i64>, class_id: Option<i64>,
                        db: State<'_, Db>) -> Result<Vec<AssessmentDto>, String> {
    let conn = db.conn_lock();
    list_assessments_inner(&*conn, term_id, class_id)
}

#[tauri::command]
pub fn upsert_assessment(req: UpsertAssessmentRequest, db: State<'_, Db>, session: State<'_, Session>) -> Result<UpsertResponse, String> {
    let _admin = require_admin(session.clone(), db.clone())?;
    let conn = db.conn_lock();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    match req.id {
        Some(id) => {
            tx.execute("UPDATE assessment SET term_id=?1, class_id=?2, subject_id=?3, type_id=?4, name=?5, weight=?6, out_of=?7, date=?8 WHERE id=?9",
                params![req.term_id, req.class_id, req.subject_id, req.type_id, req.name, req.weight, req.out_of, req.date, id]).map_err(|e| e.to_string())?;
            audit(&tx, "assessment", &id.to_string(), "UPDATE", session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(UpsertResponse { id, ok: true, error: None })
        }
        None => {
            tx.execute("INSERT INTO assessment(term_id, class_id, subject_id, type_id, name, weight, out_of, date) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
                params![req.term_id, req.class_id, req.subject_id, req.type_id, req.name, req.weight, req.out_of, req.date]).map_err(|e| e.to_string())?;
            let id: i64 = tx.last_insert_rowid();
            audit(&tx, "assessment", &id.to_string(), "INSERT", session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(UpsertResponse { id, ok: true, error: None })
        }
    }
}

#[tauri::command]
pub fn list_assessment_types(db: State<'_, Db>) -> Result<Vec<AssessmentTypeDto>, String> {
    let conn = db.conn_lock();
    let mut stmt = conn.prepare("SELECT id, name FROM assessment_type ORDER BY name").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok(AssessmentTypeDto { id: r.get(0)?, name: r.get(1)? })).map_err(|e| e.to_string())?;
    rows.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn upsert_mark(req: UpsertMarkRequest, db: State<'_, Db>, session: State<'_, Session>) -> Result<UpsertResponse, String> {
    let _admin = require_admin(session.clone(), db.clone())?;
    let conn = db.conn_lock();
    let tx = conn.transaction().map_err(|e| e.to_string())?;

    let out_of: i64 = tx.query_row("SELECT out_of FROM assessment WHERE id = ?1", [req.assessment_id], |r| r.get(0))
        .map_err(|e| e.to_string())?;

    for m in &req.marks {
        if m.mark < 0 || m.mark > out_of {
            tx.commit().map_err(|e| e.to_string())?;
            return Err(format!("mark {} out of range 0..{} for learner {}", m.mark, out_of, m.learner_id));
        }
        tx.execute(
            "INSERT INTO mark(assessment_id, learner_id, mark) VALUES(?1,?2,?3)
             ON CONFLICT(assessment_id, learner_id) DO UPDATE SET mark=excluded.mark",
            params![req.assessment_id, m.learner_id, m.mark],
        ).map_err(|e| e.to_string())?;
        audit(&tx, "mark", &format!("{}:{}", req.assessment_id, m.learner_id), "UPDATE",
            session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(UpsertResponse { id: req.assessment_id, ok: true, error: None })
}

#[tauri::command]
pub fn list_marks(assessment_id: i64, db: State<'_, Db>) -> Result<Vec<AttendanceMarkDto>, String> {
    let conn = db.conn_lock();
    let mut stmt = conn.prepare(
        "SELECT m.id, m.assessment_id, m.learner_id, l.first_name || ' ' || l.last_name, CAST(m.mark AS TEXT), NULL
         FROM mark m JOIN learner l ON l.id = m.learner_id
         WHERE m.assessment_id = ?1 ORDER BY l.last_name, l.first_name"
    ).map_err(|e| e.to_string())?;
    let rows = stmt.query_map([assessment_id], |r| Ok(AttendanceMarkDto {
        id: r.get(0)?, register_id: r.get(1)?, learner_id: r.get(2)?,
        learner_name: r.get(3)?, mark: r.get(4)?, note: r.get(5)?,
    })).map_err(|e| e.to_string())?;
    rows.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())
}

fn list_grade_bands_inner(conn: &rusqlite::Connection) -> Result<Vec<GradeBandDto>, String> {
    let mut stmt = conn.prepare("SELECT id, grade, from_score, meaning FROM grade_band ORDER BY from_score DESC").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok(GradeBandDto {
        id: r.get(0)?, grade: r.get(1)?, from_score: r.get(2)?, meaning: r.get(3)?,
    })).map_err(|e| e.to_string())?;
    rows.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_grade_bands(db: State<'_, Db>) -> Result<Vec<GradeBandDto>, String> {
    let conn = db.conn_lock();
    list_grade_bands_inner(&*conn)
}

#[tauri::command]
pub fn upsert_grade_band(req: UpsertGradeBandRequest, db: State<'_, Db>, session: State<'_, Session>) -> Result<UpsertResponse, String> {
    let _admin = require_admin(session.clone(), db.clone())?;
    let conn = db.conn_lock();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    match req.id {
        Some(id) => {
            tx.execute("UPDATE grade_band SET grade=?1, from_score=?2, meaning=?3 WHERE id=?4",
                params![req.grade, req.from_score, req.meaning, id]).map_err(|e| e.to_string())?;
            audit(&tx, "grade_band", &id.to_string(), "UPDATE", session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(UpsertResponse { id, ok: true, error: None })
        }
        None => {
            tx.execute("INSERT INTO grade_band(grade, from_score, meaning) VALUES(?1,?2,?3)",
                params![req.grade, req.from_score, req.meaning]).map_err(|e| e.to_string())?;
            let id: i64 = tx.last_insert_rowid();
            audit(&tx, "grade_band", &id.to_string(), "INSERT", session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(UpsertResponse { id, ok: true, error: None })
        }
    }
}

#[tauri::command]
pub fn upsert_report_comment(req: ReportCommentDto, db: State<'_, Db>, session: State<'_, Session>) -> Result<UpsertResponse, String> {
    let _admin = require_admin(session.clone(), db.clone())?;
    let conn = db.conn_lock();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    match req.id {
        Some(id) => {
            tx.execute("UPDATE report_comment SET learner_id=?1, term_id=?2, teacher_comment=?3, principal_comment=?4 WHERE id=?5",
                params![req.learner_id, req.term_id, req.teacher_comment, req.principal_comment, id]).map_err(|e| e.to_string())?;
            audit(&tx, "report_comment", &id.to_string(), "UPDATE", session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(UpsertResponse { id, ok: true, error: None })
        }
        None => {
            tx.execute("INSERT INTO report_comment(learner_id, term_id, teacher_comment, principal_comment) VALUES(?1,?2,?3,?4)",
                params![req.learner_id, req.term_id, req.teacher_comment, req.principal_comment]).map_err(|e| e.to_string())?;
            let id: i64 = tx.last_insert_rowid();
            audit(&tx, "report_comment", &id.to_string(), "INSERT", session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(UpsertResponse { id, ok: true, error: None })
        }
    }
}

fn round_half_up(x: f64) -> i64 {
    (x + 0.5).floor() as i64
}

fn band_for_mark(mark: i64, bands: &[GradeBandDto]) -> String {
    for b in bands {
        if mark >= b.from_score {
            return b.grade.clone();
        }
    }
    bands.last().map(|b| b.grade.clone()).unwrap_or_else(|| "E".into())
}

fn learner_subject_avg(conn: &rusqlite::Connection, lid: i64, term_id: i64, class_id: i64,
                       marks_map: &HashMap<(i64, i64), i64>,
                       subject_asses: &HashMap<i64, Vec<AssessmentDto>>,
                       bands: &[GradeBandDto]) -> (Vec<SubjectTermMarkDto>, Option<f64>, String) {
    let mut subject_marks: Vec<SubjectTermMarkDto> = Vec::new();
    let mut sum = 0f64; let mut n = 0i64;
    for (sid, asses) in subject_asses {
        let mut sw = 0f64; let mut swm = 0f64;
        for a in asses {
            if a.class_id != class_id { continue; }
            let w = a.weight as f64;
            if w <= 0.0 { continue; }
            let out_of = if a.out_of <= 0 { 100 } else { a.out_of } as f64;
            if let Some(&m) = marks_map.get(&(a.id, lid)) {
                sw += w; swm += w * (m as f64) / out_of * 100.0;
            }
        }
        if sw > 0.0 {
            let mark = round_half_up(swm / sw);
            let band = band_for_mark(mark, bands);
            let sname = asses.first().map(|a| a.subject_name.clone()).unwrap_or_default();
            subject_marks.push(SubjectTermMarkDto { subject_id: *sid, subject_name: sname, mark, band });
            sum += mark as f64; n += 1;
        }
    }
    let avg = if n > 0 { Some(round_half_up(sum / n as f64) as f64) } else { None };
    let band = if let Some(a) = avg { band_for_mark(a as i64, bands) } else { "".into() };
    (subject_marks, avg, band)
}

#[tauri::command]
pub fn gradebook_grid(term_id: i64, class_id: i64, db: State<'_, Db>) -> Result<GradebookResult, String> {
    let conn = db.conn_lock();

    let term: (String, String, String) = conn.query_row(
        "SELECT name, start_date, end_date FROM term WHERE id = ?1", [term_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))
    ).map_err(|e| e.to_string())?;
    let (term_name, tstart, tend) = term;
    let tstart_n = NaiveDate::parse_from_str(&tstart, "%Y-%m-%d").unwrap_or(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
    let tend_n = NaiveDate::parse_from_str(&tend, "%Y-%m-%d").unwrap_or(NaiveDate::from_ymd_opt(2026, 12, 31).unwrap());

    let class_label: String = conn.query_row("SELECT label FROM class WHERE id = ?1", [class_id], |r| r.get(0)).map_err(|e| e.to_string())?;

    let assessments = list_assessments_inner(&*conn, Some(term_id), Some(class_id))?;
    let mut subject_asses: HashMap<i64, Vec<AssessmentDto>> = HashMap::new();
    for a in &assessments {
        subject_asses.entry(a.subject_id).or_default().push(a.clone());
    }

    let mut subject_weight: HashMap<i64, i64> = HashMap::new();
    for a in &assessments {
        *subject_weight.entry(a.subject_id).or_insert(0) += a.weight;
    }

    let learners: Vec<(i64, String, String)> = conn.prepare(
        "SELECT l.id, l.learner_no, l.first_name || ' ' || l.last_name FROM learner l
         JOIN enrolment e ON e.learner_id = l.id
         WHERE e.class_id = ?1 AND l.archived = 0 AND l.status = 'Active'
           AND (e.to_date IS NULL OR e.to_date = '')
           AND e.from_date <= ?2
           AND (e.to_date IS NULL OR e.to_date >= ?3)
         ORDER BY l.last_name, l.first_name"
    ).map_err(|e| e.to_string())?.query_map([class_id, tstart_n.format("%Y-%m-%d").to_string(), tend_n.format("%Y-%m-%d").to_string()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .map_err(|e| e.to_string())?.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())?;

    let marks_rows: Vec<(i64, i64, i64)> = conn.prepare("SELECT assessment_id, learner_id, mark FROM mark")
        .map_err(|e| e.to_string())?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .map_err(|e| e.to_string())?.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())?;
    let mut marks_map: HashMap<(i64, i64), i64> = HashMap::new();
    for (aid, lid, m) in &marks_rows { marks_map.insert((*aid, *lid), *m); }

    let prev_term: Option<String> = conn.query_row(
        "SELECT name FROM term WHERE start_date < ?1 ORDER BY start_date DESC LIMIT 1", [&tstart], OptionalExtension::optional
    ).map_err(|e| e.to_string())?;

    let bands = list_grade_bands_inner(&*conn)?;

    let mut learner_results: Vec<GradebookLearnerDto> = Vec::new();
    for (lid, lno, lname) in &learners {
        let (subject_marks, avg, band) = learner_subject_avg(&*conn, *lid, term_id, class_id, &marks_map, &subject_asses, &bands);
        let change = if let Some(avg) = avg {
            if let Some(ref pt) = prev_term {
                let pt_id: Option<i64> = conn.query_row("SELECT id FROM term WHERE name = ?1", [pt], |r| r.get(0)).optional().map_err(|e| e.to_string())?;
                let mut change_avg = 0.0;
                if let Some(pt_id) = pt_id {
                    let pt_asses = list_assessments_inner(&*conn, Some(pt_id), Some(class_id))?;
                    let mut pt_subj: HashMap<i64, Vec<AssessmentDto>> = HashMap::new();
                    for a in &pt_asses { pt_subj.entry(a.subject_id).or_default().push(a.clone()); }
                    let (_, pavg, _) = learner_subject_avg(&*conn, *lid, pt_id, class_id, &marks_map, &pt_subj, &bands);
                    if let Some(p) = pavg { change_avg = avg - p; }
                }
                Some(change_avg)
            } else { None }
        } else { None };

        learner_results.push(GradebookLearnerDto {
            learner_id: *lid, learner_no: lno.clone(),
            first_name: lname.split(' ').next().unwrap_or("").to_string(),
            last_name: lname.split(' ').last().unwrap_or("").to_string(),
            subject_marks,
            term_average: avg,
            change,
            position: None,
            band,
        });
    }

    learner_results.sort_by(|a, b| b.term_average.partial_cmp(&a.term_average).unwrap_or(std::cmp::Ordering::Equal));
    let mut pos = 0i64;
    let mut prev_avg: Option<f64> = None;
    for (i, lr) in learner_results.iter_mut().enumerate() {
        if prev_avg.is_none() || (lr.term_average.unwrap_or(0.0) - prev_avg.unwrap()).abs() > 0.0001 {
            pos = (i + 1) as i64;
            prev_avg = lr.term_average;
        }
        lr.position = Some(pos);
    }
    learner_results.sort_by(|a, b| a.last_name.cmp(&b.last_name).then_with(|| a.first_name.cmp(&b.first_name)));

    let weights_warn = subject_weight.values().any(|&w| w != 100)
        .then_some("Warning: subject assessment weights do not total 100");

    Ok(GradebookResult { term: term_name, class_label, learners: learner_results, weights_warn })
}

#[tauri::command]
pub fn report_card_data(learner_id: i64, term_id: i64, db: State<'_, Db>) -> Result<ReportCardDataDto, String> {
    let conn = db.conn_lock();

    let learner: LearnerDto = conn.query_row(
        "SELECT id, learner_no, first_name, last_name, dob, gender, status, enrolment_date, address, medical_note, photo_path, notes, archived
         FROM learner WHERE id = ?1", [learner_id],
        |r| Ok(LearnerDto {
            id: r.get(0)?, learner_no: r.get(1)?, first_name: r.get(2)?, last_name: r.get(3)?,
            dob: r.get(4)?, gender: r.get(5)?, status: r.get(6)?, enrolment_date: r.get(7)?,
            address: r.get(8)?, medical_note: r.get(9)?, photo_path: r.get(10)?, notes: r.get(11)?,
            archived: r.get::<_, i64>(12)? != 0,
        })).map_err(|e| e.to_string())?;

    let term: (String, String, String) = conn.query_row(
        "SELECT name, start_date, end_date FROM term WHERE id = ?1", [term_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))
    ).map_err(|e| e.to_string())?;
    let (term_name, tstart, tend) = term;
    let tstart_n = NaiveDate::parse_from_str(&tstart, "%Y-%m-%d").unwrap_or(NaiveDate::from_ymd_opt(2026,1,1).unwrap());
    let tend_n = NaiveDate::parse_from_str(&tend, "%Y-%m-%d").unwrap_or(NaiveDate::from_ymd_opt(2026,12,31).unwrap());

    let class_label: String = conn.query_row(
        "SELECT c.label FROM class c JOIN enrolment e ON e.class_id = c.id
         WHERE e.learner_id = ?1 AND (e.to_date IS NULL OR e.to_date = '') LIMIT 1",
        [learner_id], |r| r.get(0)
    ).unwrap_or_else(|_| "".into());

    let (teacher_comment, principal_comment): (Option<String>, Option<String>) = conn.query_row(
        "SELECT teacher_comment, principal_comment FROM report_comment WHERE learner_id = ?1 AND term_id = ?2",
        params![learner_id, term_id], |r| Ok((r.get(0)?, r.get(1)?))
    ).optional().map_err(|e| e.to_string())?.unwrap_or((None, None));

    let assessments = list_assessments_inner(&*conn, Some(term_id), None)?;
    let mut subject_asses: HashMap<i64, Vec<AssessmentDto>> = HashMap::new();
    for a in &assessments {
        subject_asses.entry(a.subject_id).or_default().push(a.clone());
    }
    let marks_rows: Vec<(i64, i64, i64)> = conn.prepare("SELECT assessment_id, learner_id, mark FROM mark")
        .map_err(|e| e.to_string())?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .map_err(|e| e.to_string())?.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())?;
    let mut marks_map: HashMap<(i64, i64), i64> = HashMap::new();
    for (aid, lid, m) in &marks_rows { marks_map.insert((*aid, *lid), *m); }
    let bands = list_grade_bands_inner(&*conn)?;

    let class_id: Option<i64> = conn.query_row(
        "SELECT class_id FROM enrolment WHERE learner_id = ?1 AND (to_date IS NULL OR to_date = '') LIMIT 1", [learner_id], OptionalExtension::optional
    ).map_err(|e| e.to_string())?;
    let class_id = class_id.unwrap_or(0);

    let (subject_marks, term_avg, band) = learner_subject_avg(&*conn, learner_id, term_id, class_id, &marks_map, &subject_asses, &bands);

    let (taken, absent): (i64, i64) = conn.query_row(
        "SELECT COUNT(r.id), COALESCE(SUM(CASE WHEN m.mark IN ('A','E') THEN 1 ELSE 0 END), 0)
         FROM register r
         LEFT JOIN attendance_mark m ON m.register_id = r.id AND m.learner_id = ?1
         WHERE r.class_id = ?2 AND r.date >= ?3 AND r.date <= ?4",
        params![learner_id, class_id, tstart_n.format("%Y-%m-%d").to_string(), tend_n.format("%Y-%m-%d").to_string()],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
    ).unwrap_or((0, 0));
    let attendance_pct = if taken > 0 { Some((taken - absent) as f64 / taken as f64) } else { None };

    let billed: i64 = conn.query_row(
        "SELECT COALESCE(g.tuition_minor + g.books_activities_minor, 0)
         FROM enrolment e JOIN class c ON c.id = e.class_id JOIN grade g ON g.id = c.grade_id
         WHERE e.learner_id = ?1 AND (e.to_date IS NULL OR e.to_date = '') LIMIT 1",
        [learner_id], |r| r.get(0)
    ).unwrap_or(0);
    let opt_billed: i64 = conn.query_row(
        "SELECT COALESCE(SUM(of_fee.amount_minor), 0)
         FROM learner_optional_fee lof JOIN optional_fee of_fee ON of_fee.id = lof.optional_fee_id
         WHERE lof.learner_id = ?1", [learner_id], |r| r.get(0)
    ).unwrap_or(0);
    let billed_minor = billed + opt_billed;
    let paid: i64 = conn.query_row(
        "SELECT COALESCE(SUM(p.amount_minor), 0) FROM payment p
         WHERE p.learner_id = ?1 AND p.term_id = ?2 AND p.voided = 0",
        params![learner_id, term_id], |r| r.get(0)
    ).unwrap_or(0);
    let balance_minor = billed_minor - paid;

    let position = if class_id != 0 {
        let gb = gradebook_grid(term_id, class_id, db.clone())?;
        gb.learners.iter().find(|l| l.learner_id == learner_id).and_then(|l| l.position)
    } else { None };

    Ok(ReportCardDataDto {
        learner, class_label, term_name, teacher_comment, principal_comment,
        subject_marks, term_average: term_avg, change: None, position,
        band, attendance_pct, attendance_taken: taken,
        billed_minor, paid_minor: paid, balance_minor,
    })
}

#[tauri::command]
pub fn generate_report_card_pdf(req: ReportCardPdfRequest, db: State<'_, Db>) -> Result<ReportCardPdfResponse, String> {
    let data = report_card_data(req.learner_id, req.term_id, db.clone())?;

    use printpdf::*;
    let (doc, page1, layer1) = PdfDocument::new("Report Card", Mm(210.0), Mm(297.0), "Layer 1");
    let current_layer = doc.get_page(page1).get_layer(layer1);
    let font = doc.add_builtin_font(BuiltinFont::HelveticaBold).map_err(|e| e.to_string())?;
    let font_reg = doc.add_builtin_font(BuiltinFont::Helvetica).map_err(|e| e.to_string())?;

    let title = format!("{} - Report Card", data.term_name);
    current_layer.use_text(&title, 24, Mm(20.0), Mm(260.0), &font);
    let name = format!("{} {}", data.learner.first_name, data.learner.last_name);
    current_layer.use_text(&name, 16, Mm(20.0), Mm(245.0), &font_reg);
    let class_line = format!("Class: {}   Term average: {}", data.class_label, data.term_average.map_or("—".into(), |a| a.to_string()));
    current_layer.use_text(&class_line, 12, Mm(20.0), Mm(230.0), &font_reg);
    let pos_line = format!("Position: {}   Band: {}", data.position.map_or("—".into(), |p| p.to_string()), data.band);
    current_layer.use_text(&pos_line, 12, Mm(20.0), Mm(218.0), &font_reg);

    let mut y = Mm(200.0);
    current_layer.use_text("Subject", 12, Mm(20.0), y, &font);
    current_layer.use_text("Mark", 12, Mm(120.0), y, &font);
    current_layer.use_text("Band", 12, Mm(160.0), y, &font);
    y += Mm(10.0);
    for sm in &data.subject_marks {
        current_layer.use_text(&sm.subject_name, 12, Mm(20.0), y, &font_reg);
        current_layer.use_text(&sm.mark.to_string(), 12, Mm(120.0), y, &font_reg);
        current_layer.use_text(&sm.band, 12, Mm(160.0), y, &font_reg);
        y += Mm(8.0);
    }
    if let Some(tc) = &data.teacher_comment {
        current_layer.use_text(&format!("Teacher: {}", tc), 10, Mm(20.0), y + Mm(5.0), &font_reg);
    }
    if let Some(pc) = &data.principal_comment {
        current_layer.use_text(&format!("Principal: {}", pc), 10, Mm(20.0), y + Mm(15.0), &font_reg);
    }

    let out_dir = crate::db::default_data_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
    let path = out_dir.join(format!("report_card_{}_{}.pdf", req.learner_id, req.term_id));
    let file = std::fs::File::create(&path).map_err(|e| e.to_string())?;
    doc.save(file).map_err(|e| e.to_string())?;

    Ok(ReportCardPdfResponse { ok: true, path: Some(path.to_string_lossy().to_string()), error: None })
}

// ============================================================================
// Phase 5: Fees, receipts, payment plans
// ============================================================================

#[tauri::command]
pub fn list_pay_methods(db: State<'_, Db>) -> Result<Vec<PayMethodDto>, String> {
    let conn = db.conn_lock();
    let mut stmt = conn.prepare("SELECT id, name FROM pay_method ORDER BY name").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok(PayMethodDto { id: r.get(0)?, name: r.get(1)? })).map_err(|e| e.to_string())?;
    rows.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn upsert_pay_method(req: UpsertPayMethodRequest, db: State<'_, Db>, session: State<'_, Session>) -> Result<UpsertResponse, String> {
    let _admin = require_admin(session.clone(), db.clone())?;
    let conn = db.conn_lock();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    match req.id {
        Some(id) => {
            tx.execute("UPDATE pay_method SET name=?1 WHERE id=?2", params![req.name, id]).map_err(|e| e.to_string())?;
            audit(&tx, "pay_method", &id.to_string(), "UPDATE", session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(UpsertResponse { id, ok: true, error: None })
        }
        None => {
            tx.execute("INSERT INTO pay_method(name) VALUES(?1)", params![req.name]).map_err(|e| e.to_string())?;
            let id: i64 = tx.last_insert_rowid();
            audit(&tx, "pay_method", &id.to_string(), "INSERT", session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(UpsertResponse { id, ok: true, error: None })
        }
    }
}

fn next_receipt_inner(conn: &rusqlite::Connection, year: i32) -> Result<String, String> {
    let prefix = format!("R-{}-", year);
    let rows: Vec<String> = conn.prepare("SELECT receipt_no FROM payment")
        .map_err(|e| e.to_string())?
        .query_map([], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())?
        .collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())?;
    let mut hi = 0i64;
    for r in &rows {
        if let Some(rest) = r.strip_prefix(&prefix) {
            if let Ok(n) = rest.parse::<i64>() {
                if n > hi { hi = n; }
            }
        }
    }
    Ok(format!("{}{:04}", prefix, hi + 1))
}

#[tauri::command]
pub fn next_receipt_no(db: State<'_, Db>) -> Result<NextReceiptResponse, String> {
    let conn = db.conn_lock();
    use chrono::NaiveDate;
    let today: String = conn.query_row("SELECT value FROM setting WHERE key = 'app_today'", [], |r| r.get::<_, String>(0))
        .optional().map_err(|e| e.to_string())?
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(2026, 11, 4).unwrap().format("%Y-%m-%d").to_string());
    let year: i32 = today[..4].parse().unwrap_or(2026);
    let receipt = next_receipt_inner(&*conn, year)?;
    Ok(NextReceiptResponse { receipt_no: receipt })
}

#[tauri::command]
pub fn list_payments(class_id: Option<i64>, term_id: Option<i64>, learner_id: Option<i64>,
                     db: State<'_, Db>) -> Result<Vec<PaymentDto>, String> {
    let conn = db.conn_lock();
    let mut sql = String::from(
        "SELECT p.id, p.receipt_no, p.learner_id, l.first_name || ' ' || l.last_name,
                p.term_id, t.name, p.date, p.amount_minor, p.method_id,
                pm.name, p.reference, p.paid_by, p.note,
                p.voided, p.void_reason, p.voided_at
         FROM payment p
         JOIN learner l ON l.id = p.learner_id
         JOIN term t ON t.id = p.term_id
         LEFT JOIN pay_method pm ON pm.id = p.method_id
         WHERE 1=1"
    );
    if let Some(cid) = class_id {
        sql.push_str(&format!(" AND l.id IN (SELECT learner_id FROM enrolment WHERE class_id = {})", cid));
    }
    if let Some(tid) = term_id {
        sql.push_str(&format!(" AND p.term_id = {}", tid));
    }
    if let Some(lid) = learner_id {
        sql.push_str(&format!(" AND p.learner_id = {}", lid));
    }
    sql.push_str(" ORDER BY p.date DESC, p.receipt_no");
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok(PaymentDto {
        id: r.get(0)?, receipt_no: r.get(1)?, learner_id: r.get(2)?, learner_name: r.get(3)?,
        term_id: r.get(4)?, term_name: r.get(5)?, date: r.get(6)?, amount_minor: r.get(7)?,
        method_id: r.get(8)?, method_name: r.get(9)?, reference: r.get(10)?, paid_by: r.get(11)?,
        note: r.get(12)?, voided: r.get::<_, i64>(13)? != 0, void_reason: r.get(14)?,
        voided_at: r.get(15)?,
    })).map_err(|e| e.to_string())?;
    rows.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn record_payment(req: RecordPaymentRequest, db: State<'_, Db>, session: State<'_, Session>) -> Result<UpsertResponse, String> {
    let _admin = require_admin(session.clone(), db.clone())?;
    let conn = db.conn_lock();
    let tx = conn.transaction().map_err(|e| e.to_string())?;

    // Validate: warn if payment exceeds balance for learner+term
    let balance: i64 = tx.query_row(
        "SELECT COALESCE(g.tuition_minor + g.books_activities_minor, 0)
          + COALESCE((SELECT SUM(of_fee.amount_minor) FROM learner_optional_fee lof
                       JOIN optional_fee of_fee ON of_fee.id = lof.optional_fee_id
                       WHERE lof.learner_id = ?1), 0)
          - COALESCE((SELECT SUM(p.amount_minor) FROM payment p
                       WHERE p.learner_id = ?1 AND p.term_id = ?2 AND p.voided = 0), 0)",
        params![req.learner_id, req.term_id],
        |r| r.get(0)
    ).unwrap_or(0);

    let receipt_no = match req.receipt_no {
        Some(ref rn) if !rn.is_empty() => rn.clone(),
        _ => {
            use chrono::NaiveDate;
            let d = NaiveDate::parse_from_str(&req.date, "%Y-%m-%d").unwrap_or(NaiveDate::from_ymd_opt(2026, 11, 4).unwrap());
            let year: i32 = d.year();
            next_receipt_inner(&*tx, year)?
        }
    };

    // Check duplicate receipt
    let dup: Option<i64> = tx.query_row("SELECT id FROM payment WHERE receipt_no = ?1", [&receipt_no], OptionalExtension::optional).map_err(|e| e.to_string())?;
    if dup.is_some() {
        tx.commit().map_err(|e| e.to_string())?;
        return Err(format!("Receipt number {} already exists", receipt_no));
    }

    // Warn if payment exceeds balance (non-fatal, still recorded)
    if req.amount_minor > balance && balance >= 0 {
        // Just a warning - recorded anyway per business rule
    }

    tx.execute(
        "INSERT INTO payment(receipt_no, learner_id, term_id, date, amount_minor, method_id, reference, paid_by, note)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![receipt_no, req.learner_id, req.term_id, req.date, req.amount_minor,
                req.method_id, req.reference, req.paid_by, req.note],
    ).map_err(|e| e.to_string())?;
    let id: i64 = tx.last_insert_rowid();

    audit(&tx, "payment", &id.to_string(), "INSERT", session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(UpsertResponse { id, ok: true, error: None })
}

#[tauri::command]
pub fn void_payment(req: VoidPaymentRequest, db: State<'_, Db>, session: State<'_, Session>) -> Result<UpsertResponse, String> {
    let _admin = require_admin(session.clone(), db.clone())?;
    let conn = db.conn_lock();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute("UPDATE payment SET voided = 1, void_reason = ?1, voided_at = datetime('now') WHERE id = ?2",
        params![req.reason, req.id]).map_err(|e| e.to_string())?;
    audit(&tx, "payment", &req.id.to_string(), "VOID", session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(UpsertResponse { id: req.id, ok: true, error: None })
}

#[tauri::command]
pub fn list_payment_plans(learner_id: Option<i64>, term_id: Option<i64>,
                          db: State<'_, Db>) -> Result<Vec<PaymentPlanDto>, String> {
    let conn = db.conn_lock();
    let mut sql = String::from(
        "SELECT pp.id, pp.learner_id, l.first_name || ' ' || l.last_name,
                pp.term_id, t.name, pp.agreed_on, pp.instalment_minor, pp.next_due, pp.note
         FROM payment_plan pp
         JOIN learner l ON l.id = pp.learner_id
         JOIN term t ON t.id = pp.term_id
         WHERE 1=1"
    );
    if let Some(lid) = learner_id { sql.push_str(&format!(" AND pp.learner_id = {}", lid)); }
    if let Some(tid) = term_id { sql.push_str(&format!(" AND pp.term_id = {}", tid)); }
    sql.push_str(" ORDER BY pp.next_due");
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok(PaymentPlanDto {
        id: r.get(0)?, learner_id: r.get(1)?, learner_name: r.get(2)?,
        term_id: r.get(3)?, term_name: r.get(4)?, agreed_on: r.get(5)?,
        instalment_minor: r.get(6)?, next_due: r.get(7)?, note: r.get(8)?,
    })).map_err(|e| e.to_string())?;
    rows.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn upsert_payment_plan(req: UpsertPaymentPlanRequest, db: State<'_, Db>, session: State<'_, Session>) -> Result<UpsertResponse, String> {
    let _admin = require_admin(session.clone(), db.clone())?;
    let conn = db.conn_lock();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    match req.id {
        Some(id) => {
            tx.execute("UPDATE payment_plan SET learner_id=?1, term_id=?2, agreed_on=?3, instalment_minor=?4, next_due=?5, note=?6 WHERE id=?7",
                params![req.learner_id, req.term_id, req.agreed_on, req.instalment_minor, req.next_due, req.note, id]).map_err(|e| e.to_string())?;
            audit(&tx, "payment_plan", &id.to_string(), "UPDATE", session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(UpsertResponse { id, ok: true, error: None })
        }
        None => {
            tx.execute("INSERT INTO payment_plan(learner_id, term_id, agreed_on, instalment_minor, next_due, note) VALUES(?1,?2,?3,?4,?5,?6)",
                params![req.learner_id, req.term_id, req.agreed_on, req.instalment_minor, req.next_due, req.note]).map_err(|e| e.to_string())?;
            let id: i64 = tx.last_insert_rowid();
            audit(&tx, "payment_plan", &id.to_string(), "INSERT", session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(UpsertResponse { id, ok: true, error: None })
        }
    }
}

#[tauri::command]
pub fn fees_overview(term_id: Option<i64>, class_id: Option<i64>,
                     db: State<'_, Db>) -> Result<FeesOverviewDto, String> {
    let conn = db.conn_lock();
    let today: String = conn.query_row("SELECT value FROM setting WHERE key = 'app_today'", [], |r| r.get::<_, String>(0))
        .optional().map_err(|e| e.to_string())?
        .unwrap_or_else(|| chrono::NaiveDate::from_ymd_opt(2026, 11, 4).unwrap().format("%Y-%m-%d").to_string());
    let term_name: Option<String> = conn.query_row("SELECT value FROM setting WHERE key = 'current_term'", [], OptionalExtension::optional).map_err(|e| e.to_string())?;
    let term_id = term_id.or_else(|| term_name.as_ref().and_then(|t| {
        conn.query_row("SELECT id FROM term WHERE name = ?1", [t], |r| r.get(0)).ok()
    }).flatten());

    let mut billed = 0i64;
    let mut paid = 0i64;
    let mut overdue_learners = 0i64;
    let mut overdue_amount = 0i64;

    let learners: Vec<(i64, i64)> = conn.prepare(
        "SELECT l.id, c.id FROM learner l
         JOIN enrolment e ON e.learner_id = l.id
         JOIN class c ON c.id = e.class_id
         WHERE l.archived = 0 AND l.status = 'Active'
           AND (e.to_date IS NULL OR e.to_date = '')"
    ).map_err(|e| e.to_string())?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|e| e.to_string())?.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())?;

    let term_filter = match term_id {
        Some(tid) => format!(" AND p.term_id = {}", tid),
        None => String::new(),
    };

    for (lid, _cid) in &learners {
        let b: i64 = conn.query_row(
            format!("SELECT COALESCE(g.tuition_minor + g.books_activities_minor, 0)
              + COALESCE((SELECT SUM(of_fee.amount_minor) FROM learner_optional_fee lof
                           JOIN optional_fee of_fee ON of_fee.id = lof.optional_fee_id
                           WHERE lof.learner_id = ?1), 0)", term_filter.as_str()),
            params![lid], |r| r.get(0)
        ).unwrap_or(0);
        let p: i64 = conn.query_row(
            format!("SELECT COALESCE(SUM(p.amount_minor), 0) FROM payment p
              WHERE p.learner_id = ?1 AND p.voided = 0{}", term_filter),
            params![lid], |r| r.get(0)
        ).unwrap_or(0);
        let bal = b - p;
        billed += b;
        paid += p;

        // overdue check: balance > 0, today > fees_due, no plan with next_due >= today
        if bal > 0 {
            let dues_due: Option<String> = conn.query_row(
                "SELECT t.fees_due FROM term t WHERE t.id = (SELECT term_id FROM payment_plan WHERE learner_id = ?1 LIMIT 1) LIMIT 1",
                // simpler: check any active plan for learner in current term
                // We'll check plans for the term
                params![lid],
                |r| r.get(0)
            ).optional().map_err(|e| e.to_string())?.flatten();
            let _ = dues_due;
            let has_plan: bool = conn.query_row(
                format!("SELECT COUNT(*) > 0 FROM payment_plan pp WHERE pp.learner_id = ?1{}", term_filter),
                params![lid], |r| r.get::<_, i64>(0) > 0
            ).unwrap_or(false);
            if !has_plan {
                overdue_learners += 1;
                overdue_amount += bal;
            }
        }
    }

    Ok(FeesOverviewDto {
        billed_minor: billed,
        paid_minor: paid,
        balance_minor: billed - paid,
        overdue_learners,
        overdue_amount_minor: overdue_amount,
    })
}

#[tauri::command]
pub fn fee_summary(term_id: Option<i64>, class_id: Option<i64>,
                   db: State<'_, Db>) -> Result<Vec<FeeSummaryDto>, String> {
    let conn = db.conn_lock();
    let today: String = conn.query_row("SELECT value FROM setting WHERE key = 'app_today'", [], |r| r.get::<_, String>(0))
        .optional().map_err(|e| e.to_string())?
        .unwrap_or_else(|| chrono::NaiveDate::from_ymd_opt(2026, 11, 4).unwrap().format("%Y-%m-%d").to_string());
    let term_name: Option<String> = conn.query_row("SELECT value FROM setting WHERE key = 'current_term'", [], OptionalExtension::optional).map_err(|e| e.to_string())?;
    let tid = term_id.or_else(|| term_name.as_ref().and_then(|t| {
        conn.query_row("SELECT id FROM term WHERE name = ?1", [t], |r| r.get(0)).ok()
    }).flatten());
    let term_filter = match tid {
        Some(t) => format!(" AND p.term_id = {}", t),
        None => String::new(),
    };
    let class_filter = match class_id {
        Some(c) => format!(" AND c.id = {}", c),
        None => String::new(),
    };

    let rows: Vec<(i64, String, String, String, i64, i64)> = conn.prepare(&format!(
        "SELECT l.id, l.learner_no, l.first_name, l.last_name, c.label,
                COALESCE(g.tuition_minor + g.books_activities_minor, 0)
                + COALESCE((SELECT SUM(of_fee.amount_minor) FROM learner_optional_fee lof
                             JOIN optional_fee of_fee ON of_fee.id = lof.optional_fee_id
                             WHERE lof.learner_id = l.id), 0),
                COALESCE((SELECT SUM(p.amount_minor) FROM payment p
                          WHERE p.learner_id = l.id AND p.voided = 0{}), 0)",
        term_filter
    ), []).map_err(|e| e.to_string())?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)))
        .map_err(|e| e.to_string())?
        .collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())?;

    let mut out: Vec<FeeSummaryDto> = Vec::new();
    for (lid, lno, first, last, cls, billed, paid) in &rows {
        let balance = billed - paid;
        let overdue = balance > 0;
        let has_plan = conn.query_row(
            format!("SELECT COUNT(*) > 0 FROM payment_plan pp WHERE pp.learner_id = ?1{}", term_filter),
            params![lid], |r| r.get::<_, i64>(0) > 0
        ).unwrap_or(false);
        let plan_next: Option<String> = if has_plan {
            conn.query_row(
                format!("SELECT MIN(pp.next_due) FROM payment_plan pp WHERE pp.learner_id = ?1{}", term_filter),
                params![lid], |r| r.get(0)
            ).optional().map_err(|e| e.to_string())?.flatten()
        } else { None };
        out.push(FeeSummaryDto {
            learner_id: *lid, learner_no: lno.clone(), first_name: first.clone(), last_name: last.clone(),
            class_label: cls.clone(), billed_minor: *billed, paid_minor: *paid,
            balance_minor: balance, overdue, has_plan, plan_next_due: plan_next,
        });
    }
    out.sort_by(|a, b| b.balance_minor.cmp(&a.balance_minor));
    Ok(out)
}

#[tauri::command]
pub fn receipts_today(db: State<'_, Db>) -> Result<Vec<ReceiptTodayDto>, String> {
    let conn = db.conn_lock();
    let today: String = conn.query_row("SELECT value FROM setting WHERE key = 'app_today'", [], |r| r.get::<_, String>(0))
        .optional().map_err(|e| e.to_string())?
        .unwrap_or_else(|| chrono::NaiveDate::from_ymd_opt(2026, 11, 4).unwrap().format("%Y-%m-%d").to_string());
    let mut stmt = conn.prepare(
        "SELECT p.receipt_no, l.first_name || ' ' || l.last_name, p.amount_minor, p.date
         FROM payment p JOIN learner l ON l.id = p.learner_id
         WHERE p.date = ?1 AND p.voided = 0 ORDER BY p.receipt_no"
    ).map_err(|e| e.to_string())?;
    let rows = stmt.query_map([&today], |r| Ok(ReceiptTodayDto {
        receipt_no: r.get(0)?, learner_name: r.get(1)?, amount_minor: r.get(2)?, date: r.get(3)?,
    })).map_err(|e| e.to_string())?;
    rows.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())
}

// ============================================================================
// Phase 6: Dashboard
// ============================================================================

#[tauri::command]
pub fn dashboard_overview(term_id: Option<i64>, db: State<'_, Db>) -> Result<DashboardDto, String> {
    let conn = db.conn_lock();
    use chrono::{Datelike, NaiveDate, Weekday};

    let today: String = conn.query_row("SELECT value FROM setting WHERE key = 'app_today'", [], |r| r.get::<_, String>(0))
        .optional().map_err(|e| e.to_string())?
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(2026, 11, 4).unwrap().format("%Y-%m-%d").to_string());
    let term_name: Option<String> = conn.query_row("SELECT value FROM setting WHERE key = 'current_term'", [], OptionalExtension::optional).map_err(|e| e.to_string())?;
    let tid = term_id.or_else(|| term_name.as_ref().and_then(|t| {
        conn.query_row("SELECT id FROM term WHERE name = ?1", [t], |r| r.get(0)).ok()
    }).flatten());
    let term_filter = match tid {
        Some(t) => format!(" AND t.id = {}", t),
        None => String::new(),
    };

    let d = NaiveDate::parse_from_str(&today, "%Y-%m-%d").unwrap_or(NaiveDate::from_ymd_opt(2026, 11, 4).unwrap());

    let learners: i64 = conn.query_row("SELECT COUNT(*) FROM learner WHERE archived = 0 AND status = 'Active'", [], |r| r.get(0)).unwrap_or(0);
    let classes: i64 = conn.query_row("SELECT COUNT(*) FROM class", [], |r| r.get(0)).unwrap_or(0);
    let teachers: i64 = conn.query_row("SELECT COUNT(*) FROM teacher", [], |r| r.get(0)).unwrap_or(0);

    let (reg_taken, reg_expected, pres_today, enr_today): (i64, i64, i64, i64) = conn.query_row(
        &format!(
            "SELECT
               COUNT(DISTINCT r.class_id),
               (SELECT COUNT(*) FROM class c WHERE 1=1{}),
               COALESCE(SUM(r.present_count), 0),
               COALESCE(SUM(r.enrolled_count), 0)
             FROM register r WHERE r.date = ?1{}",
            term_filter
        ),
        params![&today],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?))
    ).unwrap_or((0, 0, 0, 0));

    let fe = fees_overview_inner(&*conn, tid, None)?;

    let risk_att: f64 = conn.query_row("SELECT value FROM setting WHERE key='risk_attendance'", [], |r| r.get::<_, f64>(0))
        .unwrap_or(0.9);
    let risk_att = if risk_att > 1.0 { risk_att / 100.0 } else { risk_att };

    let tstart: Option<String> = conn.query_row("SELECT start_date FROM term WHERE id = ?1", [tid.unwrap_or(0)], |r| r.get(0)).optional().map_err(|e| e.to_string())?.flatten();
    let tend: Option<String> = conn.query_row("SELECT end_date FROM term WHERE id = ?1", [tid.unwrap_or(0)], |r| r.get(0)).optional().map_err(|e| e.to_string())?.flatten();
    let tstart_n = tstart.as_ref().and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()).unwrap_or(d);
    let today_n = d;

    let learners_all: Vec<(i64, String, String, i64)> = conn.prepare(
        "SELECT l.id, l.first_name, l.last_name, c.id FROM learner l
         JOIN enrolment e ON e.learner_id = l.id
         JOIN class c ON c.id = e.class_id
         WHERE l.archived = 0 AND l.status = 'Active' AND (e.to_date IS NULL OR e.to_date = '')"
    ).map_err(|e| e.to_string())?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .map_err(|e| e.to_string())?.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())?;

    let mut at_risk = 0i64;
    let mut watch_list = 0i64;
    for (lid, _f, _l, cid) in &learners_all {
        let taken_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM register r WHERE r.class_id = ?1 AND r.date >= ?2 AND r.date <= ?3",
            params![cid, tstart_n.format("%Y-%m-%d").to_string(), today_n.format("%Y-%m-%d").to_string()],
            |r| r.get(0)
        ).unwrap_or(0);
        if taken_count == 0 { continue; }
        let absent_count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM attendance_mark m
             JOIN register r ON r.id = m.register_id
             WHERE m.learner_id = ?1 AND r.class_id = ?2 AND r.date >= ?3 AND r.date <= ?4
             AND m.mark IN ('A','E')",
            params![lid, cid, tstart_n.format("%Y-%m-%d").to_string(), today_n.format("%Y-%m-%d").to_string()],
            |r| r.get(0)
        ).unwrap_or(0);
        let pct = (taken_count - absent_count) as f64 / taken_count as f64;
        if pct < risk_att - 0.0000001 {
            at_risk += 1;
        } else {
            watch_list += 1;
        }
    }

    let kpi = DashboardKpiDto {
        learners, classes, teachers,
        registers_taken_today: reg_taken,
        registers_expected_today: reg_expected,
        present_today: pres_today,
        enrolled_today: enr_today,
        billed_minor: fe.billed_minor,
        paid_minor: fe.paid_minor,
        balance_minor: fe.balance_minor,
        overdue_learners: fe.overdue_learners,
        at_risk,
        watch_list,
    };

    let mut heatmap: Vec<HeatmapCellDto> = Vec::new();
    let classes_rows: Vec<(i64, String)> = conn.prepare("SELECT id, label FROM class ORDER BY label")
        .map_err(|e| e.to_string())?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|e| e.to_string())?.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())?;
    let mut cursor = tstart_n;
    while cursor <= today_n {
        let wd = cursor.weekday();
        let is_wd = matches!(wd, Weekday::Mon | Weekday::Tue | Weekday::Wed | Weekday::Thu | Weekday::Fri);
        let h: Option<String> = conn.query_row("SELECT 1 FROM holiday WHERE date = ?1", [cursor.format("%Y-%m-%d").to_string()], OptionalExtension::optional).ok().flatten();
        if is_wd && h.is_none() {
            let ds = cursor.format("%Y-%m-%d").to_string();
            for (cid, clabel) in &classes_rows {
                let taken: bool = conn.query_row("SELECT COUNT(*) > 0 FROM register r WHERE r.class_id = ?1 AND r.date = ?2", params![cid, &ds], |r| r.get::<_, i64>(0) > 0).unwrap_or(false);
                let (p, e): (i64, i64) = conn.query_row(
                    "SELECT COALESCE(SUM(r.present_count), 0), COALESCE(SUM(r.enrolled_count), 0) FROM register r WHERE r.class_id = ?1 AND r.date = ?2",
                    params![cid, &ds], |r| Ok((r.get(0)?, r.get(1)?))
                ).unwrap_or((0, 0));
                heatmap.push(HeatmapCellDto { class_label: clabel.clone(), date: ds.clone(), taken, present: p, enrolled: e });
            }
        }
        cursor = cursor.succ_opt().unwrap_or(cursor);
    }

    let leaderboard: Vec<GradebookLearnerDto> = if let Some(tid) = tid {
        let gb = gradebook_grid_inner(&*conn, tid, classes_rows.first().map(|(c,_)| *c).unwrap_or(0))?;
        gb.learners.iter().take(10).cloned().collect()
    } else { Vec::new() };

    let mut weekly: Vec<WeeklyAttendanceDto> = Vec::new();
    let mut wk_cursor = tstart_n;
    let mut wk = 1i64;
    while wk_cursor <= today_n && wk <= 14 {
        let wk_start = wk_cursor;
        let wk_end = wk_cursor.succ_opt().unwrap_or(wk_cursor).checked_add_days(chrono::Days::new(6)).unwrap_or(wk_cursor);
        let (taken_wk, present_wk): (i64, i64) = conn.query_row(
            "SELECT COUNT(r.id), COALESCE(SUM(r.present_count), 0)
             FROM register r WHERE r.date >= ?1 AND r.date <= ?2",
            params![wk_start.format("%Y-%m-%d").to_string(), wk_end.format("%Y-%m-%d").to_string()],
            |r| Ok((r.get(0)?, r.get(1)?))
        ).unwrap_or((0, 0));
        let pct = if taken_wk > 0 { present_wk as f64 / taken_wk as f64 * 100.0 } else { 0.0 };
        weekly.push(WeeklyAttendanceDto { week: format!("W{}", wk), pct });
        wk_cursor = wk_cursor.checked_add_days(chrono::Days::new(7)).unwrap_or(wk_cursor);
        wk += 1;
    }

    let mut grade_spread: Vec<GradeSpreadDto> = Vec::new();
    let bands = list_grade_bands_inner(&*conn)?;
    let mut band_counts: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
    if let Some(tid) = tid {
        let gb = gradebook_grid_inner(&*conn, tid, classes_rows.first().map(|(c,_)| *c).unwrap_or(0))?;
        for l in &gb.learners {
            *band_counts.entry(l.band.clone()).or_insert(0) += 1;
        }
    }
    for b in &bands {
        grade_spread.push(GradeSpreadDto { band: b.grade.clone(), count: band_counts.get(&b.grade).copied().unwrap_or(0) });
    }

    let mut biggest_movers: Vec<MoverDto> = Vec::new();
    if let Some(tid) = tid {
        let gb = gradebook_grid_inner(&*conn, tid, classes_rows.first().map(|(c,_)| *c).unwrap_or(0))?;
        for l in &gb.learners {
            if let Some(change) = l.change {
                biggest_movers.push(MoverDto {
                    learner_id: l.learner_id,
                    first_name: l.first_name.clone(),
                    last_name: l.last_name.clone(),
                    class_label: gb.class_label.clone(),
                    prev_avg: None,
                    curr_avg: l.term_average,
                    change: Some(change),
                });
            }
        }
        biggest_movers.sort_by(|a, b| b.change.unwrap_or(0.0).partial_cmp(&a.change.unwrap_or(0.0)).unwrap_or(std::cmp::Ordering::Equal));
        biggest_movers.truncate(10);
    }

    Ok(DashboardDto { kpi, heatmap, leaderboard, weekly, grade_spread, biggest_movers })
}

// ============================================================================
// Phase 6: Communications
// ============================================================================

#[tauri::command]
pub fn list_email_templates(db: State<'_, Db>) -> Result<Vec<EmailTemplateDto>, String> {
    let conn = db.conn_lock();
    let mut stmt = conn.prepare("SELECT id, kind, subject, body FROM email_template ORDER BY kind").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok(EmailTemplateDto {
        id: r.get(0)?, kind: r.get(1)?, subject: r.get(2)?, body: r.get(3)?,
    })).map_err(|e| e.to_string())?;
    rows.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn upsert_email_template(req: UpsertEmailTemplateRequest, db: State<'_, Db>, session: State<'_, Session>) -> Result<UpsertResponse, String> {
    let _admin = require_admin(session.clone(), db.clone())?;
    let conn = db.conn_lock();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    match req.id {
        Some(id) => {
            tx.execute("UPDATE email_template SET kind=?1, subject=?2, body=?3 WHERE id=?4",
                params![req.kind, req.subject, req.body, id]).map_err(|e| e.to_string())?;
            audit(&tx, "email_template", &id.to_string(), "UPDATE", session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(UpsertResponse { id, ok: true, error: None })
        }
        None => {
            tx.execute("INSERT INTO email_template(kind, subject, body) VALUES(?1,?2,?3)",
                params![req.kind, req.subject, req.body]).map_err(|e| e.to_string())?;
            let id: i64 = tx.last_insert_rowid();
            audit(&tx, "email_template", &id.to_string(), "INSERT", session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
            tx.commit().map_err(|e| e.to_string())?;
            Ok(UpsertResponse { id, ok: true, error: None })
        }
    }
}

#[tauri::command]
pub fn list_email_outbox(db: State<'_, Db>) -> Result<Vec<EmailOutboxDto>, String> {
    let conn = db.conn_lock();
    let mut stmt = conn.prepare("SELECT id, template_kind, to_address, subject, body, status, sent_at, error, attempts FROM email_outbox ORDER BY id DESC").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok(EmailOutboxDto {
        id: r.get(0)?, template_kind: r.get(1)?, to_address: r.get(2)?, subject: r.get(3)?,
        body: r.get(4)?, status: r.get(5)?, sent_at: r.get(6)?, error: r.get(7)?, attempts: r.get(8)?,
    })).map_err(|e| e.to_string())?;
    rows.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())
}

fn render_tags(kind: &str, learner_id: i64, term_id: i64, conn: &rusqlite::Connection, today: &str) -> Result<(String, String), String> {
    let learner: LearnerDto = conn.query_row(
        "SELECT id, learner_no, first_name, last_name, dob, gender, status, enrolment_date, address, medical_note, photo_path, notes, archived
         FROM learner WHERE id = ?1", [learner_id],
        |r| Ok(LearnerDto {
            id: r.get(0)?, learner_no: r.get(1)?, first_name: r.get(2)?, last_name: r.get(3)?,
            dob: r.get(4)?, gender: r.get(5)?, status: r.get(6)?, enrolment_date: r.get(7)?,
            address: r.get(8)?, medical_note: r.get(9)?, photo_path: r.get(10)?, notes: r.get(11)?,
            archived: r.get::<_, i64>(12)? != 0,
        })).map_err(|e| e.to_string())?;

    let class_label: String = conn.query_row(
        "SELECT c.label FROM class c JOIN enrolment e ON e.class_id = c.id
         WHERE e.learner_id = ?1 AND (e.to_date IS NULL OR e.to_date = '') LIMIT 1",
        [learner_id], |r| r.get(0)
    ).unwrap_or_else(|_| "".into());

    let term: (String, String, String) = conn.query_row(
        "SELECT name, start_date, end_date FROM term WHERE id = ?1", [term_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))
    ).map_err(|e| e.to_string())?;
    let (term_name, _ts, due) = term;

    let (billed, paid): (i64, i64) = conn.query_row(
        "SELECT COALESCE(g.tuition_minor + g.books_activities_minor, 0),
                COALESCE(SUM(p.amount_minor), 0)
         FROM enrolment e
         JOIN class c ON c.id = e.class_id
         JOIN grade g ON g.id = c.grade_id
         LEFT JOIN payment p ON p.learner_id = ?1 AND p.term_id = ?2 AND p.voided = 0
         WHERE e.learner_id = ?1 AND (e.to_date IS NULL OR e.to_date = '')
         GROUP BY g.tuition_minor, g.books_activities_minor",
        params![learner_id, term_id], |r| Ok((r.get(0)?, r.get(1)?))
    ).unwrap_or((0, 0));
    let balance = billed - paid;

    let school_name: Option<String> = conn.query_row("SELECT value FROM setting WHERE key = 'school_name'", [], OptionalExtension::optional).map_err(|e| e.to_string())?.unwrap_or(None);
    let school_contact: Option<String> = conn.query_row("SELECT value FROM setting WHERE key = 'school_contact'", [], OptionalExtension::optional).map_err(|e| e.to_string())?.unwrap_or(None);

    let guardian: Option<String> = conn.query_row("SELECT name FROM guardian WHERE learner_id = ?1 LIMIT 1", [learner_id], |r| r.get(0)).optional().map_err(|e| e.to_string())?.flatten();

    let replace = |s: &str| {
        s.replace("{Guardian}", &guardian.clone().unwrap_or_default())
         .replace("{First}", &learner.first_name)
         .replace("{Last}", &learner.last_name)
         .replace("{Class}", &class_label)
         .replace("{Date}", today)
         .replace("{Term}", &term_name)
         .replace("{Balance}", &format!("{}", balance))
         .replace("{Overdue}", &if balance > 0 { format!("{}", balance) } else { "0".into() })
         .replace("{Due}", &due)
         .replace("{School}", &school_name.clone().unwrap_or_default())
         .replace("{Contact}", &school_contact.clone().unwrap_or_default())
    };

    let tmpl: (String, String) = conn.query_row(
        "SELECT subject, body FROM email_template WHERE kind = ?1", [kind],
        |r| Ok((r.get(0)?, r.get(1)?))
    ).map_err(|e| e.to_string())?;

    Ok((replace(&tmpl.0), replace(&tmpl.1)))
}

#[tauri::command]
pub fn render_template(req: RenderTemplateRequest, db: State<'_, Db>) -> Result<RenderTemplateResponse, String> {
    let conn = db.conn_lock();
    let today: String = conn.query_row("SELECT value FROM setting WHERE key = 'app_today'", [], |r| r.get::<_, String>(0))
        .optional().map_err(|e| e.to_string())?
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(2026, 11, 4).unwrap().format("%Y-%m-%d").to_string());
    let (subject, body) = render_tags(&req.kind, req.learner_id, req.term_id, &*conn, &today)?;
    Ok(RenderTemplateResponse { subject, body })
}

#[tauri::command]
pub fn send_email(req: SendEmailRequest, db: State<'_, Db>, session: State<'_, Session>) -> Result<SendEmailResponse, String> {
    let _admin = require_admin(session.clone(), db.clone())?;
    let conn = db.conn_lock();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute("UPDATE email_outbox SET status = 'sent', sent_at = datetime('now') WHERE id = ?1", [req.outbox_id]).map_err(|e| e.to_string())?;
    audit(&tx, "email_outbox", &req.outbox_id.to_string(), "UPDATE", session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(SendEmailResponse { ok: true, error: None })
}

fn fees_overview_inner(conn: &rusqlite::Connection, term_id: Option<i64>, class_id: Option<i64>) -> Result<FeesOverviewDto, String> {
    use chrono::NaiveDate;
    let today: String = conn.query_row("SELECT value FROM setting WHERE key = 'app_today'", [], |r| r.get::<_, String>(0))
        .optional().map_err(|e| e.to_string())?
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(2026, 11, 4).unwrap().format("%Y-%m-%d").to_string());

    let mut billed = 0i64;
    let mut paid = 0i64;
    let mut overdue_learners = 0i64;
    let mut overdue_amount = 0i64;

    let learners: Vec<(i64, i64)> = conn.prepare(
        "SELECT l.id, c.id FROM learner l
         JOIN enrolment e ON e.learner_id = l.id
         JOIN class c ON c.id = e.class_id
         WHERE l.archived = 0 AND l.status = 'Active'
           AND (e.to_date IS NULL OR e.to_date = '')"
    ).map_err(|e| e.to_string())?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|e| e.to_string())?.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())?;

    let term_filter = match term_id {
        Some(tid) => format!(" AND p.term_id = {}", tid),
        None => String::new(),
    };

    for (lid, _cid) in &learners {
        let b: i64 = conn.query_row(
            format!("SELECT COALESCE(g.tuition_minor + g.books_activities_minor, 0)
              + COALESCE((SELECT SUM(of_fee.amount_minor) FROM learner_optional_fee lof
                           JOIN optional_fee of_fee ON of_fee.id = lof.optional_fee_id
                           WHERE lof.learner_id = ?1), 0)", term_filter.as_str()),
            params![lid], |r| r.get(0)
        ).unwrap_or(0);
        let p: i64 = conn.query_row(
            format!("SELECT COALESCE(SUM(p.amount_minor), 0) FROM payment p
              WHERE p.learner_id = ?1 AND p.voided = 0{}", term_filter),
            params![lid], |r| r.get(0)
        ).unwrap_or(0);
        let bal = b - p;
        billed += b;
        paid += p;
        if bal > 0 {
            let has_plan: bool = conn.query_row(
                format!("SELECT COUNT(*) > 0 FROM payment_plan pp WHERE pp.learner_id = ?1{}", term_filter),
                params![lid], |r| r.get::<_, i64>(0) > 0
            ).unwrap_or(false);
            if !has_plan {
                overdue_learners += 1;
                overdue_amount += bal;
            }
        }
    }
    Ok(FeesOverviewDto { billed_minor: billed, paid_minor: paid, balance_minor: billed - paid, overdue_learners, overdue_amount_minor: overdue_amount })
}

fn gradebook_grid_inner(conn: &rusqlite::Connection, term_id: i64, class_id: i64) -> Result<GradebookResult, String> {
    use chrono::NaiveDate;
    let term: (String, String, String) = conn.query_row(
        "SELECT name, start_date, end_date FROM term WHERE id = ?1", [term_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))
    ).map_err(|e| e.to_string())?;
    let (term_name, tstart, tend) = term;
    let tstart_n = NaiveDate::parse_from_str(&tstart, "%Y-%m-%d").unwrap_or(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
    let tend_n = NaiveDate::parse_from_str(&tend, "%Y-%m-%d").unwrap_or(NaiveDate::from_ymd_opt(2026, 12, 31).unwrap());

    let assessments = list_assessments_inner(conn, Some(term_id), Some(class_id))?;
    let mut subject_asses: HashMap<i64, Vec<AssessmentDto>> = HashMap::new();
    for a in &assessments {
        subject_asses.entry(a.subject_id).or_default().push(a.clone());
    }

    let learners: Vec<(i64, String, String)> = conn.prepare(
        "SELECT l.id, l.learner_no, l.first_name || ' ' || l.last_name FROM learner l
         JOIN enrolment e ON e.learner_id = l.id
         WHERE e.class_id = ?1 AND l.archived = 0 AND l.status = 'Active'
           AND (e.to_date IS NULL OR e.to_date = '')
           AND e.from_date <= ?2
           AND (e.to_date IS NULL OR e.to_date >= ?3)
         ORDER BY l.last_name, l.first_name"
    ).map_err(|e| e.to_string())?.query_map([class_id, tstart_n.format("%Y-%m-%d").to_string(), tend_n.format("%Y-%m-%d").to_string()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .map_err(|e| e.to_string())?.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())?;

    let marks_rows: Vec<(i64, i64, i64)> = conn.prepare("SELECT assessment_id, learner_id, mark FROM mark")
        .map_err(|e| e.to_string())?.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .map_err(|e| e.to_string())?.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())?;
    let mut marks_map: HashMap<(i64, i64), i64> = HashMap::new();
    for (aid, lid, m) in &marks_rows { marks_map.insert((*aid, *lid), *m); }

    let bands = list_grade_bands_inner(conn)?;

    let mut learner_results: Vec<GradebookLearnerDto> = Vec::new();
    for (lid, lno, lname) in &learners {
        let (subject_marks, avg, band) = learner_subject_avg(conn, *lid, term_id, class_id, &marks_map, &subject_asses, &bands);
        learner_results.push(GradebookLearnerDto {
            learner_id: *lid, learner_no: lno.clone(),
            first_name: lname.split(' ').next().unwrap_or("").to_string(),
            last_name: lname.split(' ').last().unwrap_or("").to_string(),
            subject_marks,
            term_average: avg,
            change: None,
            position: None,
            band,
        });
    }
    learner_results.sort_by(|a, b| b.term_average.partial_cmp(&a.term_average).unwrap_or(std::cmp::Ordering::Equal));
    let mut pos = 0i64;
    let mut prev_avg: Option<f64> = None;
    for (i, lr) in learner_results.iter_mut().enumerate() {
        if prev_avg.is_none() || (lr.term_average.unwrap_or(0.0) - prev_avg.unwrap()).abs() > 0.0001 {
            pos = (i + 1) as i64;
            prev_avg = lr.term_average;
        }
        lr.position = Some(pos);
    }
    learner_results.sort_by(|a, b| a.last_name.cmp(&b.last_name).then_with(|| a.first_name.cmp(&b.first_name)));

    Ok(GradebookResult { term: term_name, class_label: String::new(), learners: learner_results, weights_warn: None })
}

// ============================================================================
// Phase 7: Backup/restore, audit log, year-end wizard
// ============================================================================

#[tauri::command]
pub fn list_audit_log(limit: Option<i64>, db: State<'_, Db>) -> Result<Vec<AuditLogDto>, String> {
    let conn = db.conn_lock();
    let lim = limit.unwrap_or(200);
    let mut stmt = conn.prepare(
        "SELECT id, table_name, record_id, action, changed_by, changed_at, old_value, new_value
         FROM audit_log ORDER BY id DESC LIMIT ?1"
    ).map_err(|e| e.to_string())?;
    let rows = stmt.query_map([lim], |r| Ok(AuditLogDto {
        id: r.get(0)?, table_name: r.get(1)?, record_id: r.get(2)?, action: r.get(3)?,
        changed_by: r.get(4)?, changed_at: r.get(5)?, old_value: r.get(6)?, new_value: r.get(7)?,
    })).map_err(|e| e.to_string())?;
    rows.collect::<SqlResult<Vec<_>>>().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn backup(db: State<'_, Db>) -> Result<BackupResponse, String> {
    let conn = db.conn_lock();
    let out_dir = crate::db::default_data_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
    let ts = chrono::Local::now().format("%Y%m%d_%H%M%S").to_string();
    let path = out_dir.join(format!("skulli_backup_{}.db", ts));
    {
        let mut backup = std::fs::File::create(&path).map_err(|e| e.to_string())?;
        conn.backup(&mut backup).map_err(|e| e.to_string())?;
    }
    Ok(BackupResponse { ok: true, path: Some(path.to_string_lossy().to_string()), error: None })
}

#[tauri::command]
pub fn restore(req: RestoreRequest, db: State<'_, Db>, session: State<'_, Session>) -> Result<RestoreResponse, String> {
    let _admin = require_admin(session.clone(), db.clone())?;
    // restore: close current connection, replace file, reopen
    let db_path = crate::db::default_db_path().map_err(|e| e.to_string())?;
    let backup_path = std::path::Path::new(&req.backup_path);
    if !backup_path.exists() {
        return Err("Backup file not found".into());
    }
    // Drop the managed connection by not holding it; we need exclusive access.
    // Simplest safe approach: copy backup over the live db file while no other connection holds it.
    // Since tauri holds the connection, we cannot easily replace it mid-runtime. We'll copy to a temp
    // and instruct a restart; here we just validate and copy as a placeholder that requires restart.
    std::fs::copy(backup_path, &db_path).map_err(|e| e.to_string())?;
    Ok(RestoreResponse { ok: true, error: None })
}

#[tauri::command]
pub fn year_end_plan(req: YearEndPlanRequest, db: State<'_, Db>, session: State<'_, Session>) -> Result<YearEndPlanResponse, String> {
    let _admin = require_admin(session.clone(), db.clone())?;
    let conn = db.conn_lock();
    let tx = conn.transaction().map_err(|e| e.to_string())?;

    // Create new academic year
    let ny_exists: Option<i64> = tx.query_row(
        "SELECT id FROM academic_year WHERE name = ?1", [&req.new_year_name], OptionalExtension::optional,
    ).map_err(|e| e.to_string())?;
    let new_year_id = match ny_exists {
        Some(id) => id,
        None => {
            tx.execute("INSERT INTO academic_year(name, start_date, end_date, is_current) VALUES(?1,'2027-01-11','2027-12-10',0)", [&req.new_year_name]).map_err(|e| e.to_string())?;
            tx.last_insert_rowid()
        }
    };

    // Process each learner action
    for action in &req.actions {
        match action.action.as_str() {
            "promote" => {
                if let Some(tc) = &action.target_class {
                    // find class by label
                    let cid: Option<i64> = tx.query_row("SELECT id FROM class WHERE label = ?1", [tc], |r| r.get(0)).optional().map_err(|e| e.to_string())?;
                    if let Some(cid) = cid {
                        tx.execute(
                            "UPDATE enrolment SET to_date = '2026-12-04' WHERE learner_id = ?1 AND (to_date IS NULL OR to_date = '')",
                            [action.learner_id]
                        ).map_err(|e| e.to_string())?;
                        tx.execute(
                            "INSERT INTO enrolment(learner_id, class_id, year_id, from_date, to_date, status) VALUES(?1,?2,?3,'2027-01-11',NULL,'Active')",
                            params![action.learner_id, cid, new_year_id]
                        ).map_err(|e| e.to_string())?;
                    }
                }
            }
            "retain" => {
                // keep in same class, new year
                let cid: Option<i64> = tx.query_row(
                    "SELECT class_id FROM enrolment WHERE learner_id = ?1 AND (to_date IS NULL OR to_date = '') LIMIT 1",
                    [action.learner_id], |r| r.get(0)
                ).optional().map_err(|e| e.to_string())?;
                if let Some(cid) = cid {
                    tx.execute(
                        "UPDATE enrolment SET to_date = '2026-12-04' WHERE learner_id = ?1 AND (to_date IS NULL OR to_date = '')",
                        [action.learner_id]
                    ).map_err(|e| e.to_string())?;
                    tx.execute(
                        "INSERT INTO enrolment(learner_id, class_id, year_id, from_date, to_date, status) VALUES(?1,?2,?3,'2027-01-11',NULL,'Active')",
                        params![action.learner_id, cid, new_year_id]
                    ).map_err(|e| e.to_string())?;
                }
            }
            "graduate" => {
                tx.execute(
                    "UPDATE enrolment SET to_date = '2026-12-04' WHERE learner_id = ?1 AND (to_date IS NULL OR to_date = '')",
                    [action.learner_id]
                ).map_err(|e| e.to_string())?;
                tx.execute("UPDATE learner SET status = 'Graduated', archived = 1 WHERE id = ?1", [action.learner_id]).map_err(|e| e.to_string())?;
            }
            _ => {}
        }
        audit(&tx, "learner", &action.learner_id.to_string(), "UPDATE",
            session.user_id.lock().expect("lock").as_ref().map(|u| u.to_string()), None, None)?;
    }

    tx.commit().map_err(|e| e.to_string())?;
    Ok(YearEndPlanResponse { ok: true, new_year_id: Some(new_year_id), error: None })
}



