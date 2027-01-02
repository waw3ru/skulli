export type Role = 'admin' | 'office' | 'teacher';

export interface UserDto {
  id: number;
  username: string;
  display_name: string;
  role: Role;
  teacher_id: number | null;
  teacher_name: string | null;
  active: boolean;
  created_at: string;
}

export interface AuthStatus {
  needs_bootstrap: boolean;
  user: UserDto | null;
}

export interface SaveUserInput {
  id?: number | null;
  username: string;
  display_name: string;
  role: Role;
  teacher_id?: number | null;
  password?: string | null;
  active?: boolean;
}

export interface ClockInfo {
  today: string;
  is_overridden: boolean;
  override_date: string | null;
}

export interface SidebarBadge {
  key: string;
  subtitle: string;
  alert: boolean;
}

export interface SidebarSummary {
  school_name: string;
  school_contact: string;
  term_name: string;
  week_number: number;
  total_weeks: number;
  demo_mode: boolean;
  badges: SidebarBadge[];
}

export interface GradeFeeItem {
  id: number;
  academic_year_id: number;
  grade_id: number;
  label: string;
  amount_minor: number;
  sort_order: number;
}

export interface GradeItem {
  id: number;
  name: string;
  sort_order: number;
  active: boolean;
  fees: GradeFeeItem[];
}

export interface OptionalFeeItem {
  id: number;
  academic_year_id: number;
  name: string;
  amount_minor: number;
  active: boolean;
}

export interface SubjectItem {
  id: number;
  name: string;
  short_label: string;
  sort_order: number;
  active: boolean;
}

export interface AssessmentTypeItem {
  id: number;
  name: string;
  default_weight: number;
  sort_order: number;
  active: boolean;
}

export interface GradeBandItem {
  id: number;
  letter: string;
  min_mark: number;
  meaning: string;
  sort_order: number;
}

export interface PayMethodItem {
  id: number;
  name: string;
  sort_order: number;
  active: boolean;
}

export interface LookupItem {
  id: number;
  category: string;
  value: string;
  sort_order: number;
  active: boolean;
}

export interface TermRef {
  id: number;
  academic_year_id: number;
  name: string;
  seq: number;
  start_date: string;
  end_date: string;
  fees_due_date: string | null;
}

export interface TeacherRef {
  id: number;
  name: string;
}

export interface AdminLists {
  academic_year_id: number | null;
  academic_year_name: string | null;
  terms: TermRef[];
  grades: GradeItem[];
  optional_fees: OptionalFeeItem[];
  subjects: SubjectItem[];
  assessment_types: AssessmentTypeItem[];
  grade_bands: GradeBandItem[];
  pay_methods: PayMethodItem[];
  lookup_items: LookupItem[];
  teachers: TeacherRef[];
}

export interface ImportOptions {
  as_demo_mode: boolean;
  pictures_folder: string | null;
}

export interface RejectedRow {
  sheet: string;
  row_number: number;
  reason: string;
}

export interface ImportPreview {
  path: string;
  school_name: string;
  sample_mode: boolean;
  sample_anchor: string | null;
  current_term: string;
  learners: number;
  classes: number;
  teachers: number;
  registers: number;
  attendance_marks: number;
  assessments: number;
  marks: number;
  comments: number;
  payments: number;
  payment_plans: number;
  terms: number;
  holidays: number;
  key_dates: number;
  warnings: string[];
}

export interface ImportReport {
  academic_year: string;
  demo_mode: boolean;
  demo_today: string | null;
  learners: number;
  classes: number;
  teachers: number;
  registers: number;
  attendance_marks: number;
  assessments: number;
  marks: number;
  comments: number;
  payments: number;
  payment_plans: number;
  terms: number;
  holidays: number;
  key_dates: number;
  rejected_rows: RejectedRow[];
}

// ---------- Phase 2: Learners, Classes, Teachers, Calendar, Exports ----------

export interface LearnerFilter {
  search?: string | null;
  search_by?: string | null;
  class_id?: number | null;
  include_archived?: boolean;
}

export interface LearnerListItem {
  id: number;
  learner_no: string;
  first_name: string;
  last_name: string;
  class_id: number | null;
  class_code: string;
  status: string;
  guardian_name: string;
  guardian_phone: string;
  attendance_pct: number | null;
  term_average: number | null;
  balance_minor: number;
  flags: number;
  is_at_risk: boolean;
  is_watch_list: boolean;
  archived: boolean;
}

export interface LearnerPaymentItem {
  id: number;
  receipt_no: string;
  payment_date: string;
  term_id: number;
  term_name: string;
  amount_minor: number;
  pay_method_name: string;
  reference: string;
  paid_by: string;
  note: string;
  voided: boolean;
  void_reason: string | null;
}

export interface LearnerPaymentPlanItem {
  id: number;
  learner_id: number;
  term_id: number;
  term_name: string;
  agreed_on: string;
  instalment_minor: number;
  next_due_date: string;
  note: string;
  active: boolean;
}

export interface LearnerDetail {
  id: number;
  learner_no: string;
  first_name: string;
  last_name: string;
  dob: string | null;
  gender: string;
  status: string;
  enrolment_date: string | null;
  medical_note: string;
  photo_filename: string;
  notes: string;
  archived_at: string | null;
  class_id: number | null;
  class_code: string;
  grade_name: string;
  guardian_id: number | null;
  guardian_name: string;
  guardian_relationship: string;
  guardian_phone: string;
  guardian_email: string;
  guardian_address: string;
  optional_fee_ids: number[];
  attendance_pct: number | null;
  term_average: number | null;
  balance_minor: number;
  flags: number;
  is_at_risk: boolean;
  is_watch_list: boolean;
  payments: LearnerPaymentItem[];
  payment_plans: LearnerPaymentPlanItem[];
}

export interface SaveLearnerInput {
  id?: number | null;
  learner_no: string;
  first_name: string;
  last_name: string;
  class_id: number;
  dob?: string | null;
  gender: string;
  status: string;
  enrolment_date?: string | null;
  medical_note: string;
  notes: string;
  guardian_name: string;
  guardian_relationship: string;
  guardian_phone: string;
  guardian_email: string;
  guardian_address: string;
  optional_fee_ids: number[];
}

export interface SavePaymentPlanInput {
  id?: number | null;
  learner_id: number;
  term_id: number;
  agreed_on: string;
  instalment_minor: number;
  next_due_date: string;
  note: string;
}

export interface SubjectGlanceBar {
  subject_id: number;
  subject_name: string;
  mark: number | null;
  band: string | null;
  class_average: number | null;
}

export interface WeeklyAttendanceBar {
  label: string;
  pct: number;
}

export interface RecentDayChip {
  date: string;
  mark: string;
}

export interface LearnerTermGlance {
  learner_id: number;
  term_name: string;
  attendance_pct: number | null;
  subject_bars: SubjectGlanceBar[];
  weekly_attendance: WeeklyAttendanceBar[];
  last_10_days: RecentDayChip[];
  use_fees: boolean;
  billed_minor: number;
  paid_minor: number;
  balance_minor: number;
  overdue_minor: number;
  fee_status: string;
}

export interface ClassListItem {
  id: number;
  academic_year_id: number;
  code: string;
  grade_id: number;
  grade_name: string;
  stream: string;
  class_teacher_id: number | null;
  teacher_name: string;
  room: string;
  notes: string;
  learner_count: number;
  attendance_pct: number | null;
  term_average: number | null;
  archived: boolean;
}

export interface ClassLearnerSummary {
  id: number;
  learner_no: string;
  first_name: string;
  last_name: string;
  guardian_name: string;
  guardian_phone: string;
  status: string;
}

export interface ClassDetail {
  class: ClassListItem;
  learners: ClassLearnerSummary[];
}

export interface SaveClassInput {
  id?: number | null;
  code: string;
  grade_id: number;
  stream: string;
  class_teacher_id: number | null;
  room: string;
  notes: string;
}

export interface TeacherSubjectAssignment {
  class_id: number;
  class_code: string;
  subject_id: number;
  subject_name: string;
}

export interface TeacherListItem {
  id: number;
  name: string;
  phone: string;
  email: string;
  subjects_text: string;
  notes: string;
  class_count: number;
  archived: boolean;
}

export interface TeacherClassRef {
  id: number;
  code: string;
  grade_name: string;
  room: string;
  role_label: string;
}

export interface TeacherDetail {
  teacher: TeacherListItem;
  homeroom_classes: TeacherClassRef[];
  subject_assignments: TeacherSubjectAssignment[];
}

export interface SubjectAssignmentInput {
  class_id: number;
  subject_id: number;
}

export interface SaveTeacherInput {
  id?: number | null;
  name: string;
  phone: string;
  email: string;
  subjects_text: string;
  notes: string;
  subject_assignments: SubjectAssignmentInput[];
}

export interface AcademicYearDto {
  id: number;
  name: string;
  start_date: string;
  end_date: string;
  is_current: boolean;
  status: string;
}

export interface TermDto {
  id: number;
  academic_year_id: number;
  name: string;
  seq: number;
  start_date: string;
  end_date: string;
  fees_due_date: string | null;
}

export interface SaveTermInput {
  id?: number | null;
  academic_year_id: number;
  name: string;
  seq: number;
  start_date: string;
  end_date: string;
  fees_due_date: string | null;
}

export interface HolidayDto {
  id: number;
  academic_year_id: number;
  name: string;
  holiday_type: string;
  date: string;
}

export interface SaveHolidayInput {
  id?: number | null;
  academic_year_id: number;
  name: string;
  holiday_type: string;
  date: string;
}

export interface KeyDateDto {
  id: number;
  academic_year_id: number;
  label: string;
  date: string;
}

export interface SaveKeyDateInput {
  id?: number | null;
  academic_year_id: number;
  label: string;
  date: string;
}

export interface CalendarEvent {
  date: string;
  label: string;
  kind: 'term' | 'holiday' | 'key';
  detail: string;
}

export interface CalendarDayCell {
  date: string;
  day: number;
  in_month: boolean;
  is_today: boolean;
  is_weekend: boolean;
  in_term: boolean;
  is_holiday: boolean;
  events: CalendarEvent[];
}

export interface CalendarMonthView {
  academic_year_id: number;
  academic_year_name: string;
  current_term_id: number | null;
  year: number;
  month: number;
  school_days_in_month: number;
  holidays_in_month: number;
  cells: CalendarDayCell[];
  month_events: CalendarEvent[];
  terms: TermDto[];
  holidays: HolidayDto[];
  key_dates: KeyDateDto[];
}

// ---------- Phase 3: Attendance & Today ----------

export interface RegisterLearnerRow {
  learner_id: number;
  learner_no: string;
  full_name: string;
  mark: 'P' | 'A' | 'L' | 'E';
  note: string;
  last_5: string[];
  term_attendance_pct: number | null;
}

export interface RegisterView {
  class_id: number;
  class_code: string;
  class_label: string;
  teacher_name: string;
  date: string;
  taken: boolean;
  holiday_name: string | null;
  is_weekend: boolean;
  is_future: boolean;
  present_count: number;
  enrolled_count: number;
  late_counts_present: boolean;
  last_5_dates: string[];
  rows: RegisterLearnerRow[];
}

export interface SaveRegisterMarkInput {
  learner_id: number;
  mark: 'P' | 'A' | 'L' | 'E';
  note: string;
}

export interface SaveRegisterInput {
  class_id: number;
  date: string;
  marks: SaveRegisterMarkInput[];
}

export interface DateClassRegisterStatus {
  class_id: number;
  class_code: string;
  class_label: string;
  teacher_name: string;
  status: 'taken' | 'holiday' | 'not_taken' | 'weekend';
  present_count: number;
  enrolled_count: number;
  pct: number | null;
}

export interface DateRegisterStatusList {
  date: string;
  holiday_name: string | null;
  is_weekend: boolean;
  taken_count: number;
  total_classes: number;
  classes: DateClassRegisterStatus[];
}

export interface TodayClassCard {
  class_id: number;
  class_code: string;
  class_label: string;
  teacher_name: string;
  taken_today: boolean;
  present_count: number;
  enrolled_count: number;
  pct: number | null;
  below_risk: boolean;
}

export interface WeeklyAttendancePoint {
  label: string;
  pct: number;
}

export interface AtRiskLearnerRow {
  learner_id: number;
  first_name: string;
  last_name: string;
  class_code: string;
  attendance_pct: number | null;
  avg_change: number | null;
  overdue_minor: number;
  balance_minor: number;
  flags: number;
  flag_max: number;
}

export interface TodayLearnerCard {
  learner_id: number;
  full_name: string;
  class_label: string;
  learner_no: string;
  guardian_name: string;
  guardian_relationship: string;
  guardian_phone: string;
  guardian_email: string;
  days_present: number;
  registers_taken: number;
  attendance_pct: number | null;
  absent_today: boolean;
  term_average: number | null;
  prev_term_average: number | null;
  avg_change: number | null;
  overdue_minor: number;
  balance_minor: number;
  has_payment_plan: boolean;
  fee_status: string;
}

export interface ComingUpItem {
  date: string;
  label: string;
  kind: string;
}

export interface TodayOverview {
  today: string;
  term_name: string;
  school_day_number: number;
  holiday_name: string | null;
  registers_taken_today: number;
  total_classes: number;
  present_today: number;
  enrolled_today: number;
  risk_attendance: number;
  risk_drop: number;
  use_fees: boolean;
  class_cards: TodayClassCard[];
  weekly_attendance: WeeklyAttendancePoint[];
  at_risk_count: number;
  watch_list_count: number;
  watch_in_selected_class: number;
  at_risk_learners: AtRiskLearnerRow[];
  selected_learner_card: TodayLearnerCard | null;
  coming_up: ComingUpItem[];
  register: RegisterView | null;
}

// ---------- Phase 4: Gradebook & Report Cards ----------

export interface SubjectCol {
  id: number;
  name: string;
  short_label: string;
}

export interface TermMarkLearnerRow {
  learner_id: number;
  learner_no: string;
  first_name: string;
  full_name: string;
  subject_marks: (number | null)[];
  term_average: number | null;
  prev_term_average: number | null;
  avg_change: number | null;
  position: number | null;
  attendance_pct: number | null;
}

export interface GradebookTermMarksView {
  class_id: number;
  class_code: string;
  class_label: string;
  term_id: number;
  term_name: string;
  prev_term_name: string | null;
  subjects: SubjectCol[];
  rows: TermMarkLearnerRow[];
  subject_class_averages: (number | null)[];
  class_term_average: number | null;
  class_attendance_pct: number | null;
}

export interface AssessmentCol {
  id: number;
  name: string;
  weight: number;
  out_of: number;
  assessment_date: string | null;
}

export interface AssessmentLearnerRow {
  learner_id: number;
  learner_no: string;
  first_name: string;
  full_name: string;
  scores: (number | null)[];
  term_mark: number | null;
  grade_band: string | null;
  position: number | null;
  attendance_pct: number | null;
}

export interface GradebookAssessmentsView {
  class_id: number;
  class_code: string;
  class_label: string;
  term_id: number;
  term_name: string;
  subject_id: number;
  subject_name: string;
  assessments: AssessmentCol[];
  weight_total: number;
  weight_warning: boolean;
  rows: AssessmentLearnerRow[];
}

export interface SaveMarkEntry {
  assessment_id: number;
  learner_id: number;
  score: number | null;
}

export interface SaveMarksInput {
  class_id: number;
  term_id: number;
  subject_id: number;
  entries: SaveMarkEntry[];
}

export interface AssessmentEditItem {
  id?: number | null;
  original_name?: string | null;
  name: string;
  weight: number;
  out_of: number;
  assessment_date: string | null;
}

export interface SaveAssessmentsInput {
  class_id: number;
  term_id: number;
  subject_id: number;
  apply_to_grade: boolean;
  items: AssessmentEditItem[];
}

export interface SaveAssessmentsResult {
  classes_updated: number;
  archived_count: number;
  weight_total: number;
  weight_warning: boolean;
}

export interface ReportCardSubjectRow {
  subject_id: number;
  subject_name: string;
  mark: number | null;
  grade_band: string | null;
  class_average: number | null;
  prev_mark: number | null;
  change: number | null;
}

export interface ReportCardView {
  school_name: string;
  school_address: string;
  school_contact: string;
  principal_name: string;
  demo_mode: boolean;
  term_id: number;
  term_name: string;
  year_label: string;
  prev_term_name: string | null;
  learner_id: number;
  learner_no: string;
  full_name: string;
  class_id: number;
  class_code: string;
  class_label: string;
  teacher_name: string;
  guardian_name: string;
  guardian_phone: string;
  guardian_email: string;
  subjects: ReportCardSubjectRow[];
  term_average: number | null;
  prev_term_average: number | null;
  position: number | null;
  class_size: number;
  days_present: number;
  registers_taken: number;
  days_absent: number;
  days_late: number;
  attendance_pct: number | null;
  use_fees: boolean;
  billed_minor: number;
  paid_minor: number;
  balance_minor: number;
  currency_symbol: string;
  currency_decimals: number;
  teacher_comment: string;
  principal_comment: string;
  as_of_date: string;
}

export interface ReportCardListItem {
  learner_id: number;
  learner_no: string;
  full_name: string;
  term_average: number | null;
  position: number | null;
}

// ---------- Phase 5: Fees, Receipts & M-Pesa Daraja ----------

export interface PayMethodItem {
  id: number;
  name: string;
}

export interface TermOption {
  id: number;
  name: string;
  start_date: string;
  end_date: string;
  fees_due_date: string | null;
}

export interface FeeClassSummary {
  class_id: number;
  code: string;
  grade_name: string;
  learner_count: number;
  billed_minor: number;
  paid_minor: number;
  balance_minor: number;
  overdue_count: number;
  plan_count: number;
}

export interface LearnerFeeRow {
  learner_id: number;
  learner_no: string;
  full_name: string;
  class_id: number;
  class_code: string;
  billed_minor: number;
  paid_minor: number;
  balance_minor: number;
  overdue_minor: number;
  is_overdue: boolean;
  has_payment_plan: boolean;
  plan_next_due: string | null;
  last_payment_id: number | null;
  last_receipt_no: string | null;
  guardian_phone: string;
}

export interface LearnerPickerItem {
  learner_id: number;
  learner_no: string;
  full_name: string;
  class_code: string;
  balance_minor: number;
  guardian_name: string;
  guardian_phone: string;
}

export interface ReceiptListItem {
  payment_id: number;
  receipt_no: string;
  payment_date: string;
  learner_id: number;
  learner_no: string;
  learner_name: string;
  class_code: string;
  amount_minor: number;
  method_name: string;
  reference: string;
  paid_by: string;
  is_voided: boolean;
  void_reason: string | null;
}

export interface FeesBoardView {
  term_id: number;
  term_name: string;
  fees_due_date: string | null;
  as_of_date: string;
  currency_symbol: string;
  currency_decimals: number;
  use_fees: boolean;
  demo_mode: boolean;
  billed_minor: number;
  paid_minor: number;
  balance_minor: number;
  overdue_learners: number;
  overdue_minor: number;
  plan_learners: number;
  classes: FeeClassSummary[];
  today_receipts: ReceiptListItem[];
  recent_payments: ReceiptListItem[];
  owes_rows: LearnerFeeRow[];
  pay_methods: PayMethodItem[];
  terms: TermOption[];
  learners_picker: LearnerPickerItem[];
}

export interface ReceiptView {
  payment_id: number;
  receipt_no: string;
  payment_date: string;
  stamp: 'PAID' | 'PART PAID' | 'VOID';
  is_voided: boolean;
  voided_at: string | null;
  void_reason: string | null;
  school_name: string;
  school_address: string;
  school_contact: string;
  currency_symbol: string;
  currency_decimals: number;
  demo_mode: boolean;
  learner_id: number;
  learner_no: string;
  learner_name: string;
  class_code: string;
  term_id: number;
  term_name: string;
  method_name: string;
  reference: string;
  paid_by: string;
  note: string;
  amount_minor: number;
  term_billed_minor: number;
  paid_before_minor: number;
  balance_after_minor: number;
  credit_minor: number;
}

export interface RecordPaymentInput {
  learner_id: number;
  term_id: number;
  payment_date: string;
  amount_minor: number;
  pay_method_id: number;
  reference?: string;
  paid_by?: string;
  note?: string;
  confirm_overpayment?: boolean;
}

export interface MpesaConfig {
  enabled: boolean;
  env: 'sandbox' | 'production';
  shortcode: string;
  account_ref_prefix: string;
  callback_url: string;
  has_credentials: boolean;
  base_url: string;
}

export interface StkPushRequest {
  phone: string;
  amount_kes: number;
  account_ref: string;
  description: string;
}

export interface StkPushResponse {
  merchant_request_id: string;
  checkout_request_id: string;
  response_code: string;
  response_description: string;
  customer_message: string;
  phone_normalized: string;
}

export interface StkQueryResponse {
  response_code: string;
  response_description: string;
  result_code: string;
  result_desc: string;
  checkout_request_id: string;
}

// ---------- Phase 6: Dual Dashboards & Multi-Channel Communications ----------

export interface TeacherOption {
  id: number;
  name: string;
  homeroom_count: number;
}

export interface HeatmapCell {
  class_idx: number;
  date_idx: number;
  status: 'taken' | 'not_taken' | 'holiday';
  pct: number | null;
  present: number;
  enrolled: number;
}

export interface WeeklyPoint {
  label: string;
  pct: number;
  registers_count: number;
}

export interface DashboardClassRow {
  class_id: number;
  code: string;
  grade_name: string;
  teacher_name: string;
  learner_count: number;
  attendance_pct: number | null;
  term_average: number | null;
  at_risk_count: number;
  watch_list_count: number;
  billed_minor: number;
  paid_minor: number;
  balance_minor: number;
  overdue_count: number;
  plan_count: number;
}

export interface GradeBandCount {
  letter: string;
  meaning: string;
  count: number;
}

export interface MoverRow {
  learner_id: number;
  learner_no: string;
  full_name: string;
  class_code: string;
  prev_avg: number;
  current_avg: number;
  change: number;
}

export interface AdminDashboardView {
  term_id: number;
  term_name: string;
  prev_term_name: string | null;
  as_of_date: string;
  currency_symbol: string;
  currency_decimals: number;
  use_fees: boolean;
  risk_attendance: number;
  risk_drop: number;
  terms: TermOption[];
  teachers: TeacherOption[];
  active_learners: number;
  total_classes: number;
  school_attendance_pct: number | null;
  school_term_average: number | null;
  at_risk_count: number;
  watch_list_count: number;
  registers_taken_today: number;
  registers_not_taken_today: number;
  present_today: number;
  enrolled_today: number;
  billed_minor: number;
  paid_minor: number;
  balance_minor: number;
  overdue_learners: number;
  overdue_minor: number;
  plan_learners: number;
  heatmap_dates: string[];
  heatmap_classes: string[];
  heatmap_cells: HeatmapCell[];
  weekly_attendance: WeeklyPoint[];
  class_leaderboard: DashboardClassRow[];
  grade_spread: GradeBandCount[];
  top_improvers: MoverRow[];
  top_decliners: MoverRow[];
}

export interface SubjectPerfRow {
  subject_id: number;
  subject_name: string;
  my_avg: number | null;
  school_avg: number | null;
  learners_graded: number;
}

export interface ClassWeeklySeries {
  class_code: string;
  points: (number | null)[];
}

export interface AttentionLearnerRow {
  learner_id: number;
  learner_no: string;
  full_name: string;
  class_code: string;
  attendance_pct: number | null;
  term_average: number | null;
  avg_change: number | null;
  flags: number;
  is_at_risk: boolean;
}

export interface TeacherDashboardView {
  term_id: number;
  term_name: string;
  prev_term_name: string | null;
  as_of_date: string;
  terms: TermOption[];
  teachers: TeacherOption[];
  teacher_id: number;
  teacher_name: string;
  homeroom_classes: string[];
  taught_subjects: string[];
  register_compliance_pct: number | null;
  registers_taken_count: number;
  registers_expected_count: number;
  marking_completion_pct: number | null;
  marks_entered_count: number;
  marks_expected_count: number;
  my_attendance_pct: number | null;
  school_attendance_pct: number | null;
  my_term_average: number | null;
  school_term_average: number | null;
  my_learner_count: number;
  my_at_risk_count: number;
  my_watch_list_count: number;
  my_classes: DashboardClassRow[];
  subject_performance: SubjectPerfRow[];
  week_labels: string[];
  weekly_attendance_by_class: ClassWeeklySeries[];
  grade_spread: GradeBandCount[];
  heatmap_dates: string[];
  heatmap_classes: string[];
  heatmap_cells: HeatmapCell[];
  attention_learners: AttentionLearnerRow[];
  top_improvers: MoverRow[];
  top_decliners: MoverRow[];
}

export type CommsChannel = 'email' | 'whatsapp' | 'sms';

export interface SmtpConfig {
  host: string;
  port: number;
  username: string;
  from: string;
  tls: boolean;
  has_password: boolean;
}

export interface WhatsappConfig {
  enabled: boolean;
  phone_number_id: string;
  api_version: string;
  has_token: boolean;
}

export interface SmsConfig {
  enabled: boolean;
  provider: string;
  env: 'sandbox' | 'production';
  username: string;
  sender_id: string;
  has_api_key: boolean;
}

export interface CommsConfigSummary {
  smtp: SmtpConfig;
  whatsapp: WhatsappConfig;
  sms: SmsConfig;
}

export interface EmailTemplateDto {
  id: number;
  key: string;
  label: string;
  subject: string;
  body: string;
}

export interface PreviewAudienceInput {
  audience: 'absent_today' | 'at_risk' | 'overdue_fees' | 'single_learner';
  channel: CommsChannel;
  template_key: string;
  term_id?: number | null;
  learner_id?: number | null;
  custom_subject?: string;
  custom_body?: string;
}

export interface RenderedMessagePreview {
  learner_id: number;
  learner_name: string;
  class_code: string;
  guardian_name: string;
  recipient_email: string;
  recipient_phone: string;
  subject: string;
  body: string;
  warning: string | null;
}

export interface QueueMessageItem {
  learner_id?: number | null;
  recipient_email: string;
  recipient_phone: string;
  subject: string;
  body: string;
  attachment_path?: string | null;
}

export interface QueueMessagesInput {
  channel: CommsChannel;
  template_key: string;
  items: QueueMessageItem[];
}

export interface OutboxItem {
  id: number;
  channel: CommsChannel;
  template_key: string;
  learner_id: number | null;
  learner_name: string | null;
  recipient_email: string;
  recipient_phone: string;
  subject: string;
  body: string;
  attachment_path: string | null;
  status: 'pending' | 'sent' | 'failed';
  error_message: string | null;
  sent_at: string | null;
  created_at: string;
}

// ---------- Phase 7: Operations, Cron Jobs, Backups, Audit Log & Year-End ----------

export interface BackupInfo {
  filename: string;
  path: string;
  size_bytes: number;
  created_at: string;
}

export interface BackupVerifyInfo {
  path: string;
  integrity_ok: boolean;
  schema_version: number;
  learner_count: number;
  payment_count: number;
  message: string;
}

export interface AuditFilter {
  action?: string;
  entity_type?: string;
  search?: string;
  from_date?: string;
  to_date?: string;
  limit?: number;
}

export interface AuditLogEntry {
  id: number;
  occurred_at: string;
  user_id: number | null;
  username: string | null;
  action: string;
  entity_type: string;
  entity_id: string;
  summary: string;
}

export interface CronJobDto {
  id: number;
  job_key: string;
  label: string;
  description: string;
  cron_expr: string;
  enabled: boolean;
  channel: 'system' | 'email' | 'whatsapp' | 'sms';
  auto_dispatch: boolean;
  last_run_at: string | null;
  last_status: string | null;
  last_message: string | null;
  next_run_eat: string | null;
}

export interface UpdateCronJobInput {
  job_key: string;
  cron_expr: string;
  enabled: boolean;
  channel: 'system' | 'email' | 'whatsapp' | 'sms';
  auto_dispatch: boolean;
}

export interface CronJobRunDto {
  id: number;
  job_key: string;
  started_at: string;
  finished_at: string;
  status: 'ok' | 'skipped' | 'failed';
  summary: string;
}

export interface YearEndLearnerPlan {
  learner_id: number;
  learner_no: string;
  full_name: string;
  current_class_id: number;
  current_class_code: string;
  current_grade_id: number;
  current_grade_name: string;
  stream: string;
  suggested_action: 'promote' | 'retain' | 'graduate';
  target_grade_name: string | null;
}

export interface YearEndPreview {
  source_year_id: number;
  source_year_name: string;
  learner_count: number;
  promote_count: number;
  graduate_count: number;
  suggested_new_year_name: string;
  suggested_start_date: string;
  suggested_end_date: string;
  learners: YearEndLearnerPlan[];
}

export interface LearnerRolloverDecision {
  learner_id: number;
  action: 'promote' | 'retain' | 'graduate';
}

export interface ExecuteYearEndInput {
  source_year_id: number;
  new_year_name: string;
  new_start_date: string;
  new_end_date: string;
  term1_name: string;
  term1_start: string;
  term1_end: string;
  term1_fees_due?: string | null;
  decisions: LearnerRolloverDecision[];
}

export interface YearEndReport {
  new_year_id: number;
  new_year_name: string;
  new_term1_id: number;
  classes_created: number;
  promoted: number;
  retained: number;
  graduated: number;
}
