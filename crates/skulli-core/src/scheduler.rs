use crate::audit::write_audit;
use crate::auth::{require_role, Role, UserDto};
use crate::clock::eat_now;
use crate::comms::{
    dispatch_outbox_item, list_outbox, preview_audience_messages, queue_messages,
    PreviewAudienceInput, QueueMessageItem, QueueMessagesInput,
};
use crate::error::{CoreError, CoreResult};
use crate::ops::create_backup;
use chrono::{DateTime, Datelike, Duration, FixedOffset, NaiveDate, Timelike};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashSet;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct CronSchedule {
    minutes: HashSet<u32>,
    hours: HashSet<u32>,
    doms: HashSet<u32>,
    months: HashSet<u32>,
    dows: HashSet<u32>, // 0 = Sunday .. 6 = Saturday
}

fn parse_field(field: &str, min: u32, max: u32, is_dow: bool) -> CoreResult<HashSet<u32>> {
    let mut set = HashSet::new();
    for part in field.split(',') {
        let part = part.trim();
        if part.is_empty() {
            return Err(CoreError::Validation(format!("Invalid cron field '{field}'")));
        }
        let (range_part, step) = if let Some((r, s)) = part.split_once('/') {
            let step_val: u32 = s.parse().map_err(|_| {
                CoreError::Validation(format!("Invalid cron step '{s}' in '{field}'"))
            })?;
            if step_val == 0 {
                return Err(CoreError::Validation("Cron step cannot be 0".into()));
            }
            (r, step_val)
        } else {
            (part, 1)
        };

        let (start, end) = if range_part == "*" {
            (min, max)
        } else if let Some((a, b)) = range_part.split_once('-') {
            let s: u32 = a.parse().map_err(|_| {
                CoreError::Validation(format!("Invalid cron start '{a}' in '{field}'"))
            })?;
            let e: u32 = b.parse().map_err(|_| {
                CoreError::Validation(format!("Invalid cron end '{b}' in '{field}'"))
            })?;
            (s, e)
        } else {
            let v: u32 = range_part.parse().map_err(|_| {
                CoreError::Validation(format!("Invalid cron value '{range_part}' in '{field}'"))
            })?;
            (v, v)
        };

        let max_allowed = if is_dow { 7 } else { max };
        if start < min || end > max_allowed || start > end {
            return Err(CoreError::Validation(format!(
                "Cron value out of range ({min}-{max}) in '{field}'"
            )));
        }

        let mut v = start;
        while v <= end {
            set.insert(if is_dow && v == 7 { 0 } else { v });
            v += step;
        }
    }
    if set.is_empty() {
        return Err(CoreError::Validation(format!("Empty cron field '{field}'")));
    }
    Ok(set)
}

pub fn validate_cron_expr(expr: &str) -> CoreResult<CronSchedule> {
    let parts: Vec<&str> = expr.split_whitespace().collect();
    if parts.len() != 5 {
        return Err(CoreError::Validation(
            "Cron expression must have 5 fields: minute hour day-of-month month day-of-week".into(),
        ));
    }
    Ok(CronSchedule {
        minutes: parse_field(parts[0], 0, 59, false)?,
        hours: parse_field(parts[1], 0, 23, false)?,
        doms: parse_field(parts[2], 1, 31, false)?,
        months: parse_field(parts[3], 1, 12, false)?,
        dows: parse_field(parts[4], 0, 6, true)?,
    })
}

pub fn cron_matches(schedule: &CronSchedule, dt: DateTime<FixedOffset>) -> bool {
    let dow = dt.weekday().num_days_from_sunday();
    schedule.minutes.contains(&dt.minute())
        && schedule.hours.contains(&dt.hour())
        && schedule.doms.contains(&dt.day())
        && schedule.months.contains(&dt.month())
        && schedule.dows.contains(&dow)
}

pub fn next_run_after(expr: &str, from: DateTime<FixedOffset>) -> Option<String> {
    let schedule = validate_cron_expr(expr).ok()?;
    let mut cur = from
        .with_second(0)?
        .with_nanosecond(0)?
        + Duration::minutes(1);
    let max_steps = 31 * 24 * 60;
    for _ in 0..max_steps {
        if cron_matches(&schedule, cur) {
            return Some(cur.format("%Y-%m-%d %H:%M EAT").to_string());
        }
        cur += Duration::minutes(1);
    }
    None
}

#[derive(Debug, Clone, Default)]
pub struct CommsSecretsOwned {
    pub smtp_password: Option<String>,
    pub whatsapp_token: Option<String>,
    pub sms_api_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CronJobDto {
    pub id: i64,
    pub job_key: String,
    pub label: String,
    pub description: String,
    pub cron_expr: String,
    pub enabled: bool,
    pub channel: String,
    pub auto_dispatch: bool,
    pub last_run_at: Option<String>,
    pub last_status: Option<String>,
    pub last_message: Option<String>,
    pub next_run_eat: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateCronJobInput {
    pub job_key: String,
    pub cron_expr: String,
    pub enabled: bool,
    pub channel: String,
    pub auto_dispatch: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CronJobRunDto {
    pub id: i64,
    pub job_key: String,
    pub started_at: String,
    pub finished_at: String,
    pub status: String,
    pub summary: String,
}

pub fn list_cron_jobs(conn: &Connection, actor: &UserDto) -> CoreResult<Vec<CronJobDto>> {
    require_role(actor, &[Role::Admin])?;
    let now = eat_now();
    let mut stmt = conn.prepare(
        "SELECT id, job_key, label, description, cron_expr, enabled, channel, auto_dispatch,
                last_run_at, last_status, last_message
         FROM cron_job ORDER BY id ASC",
    )?;
    let rows = stmt
        .query_map([], |r| {
            let expr: String = r.get(4)?;
            let enabled: i64 = r.get(5)?;
            let auto_d: i64 = r.get(7)?;
            Ok(CronJobDto {
                id: r.get(0)?,
                job_key: r.get(1)?,
                label: r.get(2)?,
                description: r.get(3)?,
                next_run_eat: if enabled != 0 {
                    next_run_after(&expr, now)
                } else {
                    None
                },
                cron_expr: expr,
                enabled: enabled != 0,
                channel: r.get(6)?,
                auto_dispatch: auto_d != 0,
                last_run_at: r.get(8)?,
                last_status: r.get(9)?,
                last_message: r.get(10)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn update_cron_job(
    conn: &Connection,
    actor: &UserDto,
    input: UpdateCronJobInput,
) -> CoreResult<CronJobDto> {
    require_role(actor, &[Role::Admin])?;
    let _ = validate_cron_expr(&input.cron_expr)?;
    let ch = input.channel.trim().to_lowercase();
    if !["system", "email", "whatsapp", "sms"].contains(&ch.as_str()) {
        return Err(CoreError::Validation(format!("Invalid channel '{ch}'")));
    }
    let now = eat_now().to_rfc3339();
    let updated = conn.execute(
        "UPDATE cron_job
         SET cron_expr = ?1, enabled = ?2, channel = ?3, auto_dispatch = ?4, updated_at = ?5
         WHERE job_key = ?6",
        params![
            input.cron_expr.trim(),
            input.enabled as i64,
            ch,
            input.auto_dispatch as i64,
            now,
            input.job_key.trim()
        ],
    )?;
    if updated == 0 {
        return Err(CoreError::NotFound(format!(
            "Cron job '{}' not found",
            input.job_key
        )));
    }
    write_audit(
        conn,
        Some(actor.id),
        "update_cron_job",
        "cron_job",
        &input.job_key,
        &format!(
            "Updated cron job '{}' ({}, enabled={})",
            input.job_key, input.cron_expr, input.enabled
        ),
        None,
        Some(&json!({ "cron_expr": input.cron_expr, "enabled": input.enabled, "channel": ch })),
    )?;
    list_cron_jobs(conn, actor)?
        .into_iter()
        .find(|j| j.job_key == input.job_key.trim())
        .ok_or_else(|| CoreError::NotFound(format!("Cron job '{}' not found", input.job_key)))
}

pub fn list_cron_runs(
    conn: &Connection,
    actor: &UserDto,
    job_key: Option<String>,
    limit: Option<usize>,
) -> CoreResult<Vec<CronJobRunDto>> {
    require_role(actor, &[Role::Admin])?;
    let lim = limit.unwrap_or(50).clamp(1, 500) as i64;
    let key = job_key.unwrap_or_default().trim().to_string();
    let mut stmt = conn.prepare(
        "SELECT id, job_key, started_at, finished_at, status, summary
         FROM cron_job_run
         WHERE (?1 = '' OR job_key = ?1)
         ORDER BY id DESC
         LIMIT ?2",
    )?;
    let rows = stmt
        .query_map(params![key, lim], |r| {
            Ok(CronJobRunDto {
                id: r.get(0)?,
                job_key: r.get(1)?,
                started_at: r.get(2)?,
                finished_at: r.get(3)?,
                status: r.get(4)?,
                summary: r.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

fn system_actor() -> UserDto {
    UserDto {
        id: 0,
        username: "scheduler".into(),
        display_name: "Cron Scheduler".into(),
        role: Role::Admin,
        teacher_id: None,
        teacher_name: None,
        active: true,
        created_at: String::new(),
    }
}

fn record_job_run(
    conn: &Connection,
    job_key: &str,
    started_at: &str,
    status: &str,
    summary: &str,
) -> CoreResult<CronJobRunDto> {
    let finished_at = eat_now().to_rfc3339();
    conn.execute(
        "INSERT INTO cron_job_run (job_key, started_at, finished_at, status, summary)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![job_key, started_at, finished_at, status, summary],
    )?;
    let run_id = conn.last_insert_rowid();
    conn.execute(
        "UPDATE cron_job SET last_run_at = ?1, last_status = ?2, last_message = ?3 WHERE job_key = ?4",
        params![finished_at, status, summary, job_key],
    )?;
    Ok(CronJobRunDto {
        id: run_id,
        job_key: job_key.to_string(),
        started_at: started_at.to_string(),
        finished_at,
        status: status.to_string(),
        summary: summary.to_string(),
    })
}

pub fn run_cron_job_now(
    conn: &Connection,
    actor: Option<&UserDto>,
    today: NaiveDate,
    data_dir: &Path,
    job_key: &str,
    secrets: &CommsSecretsOwned,
) -> CoreResult<CronJobRunDto> {
    if let Some(a) = actor {
        require_role(a, &[Role::Admin])?;
    }
    let started = eat_now().to_rfc3339();
    let job_row: Option<(String, bool)> = conn
        .query_row(
            "SELECT channel, auto_dispatch FROM cron_job WHERE job_key = ?1",
            params![job_key],
            |r| Ok((r.get(0)?, r.get::<_, i64>(1)? != 0)),
        )
        .optional()?;
    let Some((channel, auto_dispatch)) = job_row else {
        return Err(CoreError::NotFound(format!("Cron job '{job_key}' not found")));
    };

    let sys_user = system_actor();
    let eff_actor = actor.unwrap_or(&sys_user);

    let result: Result<String, String> = match job_key {
        "daily_backup" => create_backup(conn, actor, data_dir, None)
            .map(|b| format!("Saved backup {} ({} bytes)", b.filename, b.size_bytes))
            .map_err(|e| e.to_string()),
        "payment_plan_check" => {
            let today_s = today.format("%Y-%m-%d").to_string();
            let soon_s = (today + Duration::days(3)).format("%Y-%m-%d").to_string();
            let cnt: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM payment_plan WHERE active = 1 AND next_due_date >= ?1 AND next_due_date <= ?2",
                    params![today_s, soon_s],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            let overdue_cnt: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM payment_plan WHERE active = 1 AND next_due_date < ?1",
                    params![today_s],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            Ok(format!("{cnt} plan(s) due within 3 days, {overdue_cnt} past due"))
        }
        "absence_alerts" | "fee_reminders" | "at_risk_digest" => {
            let (audience, tpl) = match job_key {
                "absence_alerts" => ("absent_today", "absent"),
                "fee_reminders" => ("overdue_fees", "fees"),
                _ => ("at_risk", "risk"),
            };
            let eff_channel = if channel == "system" { "email" } else { channel.as_str() };
            preview_audience_messages(
                conn,
                eff_actor,
                today,
                PreviewAudienceInput {
                    audience: audience.into(),
                    channel: eff_channel.into(),
                    template_key: tpl.into(),
                    term_id: None,
                    learner_id: None,
                    custom_subject: None,
                    custom_body: None,
                },
            )
            .and_then(|previews| {
                let sendable: Vec<QueueMessageItem> = previews
                    .into_iter()
                    .filter(|p| p.warning.is_none())
                    .map(|p| QueueMessageItem {
                        learner_id: Some(p.learner_id),
                        recipient_email: p.recipient_email,
                        recipient_phone: p.recipient_phone,
                        subject: p.subject,
                        body: p.body,
                        attachment_path: None,
                    })
                    .collect();
                if sendable.is_empty() {
                    return Ok("0 sendable recipients found".to_string());
                }
                let queued = queue_messages(
                    conn,
                    eff_actor,
                    QueueMessagesInput {
                        channel: eff_channel.into(),
                        template_key: tpl.into(),
                        items: sendable,
                    },
                )?;
                let mut sent = 0usize;
                let mut failed = 0usize;
                if auto_dispatch {
                    for item in &queued {
                        if let Ok(done) = dispatch_outbox_item(
                            conn,
                            eff_actor,
                            item.id,
                            secrets.smtp_password.as_deref(),
                            secrets.whatsapp_token.as_deref(),
                            secrets.sms_api_key.as_deref(),
                        ) {
                            if done.status == "sent" {
                                sent += 1;
                            } else {
                                failed += 1;
                            }
                        }
                    }
                    Ok(format!(
                        "Queued {} {eff_channel} message(s); dispatched {sent} sent, {failed} failed",
                        queued.len()
                    ))
                } else {
                    Ok(format!(
                        "Queued {} {eff_channel} message(s) for review in Outbox",
                        queued.len()
                    ))
                }
            })
            .map_err(|e| e.to_string())
        }
        "outbox_retry" => list_outbox(conn, eff_actor, Some(50))
            .map(|items| {
                let failed_items: Vec<_> = items.into_iter().filter(|i| i.status == "failed").collect();
                let mut sent = 0usize;
                let mut still_failed = 0usize;
                for item in failed_items {
                    if let Ok(res) = dispatch_outbox_item(
                        conn,
                        eff_actor,
                        item.id,
                        secrets.smtp_password.as_deref(),
                        secrets.whatsapp_token.as_deref(),
                        secrets.sms_api_key.as_deref(),
                    ) {
                        if res.status == "sent" {
                            sent += 1;
                        } else {
                            still_failed += 1;
                        }
                    }
                }
                format!("Retried failed outbox items: {sent} sent, {still_failed} still failed")
            })
            .map_err(|e| e.to_string()),
        other => Err(format!("Unknown job key '{other}'")),
    };

    match result {
        Ok(msg) => record_job_run(conn, job_key, &started, "ok", &msg),
        Err(err) => record_job_run(conn, job_key, &started, "failed", &err),
    }
}

pub fn run_due_cron_jobs(
    conn: &Connection,
    now_eat: DateTime<FixedOffset>,
    today: NaiveDate,
    data_dir: &Path,
    secrets: &CommsSecretsOwned,
) -> CoreResult<Vec<CronJobRunDto>> {
    let minute_prefix = now_eat.format("%Y-%m-%dT%H:%M").to_string();
    let mut stmt = conn.prepare(
        "SELECT job_key, cron_expr, last_run_at FROM cron_job WHERE enabled = 1",
    )?;
    let candidates: Vec<(String, String, Option<String>)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<Vec<_>, _>>()?;

    let mut runs = Vec::new();
    for (job_key, expr, last_run_at) in candidates {
        let Ok(schedule) = validate_cron_expr(&expr) else {
            continue;
        };
        if !cron_matches(&schedule, now_eat) {
            continue;
        }
        if last_run_at
            .as_deref()
            .map(|s| s.starts_with(&minute_prefix))
            .unwrap_or(false)
        {
            continue;
        }
        if let Ok(run) = run_cron_job_now(conn, None, today, data_dir, &job_key, secrets) {
            runs.push(run);
        }
    }
    Ok(runs)
}
