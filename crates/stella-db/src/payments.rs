//! Payments in (from customers) and out (to suppliers). Recording only; no money moves.

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use stella_core::calendar::Date;
use stella_core::ledger::JournalLine;
use stella_core::Paise;

use crate::audit::{self, AuditEvent};
use crate::banking;
use crate::common::{self, clean};
use crate::error::{DbError, Result};
use crate::ids::new_id;
use crate::ledger::{self, NewEntry};

pub const MODES: &[&str] = &["cash", "upi", "bank_transfer", "cheque", "card", "other"];

pub struct NewPayment {
    /// "in" (received) or "out" (paid)
    pub direction: &'static str,
    pub party_id: Option<String>,
    pub party_name: String,
    pub date: Date,
    pub amount: i64,
    pub mode: String,
    pub bank_account_id: Option<String>,
    pub reference: Option<String>,
    pub notes: Option<String>,
    /// (document_id, amount)
    pub allocations: Vec<(String, i64)>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PaymentInput {
    pub party_id: String,
    pub payment_date: String,
    pub amount: i64,
    pub mode: String,
    pub bank_account_id: Option<String>,
    pub reference: Option<String>,
    pub notes: Option<String>,
    /// Apply to these documents. When empty, oldest open invoices/bills are settled first.
    #[serde(default)]
    pub allocations: Vec<AllocationInput>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AllocationInput {
    pub document_id: String,
    pub amount: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentRow {
    pub id: String,
    pub direction: String,
    pub receipt_number: String,
    pub payment_date: String,
    pub party_id: Option<String>,
    pub party_name: String,
    pub amount: i64,
    pub mode: String,
    pub reference: Option<String>,
}

fn doc_type_for(direction: &str) -> &'static str {
    if direction == "in" { "sale_invoice" } else { "purchase_bill" }
}

/// Outstanding = total − payments − returns made against it.
pub(crate) const OUTSTANDING_SQL: &str = "d.grand_total
    - coalesce((SELECT sum(amount) FROM payment_allocations WHERE document_id = d.id
                AND payment_id NOT IN (SELECT payment_id FROM cheque_status WHERE status = 'bounced')), 0)
    - coalesce((SELECT sum(grand_total) FROM documents r WHERE r.source_doc_id = d.id AND r.status = 'issued'
                AND r.doc_type IN ('sale_return', 'purchase_return')), 0)";

pub(crate) fn insert(conn: &Connection, business_id: &str, user_id: &str, p: &NewPayment) -> Result<String> {
    if p.amount <= 0 {
        return Err(DbError::Validation("Enter the amount".into()));
    }
    if !MODES.contains(&p.mode.as_str()) {
        return Err(DbError::Validation("Choose the payment mode".into()));
    }
    let reference = common::optional_text(&p.reference, "Reference", 40)?;
    let notes = common::optional_text(&p.notes, "Notes", 300)?;
    let account = banking::payment_account(conn, business_id, &p.mode, p.bank_account_id.as_deref())?;
    let doc_type = doc_type_for(p.direction);

    let mut allocated = 0i64;
    for (doc, amt) in &p.allocations {
        if *amt <= 0 {
            return Err(DbError::Validation("Allocated amounts must be positive".into()));
        }
        let (due, doc_party, status, dt): (i64, Option<String>, String, String) = conn
            .query_row(
                &format!("SELECT {OUTSTANDING_SQL}, d.party_id, d.status, d.doc_type FROM documents d WHERE d.id = ?1 AND d.business_id = ?2"),
                params![doc, business_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .map_err(|_| DbError::Validation("Document not found".into()))?;
        if dt != doc_type {
            return Err(DbError::Validation("Payment cannot be applied to this document".into()));
        }
        if status != "issued" {
            return Err(DbError::Validation("Cannot apply payment to a cancelled document".into()));
        }
        if doc_party != p.party_id {
            return Err(DbError::Validation("Document belongs to a different party".into()));
        }
        if *amt > due {
            return Err(DbError::Validation("Amount is more than the balance due".into()));
        }
        allocated += amt;
    }
    if allocated > p.amount {
        return Err(DbError::Validation("Allocations add up to more than the amount".into()));
    }

    let id = new_id();
    let (series, prefix) = if p.direction == "in" { ("payment_in", "R-") } else { ("payment_out", "PAY-") };
    let number = common::next_number(conn, business_id, series, p.date, prefix)?;
    conn.execute(
        "INSERT INTO payments (id, business_id, direction, receipt_number, party_id, party_name, payment_date, amount, mode,
            account_id, reference, notes, created_by)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![id, business_id, p.direction, number, p.party_id, p.party_name, p.date.iso(), p.amount, p.mode, account, reference, notes, user_id],
    )?;
    for (doc, amt) in &p.allocations {
        conn.execute("INSERT INTO payment_allocations (payment_id, document_id, amount) VALUES (?1, ?2, ?3)", params![id, doc, amt])?;
    }
    if p.mode == "cheque" {
        conn.execute(
            "INSERT INTO cheque_status (payment_id, status, cheque_date, updated_by) VALUES (?1, 'open', ?2, ?3)",
            params![id, p.date.iso(), user_id],
        )?;
    }
    let amt = Paise(p.amount);
    let money = JournalLine { account: (account, None), debit: Paise::ZERO, credit: Paise::ZERO };
    let lines = if p.direction == "in" {
        vec![
            JournalLine { debit: amt, ..money },
            JournalLine {
                account: (ledger::account_id_by_key(conn, business_id, "receivable")?, p.party_id.clone()),
                debit: Paise::ZERO,
                credit: amt,
            },
        ]
    } else {
        vec![
            JournalLine {
                account: (ledger::account_id_by_key(conn, business_id, "payable")?, p.party_id.clone()),
                debit: amt,
                credit: Paise::ZERO,
            },
            JournalLine { credit: amt, ..money },
        ]
    };
    ledger::post(
        conn,
        &NewEntry {
            business_id,
            entry_date: &p.date.iso(),
            narration: Some(&format!("{} {number}", if p.direction == "in" { "Payment received" } else { "Payment made" })),
            source_type: series,
            source_id: Some(&id),
            created_by: user_id,
            lines,
        },
    )?;
    audit::append(
        conn,
        &AuditEvent {
            user_id: Some(user_id),
            business_id: Some(business_id),
            action: &format!("{series}.create"),
            entity_type: Some("payment"),
            entity_id: Some(&id),
            details: Some(&format!("number={number} amount={}", p.amount)),
        },
    )?;
    Ok(id)
}

/// Records a payment with a party. Without explicit allocations, settles oldest open documents first;
/// any remainder stays as an advance on the party's account.
pub fn record(conn: &Connection, business_id: &str, user_id: &str, direction: &str, input: &PaymentInput) -> Result<PaymentRow> {
    let direction: &'static str = match direction {
        "in" => "in",
        "out" => "out",
        _ => return Err(DbError::Validation("Unknown payment direction".into())),
    };
    let date = Date::parse_iso(&input.payment_date)?;
    let tx = conn.unchecked_transaction()?;
    common::ensure_party_in_business(&tx, business_id, &input.party_id)?;
    let party_name: String = tx.query_row("SELECT name FROM parties WHERE id = ?1", [&input.party_id], |r| r.get(0))?;

    let allocations: Vec<(String, i64)> = if input.allocations.is_empty() {
        let mut stmt = tx.prepare(&format!(
            "SELECT d.id, {OUTSTANDING_SQL} AS due FROM documents d
             WHERE d.business_id = ?1 AND d.party_id = ?2 AND d.doc_type = ?3 AND d.status = 'issued'
             ORDER BY d.doc_date, d.created_at"
        ))?;
        let open: Vec<(String, i64)> = stmt
            .query_map(params![business_id, input.party_id, doc_type_for(direction)], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let mut left = input.amount;
        let mut out = vec![];
        for (doc, due) in open.into_iter().filter(|(_, d)| *d > 0) {
            if left <= 0 {
                break;
            }
            let take = due.min(left);
            out.push((doc, take));
            left -= take;
        }
        out
    } else {
        input.allocations.iter().map(|a| (a.document_id.clone(), a.amount)).collect()
    };

    let id = insert(
        &tx,
        business_id,
        user_id,
        &NewPayment {
            direction,
            party_id: Some(input.party_id.clone()),
            party_name,
            date,
            amount: input.amount,
            mode: input.mode.clone(),
            bank_account_id: clean(&input.bank_account_id),
            reference: input.reference.clone(),
            notes: input.notes.clone(),
            allocations,
        },
    )?;
    tx.commit()?;
    list(conn, business_id, direction, 1, 0, Some(&id))?.into_iter().next().ok_or(DbError::NotFound)
}

pub fn list(conn: &Connection, business_id: &str, direction: &str, limit: i64, offset: i64, only_id: Option<&str>) -> Result<Vec<PaymentRow>> {
    let mut stmt = conn.prepare(
        "SELECT id, direction, receipt_number, payment_date, party_id, party_name, amount, mode, reference FROM payments
         WHERE business_id = ?1 AND direction = ?2 AND (?5 IS NULL OR id = ?5)
         ORDER BY payment_date DESC, created_at DESC LIMIT ?3 OFFSET ?4",
    )?;
    let rows = stmt.query_map(params![business_id, direction, limit.clamp(1, 500), offset.max(0), only_id], |r| {
        Ok(PaymentRow {
            id: r.get(0)?,
            direction: r.get(1)?,
            receipt_number: r.get(2)?,
            payment_date: r.get(3)?,
            party_id: r.get(4)?,
            party_name: r.get(5)?,
            amount: r.get(6)?,
            mode: r.get(7)?,
            reference: r.get(8)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::documents::tests::{doc, line};
    use crate::items::tests::rice;
    use crate::parties::tests::customer;
    use crate::testutil::setup;
    use crate::{documents, integrity, items, parties};

    fn pay(party_id: &str, amount: i64, mode: &str, bank: Option<String>) -> PaymentInput {
        PaymentInput {
            party_id: party_id.into(),
            payment_date: "2026-11-15".into(),
            amount,
            mode: mode.into(),
            bank_account_id: bank,
            reference: Some("UPI123".into()),
            notes: None,
            allocations: vec![],
        }
    }

    #[test]
    fn payments_in_settle_oldest_first() {
        let (conn, uid, bid) = setup();
        let it = items::create(&conn, &bid, &uid, &rice()).unwrap();
        let p = parties::create(&conn, &bid, &uid, &customer("Anil")).unwrap();
        let a = documents::create(&conn, &bid, &uid, "sale_invoice", &doc(Some(p.id.clone()), vec![line(&it.id, 1_000, 100_00)])).unwrap();
        let b = documents::create(&conn, &bid, &uid, "sale_invoice", &doc(Some(p.id.clone()), vec![line(&it.id, 2_000, 100_00)])).unwrap();
        assert!(record(&conn, &bid, &uid, "in", &pay(&p.id, 100_00, "upi", None)).is_err(), "UPI needs a bank account");
        let bank = banking::create_bank_account(
            &conn,
            &bid,
            &uid,
            &banking::BankAccountInput {
                display_name: "HDFC".into(),
                bank_name: None,
                account_number: None,
                ifsc: None,
                holder_name: None,
                upi_id: None,
                print_on_invoice: false,
                opening_balance: 0,
                opening_date: None,
            },
        )
        .unwrap();
        let r = record(&conn, &bid, &uid, "in", &pay(&p.id, 150_00, "upi", Some(bank.account_id.clone()))).unwrap();
        assert_eq!(r.receipt_number, "R-1");
        assert_eq!(documents::get(&conn, &bid, &a.id).unwrap().balance, 0);
        assert_eq!(documents::get(&conn, &bid, &b.id).unwrap().balance, 165_00);
        record(&conn, &bid, &uid, "in", &pay(&p.id, 165_00, "cash", None)).unwrap();
        assert_eq!(parties::get(&conn, &bid, &p.id).unwrap().balance, 0);
        assert!(integrity::check(&conn).unwrap().is_healthy());
    }

    #[test]
    fn payment_out_settles_bills() {
        let (conn, uid, bid) = setup();
        let it = items::create(&conn, &bid, &uid, &rice()).unwrap();
        let mut s = customer("Rao Wholesale");
        s.party_type = "supplier".into();
        let s = parties::create(&conn, &bid, &uid, &s).unwrap();
        let bill = documents::create(&conn, &bid, &uid, "purchase_bill", &doc(Some(s.id.clone()), vec![line(&it.id, 10_000, 90_00)])).unwrap();
        let r = record(&conn, &bid, &uid, "out", &pay(&s.id, 945_00, "cash", None)).unwrap();
        assert_eq!(r.receipt_number, "PAY-1");
        assert_eq!(documents::get(&conn, &bid, &bill.id).unwrap().balance, 0);
        assert_eq!(parties::get(&conn, &bid, &s.id).unwrap().balance, 0);
        let cash = ledger::account_id_by_key(&conn, &bid, "cash").unwrap();
        assert_eq!(ledger::account_balance(&conn, &bid, &cash).unwrap(), Paise(-945_00));
        assert!(integrity::check(&conn).unwrap().is_healthy());
    }
}
