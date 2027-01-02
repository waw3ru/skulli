# Skulli — School Management Made Simple

**Skulli** is a desktop app for running your school day to day — attendance, learner records, marks, report cards, fees, receipts, parent communication, and school-wide insights — all in one place.

It replaces complicated spreadsheets with a clean, fast app that **runs right on your school computer and works without the internet**.

---

## Who Uses Skulli?

Every staff member signs in with their own username and password and only sees what matches their job:

- **Admin / Principal**: Full access to everything — school settings, staff accounts, dashboards, fees, reports, backups, activity history, and moving the school to a new academic year.
- **Office / Bursar**: Manages learners, classes, teachers, attendance, report cards, fees, receipts, payment plans, and parent messages.
- **Teachers**: Focused view showing their own classes, registers, marks, report cards, and a personal **Teacher Dashboard** tracking their class performance.

---

## How the App Works (Screen by Screen)

### 1. Today
Your morning control center:
- Mark attendance for today with a single click (changes save automatically).
- See at a glance which classes have taken their register and which still need to.
- Spot learners who need extra support right away (low attendance, dropping marks, or overdue fees).
- Click any learner to see their quick card with guardian phone/email, attendance, marks, and fee status.
- Keep an eye on the next upcoming key dates and holidays.

### 2. Learners, Classes & Teachers
- Keep complete profiles for every learner — photo, class, guardian details, medical notes, payment plans, and a **Term at a glance** summary.
- Nothing with history is ever permanently deleted. When a learner leaves, a class closes, or a teacher retires, they are **archived** so past attendance, marks, and receipts stay intact.
- Export any list to **Excel (`.xlsx`)** or **CSV** whenever you need a copy.

### 3. Attendance
- Open any class on any school day to review or update the register.
- Marks are **Present (P)**, **Absent (A)**, **Late (L)**, or **Excused (E)**, with optional notes explaining absences.
- Choose in Settings whether **Late** counts as present.
- Warns you before leaving unsaved changes or marking a weekend, holiday, or future date.

### 4. Gradebook & Report Cards
- Enter marks for each assessment (for example: Test 1, Assignment, Project, Term Exam) using your keyboard like a spreadsheet — you can even paste columns straight from Excel.
- Skulli calculates weighted term marks, averages, grade bands (A–E, fully editable), class positions (ties share a place), and changes from the previous term automatically.
- **Report Cards** generate clean, printable A4 reports with teacher and principal comments, attendance, position, and fees. Print them or save PDFs for one learner or an entire class at once.

### 5. Fees & Receipts (Kenya-Ready)
- Built with Kenya defaults: **Kenyan Shillings (`KES`)**, **East Africa Time (`Africa/Nairobi`)**, and **M-Pesa** listed first alongside Bank transfer, Cash, and Card.
- Tracks every learner's term bill (tuition + activities + optional fees), payments, balances, credits, overdue amounts, and payment plans.
- Automatically assigns unique receipt numbers (like `R-2026-0001`).
- Warns you if a payment is larger than the balance due, and lets you record the extra amount as credit if intentional.
- Print receipts or save them as PDFs, stamped **PAID**, **PART PAID**, or **VOID**. If a mistake happens, payments are **voided with a reason** rather than erased.
- **Optional M-Pesa Integration**: If your school adds Safaricom M-Pesa Daraja keys in Settings, you can send an **M-Pesa STK Push** prompt straight to a parent's phone and check its payment status.

### 6. Two Dashboards (Admin & Teacher)
- **Admin Dashboard**: Gives school leadership the big picture with interactive charts — a register completion heatmap, weekly attendance trends, class performance leaderboard, grade distribution, fees collected vs. balance, and biggest improvers/decliners.
- **Teacher Dashboard**: Helps teachers monitor their own progress and classes — how consistently registers are taken, how much marking is complete, how their classes compare to the school average by subject, weekly class attendance, and which learners need attention.

### 7. Communications (Email, WhatsApp & SMS)
- Send absence alerts, at-risk notices, report cards, and fee reminders using editable message templates that automatically fill in each learner's name, class, dates, and fee balance.
- Supports **Email (SMTP)**, **WhatsApp**, and **SMS (Africa's Talking)**.
- **Safety first**: Skulli always shows you a full preview of every message before it is queued or sent. Nothing goes out automatically unless you confirm or explicitly turn on a scheduled job.

### 8. School Calendar
- Manage academic years, term start/end dates, fee due dates, public holidays, and key school dates in a clear monthly calendar.
- Clicking any weekday jumps straight to that day's attendance register.

### 9. Operations & Automation (Admin Only)
- **Scheduled Jobs (Cron)**: Automate recurring school chores on East Africa Time — daily database backups, checking payment plans due soon, queuing absence alerts, weekly fee reminders, Friday at-risk digests, and retrying failed messages.
- **Backups & Restore**: Create a snapshot of your school data anytime, check that a backup is healthy, and restore safely (Skulli always makes a safety copy of your current data before restoring).
- **Activity Log (Audit Trail)**: See who changed marks, recorded or voided payments, updated settings, or ran backups — and export the log to Excel or CSV.
- **End-of-Year Wizard**: Move the whole school into the next academic year in minutes. Choose who gets promoted, retained, or graduated — all past years' history stays safely preserved.

---

## Keeping Your School's Data Safe

- **Offline-first**: Your school records live directly on your school computer, so you are never locked out by a slow or missing internet connection.
- **No accidental data loss**: Learners, classes, assessments, and payments keep their full history.
- **Protected passwords & keys**: Staff passwords are securely scrambled, and optional external service keys (M-Pesa, Email, WhatsApp, SMS) are stored in your computer's built-in secure vault — never inside database files or backups.
- **Installers for every computer**: Skulli is packaged for **Windows**, **macOS**, and **Linux (`.deb`)**.

For step-by-step detailed instructions, see [docs/USER_GUIDE.md](./docs/USER_GUIDE.md). For developer setup, see [dev.md](./dev.md).
