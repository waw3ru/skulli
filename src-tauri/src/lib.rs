use skulli_core::academics::{
    get_gradebook_assessments as core_get_gradebook_assessments,
    get_gradebook_term_marks as core_get_gradebook_term_marks,
    get_report_card as core_get_report_card,
    list_report_cards_for_class as core_list_report_cards_for_class,
    save_assessments as core_save_assessments, save_gradebook_marks as core_save_gradebook_marks,
    save_report_comment as core_save_report_comment,
    setup_term_assessments as core_setup_term_assessments, GradebookAssessmentsView,
    GradebookTermMarksView, ReportCardListItem, ReportCardView, SaveAssessmentsInput,
    SaveAssessmentsResult, SaveMarksInput, SaveReportCommentInput,
};
use skulli_core::attendance::{
    class_statuses_for_date as core_class_statuses_for_date,
    get_today_overview as core_get_today_overview, load_register as core_load_register,
    mark_single_today as core_mark_single_today, save_register as core_save_register,
    step_school_day as core_step_school_day, DateRegisterStatusList, RegisterView,
    SaveRegisterInput, TodayOverview,
};
use skulli_core::auth::{
    auth_status as core_auth_status, bootstrap_admin as core_bootstrap_admin, get_user_by_id,
    list_users as core_list_users, login as core_login, reset_password as core_reset_password,
    save_user as core_save_user, set_user_active as core_set_user_active, AuthStatus,
    SaveUserInput, UserDto,
};
use skulli_core::calendar::{
    delete_holiday as core_delete_holiday, delete_key_date as core_delete_key_date,
    get_calendar_month as core_get_calendar_month, list_academic_years as core_list_academic_years,
    save_academic_year as core_save_academic_year, save_holiday as core_save_holiday,
    save_key_date as core_save_key_date, save_term as core_save_term,
    set_current_term as core_set_current_term, AcademicYearDto, CalendarMonthView,
    SaveAcademicYearInput, SaveHolidayInput, SaveKeyDateInput, SaveTermInput,
};
use skulli_core::clock::{eat_now, parse_iso_date, AppClock, Clock, ClockInfo};
use skulli_core::comms::{
    delete_outbox_pending as core_delete_outbox_pending,
    dispatch_outbox_item as core_dispatch_outbox_item, get_comms_config as core_get_comms_config,
    list_outbox as core_list_outbox, list_templates as core_list_templates,
    preview_audience_messages as core_preview_audience_messages,
    queue_messages as core_queue_messages, save_template as core_save_template,
    CommsConfigSummary, EmailTemplateDto, OutboxItem, PreviewAudienceInput, QueueMessagesInput,
    RenderedMessagePreview,
};
use skulli_core::dashboard::{
    get_admin_dashboard as core_get_admin_dashboard,
    get_teacher_dashboard as core_get_teacher_dashboard, AdminDashboardView, TeacherDashboardView,
};
use skulli_core::db::Database;
use skulli_core::error::{ApiError, CoreError};
use skulli_core::exports::{
    export_audit_log as core_export_audit_log, export_classes,
    export_fees_summary as core_export_fees_summary,
    export_gradebook_assessments as core_export_gradebook_assessments,
    export_gradebook_term_marks as core_export_gradebook_term_marks, export_learners,
    export_report_cards_summary as core_export_report_cards_summary, export_teachers, ExportFormat,
};
use skulli_core::fees::{
    get_fees_board as core_get_fees_board, get_receipt as core_get_receipt,
    latest_payment_for_learner as core_latest_payment_for_learner,
    record_payment as core_record_payment, void_payment as core_void_payment, FeesBoardView,
    ReceiptView, RecordPaymentInput,
};
use skulli_core::importer::{
    clear_sample_data as core_clear_sample_data, import_xlsm as core_import_xlsm,
    preview_xlsm as core_preview_xlsm, ImportOptions, ImportPreview, ImportReport,
};
use skulli_core::mpesa::{
    get_mpesa_config as core_get_mpesa_config, initiate_stk_push as core_initiate_stk_push,
    query_stk_push as core_query_stk_push, MpesaConfig, MpesaSecrets, StkPushRequest,
    StkPushResponse, StkQueryResponse,
};
use skulli_core::pdf::{
    export_class_report_cards_pdf as core_export_class_report_cards_pdf,
    export_receipt_pdf as core_export_receipt_pdf,
    export_report_card_pdf as core_export_report_card_pdf,
};
use skulli_core::people::{
    archive_class as core_archive_class, archive_learner as core_archive_learner,
    archive_teacher as core_archive_teacher, close_payment_plan as core_close_payment_plan,
    get_class_detail as core_get_class_detail, get_learner_detail as core_get_learner_detail,
    get_learner_term_glance as core_get_learner_term_glance,
    get_teacher_detail as core_get_teacher_detail, list_classes as core_list_classes,
    list_learners as core_list_learners, list_teachers as core_list_teachers,
    save_class as core_save_class, save_learner as core_save_learner,
    save_payment_plan as core_save_payment_plan, save_teacher as core_save_teacher, ClassDetail,
    ClassListItem, LearnerDetail, LearnerFilter, LearnerListItem, LearnerTermGlance,
    SaveClassInput, SaveLearnerInput, SavePaymentPlanInput, SaveTeacherInput, TeacherDetail,
    TeacherListItem,
};
use skulli_core::photos::{
    copy_learner_photo as core_copy_learner_photo, read_photo_data_url as core_read_photo_data_url,
    remove_learner_photo as core_remove_learner_photo,
};
use skulli_core::settings::{
    get_admin_lists as core_get_admin_lists, get_all_settings as core_get_all_settings,
    get_school_logo_data_url as core_get_school_logo_data_url, get_setting,
    save_assessment_type as core_save_assessment_type, save_grade as core_save_grade,
    save_grade_band as core_save_grade_band, save_grade_fee as core_save_grade_fee,
    save_lookup_item as core_save_lookup_item, save_optional_fee as core_save_optional_fee,
    save_pay_method as core_save_pay_method, save_subject as core_save_subject,
    set_school_logo as core_set_school_logo, update_settings as core_update_settings, AdminLists,
};
use skulli_core::ops::{
    create_backup as core_create_backup, list_backups as core_list_backups,
    query_audit_log as core_query_audit_log, restore_backup_file as core_restore_backup_file,
    verify_backup as core_verify_backup, AuditFilter, AuditLogEntry, BackupInfo, BackupVerifyInfo,
};
use skulli_core::scheduler::{
    list_cron_jobs as core_list_cron_jobs, list_cron_runs as core_list_cron_runs,
    run_cron_job_now as core_run_cron_job_now, run_due_cron_jobs as core_run_due_cron_jobs,
    update_cron_job as core_update_cron_job, CommsSecretsOwned, CronJobDto, CronJobRunDto,
    UpdateCronJobInput,
};
use skulli_core::sidebar::{get_sidebar_badges as core_get_sidebar_badges, SidebarSummary};
use skulli_core::yearend::{
    execute_year_end as core_execute_year_end, preview_year_end as core_preview_year_end,
    ExecuteYearEndInput, YearEndPreview, YearEndReport,
};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{Manager, State};

pub struct AppState {
    pub db: Mutex<Database>,
    pub clock: Arc<AppClock>,
    pub current_user_id: Mutex<Option<i64>>,
    pub data_dir: PathBuf,
    pub db_path: PathBuf,
}

fn current_user(state: &AppState, db: &Database) -> Result<UserDto, ApiError> {
    let uid = state
        .current_user_id
        .lock()
        .map_err(|_| ApiError {
            code: "STATE_ERROR",
            message: "Failed to lock session state".into(),
        })?
        .ok_or_else(|| ApiError::from(CoreError::Auth("Not signed in".into())))?;
    get_user_by_id(db.conn(), uid)
        .map_err(ApiError::from)?
        .filter(|u| u.active)
        .ok_or_else(|| ApiError::from(CoreError::Auth("Session user is no longer active".into())))
}

// ---------- Phase 1: Auth, Clock, Settings, Importer, Sidebar ----------

#[tauri::command]
fn auth_status(state: State<'_, AppState>) -> Result<AuthStatus, ApiError> {
    let db = state.db.lock().unwrap();
    let uid = *state.current_user_id.lock().unwrap();
    core_auth_status(db.conn(), uid).map_err(ApiError::from)
}

#[tauri::command]
fn auth_bootstrap_admin(
    state: State<'_, AppState>,
    username: String,
    display_name: String,
    password: String,
) -> Result<UserDto, ApiError> {
    let mut db = state.db.lock().unwrap();
    let user = core_bootstrap_admin(db.conn_mut(), &username, &display_name, &password)
        .map_err(ApiError::from)?;
    *state.current_user_id.lock().unwrap() = Some(user.id);
    Ok(user)
}

#[tauri::command]
fn auth_login(
    state: State<'_, AppState>,
    username: String,
    password: String,
) -> Result<UserDto, ApiError> {
    let db = state.db.lock().unwrap();
    let user = core_login(db.conn(), &username, &password).map_err(ApiError::from)?;
    *state.current_user_id.lock().unwrap() = Some(user.id);
    Ok(user)
}

#[tauri::command]
fn auth_logout(state: State<'_, AppState>) -> Result<(), ApiError> {
    *state.current_user_id.lock().unwrap() = None;
    Ok(())
}

#[tauri::command]
fn users_list(state: State<'_, AppState>) -> Result<Vec<UserDto>, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_list_users(db.conn(), &actor).map_err(ApiError::from)
}

#[tauri::command]
fn user_save(state: State<'_, AppState>, input: SaveUserInput) -> Result<UserDto, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_save_user(db.conn_mut(), &actor, input).map_err(ApiError::from)
}

#[tauri::command]
fn user_reset_password(
    state: State<'_, AppState>,
    target_user_id: i64,
    new_password: String,
) -> Result<(), ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_reset_password(db.conn_mut(), &actor, target_user_id, &new_password)
        .map_err(ApiError::from)
}

#[tauri::command]
fn user_set_active(
    state: State<'_, AppState>,
    target_user_id: i64,
    active: bool,
) -> Result<UserDto, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_set_user_active(db.conn_mut(), &actor, target_user_id, active).map_err(ApiError::from)
}

#[tauri::command]
fn clock_get(state: State<'_, AppState>) -> Result<ClockInfo, ApiError> {
    Ok(ClockInfo::from_clock(&state.clock))
}

#[tauri::command]
fn clock_set_override(
    state: State<'_, AppState>,
    date: Option<String>,
) -> Result<ClockInfo, ApiError> {
    let parsed = match date.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => Some(parse_iso_date(s).ok_or_else(|| ApiError {
            code: "VALIDATION_ERROR",
            message: format!("Invalid ISO date: {s}"),
        })?),
        None => None,
    };
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    let mut patch = BTreeMap::new();
    patch.insert(
        "demo_today".to_string(),
        parsed
            .map(|d| d.format("%Y-%m-%d").to_string())
            .unwrap_or_default(),
    );
    core_update_settings(db.conn_mut(), &actor, patch).map_err(ApiError::from)?;
    state.clock.set_override(parsed);
    Ok(ClockInfo::from_clock(&state.clock))
}

#[tauri::command]
fn settings_get_all(state: State<'_, AppState>) -> Result<BTreeMap<String, String>, ApiError> {
    let db = state.db.lock().unwrap();
    core_get_all_settings(db.conn()).map_err(ApiError::from)
}

#[tauri::command]
fn settings_update(
    state: State<'_, AppState>,
    patch: BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    let updated = core_update_settings(db.conn_mut(), &actor, patch).map_err(ApiError::from)?;
    if let Some(demo_today) = updated.get("demo_today") {
        let is_demo = updated
            .get("demo_mode")
            .map(|v| v == "true" || v == "Yes" || v == "1")
            .unwrap_or(false);
        if is_demo {
            state.clock.set_override(parse_iso_date(demo_today));
        } else {
            state.clock.set_override(None);
        }
    }
    Ok(updated)
}

#[tauri::command]
fn school_logo_set(state: State<'_, AppState>, source_path: String) -> Result<String, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_set_school_logo(
        db.conn_mut(),
        &actor,
        &PathBuf::from(source_path),
        &state.data_dir,
    )
    .map_err(ApiError::from)
}

#[tauri::command]
fn school_logo_get_data_url(state: State<'_, AppState>) -> Result<Option<String>, ApiError> {
    let db = state.db.lock().unwrap();
    core_get_school_logo_data_url(db.conn(), &state.data_dir).map_err(ApiError::from)
}

#[tauri::command]
fn admin_lists_get(state: State<'_, AppState>) -> Result<AdminLists, ApiError> {
    let db = state.db.lock().unwrap();
    core_get_admin_lists(db.conn()).map_err(ApiError::from)
}

#[tauri::command]
fn grade_save(
    state: State<'_, AppState>,
    id: Option<i64>,
    name: String,
    sort_order: i64,
    active: bool,
) -> Result<i64, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_save_grade(db.conn_mut(), &actor, id, &name, sort_order, active).map_err(ApiError::from)
}

#[tauri::command]
fn grade_fee_save(
    state: State<'_, AppState>,
    academic_year_id: i64,
    grade_id: i64,
    label: String,
    amount_minor: i64,
    sort_order: i64,
) -> Result<i64, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_save_grade_fee(
        db.conn_mut(),
        &actor,
        academic_year_id,
        grade_id,
        &label,
        amount_minor,
        sort_order,
    )
    .map_err(ApiError::from)
}

#[tauri::command]
fn optional_fee_save(
    state: State<'_, AppState>,
    id: Option<i64>,
    academic_year_id: i64,
    name: String,
    amount_minor: i64,
    active: bool,
) -> Result<i64, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_save_optional_fee(
        db.conn_mut(),
        &actor,
        id,
        academic_year_id,
        &name,
        amount_minor,
        active,
    )
    .map_err(ApiError::from)
}

#[tauri::command]
fn subject_save(
    state: State<'_, AppState>,
    id: Option<i64>,
    name: String,
    short_label: String,
    sort_order: i64,
    active: bool,
) -> Result<i64, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_save_subject(
        db.conn_mut(),
        &actor,
        id,
        &name,
        &short_label,
        sort_order,
        active,
    )
    .map_err(ApiError::from)
}

#[tauri::command]
fn assessment_type_save(
    state: State<'_, AppState>,
    id: Option<i64>,
    name: String,
    default_weight: f64,
    sort_order: i64,
    active: bool,
) -> Result<i64, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_save_assessment_type(
        db.conn_mut(),
        &actor,
        id,
        &name,
        default_weight,
        sort_order,
        active,
    )
    .map_err(ApiError::from)
}

#[tauri::command]
fn grade_band_save(
    state: State<'_, AppState>,
    id: Option<i64>,
    letter: String,
    min_mark: f64,
    meaning: String,
    sort_order: i64,
) -> Result<i64, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_save_grade_band(db.conn_mut(), &actor, id, &letter, min_mark, &meaning, sort_order)
        .map_err(ApiError::from)
}

#[tauri::command]
fn pay_method_save(
    state: State<'_, AppState>,
    id: Option<i64>,
    name: String,
    sort_order: i64,
    active: bool,
) -> Result<i64, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_save_pay_method(db.conn_mut(), &actor, id, &name, sort_order, active)
        .map_err(ApiError::from)
}

#[tauri::command]
fn lookup_item_save(
    state: State<'_, AppState>,
    id: Option<i64>,
    category: String,
    value: String,
    sort_order: i64,
    active: bool,
) -> Result<i64, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_save_lookup_item(
        db.conn_mut(),
        &actor,
        id,
        &category,
        &value,
        sort_order,
        active,
    )
    .map_err(ApiError::from)
}

#[tauri::command]
fn import_xlsm_preview(path: String) -> Result<ImportPreview, ApiError> {
    core_preview_xlsm(&PathBuf::from(path)).map_err(ApiError::from)
}

#[tauri::command]
fn import_xlsm_commit(
    state: State<'_, AppState>,
    path: String,
    options: ImportOptions,
) -> Result<ImportReport, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    skulli_core::auth::require_role(&actor, &[skulli_core::auth::Role::Admin])
        .map_err(ApiError::from)?;
    let report = core_import_xlsm(db.conn_mut(), Some(actor.id), &PathBuf::from(path), options)
        .map_err(ApiError::from)?;
    if report.demo_mode {
        state
            .clock
            .set_override(report.demo_today.as_deref().and_then(parse_iso_date));
    } else {
        state.clock.set_override(None);
    }
    Ok(report)
}

#[tauri::command]
fn demo_clear_sample_data(state: State<'_, AppState>) -> Result<(), ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_clear_sample_data(db.conn_mut(), &actor).map_err(ApiError::from)?;
    state.clock.set_override(None);
    Ok(())
}

#[tauri::command]
fn photos_set_folder(state: State<'_, AppState>, folder: String) -> Result<String, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    let mut patch = BTreeMap::new();
    patch.insert("pictures_folder".to_string(), folder.clone());
    core_update_settings(db.conn_mut(), &actor, patch).map_err(ApiError::from)?;
    Ok(folder)
}

#[tauri::command]
fn sidebar_badges_get(state: State<'_, AppState>) -> Result<SidebarSummary, ApiError> {
    let db = state.db.lock().unwrap();
    let today = state.clock.today();
    core_get_sidebar_badges(db.conn(), today).map_err(ApiError::from)
}

// ---------- Phase 2: Learners, Classes, Teachers, Calendar, Photos, Exports ----------

#[tauri::command]
fn learners_list(
    state: State<'_, AppState>,
    filter: LearnerFilter,
) -> Result<Vec<LearnerListItem>, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_list_learners(db.conn(), &actor, state.clock.today(), filter).map_err(ApiError::from)
}

#[tauri::command]
fn learner_get_detail(
    state: State<'_, AppState>,
    learner_id: i64,
) -> Result<LearnerDetail, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_get_learner_detail(db.conn(), &actor, state.clock.today(), learner_id)
        .map_err(ApiError::from)
}

#[tauri::command]
fn learner_term_glance(
    state: State<'_, AppState>,
    learner_id: i64,
) -> Result<LearnerTermGlance, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_get_learner_term_glance(db.conn(), &actor, state.clock.today(), learner_id)
        .map_err(ApiError::from)
}

#[tauri::command]
fn learner_save(
    state: State<'_, AppState>,
    input: SaveLearnerInput,
) -> Result<i64, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_save_learner(db.conn_mut(), &actor, state.clock.today(), input).map_err(ApiError::from)
}

#[tauri::command]
fn learner_archive(
    state: State<'_, AppState>,
    learner_id: i64,
    reason: Option<String>,
) -> Result<(), ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_archive_learner(db.conn_mut(), &actor, state.clock.today(), learner_id, reason)
        .map_err(ApiError::from)
}

#[tauri::command]
fn learner_set_photo(
    state: State<'_, AppState>,
    learner_id: i64,
    source_path: String,
) -> Result<String, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_copy_learner_photo(
        db.conn_mut(),
        &actor,
        learner_id,
        &PathBuf::from(source_path),
        &state.data_dir,
    )
    .map_err(ApiError::from)
}

#[tauri::command]
fn learner_remove_photo(
    state: State<'_, AppState>,
    learner_id: i64,
) -> Result<(), ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_remove_learner_photo(db.conn_mut(), &actor, learner_id).map_err(ApiError::from)
}

#[tauri::command]
fn photo_read_data_url(
    state: State<'_, AppState>,
    filename: String,
) -> Result<Option<String>, ApiError> {
    let db = state.db.lock().unwrap();
    core_read_photo_data_url(db.conn(), &state.data_dir, &filename).map_err(ApiError::from)
}

#[tauri::command]
fn payment_plan_save(
    state: State<'_, AppState>,
    input: SavePaymentPlanInput,
) -> Result<i64, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_save_payment_plan(db.conn_mut(), &actor, input).map_err(ApiError::from)
}

#[tauri::command]
fn payment_plan_close(state: State<'_, AppState>, plan_id: i64) -> Result<(), ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_close_payment_plan(db.conn_mut(), &actor, plan_id).map_err(ApiError::from)
}

#[tauri::command]
fn classes_list(
    state: State<'_, AppState>,
    search: Option<String>,
    include_archived: Option<bool>,
) -> Result<Vec<ClassListItem>, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_list_classes(
        db.conn(),
        &actor,
        state.clock.today(),
        search,
        include_archived.unwrap_or(false),
    )
    .map_err(ApiError::from)
}

#[tauri::command]
fn class_get_detail(
    state: State<'_, AppState>,
    class_id: i64,
) -> Result<ClassDetail, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_get_class_detail(db.conn(), &actor, state.clock.today(), class_id).map_err(ApiError::from)
}

#[tauri::command]
fn class_save(state: State<'_, AppState>, input: SaveClassInput) -> Result<i64, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_save_class(db.conn_mut(), &actor, input).map_err(ApiError::from)
}

#[tauri::command]
fn class_archive(state: State<'_, AppState>, class_id: i64) -> Result<(), ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_archive_class(db.conn_mut(), &actor, class_id).map_err(ApiError::from)
}

#[tauri::command]
fn teachers_list(
    state: State<'_, AppState>,
    search: Option<String>,
    include_archived: Option<bool>,
) -> Result<Vec<TeacherListItem>, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_list_teachers(db.conn(), &actor, search, include_archived.unwrap_or(false))
        .map_err(ApiError::from)
}

#[tauri::command]
fn teacher_get_detail(
    state: State<'_, AppState>,
    teacher_id: i64,
) -> Result<TeacherDetail, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_get_teacher_detail(db.conn(), &actor, teacher_id).map_err(ApiError::from)
}

#[tauri::command]
fn teacher_save(state: State<'_, AppState>, input: SaveTeacherInput) -> Result<i64, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_save_teacher(db.conn_mut(), &actor, input).map_err(ApiError::from)
}

#[tauri::command]
fn teacher_archive(state: State<'_, AppState>, teacher_id: i64) -> Result<(), ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_archive_teacher(db.conn_mut(), &actor, teacher_id).map_err(ApiError::from)
}

#[tauri::command]
fn academic_years_list(state: State<'_, AppState>) -> Result<Vec<AcademicYearDto>, ApiError> {
    let db = state.db.lock().unwrap();
    core_list_academic_years(db.conn()).map_err(ApiError::from)
}

#[tauri::command]
fn academic_year_save(
    state: State<'_, AppState>,
    input: SaveAcademicYearInput,
) -> Result<i64, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_save_academic_year(db.conn_mut(), &actor, input).map_err(ApiError::from)
}

#[tauri::command]
fn calendar_get_month(
    state: State<'_, AppState>,
    year: i32,
    month: u32,
    academic_year_id: Option<i64>,
) -> Result<CalendarMonthView, ApiError> {
    let db = state.db.lock().unwrap();
    core_get_calendar_month(db.conn(), state.clock.today(), year, month, academic_year_id)
        .map_err(ApiError::from)
}

#[tauri::command]
fn term_save(state: State<'_, AppState>, input: SaveTermInput) -> Result<i64, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_save_term(db.conn_mut(), &actor, input).map_err(ApiError::from)
}

#[tauri::command]
fn term_set_current(state: State<'_, AppState>, term_id: i64) -> Result<(), ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_set_current_term(db.conn_mut(), &actor, term_id).map_err(ApiError::from)
}

#[tauri::command]
fn holiday_save(state: State<'_, AppState>, input: SaveHolidayInput) -> Result<i64, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_save_holiday(db.conn_mut(), &actor, input).map_err(ApiError::from)
}

#[tauri::command]
fn holiday_delete(state: State<'_, AppState>, id: i64) -> Result<(), ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_delete_holiday(db.conn_mut(), &actor, id).map_err(ApiError::from)
}

#[tauri::command]
fn key_date_save(state: State<'_, AppState>, input: SaveKeyDateInput) -> Result<i64, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_save_key_date(db.conn_mut(), &actor, input).map_err(ApiError::from)
}

#[tauri::command]
fn key_date_delete(state: State<'_, AppState>, id: i64) -> Result<(), ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_delete_key_date(db.conn_mut(), &actor, id).map_err(ApiError::from)
}

#[tauri::command]
fn export_list(
    state: State<'_, AppState>,
    entity: String,
    format: ExportFormat,
    dest_path: String,
    search: Option<String>,
) -> Result<usize, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    let path = PathBuf::from(dest_path);
    match entity.as_str() {
        "learners" => export_learners(db.conn(), &actor, state.clock.today(), &path, format, search)
            .map_err(ApiError::from),
        "classes" => export_classes(db.conn(), &actor, state.clock.today(), &path, format, search)
            .map_err(ApiError::from),
        "teachers" => {
            export_teachers(db.conn(), &actor, &path, format, search).map_err(ApiError::from)
        }
        other => Err(ApiError::from(CoreError::Validation(format!(
            "Unsupported export entity: {other}"
        )))),
    }
}

// ---------- Phase 3: Attendance & Today ----------

#[tauri::command]
fn today_get_overview(
    state: State<'_, AppState>,
    selected_class_id: Option<i64>,
    selected_learner_id: Option<i64>,
) -> Result<TodayOverview, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_get_today_overview(
        db.conn(),
        &actor,
        state.clock.today(),
        selected_class_id,
        selected_learner_id,
    )
    .map_err(ApiError::from)
}

#[tauri::command]
fn register_load(
    state: State<'_, AppState>,
    class_id: i64,
    date: String,
) -> Result<RegisterView, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_load_register(db.conn(), &actor, state.clock.today(), class_id, &date)
        .map_err(ApiError::from)
}

#[tauri::command]
fn register_save(
    state: State<'_, AppState>,
    input: SaveRegisterInput,
) -> Result<RegisterView, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_save_register(db.conn_mut(), &actor, state.clock.today(), input).map_err(ApiError::from)
}

#[tauri::command]
fn register_mark_single_today(
    state: State<'_, AppState>,
    class_id: i64,
    learner_id: i64,
    mark: String,
) -> Result<RegisterView, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_mark_single_today(
        db.conn_mut(),
        &actor,
        state.clock.today(),
        class_id,
        learner_id,
        &mark,
    )
    .map_err(ApiError::from)
}

#[tauri::command]
fn attendance_class_status_for_date(
    state: State<'_, AppState>,
    date: String,
) -> Result<DateRegisterStatusList, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_class_statuses_for_date(db.conn(), &actor, &date).map_err(ApiError::from)
}

#[tauri::command]
fn attendance_step_school_day(
    state: State<'_, AppState>,
    current_date: String,
    direction: i32,
) -> Result<String, ApiError> {
    let db = state.db.lock().unwrap();
    let d = parse_iso_date(&current_date).ok_or_else(|| ApiError {
        code: "VALIDATION_ERROR",
        message: format!("Invalid ISO date: {current_date}"),
    })?;
    core_step_school_day(db.conn(), d, direction).map_err(ApiError::from)
}

// ---------- Phase 4: Gradebook, Report Cards (PDF) & Exports ----------

#[tauri::command]
fn gradebook_term_marks(
    state: State<'_, AppState>,
    class_id: i64,
    term_id: i64,
) -> Result<GradebookTermMarksView, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_get_gradebook_term_marks(db.conn(), &actor, state.clock.today(), class_id, term_id)
        .map_err(ApiError::from)
}

#[tauri::command]
fn gradebook_assessments_load(
    state: State<'_, AppState>,
    class_id: i64,
    term_id: i64,
    subject_id: i64,
) -> Result<GradebookAssessmentsView, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_get_gradebook_assessments(
        db.conn(),
        &actor,
        state.clock.today(),
        class_id,
        term_id,
        subject_id,
    )
    .map_err(ApiError::from)
}

#[tauri::command]
fn gradebook_marks_save(
    state: State<'_, AppState>,
    input: SaveMarksInput,
) -> Result<GradebookAssessmentsView, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_save_gradebook_marks(db.conn_mut(), &actor, state.clock.today(), input)
        .map_err(ApiError::from)
}

#[tauri::command]
fn gradebook_assessments_save(
    state: State<'_, AppState>,
    input: SaveAssessmentsInput,
) -> Result<SaveAssessmentsResult, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_save_assessments(db.conn_mut(), &actor, state.clock.today(), input).map_err(ApiError::from)
}

#[tauri::command]
fn gradebook_setup_term(state: State<'_, AppState>, term_id: i64) -> Result<usize, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_setup_term_assessments(db.conn_mut(), &actor, term_id).map_err(ApiError::from)
}

#[tauri::command]
fn report_card_get(
    state: State<'_, AppState>,
    learner_id: i64,
    term_id: i64,
) -> Result<ReportCardView, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_get_report_card(db.conn(), &actor, state.clock.today(), learner_id, term_id)
        .map_err(ApiError::from)
}

#[tauri::command]
fn report_cards_class_list(
    state: State<'_, AppState>,
    class_id: i64,
    term_id: i64,
) -> Result<Vec<ReportCardListItem>, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_list_report_cards_for_class(db.conn(), &actor, state.clock.today(), class_id, term_id)
        .map_err(ApiError::from)
}

#[tauri::command]
fn report_comment_save(
    state: State<'_, AppState>,
    input: SaveReportCommentInput,
) -> Result<(), ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_save_report_comment(db.conn_mut(), &actor, input).map_err(ApiError::from)
}

#[tauri::command]
fn report_card_export_pdf(
    state: State<'_, AppState>,
    learner_id: i64,
    term_id: i64,
    dest_path: String,
) -> Result<String, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_export_report_card_pdf(
        db.conn(),
        &actor,
        state.clock.today(),
        learner_id,
        term_id,
        &PathBuf::from(dest_path),
    )
    .map_err(ApiError::from)
}

#[tauri::command]
fn report_cards_export_class_pdf(
    state: State<'_, AppState>,
    class_id: i64,
    term_id: i64,
    dest_dir: String,
) -> Result<Vec<String>, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_export_class_report_cards_pdf(
        db.conn(),
        &actor,
        state.clock.today(),
        class_id,
        term_id,
        &PathBuf::from(dest_dir),
    )
    .map_err(ApiError::from)
}

#[tauri::command]
fn export_gradebook_term_marks(
    state: State<'_, AppState>,
    class_id: i64,
    term_id: i64,
    format: ExportFormat,
    dest_path: String,
) -> Result<usize, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_export_gradebook_term_marks(
        db.conn(),
        &actor,
        state.clock.today(),
        class_id,
        term_id,
        &PathBuf::from(dest_path),
        format,
    )
    .map_err(ApiError::from)
}

#[tauri::command]
fn export_gradebook_assessments(
    state: State<'_, AppState>,
    class_id: i64,
    term_id: i64,
    subject_id: i64,
    format: ExportFormat,
    dest_path: String,
) -> Result<usize, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_export_gradebook_assessments(
        db.conn(),
        &actor,
        state.clock.today(),
        class_id,
        term_id,
        subject_id,
        &PathBuf::from(dest_path),
        format,
    )
    .map_err(ApiError::from)
}

#[tauri::command]
fn export_report_cards_summary(
    state: State<'_, AppState>,
    class_id: i64,
    term_id: i64,
    format: ExportFormat,
    dest_path: String,
) -> Result<usize, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_export_report_cards_summary(
        db.conn(),
        &actor,
        state.clock.today(),
        class_id,
        term_id,
        &PathBuf::from(dest_path),
        format,
    )
    .map_err(ApiError::from)
}

// ---------- Phase 5: Fees, Receipts & M-Pesa Daraja ----------

const MPESA_KEYRING_SERVICE: &str = "com.skulli.app";

fn load_mpesa_secrets() -> Option<MpesaSecrets> {
    let ck = keyring::Entry::new(MPESA_KEYRING_SERVICE, "mpesa_consumer_key")
        .ok()?
        .get_password()
        .ok()?;
    let cs = keyring::Entry::new(MPESA_KEYRING_SERVICE, "mpesa_consumer_secret")
        .ok()?
        .get_password()
        .ok()?;
    let pk = keyring::Entry::new(MPESA_KEYRING_SERVICE, "mpesa_passkey")
        .ok()?
        .get_password()
        .ok()?;
    if ck.is_empty() || cs.is_empty() || pk.is_empty() {
        None
    } else {
        Some(MpesaSecrets {
            consumer_key: ck,
            consumer_secret: cs,
            passkey: pk,
        })
    }
}

#[tauri::command]
fn fees_board_get(
    state: State<'_, AppState>,
    term_id: Option<i64>,
    class_id: Option<i64>,
    search: Option<String>,
) -> Result<FeesBoardView, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_get_fees_board(db.conn(), &actor, state.clock.today(), term_id, class_id, search)
        .map_err(ApiError::from)
}

#[tauri::command]
fn payment_record(
    state: State<'_, AppState>,
    input: RecordPaymentInput,
) -> Result<ReceiptView, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_record_payment(db.conn(), &actor, state.clock.today(), input).map_err(ApiError::from)
}

#[tauri::command]
fn payment_void(
    state: State<'_, AppState>,
    payment_id: i64,
    reason: String,
) -> Result<ReceiptView, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_void_payment(db.conn(), &actor, state.clock.today(), payment_id, reason)
        .map_err(ApiError::from)
}

#[tauri::command]
fn receipt_get(state: State<'_, AppState>, payment_id: i64) -> Result<ReceiptView, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_get_receipt(db.conn(), &actor, state.clock.today(), payment_id).map_err(ApiError::from)
}

#[tauri::command]
fn learner_latest_payment_id(
    state: State<'_, AppState>,
    learner_id: i64,
    term_id: Option<i64>,
) -> Result<Option<i64>, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_latest_payment_for_learner(db.conn(), &actor, learner_id, term_id).map_err(ApiError::from)
}

#[tauri::command]
fn receipt_export_pdf(
    state: State<'_, AppState>,
    payment_id: i64,
    dest_path: String,
) -> Result<String, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_export_receipt_pdf(
        db.conn(),
        &actor,
        state.clock.today(),
        payment_id,
        &PathBuf::from(dest_path),
    )
    .map_err(ApiError::from)
}

#[tauri::command]
fn export_fees_summary(
    state: State<'_, AppState>,
    term_id: Option<i64>,
    class_id: Option<i64>,
    format: ExportFormat,
    dest_path: String,
) -> Result<usize, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_export_fees_summary(
        db.conn(),
        &actor,
        state.clock.today(),
        term_id,
        class_id,
        &PathBuf::from(dest_path),
        format,
    )
    .map_err(ApiError::from)
}

#[tauri::command]
fn mpesa_config_get(state: State<'_, AppState>) -> Result<MpesaConfig, ApiError> {
    let db = state.db.lock().unwrap();
    let has_creds = load_mpesa_secrets().is_some();
    core_get_mpesa_config(db.conn(), has_creds).map_err(ApiError::from)
}

#[tauri::command]
fn mpesa_secrets_save(
    consumer_key: String,
    consumer_secret: String,
    passkey: String,
) -> Result<(), ApiError> {
    if consumer_key.trim().is_empty()
        || consumer_secret.trim().is_empty()
        || passkey.trim().is_empty()
    {
        return Err(ApiError {
            code: "VALIDATION_ERROR",
            message: "Consumer key, consumer secret, and passkey are all required".into(),
        });
    }
    let e1 = keyring::Entry::new(MPESA_KEYRING_SERVICE, "mpesa_consumer_key")
        .map_err(|e| ApiError { code: "KEYRING_ERROR", message: e.to_string() })?;
    let e2 = keyring::Entry::new(MPESA_KEYRING_SERVICE, "mpesa_consumer_secret")
        .map_err(|e| ApiError { code: "KEYRING_ERROR", message: e.to_string() })?;
    let e3 = keyring::Entry::new(MPESA_KEYRING_SERVICE, "mpesa_passkey")
        .map_err(|e| ApiError { code: "KEYRING_ERROR", message: e.to_string() })?;
    e1.set_password(consumer_key.trim())
        .map_err(|e| ApiError { code: "KEYRING_ERROR", message: e.to_string() })?;
    e2.set_password(consumer_secret.trim())
        .map_err(|e| ApiError { code: "KEYRING_ERROR", message: e.to_string() })?;
    e3.set_password(passkey.trim())
        .map_err(|e| ApiError { code: "KEYRING_ERROR", message: e.to_string() })?;
    Ok(())
}

#[tauri::command]
fn mpesa_secrets_clear() -> Result<(), ApiError> {
    for key in ["mpesa_consumer_key", "mpesa_consumer_secret", "mpesa_passkey"] {
        if let Ok(entry) = keyring::Entry::new(MPESA_KEYRING_SERVICE, key) {
            let _ = entry.delete_credential();
        }
    }
    Ok(())
}

#[tauri::command]
fn mpesa_stk_push(
    state: State<'_, AppState>,
    req: StkPushRequest,
) -> Result<StkPushResponse, ApiError> {
    let config = {
        let db = state.db.lock().unwrap();
        let actor = current_user(&state, &db)?;
        skulli_core::auth::require_role(
            &actor,
            &[skulli_core::auth::Role::Admin, skulli_core::auth::Role::Office],
        )
        .map_err(ApiError::from)?;
        core_get_mpesa_config(db.conn(), load_mpesa_secrets().is_some()).map_err(ApiError::from)?
    };
    let secrets = load_mpesa_secrets().ok_or_else(|| ApiError {
        code: "VALIDATION_ERROR",
        message: "M-Pesa API credentials are not configured in OS keyring. Add them in Settings.".into(),
    })?;
    core_initiate_stk_push(&config, &secrets, req).map_err(ApiError::from)
}

#[tauri::command]
fn mpesa_stk_query(
    state: State<'_, AppState>,
    checkout_request_id: String,
) -> Result<StkQueryResponse, ApiError> {
    let config = {
        let db = state.db.lock().unwrap();
        let actor = current_user(&state, &db)?;
        skulli_core::auth::require_role(
            &actor,
            &[skulli_core::auth::Role::Admin, skulli_core::auth::Role::Office],
        )
        .map_err(ApiError::from)?;
        core_get_mpesa_config(db.conn(), load_mpesa_secrets().is_some()).map_err(ApiError::from)?
    };
    let secrets = load_mpesa_secrets().ok_or_else(|| ApiError {
        code: "VALIDATION_ERROR",
        message: "M-Pesa API credentials are not configured in OS keyring.".into(),
    })?;
    core_query_stk_push(&config, &secrets, &checkout_request_id).map_err(ApiError::from)
}

// ---------- Phase 6: Dual Dashboards & Multi-Channel Communications ----------

fn keyring_get(key: &str) -> Option<String> {
    keyring::Entry::new(MPESA_KEYRING_SERVICE, key)
        .ok()?
        .get_password()
        .ok()
        .filter(|s| !s.is_empty())
}

fn keyring_key_for_comms(channel: &str) -> Result<&'static str, ApiError> {
    match channel.trim().to_lowercase().as_str() {
        "smtp" => Ok("smtp_password"),
        "whatsapp" => Ok("whatsapp_api_token"),
        "sms" => Ok("sms_api_key"),
        other => Err(ApiError {
            code: "VALIDATION_ERROR",
            message: format!("Unknown channel '{other}'"),
        }),
    }
}

#[tauri::command]
fn dashboard_admin_get(
    state: State<'_, AppState>,
    term_id: Option<i64>,
) -> Result<AdminDashboardView, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_get_admin_dashboard(db.conn(), &actor, state.clock.today(), term_id)
        .map_err(ApiError::from)
}

#[tauri::command]
fn dashboard_teacher_get(
    state: State<'_, AppState>,
    term_id: Option<i64>,
    teacher_id: Option<i64>,
) -> Result<TeacherDashboardView, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_get_teacher_dashboard(db.conn(), &actor, state.clock.today(), term_id, teacher_id)
        .map_err(ApiError::from)
}

#[tauri::command]
fn comms_config_get(state: State<'_, AppState>) -> Result<CommsConfigSummary, ApiError> {
    let db = state.db.lock().unwrap();
    core_get_comms_config(
        db.conn(),
        keyring_get("smtp_password").is_some(),
        keyring_get("whatsapp_api_token").is_some(),
        keyring_get("sms_api_key").is_some(),
    )
    .map_err(ApiError::from)
}

#[tauri::command]
fn comms_secret_save(channel: String, secret: String) -> Result<(), ApiError> {
    let key = keyring_key_for_comms(&channel)?;
    if secret.trim().is_empty() {
        return Err(ApiError {
            code: "VALIDATION_ERROR",
            message: "Secret value cannot be empty".into(),
        });
    }
    let entry = keyring::Entry::new(MPESA_KEYRING_SERVICE, key)
        .map_err(|e| ApiError { code: "KEYRING_ERROR", message: e.to_string() })?;
    entry
        .set_password(secret.trim())
        .map_err(|e| ApiError { code: "KEYRING_ERROR", message: e.to_string() })?;
    Ok(())
}

#[tauri::command]
fn comms_secret_clear(channel: String) -> Result<(), ApiError> {
    let key = keyring_key_for_comms(&channel)?;
    if let Ok(entry) = keyring::Entry::new(MPESA_KEYRING_SERVICE, key) {
        let _ = entry.delete_credential();
    }
    Ok(())
}

#[tauri::command]
fn comms_templates_list(state: State<'_, AppState>) -> Result<Vec<EmailTemplateDto>, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_list_templates(db.conn(), &actor).map_err(ApiError::from)
}

#[tauri::command]
fn comms_template_save(
    state: State<'_, AppState>,
    key: String,
    subject: String,
    body: String,
) -> Result<EmailTemplateDto, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_save_template(db.conn(), &actor, &key, &subject, &body).map_err(ApiError::from)
}

#[tauri::command]
fn comms_preview_audience(
    state: State<'_, AppState>,
    input: PreviewAudienceInput,
) -> Result<Vec<RenderedMessagePreview>, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_preview_audience_messages(db.conn(), &actor, state.clock.today(), input)
        .map_err(ApiError::from)
}

#[tauri::command]
fn comms_queue_messages(
    state: State<'_, AppState>,
    input: QueueMessagesInput,
) -> Result<Vec<OutboxItem>, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_queue_messages(db.conn(), &actor, input).map_err(ApiError::from)
}

#[tauri::command]
fn comms_outbox_list(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> Result<Vec<OutboxItem>, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_list_outbox(db.conn(), &actor, limit).map_err(ApiError::from)
}

#[tauri::command]
fn comms_outbox_delete(state: State<'_, AppState>, id: i64) -> Result<(), ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_delete_outbox_pending(db.conn(), &actor, id).map_err(ApiError::from)
}

#[tauri::command]
fn comms_send_outbox_item(
    state: State<'_, AppState>,
    id: i64,
) -> Result<OutboxItem, ApiError> {
    let smtp_pwd = keyring_get("smtp_password");
    let wa_tok = keyring_get("whatsapp_api_token");
    let sms_key = keyring_get("sms_api_key");
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_dispatch_outbox_item(
        db.conn(),
        &actor,
        id,
        smtp_pwd.as_deref(),
        wa_tok.as_deref(),
        sms_key.as_deref(),
    )
    .map_err(ApiError::from)
}

#[tauri::command]
fn comms_send_pending_batch(
    state: State<'_, AppState>,
    ids: Vec<i64>,
) -> Result<Vec<OutboxItem>, ApiError> {
    let smtp_pwd = keyring_get("smtp_password");
    let wa_tok = keyring_get("whatsapp_api_token");
    let sms_key = keyring_get("sms_api_key");
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    let mut results = Vec::with_capacity(ids.len());
    for id in ids {
        results.push(
            core_dispatch_outbox_item(
                db.conn(),
                &actor,
                id,
                smtp_pwd.as_deref(),
                wa_tok.as_deref(),
                sms_key.as_deref(),
            )
            .map_err(ApiError::from)?,
        );
    }
    Ok(results)
}

// ---------- Phase 7: Backups, Audit Log, Cron Jobs & Year-End Wizard ----------

fn load_comms_secrets() -> CommsSecretsOwned {
    CommsSecretsOwned {
        smtp_password: keyring_get("smtp_password"),
        whatsapp_token: keyring_get("whatsapp_api_token"),
        sms_api_key: keyring_get("sms_api_key"),
    }
}

#[tauri::command]
fn backup_create(
    state: State<'_, AppState>,
    dest_path: Option<String>,
) -> Result<BackupInfo, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    let custom = dest_path.map(PathBuf::from);
    core_create_backup(db.conn(), Some(&actor), &state.data_dir, custom.as_deref())
        .map_err(ApiError::from)
}

#[tauri::command]
fn backups_list(state: State<'_, AppState>) -> Result<Vec<BackupInfo>, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    skulli_core::auth::require_role(&actor, &[skulli_core::auth::Role::Admin])
        .map_err(ApiError::from)?;
    core_list_backups(&state.data_dir).map_err(ApiError::from)
}

#[tauri::command]
fn backup_verify(state: State<'_, AppState>, path: String) -> Result<BackupVerifyInfo, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    skulli_core::auth::require_role(&actor, &[skulli_core::auth::Role::Admin])
        .map_err(ApiError::from)?;
    core_verify_backup(&PathBuf::from(path)).map_err(ApiError::from)
}

#[tauri::command]
fn backup_restore(
    state: State<'_, AppState>,
    backup_path: String,
) -> Result<BackupVerifyInfo, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    skulli_core::auth::require_role(&actor, &[skulli_core::auth::Role::Admin])
        .map_err(ApiError::from)?;
    let info = core_restore_backup_file(&state.db_path, &PathBuf::from(backup_path), &state.data_dir)
        .map_err(ApiError::from)?;
    // Re-open the restored database inside the mutex so all subsequent calls see the new state.
    *db = Database::open(&state.db_path).map_err(ApiError::from)?;
    Ok(info)
}

#[tauri::command]
fn audit_log_list(
    state: State<'_, AppState>,
    filter: AuditFilter,
) -> Result<Vec<AuditLogEntry>, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_query_audit_log(db.conn(), &actor, filter).map_err(ApiError::from)
}

#[tauri::command]
fn export_audit_log(
    state: State<'_, AppState>,
    filter: AuditFilter,
    format: ExportFormat,
    dest_path: String,
) -> Result<usize, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_export_audit_log(db.conn(), &actor, filter, &PathBuf::from(dest_path), format)
        .map_err(ApiError::from)
}

#[tauri::command]
fn cron_jobs_list(state: State<'_, AppState>) -> Result<Vec<CronJobDto>, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_list_cron_jobs(db.conn(), &actor).map_err(ApiError::from)
}

#[tauri::command]
fn cron_job_update(
    state: State<'_, AppState>,
    input: UpdateCronJobInput,
) -> Result<CronJobDto, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_update_cron_job(db.conn(), &actor, input).map_err(ApiError::from)
}

#[tauri::command]
fn cron_job_run_now(
    state: State<'_, AppState>,
    job_key: String,
) -> Result<CronJobRunDto, ApiError> {
    let secrets = load_comms_secrets();
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_run_cron_job_now(
        db.conn(),
        Some(&actor),
        state.clock.today(),
        &state.data_dir,
        &job_key,
        &secrets,
    )
    .map_err(ApiError::from)
}

#[tauri::command]
fn cron_runs_list(
    state: State<'_, AppState>,
    job_key: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<CronJobRunDto>, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_list_cron_runs(db.conn(), &actor, job_key, limit).map_err(ApiError::from)
}

#[tauri::command]
fn yearend_preview(
    state: State<'_, AppState>,
    source_year_id: Option<i64>,
) -> Result<YearEndPreview, ApiError> {
    let db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_preview_year_end(db.conn(), &actor, source_year_id).map_err(ApiError::from)
}

#[tauri::command]
fn yearend_execute(
    state: State<'_, AppState>,
    input: ExecuteYearEndInput,
) -> Result<YearEndReport, ApiError> {
    let mut db = state.db.lock().unwrap();
    let actor = current_user(&state, &db)?;
    core_execute_year_end(db.conn_mut(), &actor, input).map_err(ApiError::from)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| PathBuf::from("."));
            std::fs::create_dir_all(&data_dir)?;
            let db_path = data_dir.join("skulli.db");
            let db = Database::open(&db_path)?;

            let is_demo = get_setting(db.conn(), "demo_mode")
                .ok()
                .flatten()
                .map(|v| v == "true" || v == "Yes" || v == "1")
                .unwrap_or(false);
            let demo_today = if is_demo {
                get_setting(db.conn(), "demo_today")
                    .ok()
                    .flatten()
                    .and_then(|s| parse_iso_date(&s))
            } else {
                None
            };

            let app_clock = Arc::new(AppClock::new(demo_today));
            app.manage(AppState {
                db: Mutex::new(db),
                clock: Arc::clone(&app_clock),
                current_user_id: Mutex::new(None),
                data_dir: data_dir.clone(),
                db_path: db_path.clone(),
            });

            // Background cron ticker (checks every 60s in EAT UTC+03:00)
            let app_handle = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_secs(60));
                let now_eat = eat_now();
                let secrets = load_comms_secrets();
                let state = app_handle.state::<AppState>();
                let today = state.clock.today();
                if let Ok(db) = state.db.lock() {
                    let _ = core_run_due_cron_jobs(db.conn(), now_eat, today, &data_dir, &secrets);
                };
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // Phase 1
            auth_status,
            auth_bootstrap_admin,
            auth_login,
            auth_logout,
            users_list,
            user_save,
            user_reset_password,
            user_set_active,
            clock_get,
            clock_set_override,
            settings_get_all,
            settings_update,
            school_logo_set,
            school_logo_get_data_url,
            admin_lists_get,
            grade_save,
            grade_fee_save,
            optional_fee_save,
            subject_save,
            assessment_type_save,
            grade_band_save,
            pay_method_save,
            lookup_item_save,
            import_xlsm_preview,
            import_xlsm_commit,
            demo_clear_sample_data,
            photos_set_folder,
            sidebar_badges_get,
            // Phase 2
            learners_list,
            learner_get_detail,
            learner_term_glance,
            learner_save,
            learner_archive,
            learner_set_photo,
            learner_remove_photo,
            photo_read_data_url,
            payment_plan_save,
            payment_plan_close,
            classes_list,
            class_get_detail,
            class_save,
            class_archive,
            teachers_list,
            teacher_get_detail,
            teacher_save,
            teacher_archive,
            academic_years_list,
            academic_year_save,
            calendar_get_month,
            term_save,
            term_set_current,
            holiday_save,
            holiday_delete,
            key_date_save,
            key_date_delete,
            export_list,
            // Phase 3
            today_get_overview,
            register_load,
            register_save,
            register_mark_single_today,
            attendance_class_status_for_date,
            attendance_step_school_day,
            // Phase 4
            gradebook_term_marks,
            gradebook_assessments_load,
            gradebook_marks_save,
            gradebook_assessments_save,
            gradebook_setup_term,
            report_card_get,
            report_cards_class_list,
            report_comment_save,
            report_card_export_pdf,
            report_cards_export_class_pdf,
            export_gradebook_term_marks,
            export_gradebook_assessments,
            export_report_cards_summary,
            // Phase 5
            fees_board_get,
            payment_record,
            payment_void,
            receipt_get,
            learner_latest_payment_id,
            receipt_export_pdf,
            export_fees_summary,
            mpesa_config_get,
            mpesa_secrets_save,
            mpesa_secrets_clear,
            mpesa_stk_push,
            mpesa_stk_query,
            // Phase 6
            dashboard_admin_get,
            dashboard_teacher_get,
            comms_config_get,
            comms_secret_save,
            comms_secret_clear,
            comms_templates_list,
            comms_template_save,
            comms_preview_audience,
            comms_queue_messages,
            comms_outbox_list,
            comms_outbox_delete,
            comms_send_outbox_item,
            comms_send_pending_batch,
            // Phase 7
            backup_create,
            backups_list,
            backup_verify,
            backup_restore,
            audit_log_list,
            export_audit_log,
            cron_jobs_list,
            cron_job_update,
            cron_job_run_now,
            cron_runs_list,
            yearend_preview,
            yearend_execute,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Skulli");
}
