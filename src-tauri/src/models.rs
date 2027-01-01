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

// ---------- Phase 4: Gradebook & report cards ----------

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AssessmentDto {
    pub id: i64,
    pub term_id: i64,
    pub term_name: String,
    pub class_id: i64,
    pub class_label: String,
    pub subject_id: i64,
    pub subject_name: String,
    pub type_id: Option<i64>,
    pub type_name: Option<String>,
    pub name: String,
    pub weight: i64,
    pub out_of: i64,
    pub date: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UpsertAssessmentRequest {
    pub id: Option<i64>,
    pub term_id: i64,
    pub class_id: i64,
    pub subject_id: i64,
    pub type_id: Option<i64>,
    pub name: String,
    pub weight: i64,
    pub out_of: i64,
    pub date: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AssessmentTypeDto {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct MarkEntry {
    pub learner_id: i64,
    pub mark: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UpsertMarkRequest {
    pub assessment_id: i64,
    pub marks: Vec<MarkEntry>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct GradeBandDto {
    pub id: i64,
    pub grade: String,
    pub from_score: i64,
    pub meaning: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UpsertGradeBandRequest {
    pub id: Option<i64>,
    pub grade: String,
    pub from_score: i64,
    pub meaning: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ReportCommentDto {
    pub id: Option<i64>,
    pub learner_id: i64,
    pub term_id: i64,
    pub teacher_comment: Option<String>,
    pub principal_comment: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SubjectTermMarkDto {
    pub subject_id: i64,
    pub subject_name: String,
    pub mark: i64,
    pub band: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct GradebookLearnerDto {
    pub learner_id: i64,
    pub learner_no: String,
    pub first_name: String,
    pub last_name: String,
    pub subject_marks: Vec<SubjectTermMarkDto>,
    pub term_average: Option<f64>,
    pub change: Option<f64>,
    pub position: Option<i64>,
    pub band: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct GradebookResult {
    pub term: String,
    pub class_label: String,
    pub learners: Vec<GradebookLearnerDto>,
    pub weights_warn: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ReportCardDataDto {
    pub learner: LearnerDto,
    pub class_label: String,
    pub term_name: String,
    pub teacher_comment: Option<String>,
    pub principal_comment: Option<String>,
    pub subject_marks: Vec<SubjectTermMarkDto>,
    pub term_average: Option<f64>,
    pub change: Option<f64>,
    pub position: Option<i64>,
    pub band: String,
    pub attendance_pct: Option<f64>,
    pub attendance_taken: i64,
    pub billed_minor: i64,
    pub paid_minor: i64,
    pub balance_minor: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ReportCardPdfRequest {
    pub learner_id: i64,
    pub term_id: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ReportCardPdfResponse {
    pub ok: bool,
    pub path: Option<String>,
    pub error: Option<String>,
}

// ---------- Phase 3: Attendance ----------

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RegisterDto {
    pub id: i64,
    pub class_id: i64,
    pub class_label: String,
    pub date: String,
    pub taken_by: String,
    pub taken_at: String,
    pub present_count: i64,
    pub enrolled_count: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AttendanceMarkDto {
    pub id: i64,
    pub register_id: i64,
    pub learner_id: i64,
    pub learner_name: String,
    pub mark: String,
    pub note: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RegisterMarkInput {
    pub learner_id: i64,
    pub mark: String,
    pub note: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TakeRegisterRequest {
    pub class_id: i64,
    pub date: String,
    pub taken_by: String,
    pub marks: Vec<RegisterMarkInput>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SaveMarkRequest {
    pub register_id: i64,
    pub learner_id: i64,
    pub mark: String,
    pub note: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SchoolDayInfo {
    pub is_school_day: bool,
    pub prev_school_day: Option<String>,
    pub next_school_day: Option<String>,
}

// ---------- Today screen DTOs ----------

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TodayClassCard {
    pub id: i64,
    pub label: String,
    pub grade_name: String,
    pub teacher_name: Option<String>,
    pub taken: bool,
    pub present_today: Option<i64>,
    pub enrolled_today: Option<i64>,
    pub term_attendance: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TodayStats {
    pub registers_taken: i64,
    pub registers_expected: i64,
    pub present_today: i64,
    pub enrolled_today: i64,
    pub at_risk: i64,
    pub watch_list: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AtRiskLearner {
    pub id: i64,
    pub first_name: String,
    pub last_name: String,
    pub class_label: String,
    pub flags: i64,
    pub attendance: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TodayResponse {
    pub today: String,
    pub term: Option<String>,
    pub stats: TodayStats,
    pub classes: Vec<TodayClassCard>,
    pub at_risk: Vec<AtRiskLearner>,
    pub key_dates: Vec<KeyDateDto>,
    pub holidays: Vec<HolidayDto>,
}

// ---------- Phase 5: Fees, receipts, payment plans ----------

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PayMethodDto {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UpsertPayMethodRequest {
    pub id: Option<i64>,
    pub name: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PaymentDto {
    pub id: i64,
    pub receipt_no: String,
    pub learner_id: i64,
    pub learner_name: String,
    pub term_id: i64,
    pub term_name: String,
    pub date: String,
    pub amount_minor: i64,
    pub method_id: Option<i64>,
    pub method_name: Option<String>,
    pub reference: Option<String>,
    pub paid_by: Option<String>,
    pub note: Option<String>,
    pub voided: bool,
    pub void_reason: Option<String>,
    pub voided_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RecordPaymentRequest {
    pub learner_id: i64,
    pub term_id: i64,
    pub receipt_no: Option<String>,
    pub date: String,
    pub amount_minor: i64,
    pub method_id: Option<i64>,
    pub reference: Option<String>,
    pub paid_by: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct VoidPaymentRequest {
    pub id: i64,
    pub reason: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PaymentPlanDto {
    pub id: i64,
    pub learner_id: i64,
    pub learner_name: String,
    pub term_id: i64,
    pub term_name: String,
    pub agreed_on: String,
    pub instalment_minor: i64,
    pub next_due: String,
    pub note: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UpsertPaymentPlanRequest {
    pub id: Option<i64>,
    pub learner_id: i64,
    pub term_id: i64,
    pub agreed_on: String,
    pub instalment_minor: i64,
    pub next_due: String,
    pub note: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FeeSummaryDto {
    pub learner_id: i64,
    pub learner_no: String,
    pub first_name: String,
    pub last_name: String,
    pub class_label: String,
    pub billed_minor: i64,
    pub paid_minor: i64,
    pub balance_minor: i64,
    pub overdue: bool,
    pub has_plan: bool,
    pub plan_next_due: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ReceiptTodayDto {
    pub receipt_no: String,
    pub learner_name: String,
    pub amount_minor: i64,
    pub date: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct NextReceiptResponse {
    pub receipt_no: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct FeesOverviewDto {
    pub billed_minor: i64,
    pub paid_minor: i64,
    pub balance_minor: i64,
    pub overdue_learners: i64,
    pub overdue_amount_minor: i64,
}

// ---------- Phase 6: Dashboard & Communications ----------

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DashboardKpiDto {
    pub learners: i64,
    pub classes: i64,
    pub teachers: i64,
    pub registers_taken_today: i64,
    pub registers_expected_today: i64,
    pub present_today: i64,
    pub enrolled_today: i64,
    pub billed_minor: i64,
    pub paid_minor: i64,
    pub balance_minor: i64,
    pub overdue_learners: i64,
    pub at_risk: i64,
    pub watch_list: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct HeatmapCellDto {
    pub class_label: String,
    pub date: String,
    pub taken: bool,
    pub present: i64,
    pub enrolled: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct WeeklyAttendanceDto {
    pub week: String,
    pub pct: f64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct GradeSpreadDto {
    pub band: String,
    pub count: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct MoverDto {
    pub learner_id: i64,
    pub first_name: String,
    pub last_name: String,
    pub class_label: String,
    pub prev_avg: Option<f64>,
    pub curr_avg: Option<f64>,
    pub change: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DashboardDto {
    pub kpi: DashboardKpiDto,
    pub heatmap: Vec<HeatmapCellDto>,
    pub leaderboard: Vec<GradebookLearnerDto>,
    pub weekly: Vec<WeeklyAttendanceDto>,
    pub grade_spread: Vec<GradeSpreadDto>,
    pub biggest_movers: Vec<MoverDto>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EmailTemplateDto {
    pub id: i64,
    pub kind: String,
    pub subject: String,
    pub body: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UpsertEmailTemplateRequest {
    pub id: Option<i64>,
    pub kind: String,
    pub subject: String,
    pub body: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EmailOutboxDto {
    pub id: i64,
    pub template_kind: Option<String>,
    pub to_address: String,
    pub subject: String,
    pub body: String,
    pub status: String,
    pub sent_at: Option<String>,
    pub error: Option<String>,
    pub attempts: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RenderTemplateRequest {
    pub kind: String,
    pub learner_id: i64,
    pub term_id: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RenderTemplateResponse {
    pub subject: String,
    pub body: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SendEmailRequest {
    pub outbox_id: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SendEmailResponse {
    pub ok: bool,
    pub error: Option<String>,
}

// ---------- Phase 7: Backup/restore, audit log, year-end wizard ----------

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AuditLogDto {
    pub id: i64,
    pub table_name: String,
    pub record_id: String,
    pub action: String,
    pub changed_by: Option<String>,
    pub changed_at: String,
    pub old_value: Option<String>,
    pub new_value: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct BackupResponse {
    pub ok: bool,
    pub path: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RestoreRequest {
    pub backup_path: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RestoreResponse {
    pub ok: bool,
    pub error: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct YearEndAction {
    pub learner_id: i64,
    pub learner_name: String,
    pub current_class: String,
    pub action: String, // promote | retain | graduate
    pub target_class: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct YearEndPlanRequest {
    pub actions: Vec<YearEndAction>,
    pub new_year_name: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct YearEndPlanResponse {
    pub ok: bool,
    pub new_year_id: Option<i64>,
    pub error: Option<String>,
}


