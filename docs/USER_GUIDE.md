# Skulli — User Guide

Skulli is an offline-first desktop School Management application built with **Tauri 2, Angular, and SQLite**. It replaces `School_Management.xlsm` while preserving every business rule and adding login security, audit logs, dual analytics dashboards, Kenya context (`KES`, `Africa/Nairobi`, optional M-Pesa Daraja), multi-channel communications (SMTP, WhatsApp Cloud API, SMS), automated backups, recurring cron jobs, and cross-platform installers.

---

## 1. Installation

Installers are built via Tauri 2 (see `.github/workflows/release-installers.yml`):

| Platform | Package | Install |
| --- | --- | --- |
| **Windows 10/11** | `Skulli_0.1.0_x64-setup.exe` (NSIS) / `.msi` | Run the installer and follow prompts. |
| **macOS 11+** | `Skulli_0.1.0_aarch64.dmg` / `.app` | Open the `.dmg` and drag **Skulli** to `/Applications`. |
| **Linux (Ubuntu/Debian)** | `skulli_0.1.0_amd64.deb` | Run `sudo apt install ./skulli_0.1.0_amd64.deb`. |

On Linux hosts building from source, install the WebKit/GTK development packages first:
```bash
sudo apt-get install -y libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf libsecret-1-dev
```

---

## 2. First-Run Setup & Security

1. On first launch, create the initial **Admin** account (passwords are hashed with **Argon2**; minimum 8 characters).
2. Add additional **Office / Bursar** or **Teacher** accounts under **Settings → Users & Roles**. Teachers can only access their own homeroom and assigned subject classes (enforced in Rust).
3. All API secrets (M-Pesa Daraja keys, SMTP password, WhatsApp Cloud API token, SMS API key) are stored exclusively in the **OS keyring** (`com.skulli.app`) — never inside SQLite or backup files.

---

## 3. Importing Demo / Workbook Data

1. Go to **Import & Demo Data** (`/import`).
2. Select `School_Management.xlsm` to preview counts before importing in a single atomic transaction.
3. Demo mode fixes the simulated date to `2026-11-04` and displays a **SAMPLE DATA** badge. You can clear sample data at any time.

---

## 4. Kenya Context & Integrations

- **Currency & Timezone**: Defaults to `KES ` and `Africa/Nairobi` (East Africa Time, `UTC+03:00`). Configure under **Settings → Kenya & M-Pesa**.
- **M-Pesa Daraja (optional)**: Enter PayBill/Till shortcode, environment (`sandbox` / `production`), and OS-keyring API keys (`Consumer Key`, `Consumer Secret`, `Passkey`) to trigger STK Push & status queries from **Fees & Receipts**.
- **Messaging Channels (optional)**: Under **Settings → Messaging (SMTP/WA/SMS)** configure:
  - **Email (SMTP)** — pure-Rust TLS via `lettre` (supports PDF report card attachments).
  - **WhatsApp Cloud API** — Meta Graph API with Kenyan phone normalization (`07xx`/`01xx`/`+254` → `254...`).
  - **SMS (Africa's Talking)** — sandbox or production gateway with optional Sender ID.

---

## 5. Daily Workflows

- **Today (`/today`)**: Morning register (saves on click), class completion cards, weekly attendance, at-risk learners, learner quick-card, and upcoming key dates.
- **Learners / Classes / Teachers / Calendar**: Full records with soft-archiving (no hard delete of history), photos stored in an external Pictures folder, payment plans, and CSV/XLSX export.
- **Attendance (`/attendance`)**: Any class & date with last-5 history, term %, absence notes, and unsaved-change guard.
- **Gradebook (`/gradebook`)**: Term marks grid & assessment entry with arrow/Enter navigation, paste from Excel, soft-archived assessments, one-click term setup, and CSV/XLSX export.
- **Report Cards (`/reports`)**: A4 preview, auto-saving teacher/principal comments, single or class PDF export, and CSV/XLSX summary.
- **Fees & Receipts (`/fees`)**: Term KPIs, class summary, today's receipts, Who Owes What, Record Payment with overpayment confirmation & credit balance, printable/PDF receipts (`PAID` / `PART PAID` / `VOID`), and audited voids requiring a reason.
- **Dual Dashboards (`/dashboard`)**:
  - **Admin Dashboard**: whole-school KPIs, 20-weekday register heatmap, weekly attendance trend, class leaderboard, grade spread, fees collected vs balance, and biggest movers (powered by Apache ECharts).
  - **Teacher Dashboard**: register compliance %, marking completion %, my classes avg vs school avg, subject performance comparison, weekly attendance by class, heatmap, grade spread, and learners needing attention.
- **Communications (`/communications`)**: Compose & Preview with all 12 tags (`{Guardian} {First} {Last} {Class} {Date} {Term} {Details} {Balance} {Overdue} {Due} {School} {Contact}`), template editor, and Outbox with Send / Retry.

---

## 6. Operations: Cron Jobs, Backups, Audit Log & Year-End Wizard

Open **Operations** (`/operations`, Admin only):

### Recurring Cron Jobs (EAT `UTC+03:00`)
| Job | Default Schedule | Enabled by Default | Purpose |
| --- | --- | --- | --- |
| `daily_backup` | `0 18 * * 1-5` | Yes | Atomic SQLite `VACUUM INTO` snapshot + 30-file retention cleanup |
| `payment_plan_check` | `0 8 * * 1-5` | Yes | Flags payment plans due within 3 days or past due |
| `absence_alerts` | `0 10 * * 1-5` | No | Queues daily guardian alerts for absent learners |
| `fee_reminders` | `0 8 * * 1` | No | Queues weekly Monday reminders for overdue fees |
| `at_risk_digest` | `0 7 * * 5` | No | Queues weekly Friday at-risk learner summaries |
| `outbox_retry` | `*/30 * * * *` | No | Retries failed messages in the communications outbox |

The app runs a background scheduler every 60 seconds while open. You can edit any cron expression, toggle `enabled` / `auto_dispatch`, pick the delivery channel, click **Run Now**, and inspect recent run logs.

### Backups & Restore
- Create atomic snapshots on demand or to a custom path.
- Verify any backup (`PRAGMA integrity_check`, schema version, learner & payment counts).
- Restoring automatically saves a `pre-restore-*.db` safety copy before replacing the active database.

### Audit Log
- Records payments, voids, marks, settings changes, backups, template edits, cron updates, and year-end rollovers.
- Filter by action, entity type, date range, or search text, and export to **CSV** or **XLSX**.

### End-of-Year Rollover Wizard
- Preview every active learner with suggested actions (**Promote** to next grade, **Graduate** from top grade, or **Retain** in current class).
- Runs in a single transaction: closes the old academic year, creates the new year & Term 1, copies fee structures, clones classes, and opens new enrolments without deleting any historical records.
