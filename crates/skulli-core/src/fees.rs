use crate::audit::write_audit;
use crate::auth::{require_role, Role, UserDto};
use crate::clock::parse_iso_date;
use crate::engine::{compute_term_summary, next_receipt_no};
use crate::error::{CoreError, CoreResult};
use crate::settings::get_setting;
use chrono::{Datelike, NaiveDate, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

fn fmt_money(minor: i64, sym: &str, dec: usize) -> String {
    format!("{sym}{:.dec$}", minor as f64 / 100.0)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PayMethodItem {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TermOption {
    pub id: i64,
    pub name: String,
    pub start_date: String,
    pub end_date: String,
    pub fees_due_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeeClassSummary {
    pub class_id: i64,
    pub code: String,
    pub grade_name: String,
    pub learner_count: usize,
    pub billed_minor: i64,
    pub paid_minor: i64,
    pub balance_minor: i64,
    pub overdue_count: usize,
    pub plan_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LearnerFeeRow {
    pub learner_id: i64,
    pub learner_no: String,
    pub full_name: String,
    pub class_id: i64,
    pub class_code: String,
    pub billed_minor: i64,
    pub paid_minor: i64,
    pub balance_minor: i64,
    pub overdue_minor: i64,
    pub is_overdue: bool,
    pub has_payment_plan: bool,
    pub plan_next_due: Option<String>,
    pub last_payment_id: Option<i64>,
    pub last_receipt_no: Option<String>,
    pub guardian_phone: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LearnerPickerItem {
    pub learner_id: i64,
    pub learner_no: String,
    pub full_name: String,
    pub class_code: String,
    pub balance_minor: i64,
    pub guardian_name: String,
    pub guardian_phone: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReceiptListItem {
    pub payment_id: i64,
    pub receipt_no: String,
    pub payment_date: String,
    pub learner_id: i64,
    pub learner_no: String,
    pub learner_name: String,
    pub class_code: String,
    pub amount_minor: i64,
    pub method_name: String,
    pub reference: String,
    pub paid_by: String,
    pub is_voided: bool,
    pub void_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FeesBoardView {
    pub term_id: i64,
    pub term_name: String,
    pub fees_due_date: Option<String>,
    pub as_of_date: String,
    pub currency_symbol: String,
    pub currency_decimals: usize,
    pub use_fees: bool,
    pub demo_mode: bool,
    pub billed_minor: i64,
    pub paid_minor: i64,
    pub balance_minor: i64,
    pub overdue_learners: usize,
    pub overdue_minor: i64,
    pub plan_learners: usize,
    pub classes: Vec<FeeClassSummary>,
    pub today_receipts: Vec<ReceiptListItem>,
    pub recent_payments: Vec<ReceiptListItem>,
    pub owes_rows: Vec<LearnerFeeRow>,
    pub pay_methods: Vec<PayMethodItem>,
    pub terms: Vec<TermOption>,
    pub learners_picker: Vec<LearnerPickerItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReceiptView {
    pub payment_id: i64,
    pub receipt_no: String,
    pub payment_date: String,
    pub stamp: String, // "PAID" | "PART PAID" | "VOID"
    pub is_voided: bool,
    pub voided_at: Option<String>,
    pub void_reason: Option<String>,
    pub school_name: String,
    pub school_address: String,
    pub school_contact: String,
    pub currency_symbol: String,
    pub currency_decimals: usize,
    pub demo_mode: bool,
    pub learner_id: i64,
    pub learner_no: String,
    pub learner_name: String,
    pub class_code: String,
    pub term_id: i64,
    pub term_name: String,
    pub method_name: String,
    pub reference: String,
    pub paid_by: String,
    pub note: String,
    pub amount_minor: i64,
    pub term_billed_minor: i64,
    pub paid_before_minor: i64,
    pub balance_after_minor: i64,
    pub credit_minor: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RecordPaymentInput {
    pub learner_id: i64,
    pub term_id: i64,
    pub payment_date: String,
    pub amount_minor: i64,
    pub pay_method_id: i64,
    pub reference: Option<String>,
    pub paid_by: Option<String>,
    pub note: Option<String>,
    pub confirm_overpayment: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SavePaymentPlanInput {
    pub learner_id: i64,
    pub term_id: i64,
    pub agreed_on: String,
    pub instalment_minor: i64,
    pub next_due_date: String,
    pub note: Option<String>,
}

fn list_pay_methods(conn: &Connection) -> CoreResult<Vec<PayMethodItem>> {
    let mut stmt = conn.prepare(
        "SELECT id, name FROM pay_method WHERE active = 1 ORDER BY sort_order ASC, name ASC",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok(PayMethodItem {
                id: r.get(0)?,
                name: r.get(1)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

fn list_terms(conn: &Connection) -> CoreResult<Vec<TermOption>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, start_date, end_date, fees_due_date
         FROM term ORDER BY start_date DESC, seq DESC",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok(TermOption {
                id: r.get(0)?,
                name: r.get(1)?,
                start_date: r.get(2)?,
                end_date: r.get(3)?,
                fees_due_date: r.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

pub fn get_fees_board(
    conn: &Connection,
    actor: &UserDto,
    today: NaiveDate,
    term_id: Option<i64>,
    class_id_filter: Option<i64>,
    search: Option<String>,
) -> CoreResult<FeesBoardView> {
    require_role(actor, &[Role::Admin, Role::Office])?;

    let terms = list_terms(conn)?;
    let resolved_term_id = if let Some(tid) = term_id {
        tid
    } else if let Some(cur) = get_setting(conn, "current_term_id")?.and_then(|v| v.parse::<i64>().ok()) {
        cur
    } else {
        terms
            .first()
            .map(|t| t.id)
            .ok_or_else(|| CoreError::NotFound("No terms configured yet".into()))?
    };

    let summary = compute_term_summary(conn, resolved_term_id, today)?;
    let sym = get_setting(conn, "currency_symbol")?.unwrap_or_else(|| "KES ".into());
    let dec: usize = get_setting(conn, "currency_decimals")?
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let use_fees = get_setting(conn, "use_fees")?
        .map(|v| v != "false" && v != "No" && v != "0")
        .unwrap_or(true);
    let demo_mode = get_setting(conn, "demo_mode")?
        .map(|v| v == "true" || v == "Yes" || v == "1")
        .unwrap_or(false);

    // Fetch guardian contact map (primary guardian wins)
    let mut guardians = std::collections::HashMap::<i64, (String, String)>::new();
    {
        let mut stmt = conn.prepare(
            "SELECT lg.learner_id, COALESCE(g.name, ''), COALESCE(g.phone, '')
             FROM learner_guardian lg
             JOIN guardian g ON g.id = lg.guardian_id
             ORDER BY lg.is_primary DESC, g.id ASC",
        )?;
        for row in stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })? {
            let (id, name, phone) = row?;
            guardians.entry(id).or_insert((name, phone));
        }
    }

    // Last payment per learner for this term
    let mut last_pay_map = std::collections::HashMap::<i64, (i64, String)>::new();
    {
        let mut stmt = conn.prepare(
            "SELECT learner_id, id, receipt_no FROM payment
             WHERE term_id = ?1 ORDER BY payment_date DESC, id DESC",
        )?;
        for row in stmt.query_map(params![resolved_term_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
            ))
        })? {
            let (lid, pid, rno) = row?;
            last_pay_map.entry(lid).or_insert((pid, rno));
        }
    }

    let q = search.unwrap_or_default().trim().to_lowercase();

    let mut learners_picker: Vec<LearnerPickerItem> = summary
        .learners
        .iter()
        .map(|l| {
            let (gname, gphone) = guardians.get(&l.learner_id).cloned().unwrap_or_default();
            LearnerPickerItem {
                learner_id: l.learner_id,
                learner_no: l.learner_no.clone(),
                full_name: format!("{} {}", l.first_name, l.last_name).trim().to_string(),
                class_code: l.class_code.clone(),
                balance_minor: l.balance_minor,
                guardian_name: gname,
                guardian_phone: gphone,
            }
        })
        .collect();
    learners_picker.sort_by(|a, b| a.full_name.cmp(&b.full_name));

    let mut owes_rows: Vec<LearnerFeeRow> = summary
        .learners
        .iter()
        .filter(|l| {
            if let Some(cid) = class_id_filter {
                if l.class_id != cid {
                    return false;
                }
            }
            if q.is_empty() {
                l.balance_minor > 0 || l.has_payment_plan
            } else {
                let full = format!("{} {}", l.first_name, l.last_name).to_lowercase();
                full.contains(&q)
                    || l.learner_no.to_lowercase().contains(&q)
                    || l.class_code.to_lowercase().contains(&q)
            }
        })
        .map(|l| {
            let (_gname, gphone) = guardians.get(&l.learner_id).cloned().unwrap_or_default();
            let last_p = last_pay_map.get(&l.learner_id);
            LearnerFeeRow {
                learner_id: l.learner_id,
                learner_no: l.learner_no.clone(),
                full_name: format!("{} {}", l.first_name, l.last_name).trim().to_string(),
                class_id: l.class_id,
                class_code: l.class_code.clone(),
                billed_minor: l.billed_minor,
                paid_minor: l.paid_minor,
                balance_minor: l.balance_minor,
                overdue_minor: l.overdue_minor,
                is_overdue: l.is_overdue,
                has_payment_plan: l.has_payment_plan,
                plan_next_due: l.plan_next_due.clone(),
                last_payment_id: last_p.map(|p| p.0),
                last_receipt_no: last_p.map(|p| p.1.clone()),
                guardian_phone: gphone,
            }
        })
        .collect();
    owes_rows.sort_by(|a, b| {
        b.is_overdue
            .cmp(&a.is_overdue)
            .then_with(|| b.balance_minor.cmp(&a.balance_minor))
            .then_with(|| a.full_name.cmp(&b.full_name))
    });

    let classes: Vec<FeeClassSummary> = summary
        .classes
        .into_iter()
        .map(|c| FeeClassSummary {
            class_id: c.class_id,
            code: c.code,
            grade_name: c.grade_name,
            learner_count: c.learner_count,
            billed_minor: c.billed_minor,
            paid_minor: c.paid_minor,
            balance_minor: c.balance_minor,
            overdue_count: c.overdue_count,
            plan_count: c.plan_count,
        })
        .collect();

    let today_s = today.format("%Y-%m-%d").to_string();
    let learner_class_map: std::collections::HashMap<i64, String> = summary
        .learners
        .iter()
        .map(|l| (l.learner_id, l.class_code.clone()))
        .collect();

    let map_receipt_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<ReceiptListItem> {
        let lid: i64 = r.get(3)?;
        let fname: String = r.get(5)?;
        let lname: String = r.get(6)?;
        let voided_at: Option<String> = r.get(10)?;
        let void_reason: Option<String> = r.get(11)?;
        Ok(ReceiptListItem {
            payment_id: r.get(0)?,
            receipt_no: r.get(1)?,
            payment_date: r.get(2)?,
            learner_id: lid,
            learner_no: r.get(4)?,
            learner_name: format!("{fname} {lname}").trim().to_string(),
            class_code: learner_class_map.get(&lid).cloned().unwrap_or_default(),
            amount_minor: r.get(7)?,
            method_name: r.get(8)?,
            reference: r.get(9)?,
            paid_by: r.get(12)?,
            is_voided: voided_at.is_some(),
            void_reason,
        })
    };

    let today_receipts = {
        let mut stmt = conn.prepare(
            "SELECT p.id, p.receipt_no, p.payment_date, p.learner_id, l.learner_no,
                    l.first_name, l.last_name, p.amount_minor, pm.name, p.reference,
                    p.voided_at, p.void_reason, p.paid_by
             FROM payment p
             JOIN learner l ON l.id = p.learner_id
             JOIN pay_method pm ON pm.id = p.pay_method_id
             WHERE p.term_id = ?1 AND p.payment_date = ?2
             ORDER BY p.id DESC",
        )?;
        let rows = stmt
            .query_map(params![resolved_term_id, today_s], map_receipt_row)?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };

    let recent_payments = {
        let mut stmt = conn.prepare(
            "SELECT p.id, p.receipt_no, p.payment_date, p.learner_id, l.learner_no,
                    l.first_name, l.last_name, p.amount_minor, pm.name, p.reference,
                    p.voided_at, p.void_reason, p.paid_by
             FROM payment p
             JOIN learner l ON l.id = p.learner_id
             JOIN pay_method pm ON pm.id = p.pay_method_id
             WHERE p.term_id = ?1
             ORDER BY p.payment_date DESC, p.id DESC
             LIMIT 50",
        )?;
        let rows = stmt
            .query_map(params![resolved_term_id], map_receipt_row)?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };

    let pay_methods = list_pay_methods(conn)?;

    Ok(FeesBoardView {
        term_id: resolved_term_id,
        term_name: summary.term_name,
        fees_due_date: summary.fees_due_date,
        as_of_date: summary.as_of_date,
        currency_symbol: sym,
        currency_decimals: dec,
        use_fees,
        demo_mode,
        billed_minor: summary.billed_minor,
        paid_minor: summary.paid_minor,
        balance_minor: summary.balance_minor,
        overdue_learners: summary.overdue_learners,
        overdue_minor: summary.overdue_minor,
        plan_learners: summary.plan_learners,
        classes,
        today_receipts,
        recent_payments,
        owes_rows,
        pay_methods,
        terms,
        learners_picker,
    })
}

pub fn record_payment(
    conn: &Connection,
    actor: &UserDto,
    today: NaiveDate,
    input: RecordPaymentInput,
) -> CoreResult<ReceiptView> {
    require_role(actor, &[Role::Admin, Role::Office])?;

    if input.amount_minor <= 0 {
        return Err(CoreError::Validation(
            "Payment amount must be greater than zero".into(),
        ));
    }
    let pay_date = parse_iso_date(&input.payment_date)
        .ok_or_else(|| CoreError::Validation(format!("Invalid payment date: {}", input.payment_date)))?;
    let pay_date_s = pay_date.format("%Y-%m-%d").to_string();

    // Ensure learner and method exist
    let learner_exists: Option<i64> = conn
        .query_row(
            "SELECT id FROM learner WHERE id = ?1",
            params![input.learner_id],
            |r| r.get(0),
        )
        .optional()?;
    if learner_exists.is_none() {
        return Err(CoreError::NotFound(format!(
            "Learner #{} not found",
            input.learner_id
        )));
    }
    let method_name: String = conn
        .query_row(
            "SELECT name FROM pay_method WHERE id = ?1 AND active = 1",
            params![input.pay_method_id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| CoreError::Validation("Selected payment method is not available".into()))?;

    let sym = get_setting(conn, "currency_symbol")?.unwrap_or_else(|| "KES ".into());
    let dec: usize = get_setting(conn, "currency_decimals")?
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);

    // Check overpayment against learner's current balance for the term
    let summary = compute_term_summary(conn, input.term_id, today)?;
    if let Some(lrow) = summary.learners.iter().find(|l| l.learner_id == input.learner_id) {
        let remaining = lrow.balance_minor.max(0);
        if input.amount_minor > remaining && !input.confirm_overpayment.unwrap_or(false) {
            let excess = input.amount_minor - remaining;
            return Err(CoreError::Validation(format!(
                "OVERPAYMENT: This payment exceeds the remaining balance of {} by {}. Please confirm to record as credit.",
                fmt_money(remaining, &sym, dec),
                fmt_money(excess, &sym, dec)
            )));
        }
    }

    let receipt_no = next_receipt_no(conn, pay_date.year())?;
    let reference = input.reference.unwrap_or_default().trim().to_string();
    let paid_by = input.paid_by.unwrap_or_default().trim().to_string();
    let note = input.note.unwrap_or_default().trim().to_string();
    let now = Utc::now().to_rfc3339();

    conn.execute(
        "INSERT INTO payment (learner_id, term_id, receipt_no, payment_date, amount_minor, pay_method_id, reference, paid_by, note, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            input.learner_id,
            input.term_id,
            receipt_no,
            pay_date_s,
            input.amount_minor,
            input.pay_method_id,
            reference,
            paid_by,
            note,
            now
        ],
    )?;
    let payment_id = conn.last_insert_rowid();

    write_audit(
        conn,
        Some(actor.id),
        "record_payment",
        "payment",
        &payment_id.to_string(),
        &format!(
            "Recorded receipt {receipt_no} ({} via {method_name})",
            fmt_money(input.amount_minor, &sym, dec)
        ),
        None,
        Some(&serde_json::json!({
            "receipt_no": receipt_no,
            "learner_id": input.learner_id,
            "term_id": input.term_id,
            "amount_minor": input.amount_minor,
            "method": method_name,
            "reference": reference,
        })),
    )?;

    get_receipt(conn, actor, today, payment_id)
}

pub fn void_payment(
    conn: &Connection,
    actor: &UserDto,
    today: NaiveDate,
    payment_id: i64,
    reason: String,
) -> CoreResult<ReceiptView> {
    require_role(actor, &[Role::Admin, Role::Office])?;

    let trimmed = reason.trim();
    if trimmed.is_empty() {
        return Err(CoreError::Validation(
            "A reason is required to void a payment".into(),
        ));
    }

    let (receipt_no, voided_at): (String, Option<String>) = conn
        .query_row(
            "SELECT receipt_no, voided_at FROM payment WHERE id = ?1",
            params![payment_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| CoreError::NotFound(format!("Payment #{payment_id} not found")))?;

    if voided_at.is_some() {
        return Err(CoreError::Validation(format!(
            "Receipt {receipt_no} is already voided"
        )));
    }

    let now = Utc::now().to_rfc3339();
    conn.execute(
        "UPDATE payment SET voided_at = ?1, void_reason = ?2, voided_by_user_id = ?3 WHERE id = ?4",
        params![now, trimmed, actor.id, payment_id],
    )?;

    write_audit(
        conn,
        Some(actor.id),
        "void_payment",
        "payment",
        &payment_id.to_string(),
        &format!("Voided receipt {receipt_no}: {trimmed}"),
        None,
        Some(&serde_json::json!({
            "receipt_no": receipt_no,
            "reason": trimmed,
            "voided_at": now,
        })),
    )?;

    get_receipt(conn, actor, today, payment_id)
}

pub fn get_receipt(
    conn: &Connection,
    actor: &UserDto,
    today: NaiveDate,
    payment_id: i64,
) -> CoreResult<ReceiptView> {
    require_role(actor, &[Role::Admin, Role::Office])?;

    let row = conn
        .query_row(
            "SELECT p.id, p.receipt_no, p.payment_date, p.learner_id, l.learner_no,
                    l.first_name, l.last_name, p.term_id, t.name, pm.name,
                    p.reference, p.paid_by, p.note, p.amount_minor,
                    p.voided_at, p.void_reason
             FROM payment p
             JOIN learner l ON l.id = p.learner_id
             JOIN term t ON t.id = p.term_id
             JOIN pay_method pm ON pm.id = p.pay_method_id
             WHERE p.id = ?1",
            params![payment_id],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, i64>(7)?,
                    r.get::<_, String>(8)?,
                    r.get::<_, String>(9)?,
                    r.get::<_, String>(10)?,
                    r.get::<_, String>(11)?,
                    r.get::<_, String>(12)?,
                    r.get::<_, i64>(13)?,
                    r.get::<_, Option<String>>(14)?,
                    r.get::<_, Option<String>>(15)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| CoreError::NotFound(format!("Payment #{payment_id} not found")))?;

    let (
        pid,
        receipt_no,
        payment_date,
        learner_id,
        learner_no,
        first_name,
        last_name,
        term_id,
        term_name,
        method_name,
        reference,
        paid_by,
        note,
        amount_minor,
        voided_at,
        void_reason,
    ) = row;

    let school_name = get_setting(conn, "school_name")?.unwrap_or_else(|| "School".into());
    let school_address = get_setting(conn, "school_address")?.unwrap_or_default();
    let school_contact = get_setting(conn, "school_contact")?.unwrap_or_default();
    let sym = get_setting(conn, "currency_symbol")?.unwrap_or_else(|| "KES ".into());
    let dec: usize = get_setting(conn, "currency_decimals")?
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let demo_mode = get_setting(conn, "demo_mode")?
        .map(|v| v == "true" || v == "Yes" || v == "1")
        .unwrap_or(false);

    let summary = compute_term_summary(conn, term_id, today)?;
    let (class_code, term_billed_minor) = summary
        .learners
        .iter()
        .find(|l| l.learner_id == learner_id)
        .map(|l| (l.class_code.clone(), l.billed_minor))
        .unwrap_or_else(|| (String::new(), 0));

    // Sum of non-voided payments strictly before this receipt in chronological order
    let paid_before_minor: i64 = conn.query_row(
        "SELECT COALESCE(SUM(amount_minor), 0)
         FROM payment
         WHERE learner_id = ?1 AND term_id = ?2 AND voided_at IS NULL
           AND (payment_date < ?3 OR (payment_date = ?3 AND id < ?4))",
        params![learner_id, term_id, payment_date, pid],
        |r| r.get(0),
    )?;

    let is_voided = voided_at.is_some();
    let effective_after = if is_voided {
        term_billed_minor - paid_before_minor
    } else {
        term_billed_minor - (paid_before_minor + amount_minor)
    };
    let balance_after_minor = effective_after.max(0);
    let credit_minor = (-effective_after).max(0);

    let stamp = if is_voided {
        "VOID".to_string()
    } else if balance_after_minor <= 0 {
        "PAID".to_string()
    } else {
        "PART PAID".to_string()
    };

    Ok(ReceiptView {
        payment_id: pid,
        receipt_no,
        payment_date,
        stamp,
        is_voided,
        voided_at,
        void_reason,
        school_name,
        school_address,
        school_contact,
        currency_symbol: sym,
        currency_decimals: dec,
        demo_mode,
        learner_id,
        learner_no,
        learner_name: format!("{first_name} {last_name}").trim().to_string(),
        class_code,
        term_id,
        term_name,
        method_name,
        reference,
        paid_by,
        note,
        amount_minor,
        term_billed_minor,
        paid_before_minor,
        balance_after_minor,
        credit_minor,
    })
}

pub fn latest_payment_for_learner(
    conn: &Connection,
    actor: &UserDto,
    learner_id: i64,
    term_id: Option<i64>,
) -> CoreResult<Option<i64>> {
    require_role(actor, &[Role::Admin, Role::Office])?;
    let id = if let Some(tid) = term_id {
        conn.query_row(
            "SELECT id FROM payment WHERE learner_id = ?1 AND term_id = ?2
             ORDER BY payment_date DESC, id DESC LIMIT 1",
            params![learner_id, tid],
            |r| r.get(0),
        )
        .optional()?
    } else {
        conn.query_row(
            "SELECT id FROM payment WHERE learner_id = ?1
             ORDER BY payment_date DESC, id DESC LIMIT 1",
            params![learner_id],
            |r| r.get(0),
        )
        .optional()?
    };
    Ok(id)
}

pub fn save_payment_plan(
    conn: &Connection,
    actor: &UserDto,
    input: SavePaymentPlanInput,
) -> CoreResult<i64> {
    require_role(actor, &[Role::Admin, Role::Office])?;
    if parse_iso_date(&input.agreed_on).is_none() {
        return Err(CoreError::Validation("Invalid agreed-on date".into()));
    }
    if parse_iso_date(&input.next_due_date).is_none() {
        return Err(CoreError::Validation("Invalid next due date".into()));
    }
    // Deactivate existing active plans for this learner+term so only the latest is active
    conn.execute(
        "UPDATE payment_plan SET active = 0 WHERE learner_id = ?1 AND term_id = ?2 AND active = 1",
        params![input.learner_id, input.term_id],
    )?;
    conn.execute(
        "INSERT INTO payment_plan (learner_id, term_id, agreed_on, instalment_minor, next_due_date, note, active)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1)",
        params![
            input.learner_id,
            input.term_id,
            input.agreed_on,
            input.instalment_minor.max(0),
            input.next_due_date,
            input.note.unwrap_or_default().trim()
        ],
    )?;
    let id = conn.last_insert_rowid();
    write_audit(
        conn,
        Some(actor.id),
        "save_payment_plan",
        "payment_plan",
        &id.to_string(),
        &format!("Saved payment plan for learner #{} (next due {})", input.learner_id, input.next_due_date),
        None,
        None,
    )?;
    Ok(id)
}
