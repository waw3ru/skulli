import {Injectable} from '@angular/core';
import {invoke} from '@tauri-apps/api/core';
import {
    AssessmentDto,
    AssessmentTypeDto,
    AttendanceMarkDto,
    AuditLogDto,
    BackupResponse,
    ClassDto,
    DashboardDto,
    EmailOutboxDto,
    EmailTemplateDto,
    FeesOverviewDto,
    FeeSummaryDto,
    GradeBandDto,
    GradebookResult,
    GradeDto,
    GuardianDto,
    HolidayDto,
    ImportResponse,
    KeyDateDto,
    LearnerDto,
    LearnerProfileDto,
    ListSettingsResponse,
    LoginRequest,
    LoginResponse,
    NextReceiptResponse,
    PaymentDto,
    PaymentPlanDto,
    PayMethodDto,
    ReceiptTodayDto,
    RecordPaymentRequest,
    RegisterDto,
    RenderTemplateRequest,
    RenderTemplateResponse,
    ReportCardDataDto,
    ReportCardPdfRequest,
    ReportCardPdfResponse,
    ReportCommentDto,
    RestoreRequest,
    RestoreResponse,
    SaveMarkRequest,
    SchoolDayInfo,
    SendEmailRequest,
    SendEmailResponse,
    SettingResponse,
    SubjectDto,
    TakeRegisterRequest,
    TeacherDto,
    TermDto,
    TodayResponse,
    UpsertAssessmentRequest,
    UpsertClassRequest,
    UpsertEmailTemplateRequest,
    UpsertGradeBandRequest,
    UpsertHolidayRequest,
    UpsertKeyDateRequest,
    UpsertLearnerRequest,
    UpsertMarkRequest,
    UpsertPaymentPlanRequest,
    UpsertPayMethodRequest,
    UpsertResponse,
    UpsertTeacherRequest,
    UpsertTermRequest,
    UserDto,
    VoidPaymentRequest,
    YearEndPlanRequest,
    YearEndPlanResponse,
} from '../models';

@Injectable({ providedIn: 'root' })
export class ApiService {
  async login(req: LoginRequest): Promise<LoginResponse> {
    return invoke<LoginResponse>('login', { req });
  }

  async me(): Promise<UserDto> {
    return invoke<UserDto>('me');
  }

  async logout(): Promise<void> {
    return invoke<void>('logout');
  }

  async getToday(): Promise<TodayResponse> {
    return invoke<TodayResponse>('get_today');
  }

  async setToday(date: string): Promise<void> {
    return invoke<void>('set_today', { req: { date } });
  }

  async getSetting(key: string): Promise<SettingResponse> {
    return invoke<SettingResponse>('get_setting', { req: { key } });
  }

  async setSetting(key: string, value: string): Promise<SettingResponse> {
    return invoke<SettingResponse>('set_setting', { req: { key, value } });
  }

  async listSettings(): Promise<ListSettingsResponse> {
    return invoke<ListSettingsResponse>('list_settings');
  }

  async listTerms(): Promise<TermDto[]> {
    return invoke<TermDto[]>('list_terms');
  }

  async upsertTerm(req: UpsertTermRequest): Promise<UpsertResponse> {
    return invoke<UpsertResponse>('upsert_term', { req });
  }

  async listGrades(): Promise<GradeDto[]> {
    return invoke<GradeDto[]>('list_grades');
  }

  async listSubjects(): Promise<SubjectDto[]> {
    return invoke<SubjectDto[]>('list_subjects');
  }

  async listTeachers(): Promise<TeacherDto[]> {
    return invoke<TeacherDto[]>('list_teachers');
  }

  async upsertTeacher(req: UpsertTeacherRequest): Promise<UpsertResponse> {
    return invoke<UpsertResponse>('upsert_teacher', { req });
  }

  async listClasses(): Promise<ClassDto[]> {
    return invoke<ClassDto[]>('list_classes');
  }

  async upsertClass(req: UpsertClassRequest): Promise<UpsertResponse> {
    return invoke<UpsertResponse>('upsert_class', { req });
  }

  async listLearners(): Promise<LearnerDto[]> {
    return invoke<LearnerDto[]>('list_learners');
  }

  async upsertLearner(req: UpsertLearnerRequest): Promise<UpsertResponse> {
    return invoke<UpsertResponse>('upsert_learner', { req });
  }

  async archiveLearner(id: number): Promise<UpsertResponse> {
    return invoke<UpsertResponse>('archive_learner', { req: { id } });
  }

  async getLearnerProfile(id: number): Promise<LearnerProfileDto> {
    return invoke<LearnerProfileDto>('get_learner_profile', { id });
  }

  async listGuardians(): Promise<GuardianDto[]> {
    return invoke<GuardianDto[]>('list_guardians');
  }

  async listHolidays(): Promise<HolidayDto[]> {
    return invoke<HolidayDto[]>('list_holidays');
  }

  async upsertHoliday(req: UpsertHolidayRequest): Promise<UpsertResponse> {
    return invoke<UpsertResponse>('upsert_holiday', { req });
  }

  async listKeyDates(): Promise<KeyDateDto[]> {
    return invoke<KeyDateDto[]>('list_key_dates');
  }

  async upsertKeyDate(req: UpsertKeyDateRequest): Promise<UpsertResponse> {
    return invoke<UpsertResponse>('upsert_key_date', { req });
  }

  async importWorkbook(workbookPath: string, picturesDir: string): Promise<ImportResponse> {
    return invoke<ImportResponse>('import_workbook', {
      req: { workbook_path: workbookPath, pictures_dir: picturesDir },
    });
  }

  // ---------- Attendance ----------
  async listRegisters(classId?: number, from?: string, to?: string): Promise<RegisterDto[]> {
    return invoke<RegisterDto[]>('list_registers', { class_id: classId ?? null, from, to });
  }

  async listAttendanceMarks(registerId: number): Promise<AttendanceMarkDto[]> {
    return invoke<AttendanceMarkDto[]>('list_attendance_marks', { register_id: registerId });
  }

  async takeRegister(req: TakeRegisterRequest): Promise<UpsertResponse> {
    return invoke<UpsertResponse>('take_register', { req });
  }

  async saveMark(req: SaveMarkRequest): Promise<UpsertResponse> {
    return invoke<UpsertResponse>('save_mark', { req });
  }

  async schoolDayInfo(date: string): Promise<SchoolDayInfo> {
    return invoke<SchoolDayInfo>('school_day_info', { date });
  }

  // ---------- Today ----------
  async today(): Promise<TodayResponse> {
    return invoke<TodayResponse>('today');
  }

  // ---------- Gradebook ----------
  async listAssessments(termId?: number, classId?: number): Promise<AssessmentDto[]> {
    return invoke<AssessmentDto[]>('list_assessments', { term_id: termId ?? null, class_id: classId ?? null });
  }

  async upsertAssessment(req: UpsertAssessmentRequest): Promise<UpsertResponse> {
    return invoke<UpsertResponse>('upsert_assessment', { req });
  }

  async listAssessmentTypes(): Promise<AssessmentTypeDto[]> {
    return invoke<AssessmentTypeDto[]>('list_assessment_types');
  }

  async upsertMark(req: UpsertMarkRequest): Promise<UpsertResponse> {
    return invoke<UpsertResponse>('upsert_mark', { req });
  }

  async listMarks(assessmentId: number): Promise<AttendanceMarkDto[]> {
    return invoke<AttendanceMarkDto[]>('list_marks', { assessment_id: assessmentId });
  }

  async listGradeBands(): Promise<GradeBandDto[]> {
    return invoke<GradeBandDto[]>('list_grade_bands');
  }

  async upsertGradeBand(req: UpsertGradeBandRequest): Promise<UpsertResponse> {
    return invoke<UpsertResponse>('upsert_grade_band', { req });
  }

  async upsertReportComment(req: ReportCommentDto): Promise<UpsertResponse> {
    return invoke<UpsertResponse>('upsert_report_comment', { req });
  }

  async gradebookGrid(termId: number, classId: number): Promise<GradebookResult> {
    return invoke<GradebookResult>('gradebook_grid', { term_id: termId, class_id: classId });
  }

  async reportCardData(learnerId: number, termId: number): Promise<ReportCardDataDto> {
    return invoke<ReportCardDataDto>('report_card_data', { learner_id: learnerId, term_id: termId });
  }

  async generateReportCardPdf(req: ReportCardPdfRequest): Promise<ReportCardPdfResponse> {
    return invoke<ReportCardPdfResponse>('generate_report_card_pdf', { req });
  }

  // ---------- Fees & receipts ----------
  async listPayMethods(): Promise<PayMethodDto[]> {
    return invoke<PayMethodDto[]>('list_pay_methods');
  }

  async upsertPayMethod(req: UpsertPayMethodRequest): Promise<UpsertResponse> {
    return invoke<UpsertResponse>('upsert_pay_method', { req });
  }

  async nextReceiptNo(): Promise<NextReceiptResponse> {
    return invoke<NextReceiptResponse>('next_receipt_no');
  }

  async listPayments(classId?: number, termId?: number, learnerId?: number): Promise<PaymentDto[]> {
    return invoke<PaymentDto[]>('list_payments', { class_id: classId ?? null, term_id: termId ?? null, learner_id: learnerId ?? null });
  }

  async recordPayment(req: RecordPaymentRequest): Promise<UpsertResponse> {
    return invoke<UpsertResponse>('record_payment', { req });
  }

  async voidPayment(req: VoidPaymentRequest): Promise<UpsertResponse> {
    return invoke<UpsertResponse>('void_payment', { req });
  }

  async listPaymentPlans(learnerId?: number, termId?: number): Promise<PaymentPlanDto[]> {
    return invoke<PaymentPlanDto[]>('list_payment_plans', { learner_id: learnerId ?? null, term_id: termId ?? null });
  }

  async upsertPaymentPlan(req: UpsertPaymentPlanRequest): Promise<UpsertResponse> {
    return invoke<UpsertResponse>('upsert_payment_plan', { req });
  }

  async feesOverview(termId?: number, classId?: number): Promise<FeesOverviewDto> {
    return invoke<FeesOverviewDto>('fees_overview', { term_id: termId ?? null, class_id: classId ?? null });
  }

  async feeSummary(termId?: number, classId?: number): Promise<FeeSummaryDto[]> {
    return invoke<FeeSummaryDto[]>('fee_summary', { term_id: termId ?? null, class_id: classId ?? null });
  }

  async receiptsToday(): Promise<ReceiptTodayDto[]> {
    return invoke<ReceiptTodayDto[]>('receipts_today');
  }

  // ---------- Dashboard ----------
  async dashboardOverview(termId?: number): Promise<DashboardDto> {
    return invoke<DashboardDto>('dashboard_overview', { term_id: termId ?? null });
  }

  // ---------- Communications ----------
  async listEmailTemplates(): Promise<EmailTemplateDto[]> {
    return invoke<EmailTemplateDto[]>('list_email_templates');
  }

  async upsertEmailTemplate(req: UpsertEmailTemplateRequest): Promise<UpsertResponse> {
    return invoke<UpsertResponse>('upsert_email_template', { req });
  }

  async listEmailOutbox(): Promise<EmailOutboxDto[]> {
    return invoke<EmailOutboxDto[]>('list_email_outbox');
  }

  async renderTemplate(req: RenderTemplateRequest): Promise<RenderTemplateResponse> {
    return invoke<RenderTemplateResponse>('render_template', { req });
  }

  async sendEmail(req: SendEmailRequest): Promise<SendEmailResponse> {
    return invoke<SendEmailResponse>('send_email', { req });
  }

  // ---------- Phase 7: Backup/restore, audit log, year-end wizard ----------
  async listAuditLog(limit?: number): Promise<AuditLogDto[]> {
    return invoke<AuditLogDto[]>('list_audit_log', { limit: limit ?? null });
  }

  async backup(): Promise<BackupResponse> {
    return invoke<BackupResponse>('backup');
  }

  async restore(req: RestoreRequest): Promise<RestoreResponse> {
    return invoke<RestoreResponse>('restore', { req });
  }

  async yearEndPlan(req: YearEndPlanRequest): Promise<YearEndPlanResponse> {
    return invoke<YearEndPlanResponse>('year_end_plan', { req });
  }
}
