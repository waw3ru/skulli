-- Skulli initial schema (version 1)
-- Foreign keys ON, WAL mode enabled by Database::open.
-- Money is stored as integer minor units (100 minor units per 1 major unit).
-- Dates are ISO-8601 strings: YYYY-MM-DD (or YYYY-MM-DDTHH:MM:SSZ for timestamps).

CREATE TABLE IF NOT EXISTS schema_migrations (
    version    INTEGER PRIMARY KEY,
    applied_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS academic_year (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    name       TEXT NOT NULL UNIQUE,
    start_date TEXT NOT NULL,
    end_date   TEXT NOT NULL,
    is_current INTEGER NOT NULL DEFAULT 0 CHECK (is_current IN (0, 1)),
    status     TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('planned', 'active', 'closed'))
);

CREATE TABLE IF NOT EXISTS term (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    academic_year_id INTEGER NOT NULL REFERENCES academic_year(id) ON DELETE RESTRICT,
    name             TEXT NOT NULL,
    seq              INTEGER NOT NULL,
    start_date       TEXT NOT NULL,
    end_date         TEXT NOT NULL,
    fees_due_date    TEXT,
    UNIQUE (academic_year_id, name)
);

CREATE TABLE IF NOT EXISTS holiday (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    academic_year_id INTEGER NOT NULL REFERENCES academic_year(id) ON DELETE RESTRICT,
    name             TEXT NOT NULL,
    holiday_type     TEXT NOT NULL DEFAULT 'Public holiday',
    date             TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS key_date (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    academic_year_id INTEGER NOT NULL REFERENCES academic_year(id) ON DELETE RESTRICT,
    label            TEXT NOT NULL,
    date             TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS grade (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    name       TEXT NOT NULL UNIQUE,
    sort_order INTEGER NOT NULL DEFAULT 0,
    active     INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1))
);

CREATE TABLE IF NOT EXISTS grade_fee (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    academic_year_id INTEGER NOT NULL REFERENCES academic_year(id) ON DELETE RESTRICT,
    grade_id         INTEGER NOT NULL REFERENCES grade(id) ON DELETE RESTRICT,
    label            TEXT NOT NULL,
    amount_minor     INTEGER NOT NULL DEFAULT 0,
    sort_order       INTEGER NOT NULL DEFAULT 0,
    UNIQUE (academic_year_id, grade_id, label)
);

CREATE TABLE IF NOT EXISTS optional_fee (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    academic_year_id INTEGER NOT NULL REFERENCES academic_year(id) ON DELETE RESTRICT,
    name             TEXT NOT NULL,
    amount_minor     INTEGER NOT NULL DEFAULT 0,
    active           INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    UNIQUE (academic_year_id, name)
);

CREATE TABLE IF NOT EXISTS teacher (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    name          TEXT NOT NULL,
    phone         TEXT NOT NULL DEFAULT '',
    email         TEXT NOT NULL DEFAULT '',
    subjects_text TEXT NOT NULL DEFAULT '',
    notes         TEXT NOT NULL DEFAULT '',
    archived_at   TEXT
);

CREATE TABLE IF NOT EXISTS subject (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    name        TEXT NOT NULL UNIQUE,
    short_label TEXT NOT NULL DEFAULT '',
    sort_order  INTEGER NOT NULL DEFAULT 0,
    active      INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1))
);

CREATE TABLE IF NOT EXISTS class (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    academic_year_id INTEGER NOT NULL REFERENCES academic_year(id) ON DELETE RESTRICT,
    code             TEXT NOT NULL,
    grade_id         INTEGER NOT NULL REFERENCES grade(id) ON DELETE RESTRICT,
    stream           TEXT NOT NULL DEFAULT '',
    class_teacher_id INTEGER REFERENCES teacher(id) ON DELETE SET NULL,
    room             TEXT NOT NULL DEFAULT '',
    notes            TEXT NOT NULL DEFAULT '',
    archived_at      TEXT,
    UNIQUE (academic_year_id, code)
);

CREATE TABLE IF NOT EXISTS class_subject_teacher (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    class_id   INTEGER NOT NULL REFERENCES class(id) ON DELETE RESTRICT,
    subject_id INTEGER NOT NULL REFERENCES subject(id) ON DELETE RESTRICT,
    teacher_id INTEGER NOT NULL REFERENCES teacher(id) ON DELETE RESTRICT,
    UNIQUE (class_id, subject_id, teacher_id)
);

CREATE TABLE IF NOT EXISTS guardian (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    name         TEXT NOT NULL,
    relationship TEXT NOT NULL DEFAULT '',
    phone        TEXT NOT NULL DEFAULT '',
    email        TEXT NOT NULL DEFAULT '',
    address      TEXT NOT NULL DEFAULT ''
);

CREATE TABLE IF NOT EXISTS learner (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    learner_no     TEXT NOT NULL UNIQUE,
    first_name     TEXT NOT NULL,
    last_name      TEXT NOT NULL DEFAULT '',
    dob            TEXT,
    gender         TEXT NOT NULL DEFAULT '',
    status         TEXT NOT NULL DEFAULT 'Active',
    enrolment_date TEXT,
    medical_note   TEXT NOT NULL DEFAULT '',
    photo_filename TEXT NOT NULL DEFAULT '',
    notes          TEXT NOT NULL DEFAULT '',
    archived_at    TEXT
);

CREATE TABLE IF NOT EXISTS learner_guardian (
    learner_id  INTEGER NOT NULL REFERENCES learner(id) ON DELETE RESTRICT,
    guardian_id INTEGER NOT NULL REFERENCES guardian(id) ON DELETE RESTRICT,
    is_primary  INTEGER NOT NULL DEFAULT 1 CHECK (is_primary IN (0, 1)),
    PRIMARY KEY (learner_id, guardian_id)
);

CREATE TABLE IF NOT EXISTS enrolment (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    learner_id       INTEGER NOT NULL REFERENCES learner(id) ON DELETE RESTRICT,
    class_id         INTEGER NOT NULL REFERENCES class(id) ON DELETE RESTRICT,
    academic_year_id INTEGER NOT NULL REFERENCES academic_year(id) ON DELETE RESTRICT,
    from_date        TEXT NOT NULL,
    to_date          TEXT,
    status           TEXT NOT NULL DEFAULT 'Active'
);

CREATE TABLE IF NOT EXISTS learner_optional_fee (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    learner_id       INTEGER NOT NULL REFERENCES learner(id) ON DELETE RESTRICT,
    academic_year_id INTEGER NOT NULL REFERENCES academic_year(id) ON DELETE RESTRICT,
    optional_fee_id  INTEGER NOT NULL REFERENCES optional_fee(id) ON DELETE RESTRICT,
    UNIQUE (learner_id, academic_year_id, optional_fee_id)
);

CREATE TABLE IF NOT EXISTS user (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    username      TEXT NOT NULL UNIQUE,
    display_name  TEXT NOT NULL,
    password_hash TEXT NOT NULL,
    role          TEXT NOT NULL CHECK (role IN ('admin', 'office', 'teacher')),
    teacher_id    INTEGER REFERENCES teacher(id) ON DELETE SET NULL,
    active        INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_at    TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS register (
    id                  INTEGER PRIMARY KEY AUTOINCREMENT,
    class_id            INTEGER NOT NULL REFERENCES class(id) ON DELETE RESTRICT,
    register_date       TEXT NOT NULL,
    taken_by_teacher_id INTEGER REFERENCES teacher(id) ON DELETE SET NULL,
    taken_by_user_id    INTEGER REFERENCES user(id) ON DELETE SET NULL,
    present_count       INTEGER NOT NULL DEFAULT 0,
    enrolled_count      INTEGER NOT NULL DEFAULT 0,
    updated_at          TEXT NOT NULL,
    UNIQUE (class_id, register_date)
);

CREATE TABLE IF NOT EXISTS attendance_mark (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    register_id INTEGER NOT NULL REFERENCES register(id) ON DELETE RESTRICT,
    learner_id  INTEGER NOT NULL REFERENCES learner(id) ON DELETE RESTRICT,
    mark        TEXT NOT NULL CHECK (mark IN ('A', 'L', 'E')),
    note        TEXT NOT NULL DEFAULT '',
    UNIQUE (register_id, learner_id)
);

CREATE TABLE IF NOT EXISTS assessment_type (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    name           TEXT NOT NULL UNIQUE,
    default_weight REAL NOT NULL DEFAULT 0,
    sort_order     INTEGER NOT NULL DEFAULT 0,
    active         INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1))
);

CREATE TABLE IF NOT EXISTS assessment (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    term_id         INTEGER NOT NULL REFERENCES term(id) ON DELETE RESTRICT,
    class_id        INTEGER NOT NULL REFERENCES class(id) ON DELETE RESTRICT,
    subject_id      INTEGER NOT NULL REFERENCES subject(id) ON DELETE RESTRICT,
    name            TEXT NOT NULL,
    weight          REAL NOT NULL DEFAULT 0,
    out_of          REAL NOT NULL DEFAULT 100 CHECK (out_of > 0),
    assessment_date TEXT,
    archived_at     TEXT
);

CREATE TABLE IF NOT EXISTS mark (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    assessment_id INTEGER NOT NULL REFERENCES assessment(id) ON DELETE RESTRICT,
    learner_id    INTEGER NOT NULL REFERENCES learner(id) ON DELETE RESTRICT,
    score         REAL NOT NULL CHECK (score >= 0),
    updated_at    TEXT NOT NULL,
    UNIQUE (assessment_id, learner_id)
);

CREATE TABLE IF NOT EXISTS grade_band (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    letter     TEXT NOT NULL UNIQUE,
    min_mark   REAL NOT NULL,
    meaning    TEXT NOT NULL DEFAULT '',
    sort_order INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS report_comment (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    learner_id        INTEGER NOT NULL REFERENCES learner(id) ON DELETE RESTRICT,
    term_id           INTEGER NOT NULL REFERENCES term(id) ON DELETE RESTRICT,
    teacher_comment   TEXT NOT NULL DEFAULT '',
    principal_comment TEXT NOT NULL DEFAULT '',
    updated_at        TEXT NOT NULL,
    UNIQUE (learner_id, term_id)
);

CREATE TABLE IF NOT EXISTS pay_method (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    name       TEXT NOT NULL UNIQUE,
    sort_order INTEGER NOT NULL DEFAULT 0,
    active     INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1))
);

CREATE TABLE IF NOT EXISTS payment (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    learner_id        INTEGER NOT NULL REFERENCES learner(id) ON DELETE RESTRICT,
    term_id           INTEGER NOT NULL REFERENCES term(id) ON DELETE RESTRICT,
    receipt_no        TEXT NOT NULL UNIQUE,
    payment_date      TEXT NOT NULL,
    amount_minor      INTEGER NOT NULL,
    pay_method_id     INTEGER NOT NULL REFERENCES pay_method(id) ON DELETE RESTRICT,
    reference         TEXT NOT NULL DEFAULT '',
    paid_by           TEXT NOT NULL DEFAULT '',
    note              TEXT NOT NULL DEFAULT '',
    voided_at         TEXT,
    void_reason       TEXT,
    voided_by_user_id INTEGER REFERENCES user(id) ON DELETE SET NULL,
    created_at        TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS payment_plan (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    learner_id       INTEGER NOT NULL REFERENCES learner(id) ON DELETE RESTRICT,
    term_id          INTEGER NOT NULL REFERENCES term(id) ON DELETE RESTRICT,
    agreed_on        TEXT NOT NULL,
    instalment_minor INTEGER NOT NULL DEFAULT 0,
    next_due_date    TEXT NOT NULL,
    note             TEXT NOT NULL DEFAULT '',
    active           INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1))
);

CREATE TABLE IF NOT EXISTS email_template (
    id      INTEGER PRIMARY KEY AUTOINCREMENT,
    key     TEXT NOT NULL UNIQUE,
    label   TEXT NOT NULL,
    subject TEXT NOT NULL DEFAULT '',
    body    TEXT NOT NULL DEFAULT ''
);

CREATE TABLE IF NOT EXISTS email_outbox (
    id                 INTEGER PRIMARY KEY AUTOINCREMENT,
    template_key       TEXT NOT NULL DEFAULT '',
    learner_id         INTEGER REFERENCES learner(id) ON DELETE SET NULL,
    recipient_email    TEXT NOT NULL,
    subject            TEXT NOT NULL,
    body               TEXT NOT NULL,
    attachment_path    TEXT,
    status             TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'sent', 'failed')),
    error_message      TEXT,
    created_by_user_id INTEGER REFERENCES user(id) ON DELETE SET NULL,
    sent_at            TEXT,
    created_at         TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS setting (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS lookup_item (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    category   TEXT NOT NULL,
    value      TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
    active     INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    UNIQUE (category, value)
);

CREATE TABLE IF NOT EXISTS audit_log (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    occurred_at TEXT NOT NULL,
    user_id     INTEGER REFERENCES user(id) ON DELETE SET NULL,
    action      TEXT NOT NULL,
    entity_type TEXT NOT NULL,
    entity_id   TEXT NOT NULL,
    summary     TEXT NOT NULL,
    before_json TEXT,
    after_json  TEXT
);

-- Indexes for common queries and recalculation
CREATE INDEX IF NOT EXISTS idx_enrolment_learner_year ON enrolment(learner_id, academic_year_id);
CREATE INDEX IF NOT EXISTS idx_enrolment_class_year ON enrolment(class_id, academic_year_id);
CREATE INDEX IF NOT EXISTS idx_register_class_date ON register(class_id, register_date);
CREATE INDEX IF NOT EXISTS idx_attendance_mark_learner ON attendance_mark(learner_id);
CREATE INDEX IF NOT EXISTS idx_assessment_term_class_subj ON assessment(term_id, class_id, subject_id);
CREATE INDEX IF NOT EXISTS idx_mark_learner ON mark(learner_id);
CREATE INDEX IF NOT EXISTS idx_payment_learner_term ON payment(learner_id, term_id);
CREATE INDEX IF NOT EXISTS idx_payment_date ON payment(payment_date);
CREATE INDEX IF NOT EXISTS idx_payment_plan_learner_term ON payment_plan(learner_id, term_id);
CREATE INDEX IF NOT EXISTS idx_audit_log_occurred ON audit_log(occurred_at);
