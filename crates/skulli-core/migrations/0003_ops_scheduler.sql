-- Phase 7: Recurring cron jobs, backup retention, and operational history

CREATE TABLE IF NOT EXISTS cron_job (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    job_key       TEXT NOT NULL UNIQUE,
    label         TEXT NOT NULL,
    description   TEXT NOT NULL DEFAULT '',
    cron_expr     TEXT NOT NULL,
    enabled       INTEGER NOT NULL DEFAULT 0 CHECK (enabled IN (0, 1)),
    channel       TEXT NOT NULL DEFAULT 'system' CHECK (channel IN ('system', 'email', 'whatsapp', 'sms')),
    auto_dispatch INTEGER NOT NULL DEFAULT 0 CHECK (auto_dispatch IN (0, 1)),
    last_run_at   TEXT,
    last_status   TEXT,
    last_message  TEXT,
    updated_at    TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS cron_job_run (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    job_key     TEXT NOT NULL,
    started_at  TEXT NOT NULL,
    finished_at TEXT NOT NULL,
    status      TEXT NOT NULL CHECK (status IN ('ok', 'skipped', 'failed')),
    summary     TEXT NOT NULL DEFAULT ''
);

CREATE INDEX IF NOT EXISTS idx_cron_job_run_key_time ON cron_job_run(job_key, started_at);

INSERT OR IGNORE INTO setting (key, value) VALUES ('backup_retention_count', '30');

INSERT OR IGNORE INTO cron_job (job_key, label, description, cron_expr, enabled, channel, auto_dispatch, updated_at) VALUES
('daily_backup', 'Daily Database Backup', 'Creates an atomic SQLite snapshot in the backups folder and prunes old backups beyond retention count.', '0 18 * * 1-5', 1, 'system', 0, '2026-01-01T00:00:00Z'),
('payment_plan_check', 'Payment Plan Due Check', 'Checks active payment plans due today or within 3 days and logs upcoming instalments.', '0 8 * * 1-5', 1, 'system', 0, '2026-01-01T00:00:00Z'),
('absence_alerts', 'Daily Absence Alerts', 'Queues guardian alerts for learners marked absent today using the absence template.', '0 10 * * 1-5', 0, 'sms', 0, '2026-01-01T00:00:00Z'),
('fee_reminders', 'Weekly Fee Reminders', 'Queues fee reminders every Monday morning for learners with overdue term balances.', '0 8 * * 1', 0, 'sms', 0, '2026-01-01T00:00:00Z'),
('at_risk_digest', 'Weekly At-Risk Digest', 'Queues at-risk learner summaries every Friday morning for guardians.', '0 7 * * 5', 0, 'email', 0, '2026-01-01T00:00:00Z'),
('outbox_retry', 'Outbox Retry', 'Retries failed messages in the communications outbox every 30 minutes.', '*/30 * * * *', 0, 'system', 1, '2026-01-01T00:00:00Z');
