use crate::audit::write_audit;
use crate::auth::{require_role, Role, UserDto};
use crate::engine::compute_term_summary;
use crate::error::{CoreError, CoreResult};
use crate::mpesa::normalize_kenyan_phone;
use crate::settings::get_setting;
use chrono::{NaiveDate, Utc};
use lettre::message::{header::ContentType, Attachment, Mailbox, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{Message, SmtpTransport, Transport};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub from: String,
    pub tls: bool,
    pub has_password: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WhatsappConfig {
    pub enabled: bool,
    pub phone_number_id: String,
    pub api_version: String,
    pub has_token: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SmsConfig {
    pub enabled: bool,
    pub provider: String, // "africastalking"
    pub env: String,      // "sandbox" | "production"
    pub username: String,
    pub sender_id: String,
    pub has_api_key: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommsConfigSummary {
    pub smtp: SmtpConfig,
    pub whatsapp: WhatsappConfig,
    pub sms: SmsConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailTemplateDto {
    pub id: i64,
    pub key: String,
    pub label: String,
    pub subject: String,
    pub body: String,
}

#[derive(Debug, Clone)]
pub struct TemplateContext {
    pub guardian: String,
    pub first: String,
    pub last: String,
    pub class_name: String,
    pub date: String,
    pub term: String,
    pub details: String,
    pub balance: String,
    pub overdue: String,
    pub due: String,
    pub school: String,
    pub contact: String,
}

pub fn render_template_text(template: &str, ctx: &TemplateContext) -> String {
    template
        .replace("{Guardian}", &ctx.guardian)
        .replace("{First}", &ctx.first)
        .replace("{Last}", &ctx.last)
        .replace("{Class}", &ctx.class_name)
        .replace("{Date}", &ctx.date)
        .replace("{Term}", &ctx.term)
        .replace("{Details}", &ctx.details)
        .replace("{Balance}", &ctx.balance)
        .replace("{Overdue}", &ctx.overdue)
        .replace("{Due}", &ctx.due)
        .replace("{School}", &ctx.school)
        .replace("{Contact}", &ctx.contact)
}

#[derive(Debug, Clone, Deserialize)]
pub struct PreviewAudienceInput {
    pub audience: String, // "absent_today" | "at_risk" | "overdue_fees" | "single_learner"
    pub channel: String,  // "email" | "whatsapp" | "sms"
    pub template_key: String,
    pub term_id: Option<i64>,
    pub learner_id: Option<i64>,
    pub custom_subject: Option<String>,
    pub custom_body: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderedMessagePreview {
    pub learner_id: i64,
    pub learner_name: String,
    pub class_code: String,
    pub guardian_name: String,
    pub recipient_email: String,
    pub recipient_phone: String,
    pub subject: String,
    pub body: String,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct QueueMessageItem {
    pub learner_id: Option<i64>,
    pub recipient_email: String,
    pub recipient_phone: String,
    pub subject: String,
    pub body: String,
    pub attachment_path: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct QueueMessagesInput {
    pub channel: String, // "email" | "whatsapp" | "sms"
    pub template_key: String,
    pub items: Vec<QueueMessageItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutboxItem {
    pub id: i64,
    pub channel: String,
    pub template_key: String,
    pub learner_id: Option<i64>,
    pub learner_name: Option<String>,
    pub recipient_email: String,
    pub recipient_phone: String,
    pub subject: String,
    pub body: String,
    pub attachment_path: Option<String>,
    pub status: String, // "pending" | "sent" | "failed"
    pub error_message: Option<String>,
    pub sent_at: Option<String>,
    pub created_at: String,
}

pub fn get_comms_config(
    conn: &Connection,
    has_smtp_password: bool,
    has_whatsapp_token: bool,
    has_sms_api_key: bool,
) -> CoreResult<CommsConfigSummary> {
    let smtp = SmtpConfig {
        host: get_setting(conn, "smtp_host")?.unwrap_or_default(),
        port: get_setting(conn, "smtp_port")?
            .and_then(|v| v.parse().ok())
            .unwrap_or(587),
        username: get_setting(conn, "smtp_username")?.unwrap_or_default(),
        from: get_setting(conn, "smtp_from")?.unwrap_or_default(),
        tls: get_setting(conn, "smtp_tls")?
            .map(|v| v != "false" && v != "No" && v != "0")
            .unwrap_or(true),
        has_password: has_smtp_password,
    };
    let whatsapp = WhatsappConfig {
        enabled: get_setting(conn, "whatsapp_enabled")?
            .map(|v| v == "true" || v == "Yes" || v == "1")
            .unwrap_or(false),
        phone_number_id: get_setting(conn, "whatsapp_phone_number_id")?.unwrap_or_default(),
        api_version: get_setting(conn, "whatsapp_api_version")?
            .filter(|v| !v.trim().is_empty())
            .unwrap_or_else(|| "v21.0".into()),
        has_token: has_whatsapp_token,
    };
    let sms = SmsConfig {
        enabled: get_setting(conn, "sms_enabled")?
            .map(|v| v == "true" || v == "Yes" || v == "1")
            .unwrap_or(false),
        provider: get_setting(conn, "sms_provider")?
            .filter(|v| !v.trim().is_empty())
            .unwrap_or_else(|| "africastalking".into()),
        env: get_setting(conn, "sms_env")?
            .map(|v| {
                if v.eq_ignore_ascii_case("production") {
                    "production"
                } else {
                    "sandbox"
                }
                .to_string()
            })
            .unwrap_or_else(|| "sandbox".into()),
        username: get_setting(conn, "sms_username")?
            .filter(|v| !v.trim().is_empty())
            .unwrap_or_else(|| "sandbox".into()),
        sender_id: get_setting(conn, "sms_sender_id")?.unwrap_or_default(),
        has_api_key: has_sms_api_key,
    };
    Ok(CommsConfigSummary {
        smtp,
        whatsapp,
        sms,
    })
}

pub fn list_templates(conn: &Connection, actor: &UserDto) -> CoreResult<Vec<EmailTemplateDto>> {
    require_role(actor, &[Role::Admin, Role::Office])?;
    let mut stmt = conn.prepare(
        "SELECT id, key, label, subject, body FROM email_template ORDER BY id ASC",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok(EmailTemplateDto {
                id: r.get(0)?,
                key: r.get(1)?,
                label: r.get(2)?,
                subject: r.get(3)?,
                body: r.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn save_template(
    conn: &Connection,
    actor: &UserDto,
    key: &str,
    subject: &str,
    body: &str,
) -> CoreResult<EmailTemplateDto> {
    require_role(actor, &[Role::Admin, Role::Office])?;
    let updated = conn.execute(
        "UPDATE email_template SET subject = ?1, body = ?2 WHERE key = ?3",
        params![subject.trim(), body, key.trim()],
    )?;
    if updated == 0 {
        return Err(CoreError::NotFound(format!("Template '{key}' not found")));
    }
    write_audit(
        conn,
        Some(actor.id),
        "update_template",
        "email_template",
        key,
        &format!("Updated communication template '{key}'"),
        None,
        Some(&json!({ "key": key, "subject": subject.trim() })),
    )?;
    conn.query_row(
        "SELECT id, key, label, subject, body FROM email_template WHERE key = ?1",
        params![key.trim()],
        |r| {
            Ok(EmailTemplateDto {
                id: r.get(0)?,
                key: r.get(1)?,
                label: r.get(2)?,
                subject: r.get(3)?,
                body: r.get(4)?,
            })
        },
    )
    .map_err(CoreError::from)
}

fn fmt_money(minor: i64, sym: &str, dec: usize) -> String {
    format!("{sym}{:.dec$}", minor as f64 / 100.0)
}

pub fn preview_audience_messages(
    conn: &Connection,
    actor: &UserDto,
    today: NaiveDate,
    input: PreviewAudienceInput,
) -> CoreResult<Vec<RenderedMessagePreview>> {
    require_role(actor, &[Role::Admin, Role::Office])?;

    let channel = input.channel.trim().to_lowercase();
    if !["email", "whatsapp", "sms"].contains(&channel.as_str()) {
        return Err(CoreError::Validation(format!(
            "Unsupported channel '{channel}'"
        )));
    }

    let term_id = if let Some(tid) = input.term_id {
        tid
    } else if let Some(cur) = get_setting(conn, "current_term_id")?.and_then(|v| v.parse().ok()) {
        cur
    } else {
        conn.query_row(
            "SELECT id FROM term ORDER BY start_date DESC LIMIT 1",
            [],
            |r| r.get(0),
        )?
    };

    let summary = compute_term_summary(conn, term_id, today)?;
    let school = get_setting(conn, "school_name")?.unwrap_or_else(|| "School".into());
    let contact = get_setting(conn, "school_contact")?.unwrap_or_default();
    let sym = get_setting(conn, "currency_symbol")?.unwrap_or_else(|| "KES ".into());
    let dec: usize = get_setting(conn, "currency_decimals")?
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let risk_att: f64 = get_setting(conn, "risk_attendance")?
        .and_then(|v| v.parse().ok())
        .map(|v: f64| if v > 1.0 { v / 100.0 } else { v })
        .unwrap_or(0.9);
    let risk_drop: f64 = get_setting(conn, "risk_drop")?
        .and_then(|v| v.parse().ok())
        .unwrap_or(5.0);

    let (tpl_subject, tpl_body): (String, String) = conn
        .query_row(
            "SELECT subject, body FROM email_template WHERE key = ?1",
            params![input.template_key],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .unwrap_or_else(|| (String::new(), String::new()));

    let subj_tpl = input
        .custom_subject
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or(&tpl_subject);
    let body_tpl = input
        .custom_body
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or(&tpl_body);

    // Primary guardian map
    let mut guardians: HashMap<i64, (String, String, String)> = HashMap::new();
    {
        let mut stmt = conn.prepare(
            "SELECT lg.learner_id, COALESCE(g.name, ''), COALESCE(g.phone, ''), COALESCE(g.email, '')
             FROM learner_guardian lg
             JOIN guardian g ON g.id = lg.guardian_id
             ORDER BY lg.is_primary DESC, g.id ASC",
        )?;
        for row in stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })? {
            let (lid, name, phone, email) = row?;
            guardians.entry(lid).or_insert((name, phone, email));
        }
    }

    let today_s = today.format("%Y-%m-%d").to_string();
    let absent_today_ids: HashSet<i64> = if input.audience == "absent_today" {
        let mut stmt = conn.prepare(
            "SELECT DISTINCT am.learner_id
             FROM attendance_mark am
             JOIN register r ON r.id = am.register_id
             WHERE r.register_date = ?1 AND am.mark = 'A'",
        )?;
        let ids = stmt
            .query_map(params![today_s], |r| r.get::<_, i64>(0))?
            .collect::<Result<HashSet<_>, _>>()?;
        ids
    } else {
        HashSet::new()
    };

    let targets: Vec<_> = summary
        .learners
        .iter()
        .filter(|l| match input.audience.as_str() {
            "absent_today" => absent_today_ids.contains(&l.learner_id),
            "at_risk" => l.is_at_risk,
            "overdue_fees" => l.is_overdue,
            "single_learner" => input.learner_id == Some(l.learner_id),
            _ => false,
        })
        .collect();

    let mut out = Vec::with_capacity(targets.len());
    for l in targets {
        let (gname, raw_phone, email) = guardians
            .get(&l.learner_id)
            .cloned()
            .unwrap_or_else(|| ("Guardian".into(), String::new(), String::new()));

        let mut detail_parts = Vec::new();
        if let Some(att) = l.attendance_pct {
            if att < risk_att {
                detail_parts.push(format!("- Attendance is {:.1}%", att * 100.0));
            }
        }
        if let Some(chg) = l.avg_change {
            if chg <= -risk_drop {
                detail_parts.push(format!("- Average dropped by {:.1} points", chg.abs()));
            }
        }
        if l.is_overdue {
            detail_parts.push(format!(
                "- Overdue fees: {}",
                fmt_money(l.overdue_minor, &sym, dec)
            ));
        }
        let details = detail_parts.join("\n");

        let ctx = TemplateContext {
            guardian: if gname.trim().is_empty() {
                "Guardian".into()
            } else {
                gname.clone()
            },
            first: l.first_name.clone(),
            last: l.last_name.clone(),
            class_name: l.class_code.clone(),
            date: today_s.clone(),
            term: summary.term_name.clone(),
            details,
            balance: fmt_money(l.balance_minor.max(0), &sym, dec),
            overdue: fmt_money(l.overdue_minor, &sym, dec),
            due: summary.fees_due_date.clone().unwrap_or_default(),
            school: school.clone(),
            contact: contact.clone(),
        };

        let normalized_phone = if raw_phone.trim().is_empty() {
            String::new()
        } else {
            normalize_kenyan_phone(&raw_phone).unwrap_or_else(|_| raw_phone.trim().to_string())
        };

        let warning = match channel.as_str() {
            "email" if email.trim().is_empty() => Some("Missing guardian email".into()),
            "whatsapp" | "sms" if normalized_phone.is_empty() => {
                Some("Missing guardian phone".into())
            }
            "whatsapp" | "sms" if normalize_kenyan_phone(&raw_phone).is_err() => {
                Some("Invalid Kenyan phone format".into())
            }
            _ => None,
        };

        out.push(RenderedMessagePreview {
            learner_id: l.learner_id,
            learner_name: format!("{} {}", l.first_name, l.last_name).trim().to_string(),
            class_code: l.class_code.clone(),
            guardian_name: gname,
            recipient_email: email.trim().to_string(),
            recipient_phone: normalized_phone,
            subject: render_template_text(subj_tpl, &ctx),
            body: render_template_text(body_tpl, &ctx),
            warning,
        });
    }

    Ok(out)
}

pub fn queue_messages(
    conn: &Connection,
    actor: &UserDto,
    input: QueueMessagesInput,
) -> CoreResult<Vec<OutboxItem>> {
    require_role(actor, &[Role::Admin, Role::Office])?;
    let channel = input.channel.trim().to_lowercase();
    if !["email", "whatsapp", "sms"].contains(&channel.as_str()) {
        return Err(CoreError::Validation(format!(
            "Unsupported channel '{channel}'"
        )));
    }
    if input.items.is_empty() {
        return Err(CoreError::Validation("No messages to queue".into()));
    }

    let now = Utc::now().to_rfc3339();
    let mut ids = Vec::with_capacity(input.items.len());
    for item in &input.items {
        conn.execute(
            "INSERT INTO email_outbox
                (channel, template_key, learner_id, recipient_email, recipient_phone, subject, body, attachment_path, status, created_by_user_id, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'pending', ?9, ?10)",
            params![
                channel,
                input.template_key.trim(),
                item.learner_id,
                item.recipient_email.trim(),
                item.recipient_phone.trim(),
                item.subject.trim(),
                item.body,
                item.attachment_path,
                actor.id,
                now
            ],
        )?;
        ids.push(conn.last_insert_rowid());
    }

    write_audit(
        conn,
        Some(actor.id),
        "queue_messages",
        "email_outbox",
        &channel,
        &format!("Queued {} {channel} message(s)", ids.len()),
        None,
        Some(&json!({ "channel": channel, "count": ids.len(), "template_key": input.template_key })),
    )?;

    let mut queued = Vec::with_capacity(ids.len());
    for id in ids {
        queued.push(get_outbox_item(conn, id)?);
    }
    Ok(queued)
}

fn get_outbox_item(conn: &Connection, id: i64) -> CoreResult<OutboxItem> {
    conn.query_row(
        "SELECT o.id, o.channel, o.template_key, o.learner_id,
                CASE WHEN l.id IS NULL THEN NULL ELSE TRIM(l.first_name || ' ' || l.last_name) END,
                o.recipient_email, o.recipient_phone, o.subject, o.body,
                o.attachment_path, o.status, o.error_message, o.sent_at, o.created_at
         FROM email_outbox o
         LEFT JOIN learner l ON l.id = o.learner_id
         WHERE o.id = ?1",
        params![id],
        |r| {
            Ok(OutboxItem {
                id: r.get(0)?,
                channel: r.get(1)?,
                template_key: r.get(2)?,
                learner_id: r.get(3)?,
                learner_name: r.get(4)?,
                recipient_email: r.get(5)?,
                recipient_phone: r.get(6)?,
                subject: r.get(7)?,
                body: r.get(8)?,
                attachment_path: r.get(9)?,
                status: r.get(10)?,
                error_message: r.get(11)?,
                sent_at: r.get(12)?,
                created_at: r.get(13)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| CoreError::NotFound(format!("Outbox item #{id} not found")))
}

pub fn list_outbox(
    conn: &Connection,
    actor: &UserDto,
    limit: Option<usize>,
) -> CoreResult<Vec<OutboxItem>> {
    require_role(actor, &[Role::Admin, Role::Office])?;
    let lim = limit.unwrap_or(100) as i64;
    let mut stmt = conn.prepare(
        "SELECT o.id, o.channel, o.template_key, o.learner_id,
                CASE WHEN l.id IS NULL THEN NULL ELSE TRIM(l.first_name || ' ' || l.last_name) END,
                o.recipient_email, o.recipient_phone, o.subject, o.body,
                o.attachment_path, o.status, o.error_message, o.sent_at, o.created_at
         FROM email_outbox o
         LEFT JOIN learner l ON l.id = o.learner_id
         ORDER BY o.id DESC
         LIMIT ?1",
    )?;
    let rows = stmt
        .query_map(params![lim], |r| {
            Ok(OutboxItem {
                id: r.get(0)?,
                channel: r.get(1)?,
                template_key: r.get(2)?,
                learner_id: r.get(3)?,
                learner_name: r.get(4)?,
                recipient_email: r.get(5)?,
                recipient_phone: r.get(6)?,
                subject: r.get(7)?,
                body: r.get(8)?,
                attachment_path: r.get(9)?,
                status: r.get(10)?,
                error_message: r.get(11)?,
                sent_at: r.get(12)?,
                created_at: r.get(13)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn delete_outbox_pending(conn: &Connection, actor: &UserDto, id: i64) -> CoreResult<()> {
    require_role(actor, &[Role::Admin, Role::Office])?;
    let affected = conn.execute(
        "DELETE FROM email_outbox WHERE id = ?1 AND status != 'sent'",
        params![id],
    )?;
    if affected == 0 {
        return Err(CoreError::Validation(
            "Only pending or failed messages can be deleted".into(),
        ));
    }
    Ok(())
}

fn send_email_smtp(
    cfg: &SmtpConfig,
    password: Option<&str>,
    item: &OutboxItem,
) -> Result<(), String> {
    if cfg.host.trim().is_empty() || cfg.from.trim().is_empty() {
        return Err("SMTP host and From address are not configured in Settings.".into());
    }
    let pwd = password
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "SMTP password is not stored in OS keyring. Add it in Settings → Messaging.".to_string())?;
    if item.recipient_email.trim().is_empty() {
        return Err("Recipient email address is empty.".into());
    }

    let from_mbox: Mailbox = cfg
        .from
        .trim()
        .parse()
        .map_err(|e| format!("Invalid From email address: {e}"))?;
    let to_mbox: Mailbox = item
        .recipient_email
        .trim()
        .parse()
        .map_err(|e| format!("Invalid recipient email address: {e}"))?;

    let builder = Message::builder()
        .from(from_mbox)
        .to(to_mbox)
        .subject(&item.subject);

    let email = if let Some(att_path) = item.attachment_path.as_deref().filter(|s| !s.is_empty()) {
        let p = Path::new(att_path);
        let bytes = std::fs::read(p).map_err(|e| format!("Failed to read attachment: {e}"))?;
        let fname = p
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("attachment.pdf")
            .to_string();
        let attachment = Attachment::new(fname).body(bytes, ContentType::parse("application/pdf").unwrap());
        builder
            .multipart(
                MultiPart::mixed()
                    .singlepart(SinglePart::plain(item.body.clone()))
                    .singlepart(attachment),
            )
            .map_err(|e| format!("Failed to build email: {e}"))?
    } else {
        builder
            .body(item.body.clone())
            .map_err(|e| format!("Failed to build email: {e}"))?
    };

    let creds = Credentials::new(cfg.username.trim().to_string(), pwd.to_string());
    let transport = if cfg.port == 465 {
        SmtpTransport::relay(cfg.host.trim())
            .map_err(|e| format!("SMTP relay error: {e}"))?
            .port(cfg.port)
            .credentials(creds)
            .timeout(Some(Duration::from_secs(20)))
            .build()
    } else {
        SmtpTransport::starttls_relay(cfg.host.trim())
            .map_err(|e| format!("SMTP StartTLS error: {e}"))?
            .port(cfg.port)
            .credentials(creds)
            .timeout(Some(Duration::from_secs(20)))
            .build()
    };

    transport
        .send(&email)
        .map(|_| ())
        .map_err(|e| format!("SMTP send failed: {e}"))
}

fn send_whatsapp(
    cfg: &WhatsappConfig,
    api_token: Option<&str>,
    item: &OutboxItem,
) -> Result<(), String> {
    if !cfg.enabled {
        return Err("WhatsApp Cloud API is disabled. Enable it in Settings → Messaging.".into());
    }
    if cfg.phone_number_id.trim().is_empty() {
        return Err("WhatsApp Phone Number ID is not configured in Settings.".into());
    }
    let token = api_token
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "WhatsApp API token is not stored in OS keyring. Add it in Settings → Messaging.".to_string())?;
    let phone = normalize_kenyan_phone(&item.recipient_phone).map_err(|e| e.to_string())?;

    let url = format!(
        "https://graph.facebook.com/{}/{}/messages",
        cfg.api_version.trim(),
        cfg.phone_number_id.trim()
    );
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;
    let payload = json!({
        "messaging_product": "whatsapp",
        "to": phone,
        "type": "text",
        "text": { "body": item.body }
    });
    let resp = client
        .post(&url)
        .bearer_auth(token)
        .json(&payload)
        .send()
        .map_err(|e| format!("WhatsApp API request failed (check internet): {e}"))?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().unwrap_or_default();
        return Err(format!("WhatsApp API error ({status}): {text}"));
    }
    Ok(())
}

fn send_sms(cfg: &SmsConfig, api_key: Option<&str>, item: &OutboxItem) -> Result<(), String> {
    if !cfg.enabled {
        return Err("SMS is disabled. Enable it in Settings → Messaging.".into());
    }
    let key = api_key
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| "SMS API key is not stored in OS keyring. Add it in Settings → Messaging.".to_string())?;
    let phone = normalize_kenyan_phone(&item.recipient_phone).map_err(|e| e.to_string())?;
    let to_e164 = format!("+{phone}");

    let url = if cfg.env == "production" {
        "https://api.africastalking.com/version1/messaging"
    } else {
        "https://api.sandbox.africastalking.com/version1/messaging"
    };
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let mut form: Vec<(&str, String)> = vec![
        ("username", cfg.username.trim().to_string()),
        ("to", to_e164),
        ("message", item.body.clone()),
    ];
    if !cfg.sender_id.trim().is_empty() {
        form.push(("from", cfg.sender_id.trim().to_string()));
    }

    let resp = client
        .post(url)
        .header("apiKey", key)
        .header("Accept", "application/json")
        .form(&form)
        .send()
        .map_err(|e| format!("SMS API request failed (check internet): {e}"))?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().unwrap_or_default();
        return Err(format!("SMS API error ({status}): {text}"));
    }
    Ok(())
}

pub fn dispatch_outbox_item(
    conn: &Connection,
    actor: &UserDto,
    id: i64,
    smtp_password: Option<&str>,
    whatsapp_token: Option<&str>,
    sms_api_key: Option<&str>,
) -> CoreResult<OutboxItem> {
    require_role(actor, &[Role::Admin, Role::Office])?;
    let item = get_outbox_item(conn, id)?;
    let cfg = get_comms_config(
        conn,
        smtp_password.is_some(),
        whatsapp_token.is_some(),
        sms_api_key.is_some(),
    )?;

    let res = match item.channel.as_str() {
        "email" => send_email_smtp(&cfg.smtp, smtp_password, &item),
        "whatsapp" => send_whatsapp(&cfg.whatsapp, whatsapp_token, &item),
        "sms" => send_sms(&cfg.sms, sms_api_key, &item),
        other => Err(format!("Unsupported channel '{other}'")),
    };

    match res {
        Ok(()) => {
            let now = Utc::now().to_rfc3339();
            conn.execute(
                "UPDATE email_outbox SET status = 'sent', sent_at = ?1, error_message = NULL WHERE id = ?2",
                params![now, id],
            )?;
            write_audit(
                conn,
                Some(actor.id),
                "send_message",
                "email_outbox",
                &id.to_string(),
                &format!("Sent {} message #{id}", item.channel),
                None,
                None,
            )?;
        }
        Err(err_msg) => {
            conn.execute(
                "UPDATE email_outbox SET status = 'failed', error_message = ?1 WHERE id = ?2",
                params![err_msg, id],
            )?;
        }
    }

    get_outbox_item(conn, id)
}
