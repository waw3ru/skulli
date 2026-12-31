PRAGMA foreign_keys = ON;

-- Version tracking
CREATE TABLE IF NOT EXISTS schema_migrations (
    version TEXT PRIMARY KEY,
    applied_at TEXT NOT NULL DEFAULT (datetime('now'))
);

-- Settings (key/value). Includes app_today (injectable clock), demo_mode, school info, thresholds.
CREATE TABLE setting (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

-- Users with Argon2 hashed passwords and roles
CREATE TABLE user (
    id INTEGER PRIMARY KEY,
    username TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN ('Admin','Office','Teacher')),
    active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

-- Audit log
CREATE TABLE audit_log (
    id INTEGER PRIMARY KEY,
    table_name TEXT NOT NULL,
    record_id TEXT NOT NULL,
    action TEXT NOT NULL CHECK (action IN ('INSERT','UPDATE','DELETE','VOID','ARCHIVE')),
    changed_by TEXT,
    changed_at TEXT NOT NULL DEFAULT (datetime('now')),
    old_value TEXT,
    new_value TEXT
);

-- Academic years
CREATE TABLE academic_year (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    start_date TEXT NOT NULL,
    end_date TEXT NOT NULL,
    is_current INTEGER NOT NULL DEFAULT 0
);

-- Terms belong to a year; terms have start/end/fees_due
CREATE TABLE term (
    id INTEGER PRIMARY KEY,
    year_id INTEGER NOT NULL REFERENCES academic_year(id),
    name TEXT NOT NULL,
    start_date TEXT NOT NULL,
    end_date TEXT NOT NULL,
    fees_due TEXT NOT NULL,
    UNIQUE(year_id, name)
);

-- Holidays
CREATE TABLE holiday (
    id INTEGER PRIMARY KEY,
    date TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    type TEXT NOT NULL DEFAULT 'holiday'
);

-- Key dates (shown on Today screen)
CREATE TABLE key_date (
    id INTEGER PRIMARY KEY,
    term_id INTEGER NOT NULL REFERENCES term(id),
    title TEXT NOT NULL,
    date TEXT NOT NULL,
    kind TEXT NOT NULL DEFAULT 'event'
);

-- Grades / year groups with fee columns
CREATE TABLE grade (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    tuition_minor INTEGER NOT NULL DEFAULT 0,
    books_activities_minor INTEGER NOT NULL DEFAULT 0
);

-- Subjects
CREATE TABLE subject (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE
);

-- Teachers
CREATE TABLE teacher (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    phone TEXT,
    email TEXT
);

-- Classes linked by ID to grade & teacher
CREATE TABLE class (
    id INTEGER PRIMARY KEY,
    label TEXT NOT NULL,
    grade_id INTEGER NOT NULL REFERENCES grade(id),
    stream TEXT NOT NULL DEFAULT '',
    teacher_id INTEGER REFERENCES teacher(id),
    room TEXT,
    notes TEXT,
    UNIQUE(grade_id, stream, label)
);

-- Learners
CREATE TABLE learner (
    id INTEGER PRIMARY KEY,
    learner_no TEXT NOT NULL UNIQUE,
    first_name TEXT NOT NULL,
    last_name TEXT NOT NULL,
    dob TEXT,
    gender TEXT,
    status TEXT NOT NULL DEFAULT 'Active',
    enrolment_date TEXT,
    address TEXT,
    medical_note TEXT,
    photo_path TEXT,
    notes TEXT,
    archived INTEGER NOT NULL DEFAULT 0
);

-- Guardians (one per learner in the workbook)
CREATE TABLE guardian (
    id INTEGER PRIMARY KEY,
    learner_id INTEGER NOT NULL REFERENCES learner(id),
    name TEXT NOT NULL,
    relationship TEXT,
    phone TEXT,
    email TEXT
);

-- Enrolment: learner in a class within a year, with from/to dates and status
CREATE TABLE enrolment (
    id INTEGER PRIMARY KEY,
    learner_id INTEGER NOT NULL REFERENCES learner(id),
    class_id INTEGER NOT NULL REFERENCES class(id),
    year_id INTEGER NOT NULL REFERENCES academic_year(id),
    from_date TEXT NOT NULL,
    to_date TEXT,
    status TEXT NOT NULL DEFAULT 'Active'
);

-- Optional fees
CREATE TABLE optional_fee (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    amount_minor INTEGER NOT NULL DEFAULT 0
);

-- Learner's selected optional fees
CREATE TABLE learner_optional_fee (
    learner_id INTEGER NOT NULL REFERENCES learner(id),
    optional_fee_id INTEGER NOT NULL REFERENCES optional_fee(id),
    PRIMARY KEY (learner_id, optional_fee_id)
);

-- Registers: records that a class register was taken on a date
CREATE TABLE register (
    id INTEGER PRIMARY KEY,
    class_id INTEGER NOT NULL REFERENCES class(id),
    date TEXT NOT NULL,
    taken_by TEXT NOT NULL,
    taken_at TEXT NOT NULL DEFAULT (datetime('now')),
    present_count INTEGER NOT NULL DEFAULT 0,
    enrolled_count INTEGER NOT NULL DEFAULT 0
);

-- Attendance marks: only A, L, E stored; P is implicit
CREATE TABLE attendance_mark (
    id INTEGER PRIMARY KEY,
    register_id INTEGER NOT NULL REFERENCES register(id),
    learner_id INTEGER NOT NULL REFERENCES learner(id),
    mark TEXT NOT NULL CHECK (mark IN ('A','L','E')),
    note TEXT
);

-- Assessment types
CREATE TABLE assessment_type (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE
);

-- Assessments belong to a term + class + subject
CREATE TABLE assessment (
    id INTEGER PRIMARY KEY,
    term_id INTEGER NOT NULL REFERENCES term(id),
    class_id INTEGER NOT NULL REFERENCES class(id),
    subject_id INTEGER NOT NULL REFERENCES subject(id),
    type_id INTEGER REFERENCES assessment_type(id),
    name TEXT NOT NULL,
    weight INTEGER NOT NULL,
    out_of INTEGER NOT NULL,
    date TEXT
);

-- Marks: 0 <= mark <= out_of
CREATE TABLE mark (
    id INTEGER PRIMARY KEY,
    assessment_id INTEGER NOT NULL REFERENCES assessment(id),
    learner_id INTEGER NOT NULL REFERENCES learner(id),
    mark INTEGER NOT NULL,
    UNIQUE(assessment_id, learner_id)
);

-- Report comments
CREATE TABLE report_comment (
    id INTEGER PRIMARY KEY,
    learner_id INTEGER NOT NULL REFERENCES learner(id),
    term_id INTEGER NOT NULL REFERENCES term(id),
    teacher_comment TEXT,
    principal_comment TEXT,
    UNIQUE(learner_id, term_id)
);

-- Grade bands (editable)
CREATE TABLE grade_band (
    id INTEGER PRIMARY KEY,
    grade TEXT NOT NULL UNIQUE,
    from_score INTEGER NOT NULL,
    meaning TEXT
);

-- Payment methods
CREATE TABLE pay_method (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE
);

-- Payments: money in minor units, receipt no unique per year
CREATE TABLE payment (
    id INTEGER PRIMARY KEY,
    receipt_no TEXT NOT NULL,
    learner_id INTEGER NOT NULL REFERENCES learner(id),
    term_id INTEGER NOT NULL REFERENCES term(id),
    date TEXT NOT NULL,
    amount_minor INTEGER NOT NULL,
    method_id INTEGER REFERENCES pay_method(id),
    reference TEXT,
    paid_by TEXT,
    note TEXT,
    voided INTEGER NOT NULL DEFAULT 0,
    void_reason TEXT,
    voided_at TEXT
);

-- Payment plans
CREATE TABLE payment_plan (
    id INTEGER PRIMARY KEY,
    learner_id INTEGER NOT NULL REFERENCES learner(id),
    term_id INTEGER NOT NULL REFERENCES term(id),
    agreed_on TEXT NOT NULL,
    instalment_minor INTEGER NOT NULL,
    next_due TEXT NOT NULL,
    note TEXT
);

-- Email templates
CREATE TABLE email_template (
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL,
    subject TEXT NOT NULL,
    body TEXT NOT NULL
);

-- Email outbox with send status & retry
CREATE TABLE email_outbox (
    id INTEGER PRIMARY KEY,
    template_kind TEXT,
    to_address TEXT NOT NULL,
    subject TEXT NOT NULL,
    body TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending',
    sent_at TEXT,
    error TEXT,
    attempts INTEGER NOT NULL DEFAULT 0
);

-- Indexes
CREATE INDEX IF NOT EXISTS idx_enrolment_learner ON enrolment(learner_id);
CREATE INDEX IF NOT EXISTS idx_enrolment_class ON enrolment(class_id);
CREATE INDEX IF NOT EXISTS idx_attendance_mark_register ON attendance_mark(register_id);
CREATE INDEX IF NOT EXISTS idx_attendance_mark_learner ON attendance_mark(learner_id);
CREATE INDEX IF NOT EXISTS idx_mark_assessment ON mark(assessment_id);
CREATE INDEX IF NOT EXISTS idx_mark_learner ON mark(learner_id);
CREATE INDEX IF NOT EXISTS idx_payment_learner_term ON payment(learner_id, term_id);
CREATE INDEX IF NOT EXISTS idx_register_class_date ON register(class_id, date);
CREATE INDEX IF NOT EXISTS idx_assessment_term_class ON assessment(term_id, class_id);
