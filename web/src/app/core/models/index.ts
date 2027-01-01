export interface UserDto {
  id: number;
  username: string;
  role: 'Admin' | 'Office' | 'Teacher';
}

export interface LoginRequest {
  username: string;
  password: string;
}

export interface LoginResponse {
  ok: boolean;
  user?: UserDto;
  error?: string;
}

export interface TodayResponse {
  today: string;
}

export interface SetTodayRequest {
  date: string;
}

export interface SettingRequest {
  key: string;
  value: string;
}

export interface SettingResponse {
  key: string;
  value: string;
}

export interface ListSettingsResponse {
  settings: SettingResponse[];
}

export interface TermDto {
  id: number;
  year_id: number;
  year_name: string;
  name: string;
  start_date: string;
  end_date: string;
  fees_due: string;
}

export interface GradeDto {
  id: number;
  name: string;
  tuition_minor: number;
  books_activities_minor: number;
}

export interface SubjectDto {
  id: number;
  name: string;
}

export interface TeacherDto {
  id: number;
  name: string;
  phone?: string | null;
  email?: string | null;
}

export interface ClassDto {
  id: number;
  label: string;
  grade_id: number;
  grade_name: string;
  stream: string;
  teacher_id?: number | null;
  teacher_name?: string | null;
  room?: string | null;
  notes?: string | null;
}

export interface LearnerDto {
  id: number;
  learner_no: string;
  first_name: string;
  last_name: string;
  dob?: string | null;
  gender?: string | null;
  status: string;
  enrolment_date?: string | null;
  address?: string | null;
  medical_note?: string | null;
  photo_path?: string | null;
  notes?: string | null;
  archived: boolean;
}

export interface GuardianDto {
  id: number;
  learner_id: number;
  name: string;
  relationship?: string | null;
  phone?: string | null;
  email?: string | null;
}

export interface ImportRequest {
  workbook_path: string;
  pictures_dir: string;
}

export interface ImportCount {
  table: string;
  imported: number;
  rejected: number;
}

export interface ImportRejectedRow {
  table: string;
  row: number;
  reason: string;
}

export interface ImportResponse {
  ok: boolean;
  counts: ImportCount[];
  rejected: ImportRejectedRow[];
  error?: string;
}

export interface AppState {
  user?: UserDto;
  today: string;
  demoMode: boolean;
}

// ---------- Phase 2: upsert requests ----------

export interface UpsertLearnerRequest {
  id?: number;
  learner_no: string;
  first_name: string;
  last_name: string;
  dob?: string | null;
  gender?: string | null;
  status?: string;
  enrolment_date?: string | null;
  class_id?: number | null;
  address?: string | null;
  medical_note?: string | null;
  notes?: string | null;
}

export interface UpsertClassRequest {
  id?: number;
  label: string;
  grade_id: number;
  stream: string;
  teacher_id?: number | null;
  room?: string | null;
  notes?: string | null;
}

export interface UpsertTeacherRequest {
  id?: number;
  name: string;
  phone?: string | null;
  email?: string | null;
}

export interface ArchiveRequest {
  id: number;
}

export interface UpsertResponse {
  id: number;
  ok: boolean;
  error?: string | null;
}

// ---------- Calendar DTOs ----------

export interface HolidayDto {
  id: number;
  date: string;
  name: string;
  ty: string;
}

export interface KeyDateDto {
  id: number;
  term_id: number;
  term_name: string;
  title: string;
  date: string;
  kind: string;
}

export interface UpsertHolidayRequest {
  id?: number;
  date: string;
  name: string;
  ty: string;
}

export interface UpsertKeyDateRequest {
  id?: number;
  term_id: number;
  title: string;
  date: string;
  kind: string;
}

export interface UpsertTermRequest {
  id?: number;
  year_id: number;
  name: string;
  start_date: string;
  end_date: string;
  fees_due: string;
}

// ---------- Learner detail (for profile) ----------

export interface LearnerProfileDto {
  learner: LearnerDto;
  guardians: GuardianDto[];
  class?: ClassDto | null;
  enrolment_id?: number | null;
}

// ---------- Phase 3: Attendance ----------

export interface RegisterDto {
  id: number;
  class_id: number;
  class_label: string;
  date: string;
  taken_by: string;
  taken_at: string;
  present_count: number;
  enrolled_count: number;
}

export interface AttendanceMarkDto {
  id: number;
  register_id: number;
  learner_id: number;
  learner_name: string;
  mark: 'A' | 'L' | 'E';
  note?: string | null;
}

export interface RegisterMarkInput {
  learner_id: number;
  mark: 'A' | 'L' | 'E';
  note?: string | null;
}

export interface TakeRegisterRequest {
  class_id: number;
  date: string;
  taken_by: string;
  marks: RegisterMarkInput[];
}

export interface SaveMarkRequest {
  register_id: number;
  learner_id: number;
  mark: 'A' | 'L' | 'E';
  note?: string | null;
}

export interface SchoolDayInfo {
  is_school_day: boolean;
  prev_school_day: string | null;
  next_school_day: string | null;
}

// ---------- Today screen DTOs ----------

export interface TodayClassCard {
  id: number;
  label: string;
  grade_name: string;
  teacher_name?: string | null;
  taken: boolean;
  present_today: number | null;
  enrolled_today: number | null;
  term_attendance: number | null;
}

export interface TodayStats {
  registers_taken: number;
  registers_expected: number;
  present_today: number;
  enrolled_today: number;
  at_risk: number;
  watch_list: number;
}

export interface AtRiskLearner {
  id: number;
  first_name: string;
  last_name: string;
  class_label: string;
  flags: number;
  attendance: number | null;
}

export interface TodayResponse {
  today: string;
  term: string | null;
  stats: TodayStats;
  classes: TodayClassCard[];
  at_risk: AtRiskLearner[];
  key_dates: KeyDateDto[];
  holidays: HolidayDto[];
}

// ---------- Phase 4: Gradebook & report cards ----------

export interface AssessmentDto {
  id: number;
  term_id: number;
  term_name: string;
  class_id: number;
  class_label: string;
  subject_id: number;
  subject_name: string;
  type_id?: number | null;
  type_name?: string | null;
  name: string;
  weight: number;
  out_of: number;
  date?: string | null;
}

export interface UpsertAssessmentRequest {
  id?: number;
  term_id: number;
  class_id: number;
  subject_id: number;
  type_id?: number | null;
  name: string;
  weight: number;
  out_of: number;
  date?: string | null;
}

export interface AssessmentTypeDto {
  id: number;
  name: string;
}

export interface MarkEntry {
  learner_id: number;
  mark: number;
}

export interface UpsertMarkRequest {
  assessment_id: number;
  marks: MarkEntry[];
}

export interface GradeBandDto {
  id: number;
  grade: string;
  from_score: number;
  meaning?: string | null;
}

export interface UpsertGradeBandRequest {
  id?: number;
  grade: string;
  from_score: number;
  meaning?: string | null;
}

export interface ReportCommentDto {
  id?: number;
  learner_id: number;
  term_id: number;
  teacher_comment?: string | null;
  principal_comment?: string | null;
}

export interface SubjectTermMarkDto {
  subject_id: number;
  subject_name: string;
  mark: number;
  band: string;
}

export interface GradebookLearnerDto {
  learner_id: number;
  learner_no: string;
  first_name: string;
  last_name: string;
  subject_marks: SubjectTermMarkDto[];
  term_average?: number | null;
  change?: number | null;
  position?: number | null;
  band: string;
}

export interface GradebookResult {
  term: string;
  class_label: string;
  learners: GradebookLearnerDto[];
  weights_warn?: string | null;
}

export interface ReportCardDataDto {
  learner: LearnerDto;
  class_label: string;
  term_name: string;
  teacher_comment?: string | null;
  principal_comment?: string | null;
  subject_marks: SubjectTermMarkDto[];
  term_average?: number | null;
  change?: number | null;
  position?: number | null;
  band: string;
  attendance_pct?: number | null;
  attendance_taken: number;
  billed_minor: number;
  paid_minor: number;
  balance_minor: number;
}

export interface ReportCardPdfRequest {
  learner_id: number;
  term_id: number;
}

export interface ReportCardPdfResponse {
  ok: boolean;
  path?: string | null;
  error?: string | null;
}

// ---------- Phase 5: Fees, receipts, payment plans ----------

export interface PayMethodDto {
  id: number;
  name: string;
}

export interface UpsertPayMethodRequest {
  id?: number;
  name: string;
}

export interface PaymentDto {
  id: number;
  receipt_no: string;
  learner_id: number;
  learner_name: string;
  term_id: number;
  term_name: string;
  date: string;
  amount_minor: number;
  method_id?: number | null;
  method_name?: string | null;
  reference?: string | null;
  paid_by?: string | null;
  note?: string | null;
  voided: boolean;
  void_reason?: string | null;
  voided_at?: string | null;
}

export interface RecordPaymentRequest {
  learner_id: number;
  term_id: number;
  receipt_no?: string | null;
  date: string;
  amount_minor: number;
  method_id?: number | null;
  reference?: string | null;
  paid_by?: string | null;
  note?: string | null;
}

export interface VoidPaymentRequest {
  id: number;
  reason: string;
}

export interface PaymentPlanDto {
  id: number;
  learner_id: number;
  learner_name: string;
  term_id: number;
  term_name: string;
  agreed_on: string;
  instalment_minor: number;
  next_due: string;
  note?: string | null;
}

export interface UpsertPaymentPlanRequest {
  id?: number;
  learner_id: number;
  term_id: number;
  agreed_on: string;
  instalment_minor: number;
  next_due: string;
  note?: string | null;
}

export interface FeeSummaryDto {
  learner_id: number;
  learner_no: string;
  first_name: string;
  last_name: string;
  class_label: string;
  billed_minor: number;
  paid_minor: number;
  balance_minor: number;
  overdue: boolean;
  has_plan: boolean;
  plan_next_due?: string | null;
}

export interface ReceiptTodayDto {
  receipt_no: string;
  learner_name: string;
  amount_minor: number;
  date: string;
}

export interface NextReceiptResponse {
  receipt_no: string;
}

export interface FeesOverviewDto {
  billed_minor: number;
  paid_minor: number;
  balance_minor: number;
  overdue_learners: number;
  overdue_amount_minor: number;
}

// ---------- Phase 6: Dashboard & Communications ----------

export interface DashboardKpiDto {
  learners: number;
  classes: number;
  teachers: number;
  registers_taken_today: number;
  registers_expected_today: number;
  present_today: number;
  enrolled_today: number;
  billed_minor: number;
  paid_minor: number;
  balance_minor: number;
  overdue_learners: number;
  at_risk: number;
  watch_list: number;
}

export interface HeatmapCellDto {
  class_label: string;
  date: string;
  taken: boolean;
  present: number;
  enrolled: number;
}

export interface WeeklyAttendanceDto {
  week: string;
  pct: number;
}

export interface GradeSpreadDto {
  band: string;
  count: number;
}

export interface MoverDto {
  learner_id: number;
  first_name: string;
  last_name: string;
  class_label: string;
  prev_avg?: number | null;
  curr_avg?: number | null;
  change?: number | null;
}

export interface DashboardDto {
  kpi: DashboardKpiDto;
  heatmap: HeatmapCellDto[];
  leaderboard: GradebookLearnerDto[];
  weekly: WeeklyAttendanceDto[];
  grade_spread: GradeSpreadDto[];
  biggest_movers: MoverDto[];
}

export interface EmailTemplateDto {
  id: number;
  kind: string;
  subject: string;
  body: string;
}

export interface UpsertEmailTemplateRequest {
  id?: number;
  kind: string;
  subject: string;
  body: string;
}

export interface EmailOutboxDto {
  id: number;
  template_kind?: string | null;
  to_address: string;
  subject: string;
  body: string;
  status: string;
  sent_at?: string | null;
  error?: string | null;
  attempts: number;
}

export interface RenderTemplateRequest {
  kind: string;
  learner_id: number;
  term_id: number;
}

export interface RenderTemplateResponse {
  subject: string;
  body: string;
}

export interface SendEmailRequest {
  outbox_id: number;
}

export interface SendEmailResponse {
  ok: boolean;
  error?: string | null;
}

// ---------- Phase 7: Backup/restore, audit log, year-end wizard ----------

export interface AuditLogDto {
  id: number;
  table_name: string;
  record_id: string;
  action: string;
  changed_by?: string | null;
  changed_at: string;
  old_value?: string | null;
  new_value?: string | null;
}

export interface BackupResponse {
  ok: boolean;
  path?: string | null;
  error?: string | null;
}

export interface RestoreRequest {
  backup_path: string;
}

export interface RestoreResponse {
  ok: boolean;
  error?: string | null;
}

export interface YearEndAction {
  learner_id: number;
  learner_name: string;
  current_class: string;
  action: 'promote' | 'retain' | 'graduate';
  target_class?: string | null;
}

export interface YearEndPlanRequest {
  actions: YearEndAction[];
  new_year_name: string;
}

export interface YearEndPlanResponse {
  ok: boolean;
  new_year_id?: number | null;
  error?: string | null;
}

