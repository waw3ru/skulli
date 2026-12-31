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
