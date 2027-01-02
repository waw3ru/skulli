import { Injectable } from '@angular/core';
import { invoke } from '@tauri-apps/api/core';
import { open, save } from '@tauri-apps/plugin-dialog';
import {
  AcademicYearDto,
  AdminDashboardView,
  AdminLists,
  AuditFilter,
  AuditLogEntry,
  AuthStatus,
  BackupInfo,
  BackupVerifyInfo,
  CalendarMonthView,
  ClassDetail,
  ClassListItem,
  ClockInfo,
  CommsChannel,
  CommsConfigSummary,
  CronJobDto,
  CronJobRunDto,
  DateRegisterStatusList,
  EmailTemplateDto,
  ExecuteYearEndInput,
  FeesBoardView,
  GradebookAssessmentsView,
  GradebookTermMarksView,
  ImportOptions,
  ImportPreview,
  ImportReport,
  LearnerDetail,
  LearnerFilter,
  LearnerListItem,
  LearnerTermGlance,
  MpesaConfig,
  OutboxItem,
  PreviewAudienceInput,
  QueueMessagesInput,
  ReceiptView,
  RecordPaymentInput,
  RegisterView,
  RenderedMessagePreview,
  ReportCardListItem,
  ReportCardView,
  SaveAssessmentsInput,
  SaveAssessmentsResult,
  SaveClassInput,
  SaveHolidayInput,
  SaveKeyDateInput,
  SaveLearnerInput,
  SaveMarksInput,
  SavePaymentPlanInput,
  SaveRegisterInput,
  SaveTeacherInput,
  SaveTermInput,
  SaveUserInput,
  SidebarSummary,
  StkPushRequest,
  StkPushResponse,
  StkQueryResponse,
  TeacherDashboardView,
  TeacherDetail,
  TeacherListItem,
  TodayOverview,
  UpdateCronJobInput,
  UserDto,
  YearEndPreview,
  YearEndReport,
} from './models';

export interface ApiErrorShape {
  code?: string;
  message?: string;
}

export function extractError(err: unknown): string {
  if (typeof err === 'string') return err;
  if (err && typeof err === 'object') {
    const e = err as ApiErrorShape;
    if (e.message) return e.message;
  }
  return 'An unexpected error occurred.';
}

@Injectable({ providedIn: 'root' })
export class TauriApiService {
  readonly isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

  private call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
    if (!this.isTauri) {
      return Promise.reject({
        code: 'NO_TAURI',
        message: 'Skulli backend is available inside the Tauri desktop window.',
      });
    }
    return invoke<T>(cmd, args);
  }

  // Auth & users
  authStatus(): Promise<AuthStatus> {
    return this.call('auth_status');
  }

  authBootstrapAdmin(username: string, displayName: string, password: string): Promise<UserDto> {
    return this.call('auth_bootstrap_admin', { username, displayName, password });
  }

  authLogin(username: string, password: string): Promise<UserDto> {
    return this.call('auth_login', { username, password });
  }

  authLogout(): Promise<void> {
    return this.call('auth_logout');
  }

  usersList(): Promise<UserDto[]> {
    return this.call('users_list');
  }

  userSave(input: SaveUserInput): Promise<UserDto> {
    return this.call('user_save', { input });
  }

  userResetPassword(targetUserId: number, newPassword: string): Promise<void> {
    return this.call('user_reset_password', { targetUserId, newPassword });
  }

  userSetActive(targetUserId: number, active: boolean): Promise<UserDto> {
    return this.call('user_set_active', { targetUserId, active });
  }

  // Clock
  clockGet(): Promise<ClockInfo> {
    return this.call('clock_get');
  }

  clockSetOverride(date: string | null): Promise<ClockInfo> {
    return this.call('clock_set_override', { date });
  }

  // Settings & admin lists
  settingsGetAll(): Promise<Record<string, string>> {
    return this.call('settings_get_all');
  }

  settingsUpdate(patch: Record<string, string>): Promise<Record<string, string>> {
    return this.call('settings_update', { patch });
  }

  schoolLogoSet(sourcePath: string): Promise<string> {
    return this.call('school_logo_set', { sourcePath });
  }

  schoolLogoGetDataUrl(): Promise<string | null> {
    return this.call('school_logo_get_data_url');
  }

  adminListsGet(): Promise<AdminLists> {
    return this.call('admin_lists_get');
  }

  gradeSave(id: number | null, name: string, sortOrder: number, active: boolean): Promise<number> {
    return this.call('grade_save', { id, name, sortOrder, active });
  }

  gradeFeeSave(
    academicYearId: number,
    gradeId: number,
    label: string,
    amountMinor: number,
    sortOrder: number
  ): Promise<number> {
    return this.call('grade_fee_save', { academicYearId, gradeId, label, amountMinor, sortOrder });
  }

  optionalFeeSave(
    id: number | null,
    academicYearId: number,
    name: string,
    amountMinor: number,
    active: boolean
  ): Promise<number> {
    return this.call('optional_fee_save', { id, academicYearId, name, amountMinor, active });
  }

  subjectSave(
    id: number | null,
    name: string,
    shortLabel: string,
    sortOrder: number,
    active: boolean
  ): Promise<number> {
    return this.call('subject_save', { id, name, shortLabel, sortOrder, active });
  }

  assessmentTypeSave(
    id: number | null,
    name: string,
    defaultWeight: number,
    sortOrder: number,
    active: boolean
  ): Promise<number> {
    return this.call('assessment_type_save', { id, name, defaultWeight, sortOrder, active });
  }

  gradeBandSave(
    id: number | null,
    letter: string,
    minMark: number,
    meaning: string,
    sortOrder: number
  ): Promise<number> {
    return this.call('grade_band_save', { id, letter, minMark, meaning, sortOrder });
  }

  payMethodSave(id: number | null, name: string, sortOrder: number, active: boolean): Promise<number> {
    return this.call('pay_method_save', { id, name, sortOrder, active });
  }

  lookupItemSave(
    id: number | null,
    category: string,
    value: string,
    sortOrder: number,
    active: boolean
  ): Promise<number> {
    return this.call('lookup_item_save', { id, category, value, sortOrder, active });
  }

  // Importer & Demo Mode
  importXlsmPreview(path: string): Promise<ImportPreview> {
    return this.call('import_xlsm_preview', { path });
  }

  importXlsmCommit(path: string, options: ImportOptions): Promise<ImportReport> {
    return this.call('import_xlsm_commit', { path, options });
  }

  demoClearSampleData(): Promise<void> {
    return this.call('demo_clear_sample_data');
  }

  photosSetFolder(folder: string): Promise<string> {
    return this.call('photos_set_folder', { folder });
  }

  // Sidebar
  sidebarBadgesGet(): Promise<SidebarSummary> {
    return this.call('sidebar_badges_get');
  }

  // Native file dialogs
  async pickWorkbookFile(): Promise<string | null> {
    if (!this.isTauri) return null;
    const selected = await open({
      multiple: false,
      title: 'Select School_Management.xlsm',
      filters: [{ name: 'Excel Workbook', extensions: ['xlsm', 'xlsx'] }],
    });
    return typeof selected === 'string' ? selected : null;
  }

  async pickImageFile(): Promise<string | null> {
    if (!this.isTauri) return null;
    const selected = await open({
      multiple: false,
      title: 'Select School Logo',
      filters: [{ name: 'Images', extensions: ['png', 'jpg', 'jpeg', 'webp', 'gif', 'svg'] }],
    });
    return typeof selected === 'string' ? selected : null;
  }

  async pickFolder(title = 'Select Folder'): Promise<string | null> {
    if (!this.isTauri) return null;
    const selected = await open({
      directory: true,
      multiple: false,
      title,
    });
    return typeof selected === 'string' ? selected : null;
  }

  async saveExportFile(defaultName: string, format: 'csv' | 'xlsx'): Promise<string | null> {
    if (!this.isTauri) return null;
    const selected = await save({
      defaultPath: `${defaultName}.${format}`,
      filters: [
        {
          name: format === 'csv' ? 'CSV File' : 'Excel Workbook',
          extensions: [format],
        },
      ],
    });
    return typeof selected === 'string' ? selected : null;
  }

  // ---------- Phase 2 ----------
  learnersList(filter: LearnerFilter = {}): Promise<LearnerListItem[]> {
    return this.call('learners_list', { filter });
  }

  learnerGetDetail(learnerId: number): Promise<LearnerDetail> {
    return this.call('learner_get_detail', { learnerId });
  }

  learnerTermGlance(learnerId: number): Promise<LearnerTermGlance> {
    return this.call('learner_term_glance', { learnerId });
  }

  learnerSave(input: SaveLearnerInput): Promise<number> {
    return this.call('learner_save', { input });
  }

  learnerArchive(learnerId: number, reason: string | null = null): Promise<void> {
    return this.call('learner_archive', { learnerId, reason });
  }

  learnerSetPhoto(learnerId: number, sourcePath: string): Promise<string> {
    return this.call('learner_set_photo', { learnerId, sourcePath });
  }

  learnerRemovePhoto(learnerId: number): Promise<void> {
    return this.call('learner_remove_photo', { learnerId });
  }

  photoReadDataUrl(filename: string): Promise<string | null> {
    return this.call('photo_read_data_url', { filename });
  }

  paymentPlanSave(input: SavePaymentPlanInput): Promise<number> {
    return this.call('payment_plan_save', { input });
  }

  paymentPlanClose(planId: number): Promise<void> {
    return this.call('payment_plan_close', { planId });
  }

  classesList(search?: string, includeArchived = false): Promise<ClassListItem[]> {
    return this.call('classes_list', { search: search ?? null, includeArchived });
  }

  classGetDetail(classId: number): Promise<ClassDetail> {
    return this.call('class_get_detail', { classId });
  }

  classSave(input: SaveClassInput): Promise<number> {
    return this.call('class_save', { input });
  }

  classArchive(classId: number): Promise<void> {
    return this.call('class_archive', { classId });
  }

  teachersList(search?: string, includeArchived = false): Promise<TeacherListItem[]> {
    return this.call('teachers_list', { search: search ?? null, includeArchived });
  }

  teacherGetDetail(teacherId: number): Promise<TeacherDetail> {
    return this.call('teacher_get_detail', { teacherId });
  }

  teacherSave(input: SaveTeacherInput): Promise<number> {
    return this.call('teacher_save', { input });
  }

  teacherArchive(teacherId: number): Promise<void> {
    return this.call('teacher_archive', { teacherId });
  }

  academicYearsList(): Promise<AcademicYearDto[]> {
    return this.call('academic_years_list');
  }

  calendarGetMonth(
    year: number,
    month: number,
    academicYearId: number | null = null
  ): Promise<CalendarMonthView> {
    return this.call('calendar_get_month', { year, month, academicYearId });
  }

  termSave(input: SaveTermInput): Promise<number> {
    return this.call('term_save', { input });
  }

  termSetCurrent(termId: number): Promise<void> {
    return this.call('term_set_current', { termId });
  }

  holidaySave(input: SaveHolidayInput): Promise<number> {
    return this.call('holiday_save', { input });
  }

  holidayDelete(id: number): Promise<void> {
    return this.call('holiday_delete', { id });
  }

  keyDateSave(input: SaveKeyDateInput): Promise<number> {
    return this.call('key_date_save', { input });
  }

  keyDateDelete(id: number): Promise<void> {
    return this.call('key_date_delete', { id });
  }

  exportList(
    entity: 'learners' | 'classes' | 'teachers',
    format: 'csv' | 'xlsx',
    destPath: string,
    search?: string
  ): Promise<number> {
    return this.call('export_list', { entity, format, destPath, search: search ?? null });
  }

  // ---------- Phase 3 ----------
  todayGetOverview(
    selectedClassId: number | null = null,
    selectedLearnerId: number | null = null
  ): Promise<TodayOverview> {
    return this.call('today_get_overview', { selectedClassId, selectedLearnerId });
  }

  registerLoad(classId: number, date: string): Promise<RegisterView> {
    return this.call('register_load', { classId, date });
  }

  registerSave(input: SaveRegisterInput): Promise<RegisterView> {
    return this.call('register_save', { input });
  }

  registerMarkSingleToday(
    classId: number,
    learnerId: number,
    mark: 'P' | 'A' | 'L' | 'E'
  ): Promise<RegisterView> {
    return this.call('register_mark_single_today', { classId, learnerId, mark });
  }

  attendanceClassStatusForDate(date: string): Promise<DateRegisterStatusList> {
    return this.call('attendance_class_status_for_date', { date });
  }

  attendanceStepSchoolDay(currentDate: string, direction: -1 | 1): Promise<string> {
    return this.call('attendance_step_school_day', { currentDate, direction });
  }

  // ---------- Phase 4 ----------
  async savePdfFile(defaultName: string): Promise<string | null> {
    if (!this.isTauri) return null;
    const selected = await save({
      defaultPath: `${defaultName}.pdf`,
      filters: [{ name: 'PDF Document', extensions: ['pdf'] }],
    });
    return typeof selected === 'string' ? selected : null;
  }

  gradebookTermMarks(classId: number, termId: number): Promise<GradebookTermMarksView> {
    return this.call('gradebook_term_marks', { classId, termId });
  }

  gradebookAssessmentsLoad(
    classId: number,
    termId: number,
    subjectId: number
  ): Promise<GradebookAssessmentsView> {
    return this.call('gradebook_assessments_load', { classId, termId, subjectId });
  }

  gradebookMarksSave(input: SaveMarksInput): Promise<GradebookAssessmentsView> {
    return this.call('gradebook_marks_save', { input });
  }

  gradebookAssessmentsSave(input: SaveAssessmentsInput): Promise<SaveAssessmentsResult> {
    return this.call('gradebook_assessments_save', { input });
  }

  gradebookSetupTerm(termId: number): Promise<number> {
    return this.call('gradebook_setup_term', { termId });
  }

  reportCardGet(learnerId: number, termId: number): Promise<ReportCardView> {
    return this.call('report_card_get', { learnerId, termId });
  }

  reportCardsClassList(classId: number, termId: number): Promise<ReportCardListItem[]> {
    return this.call('report_cards_class_list', { classId, termId });
  }

  reportCommentSave(
    learnerId: number,
    termId: number,
    teacherComment: string,
    principalComment: string
  ): Promise<void> {
    return this.call('report_comment_save', {
      input: {
        learner_id: learnerId,
        term_id: termId,
        teacher_comment: teacherComment,
        principal_comment: principalComment,
      },
    });
  }

  reportCardExportPdf(learnerId: number, termId: number, destPath: string): Promise<string> {
    return this.call('report_card_export_pdf', { learnerId, termId, destPath });
  }

  reportCardsExportClassPdf(classId: number, termId: number, destDir: string): Promise<string[]> {
    return this.call('report_cards_export_class_pdf', { classId, termId, destDir });
  }

  exportGradebookTermMarks(
    classId: number,
    termId: number,
    format: 'csv' | 'xlsx',
    destPath: string
  ): Promise<number> {
    return this.call('export_gradebook_term_marks', { classId, termId, format, destPath });
  }

  exportGradebookAssessments(
    classId: number,
    termId: number,
    subjectId: number,
    format: 'csv' | 'xlsx',
    destPath: string
  ): Promise<number> {
    return this.call('export_gradebook_assessments', { classId, termId, subjectId, format, destPath });
  }

  exportReportCardsSummary(
    classId: number,
    termId: number,
    format: 'csv' | 'xlsx',
    destPath: string
  ): Promise<number> {
    return this.call('export_report_cards_summary', { classId, termId, format, destPath });
  }

  // ---------- Phase 5: Fees, Receipts & M-Pesa Daraja ----------
  feesBoardGet(
    termId: number | null = null,
    classId: number | null = null,
    search?: string
  ): Promise<FeesBoardView> {
    return this.call('fees_board_get', {
      termId,
      classId,
      search: search ?? null,
    });
  }

  paymentRecord(input: RecordPaymentInput): Promise<ReceiptView> {
    return this.call('payment_record', { input });
  }

  paymentVoid(paymentId: number, reason: string): Promise<ReceiptView> {
    return this.call('payment_void', { paymentId, reason });
  }

  receiptGet(paymentId: number): Promise<ReceiptView> {
    return this.call('receipt_get', { paymentId });
  }

  learnerLatestPaymentId(learnerId: number, termId: number | null = null): Promise<number | null> {
    return this.call('learner_latest_payment_id', { learnerId, termId });
  }

  receiptExportPdf(paymentId: number, destPath: string): Promise<string> {
    return this.call('receipt_export_pdf', { paymentId, destPath });
  }

  exportFeesSummary(
    termId: number | null,
    classId: number | null,
    format: 'csv' | 'xlsx',
    destPath: string
  ): Promise<number> {
    return this.call('export_fees_summary', { termId, classId, format, destPath });
  }

  mpesaConfigGet(): Promise<MpesaConfig> {
    return this.call('mpesa_config_get');
  }

  mpesaSecretsSave(
    consumerKey: string,
    consumerSecret: string,
    passkey: string
  ): Promise<void> {
    return this.call('mpesa_secrets_save', { consumerKey, consumerSecret, passkey });
  }

  mpesaSecretsClear(): Promise<void> {
    return this.call('mpesa_secrets_clear');
  }

  mpesaStkPush(req: StkPushRequest): Promise<StkPushResponse> {
    return this.call('mpesa_stk_push', { req });
  }

  mpesaStkQuery(checkoutRequestId: string): Promise<StkQueryResponse> {
    return this.call('mpesa_stk_query', { checkoutRequestId });
  }

  // ---------- Phase 6: Dual Dashboards & Multi-Channel Communications ----------
  dashboardAdminGet(termId: number | null = null): Promise<AdminDashboardView> {
    return this.call('dashboard_admin_get', { termId });
  }

  dashboardTeacherGet(
    termId: number | null = null,
    teacherId: number | null = null
  ): Promise<TeacherDashboardView> {
    return this.call('dashboard_teacher_get', { termId, teacherId });
  }

  commsConfigGet(): Promise<CommsConfigSummary> {
    return this.call('comms_config_get');
  }

  commsSecretSave(channel: 'smtp' | 'whatsapp' | 'sms', secret: string): Promise<void> {
    return this.call('comms_secret_save', { channel, secret });
  }

  commsSecretClear(channel: 'smtp' | 'whatsapp' | 'sms'): Promise<void> {
    return this.call('comms_secret_clear', { channel });
  }

  commsTemplatesList(): Promise<EmailTemplateDto[]> {
    return this.call('comms_templates_list');
  }

  commsTemplateSave(key: string, subject: string, body: string): Promise<EmailTemplateDto> {
    return this.call('comms_template_save', { key, subject, body });
  }

  commsPreviewAudience(input: PreviewAudienceInput): Promise<RenderedMessagePreview[]> {
    return this.call('comms_preview_audience', { input });
  }

  commsQueueMessages(input: QueueMessagesInput): Promise<OutboxItem[]> {
    return this.call('comms_queue_messages', { input });
  }

  commsOutboxList(limit = 100): Promise<OutboxItem[]> {
    return this.call('comms_outbox_list', { limit });
  }

  commsOutboxDelete(id: number): Promise<void> {
    return this.call('comms_outbox_delete', { id });
  }

  commsSendOutboxItem(id: number): Promise<OutboxItem> {
    return this.call('comms_send_outbox_item', { id });
  }

  commsSendPendingBatch(ids: number[]): Promise<OutboxItem[]> {
    return this.call('comms_send_pending_batch', { ids });
  }

  // ---------- Phase 7: Backups, Audit Log, Cron Jobs & Year-End ----------
  backupCreate(destPath: string | null = null): Promise<BackupInfo> {
    return this.call('backup_create', { destPath });
  }

  backupsList(): Promise<BackupInfo[]> {
    return this.call('backups_list');
  }

  backupVerify(path: string): Promise<BackupVerifyInfo> {
    return this.call('backup_verify', { path });
  }

  backupRestore(backupPath: string): Promise<BackupVerifyInfo> {
    return this.call('backup_restore', { backupPath });
  }

  auditLogList(filter: AuditFilter): Promise<AuditLogEntry[]> {
    return this.call('audit_log_list', { filter });
  }

  exportAuditLog(
    filter: AuditFilter,
    format: 'csv' | 'xlsx',
    destPath: string
  ): Promise<number> {
    return this.call('export_audit_log', { filter, format, destPath });
  }

  cronJobsList(): Promise<CronJobDto[]> {
    return this.call('cron_jobs_list');
  }

  cronJobUpdate(input: UpdateCronJobInput): Promise<CronJobDto> {
    return this.call('cron_job_update', { input });
  }

  cronJobRunNow(jobKey: string): Promise<CronJobRunDto> {
    return this.call('cron_job_run_now', { jobKey });
  }

  cronRunsList(jobKey: string | null = null, limit = 50): Promise<CronJobRunDto[]> {
    return this.call('cron_runs_list', { jobKey, limit });
  }

  yearendPreview(sourceYearId: number | null = null): Promise<YearEndPreview> {
    return this.call('yearend_preview', { sourceYearId });
  }

  yearendExecute(input: ExecuteYearEndInput): Promise<YearEndReport> {
    return this.call('yearend_execute', { input });
  }
}
