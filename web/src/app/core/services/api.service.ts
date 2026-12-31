import {Injectable} from '@angular/core';
import {invoke} from '@tauri-apps/api/core';
import {
    ClassDto,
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
    SettingResponse,
    SubjectDto,
    TeacherDto,
    TermDto,
    TodayResponse,
    UpsertClassRequest,
    UpsertHolidayRequest,
    UpsertKeyDateRequest,
    UpsertLearnerRequest,
    UpsertResponse,
    UpsertTeacherRequest,
    UpsertTermRequest,
    UserDto,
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
}
