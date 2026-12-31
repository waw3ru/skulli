use serde::{Deserialize, Serialize};

// ---------- Auth ----------

#[derive(Debug, Serialize, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct LoginResponse {
    pub ok: bool,
    pub user: Option<UserDto>,
    pub error: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct UserDto {
    pub id: i64,
    pub username: String,
    pub role: String,
}

// ---------- Clock / settings ----------

#[derive(Debug, Serialize, Deserialize)]
pub struct TodayResponse {
    pub today: String, // ISO YYYY-MM-DD
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SetTodayRequest {
    pub date: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SettingRequest {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SettingResponse {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ListSettingsResponse {
    pub settings: Vec<SettingResponse>,
}

// ---------- Reference lists (DTOs) ----------

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TermDto {
    pub id: i64,
    pub year_id: i64,
    pub year_name: String,
    pub name: String,
    pub start_date: String,
    pub end_date: String,
    pub fees_due: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct GradeDto {
    pub id: i64,
    pub name: String,
    pub tuition_minor: i64,
    pub books_activities_minor: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SubjectDto {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TeacherDto {
    pub id: i64,
    pub name: String,
    pub phone: Option<String>,
    pub email: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ClassDto {
    pub id: i64,
    pub label: String,
    pub grade_id: i64,
    pub grade_name: String,
    pub stream: String,
    pub teacher_id: Option<i64>,
    pub teacher_name: Option<String>,
    pub room: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LearnerDto {
    pub id: i64,
    pub learner_no: String,
    pub first_name: String,
    pub last_name: String,
    pub dob: Option<String>,
    pub gender: Option<String>,
    pub status: String,
    pub enrolment_date: Option<String>,
    pub address: Option<String>,
    pub medical_note: Option<String>,
    pub photo_path: Option<String>,
    pub notes: Option<String>,
    pub archived: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct GuardianDto {
    pub id: i64,
    pub learner_id: i64,
    pub name: String,
    pub relationship: Option<String>,
    pub phone: Option<String>,
    pub email: Option<String>,
}

// ---------- Import ----------

#[derive(Debug, Serialize, Deserialize)]
pub struct ImportRequest {
    pub workbook_path: String,
    pub pictures_dir: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ImportCount {
    pub table: String,
    pub imported: i64,
    pub rejected: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ImportResponse {
    pub ok: bool,
    pub counts: Vec<ImportCount>,
    pub rejected_rows: Vec<ImportRejectedRow>,
    pub error: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ImportRejectedRow {
    pub table: String,
    pub row: i64,
    pub reason: String,
}

// ---------- Phase 2: upsert requests ----------

#[derive(Debug, Serialize, Deserialize)]
pub struct UpsertLearnerRequest {
    pub id: Option<i64>,
    pub learner_no: String,
    pub first_name: String,
    pub last_name: String,
    pub dob: Option<String>,
    pub gender: Option<String>,
    pub status: Option<String>,
    pub enrolment_date: Option<String>,
    pub class_id: Option<i64>,
    pub address: Option<String>,
    pub medical_note: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UpsertClassRequest {
    pub id: Option<i64>,
    pub label: String,
    pub grade_id: i64,
    pub stream: String,
    pub teacher_id: Option<i64>,
    pub room: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UpsertTeacherRequest {
    pub id: Option<i64>,
    pub name: String,
    pub phone: Option<String>,
    pub email: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ArchiveRequest {
    pub id: i64,
}

// ---------- Calendar DTOs ----------

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct HolidayDto {
    pub id: i64,
    pub date: String,
    pub name: String,
    pub ty: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct KeyDateDto {
    pub id: i64,
    pub term_id: i64,
    pub term_name: String,
    pub title: String,
    pub date: String,
    pub kind: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UpsertHolidayRequest {
    pub id: Option<i64>,
    pub date: String,
    pub name: String,
    pub ty: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UpsertKeyDateRequest {
    pub id: Option<i64>,
    pub term_id: i64,
    pub title: String,
    pub date: String,
    pub kind: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UpsertTermRequest {
    pub id: Option<i64>,
    pub year_id: i64,
    pub name: String,
    pub start_date: String,
    pub end_date: String,
    pub fees_due: String,
}

// ---------- Learner detail (for profile) ----------

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LearnerProfileDto {
    pub learner: LearnerDto,
    pub guardians: Vec<GuardianDto>,
    pub class: Option<ClassDto>,
    pub enrolment_id: Option<i64>,
}

// ---------- Generic upsert response ----------

#[derive(Debug, Serialize, Deserialize)]
pub struct UpsertResponse {
    pub id: i64,
    pub ok: bool,
    pub error: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct VoidResponse {
    pub ok: bool,
    pub error: Option<String>,
}

