use chrono::NaiveDate;
use skulli_core::auth::{bootstrap_admin, Role, UserDto};
use skulli_core::comms::{
    dispatch_outbox_item, get_comms_config, list_outbox, list_templates,
    preview_audience_messages, queue_messages, render_template_text, save_template,
    PreviewAudienceInput, QueueMessageItem, QueueMessagesInput, TemplateContext,
};
use skulli_core::dashboard::{get_admin_dashboard, get_teacher_dashboard};
use skulli_core::db::Database;
use skulli_core::importer::{import_xlsm, ImportOptions};
use std::path::PathBuf;

fn xlsm_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../School_Management.xlsm")
        .canonicalize()
        .expect("School_Management.xlsm should exist")
}

fn setup_imported_db() -> (Database, UserDto, NaiveDate) {
    let mut db = Database::open_in_memory().expect("in-memory db");
    let admin = bootstrap_admin(db.conn_mut(), "admin", "Admin User", "Password123!")
        .expect("bootstrap admin");
    let _report = import_xlsm(
        db.conn_mut(),
        Some(admin.id),
        &xlsm_path(),
        ImportOptions {
            as_demo_mode: true,
            pictures_folder: None,
        },
    )
    .expect("import xlsm");
    let today = NaiveDate::from_ymd_opt(2026, 11, 4).unwrap();
    (db, admin, today)
}

#[test]
fn admin_and_teacher_dashboards_match_acceptance_and_rbac() {
    let (db, admin, today) = setup_imported_db();

    // 1. Admin dashboard acceptance checks
    let ad = get_admin_dashboard(db.conn(), &admin, today, None).expect("admin dashboard");
    assert_eq!(ad.active_learners, 280);
    assert_eq!(ad.total_classes, 14);
    assert_eq!(ad.at_risk_count, 6);
    assert_eq!(ad.watch_list_count, 36);
    assert_eq!(ad.billed_minor, 146_475_00);
    assert_eq!(ad.paid_minor, 135_450_00);
    assert_eq!(ad.balance_minor, 11_025_00);
    assert_eq!(ad.overdue_learners, 29);
    assert_eq!(ad.overdue_minor, 8_655_00);
    assert_eq!(ad.class_leaderboard.len(), 14);
    assert!(!ad.heatmap_dates.is_empty());
    assert_eq!(ad.heatmap_classes.len(), 14);
    assert_eq!(
        ad.heatmap_cells.len(),
        ad.heatmap_dates.len() * ad.heatmap_classes.len()
    );
    assert!(!ad.weekly_attendance.is_empty());
    assert!(!ad.grade_spread.is_empty());
    assert!(!ad.top_improvers.is_empty());

    // 2. Teacher dashboard scoped strictly to own classes
    let first_teacher_id = ad
        .teachers
        .iter()
        .find(|t| t.homeroom_count > 0)
        .expect("teacher with homeroom class")
        .id;
    let teacher_user = UserDto {
        id: 200,
        username: "teacher1".into(),
        display_name: "Teacher One".into(),
        role: Role::Teacher,
        teacher_id: Some(first_teacher_id),
        teacher_name: Some("Teacher One".into()),
        active: true,
        created_at: String::new(),
    };

    // Teacher cannot access Admin dashboard
    assert!(get_admin_dashboard(db.conn(), &teacher_user, today, None).is_err());

    // Teacher dashboard ignores teacher_id_override and stays scoped
    let td = get_teacher_dashboard(db.conn(), &teacher_user, today, None, Some(999_999))
        .expect("teacher dashboard");
    assert_eq!(td.teacher_id, first_teacher_id);
    assert!(!td.my_classes.is_empty());
    assert!(td.my_learner_count > 0 && td.my_learner_count < 280);
    assert!(td.register_compliance_pct.is_some());
    assert!(td.marking_completion_pct.is_some());
    assert!(!td.subject_performance.is_empty());
    assert!(!td.heatmap_cells.is_empty());
}

#[test]
fn comms_tags_preview_queue_and_offline_dispatch() {
    let (db, admin, today) = setup_imported_db();

    // 1. All 12 template tags render accurately
    let ctx = TemplateContext {
        guardian: "Amina Otieno".into(),
        first: "Brian".into(),
        last: "Otieno".into(),
        class_name: "Grade 5A".into(),
        date: "2026-11-04".into(),
        term: "Term 3".into(),
        details: "- Attendance 82%".into(),
        balance: "KES 5,000".into(),
        overdue: "KES 3,000".into(),
        due: "2026-10-15".into(),
        school: "Skulli Academy".into(),
        contact: "0700111222".into(),
    };
    let rendered = render_template_text(
        "{Guardian}|{First}|{Last}|{Class}|{Date}|{Term}|{Details}|{Balance}|{Overdue}|{Due}|{School}|{Contact}",
        &ctx,
    );
    assert_eq!(
        rendered,
        "Amina Otieno|Brian|Otieno|Grade 5A|2026-11-04|Term 3|- Attendance 82%|KES 5,000|KES 3,000|2026-10-15|Skulli Academy|0700111222"
    );

    // 2. Comms config defaults are offline-safe
    let cfg = get_comms_config(db.conn(), false, false, false).expect("comms config");
    assert!(!cfg.whatsapp.enabled);
    assert!(!cfg.sms.enabled);
    assert_eq!(cfg.sms.provider, "africastalking");

    // 3. Templates list & update
    let tpls = list_templates(db.conn(), &admin).expect("list templates");
    assert_eq!(tpls.len(), 4);
    let updated = save_template(
        db.conn(),
        &admin,
        "fees",
        "Reminder for {First}",
        "Dear {Guardian}, {Overdue} overdue for {Term}.",
    )
    .expect("save template");
    assert_eq!(updated.subject, "Reminder for {First}");

    // 4. Audience preview counts match acceptance metrics
    let at_risk = preview_audience_messages(
        db.conn(),
        &admin,
        today,
        PreviewAudienceInput {
            audience: "at_risk".into(),
            channel: "email".into(),
            template_key: "risk".into(),
            term_id: None,
            learner_id: None,
            custom_subject: None,
            custom_body: None,
        },
    )
    .expect("at_risk preview");
    assert_eq!(at_risk.len(), 6);

    let overdue = preview_audience_messages(
        db.conn(),
        &admin,
        today,
        PreviewAudienceInput {
            audience: "overdue_fees".into(),
            channel: "sms".into(),
            template_key: "fees".into(),
            term_id: None,
            learner_id: None,
            custom_subject: None,
            custom_body: None,
        },
    )
    .expect("overdue preview");
    assert_eq!(overdue.len(), 29);

    // 5. Queue messages for email, whatsapp, and sms; offline dispatch records 'failed' gracefully
    let q = queue_messages(
        db.conn(),
        &admin,
        QueueMessagesInput {
            channel: "whatsapp".into(),
            template_key: "fees".into(),
            items: vec![QueueMessageItem {
                learner_id: Some(overdue[0].learner_id),
                recipient_email: String::new(),
                recipient_phone: "0712345678".into(),
                subject: overdue[0].subject.clone(),
                body: overdue[0].body.clone(),
                attachment_path: None,
            }],
        },
    )
    .expect("queue whatsapp");
    assert_eq!(q.len(), 1);
    assert_eq!(q[0].status, "pending");
    assert_eq!(q[0].channel, "whatsapp");

    let dispatched = dispatch_outbox_item(db.conn(), &admin, q[0].id, None, None, None)
        .expect("graceful offline dispatch");
    assert_eq!(dispatched.status, "failed");
    assert!(dispatched
        .error_message
        .as_deref()
        .unwrap_or("")
        .contains("disabled"));

    let outbox = list_outbox(db.conn(), &admin, Some(10)).expect("list outbox");
    assert_eq!(outbox.len(), 1);
}
