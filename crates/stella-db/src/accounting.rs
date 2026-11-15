//! Chart of accounts, cash/bank transfers, manual journal entries, cheques and loans.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use stella_core::calendar::Date;
use stella_core::ledger::{AccountType, JournalLine};
use stella_core::Paise;

use crate::audit::{self, AuditEvent};
use crate::common;
use crate::error::{DbError, Result};
use crate::ids::new_id;
use crate::ledger::{self, NewEntry};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountRow {
    pub id: String,
    pub code: String,
    pub name: String,
    pub kind: String,
    pub group: String,
    /// Natural balance (positive = normal side).
    pub balance: i64,
}

fn group_of(key: Option<&str>, kind: &str) -> &'static str {
    match key {
        Some("cash") => "Cash",
        Some(k) if k.starts_with("bank:") => "Bank",
        Some(k) if k.starts_with("loan:") || k == "loans" => "Loans",
        Some("receivable") | Some("payable") => "Parties",
        Some(k) if k.starts_with("input_") || k.starts_with("output_") => "GST",
        Some(k) if k.starts_with("expcat:") => "Expense categories",
        Some(k) if k.starts_with("inccat:") => "Income categories",
        _ => match kind {
            "asset" => "Assets",
            "liability" => "Liabilities",
            "equity" => "Capital",
            "income" => "Income",
            _ => "Expenses",
        },
    }
}

pub fn chart(conn: &Connection, business_id: &str) -> Result<Vec<AccountRow>> {
    let mut stmt = conn.prepare(
        "SELECT a.id, a.code, a.name, a.kind, a.system_key,
                coalesce((SELECT sum(l.debit) - sum(l.credit) FROM journal_lines l WHERE l.account_id = a.id), 0)
         FROM accounts a WHERE a.business_id = ?1 AND a.archived_at IS NULL ORDER BY a.code",
    )?;
    let rows = stmt.query_map([business_id], |r| {
        let kind: String = r.get(3)?;
        let key: Option<String> = r.get(4)?;
        let dr_minus_cr: i64 = r.get(5)?;
        let debit_normal = AccountType::parse(&kind).map(|k| k.debit_normal()).unwrap_or(true);
        Ok(AccountRow {
            id: r.get(0)?,
            code: r.get(1)?,
            name: r.get(2)?,
            group: group_of(key.as_deref(), &kind).to_string(),
            kind,
            balance: if debit_normal { dr_minus_cr } else { -dr_minus_cr },
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

fn is_money_account(conn: &Connection, business_id: &str, id: &str) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM accounts WHERE id = ?1 AND business_id = ?2 AND (system_key = 'cash' OR system_key LIKE 'bank:%'))",
        params![id, business_id],
        |r| r.get(0),
    )?)
}

/// Moves money between cash and bank accounts (deposit, withdrawal, bank-to-bank).
pub fn transfer(conn: &Connection, business_id: &str, user_id: &str, from: &str, to: &str, amount: i64, date: &str, note: Option<&str>) -> Result<String> {
    if from == to {
        return Err(DbError::Validation("Choose two different accounts".into()));
    }
    if amount <= 0 {
        return Err(DbError::Validation("Enter the amount".into()));
    }
    if !is_money_account(conn, business_id, from)? || !is_money_account(conn, business_id, to)? {
        return Err(DbError::Validation("Transfers are between cash and bank accounts".into()));
    }
    let date = Date::parse_iso(date)?;
    let tx = conn.unchecked_transaction()?;
    let id = ledger::post(
        &tx,
        &NewEntry {
            business_id,
            entry_date: &date.iso(),
            narration: Some(note.filter(|n| !n.trim().is_empty()).unwrap_or("Transfer")),
            source_type: "transfer",
            source_id: None,
            created_by: user_id,
            lines: vec![
                JournalLine { account: (to.to_string(), None), debit: Paise(amount), credit: Paise::ZERO },
                JournalLine { account: (from.to_string(), None), debit: Paise::ZERO, credit: Paise(amount) },
            ],
        },
    )?;
    audit::append(&tx, &AuditEvent { user_id: Some(user_id), business_id: Some(business_id), action: "transfer.create", entity_type: Some("journal"), entity_id: Some(&id), details: Some(&format!("amount={amount}")) })?;
    tx.commit()?;
    Ok(id)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct JournalLineInput {
    pub account_id: String,
    pub party_id: Option<String>,
    pub debit: i64,
    pub credit: i64,
}

/// Manual journal entry (accountant use). Must balance; cannot touch another business's accounts.
pub fn post_journal(conn: &Connection, business_id: &str, user_id: &str, date: &str, narration: &str, lines: &[JournalLineInput]) -> Result<String> {
    let narration = common::required_text(narration, "a narration", 200)?;
    let date = Date::parse_iso(date)?;
    for l in lines {
        if let Some(p) = &l.party_id {
            common::ensure_party_in_business(conn, business_id, p)?;
            let key: Option<String> = conn.query_row("SELECT system_key FROM accounts WHERE id = ?1", [&l.account_id], |r| r.get(0)).optional()?.flatten();
            if !matches!(key.as_deref(), Some("receivable") | Some("payable")) {
                return Err(DbError::Validation("A party can only be used with Accounts Receivable or Payable".into()));
            }
        }
    }
    let tx = conn.unchecked_transaction()?;
    let id = ledger::post(
        &tx,
        &NewEntry {
            business_id,
            entry_date: &date.iso(),
            narration: Some(&narration),
            source_type: "journal",
            source_id: None,
            created_by: user_id,
            lines: lines
                .iter()
                .map(|l| JournalLine { account: (l.account_id.clone(), l.party_id.clone()), debit: Paise(l.debit), credit: Paise(l.credit) })
                .collect(),
        },
    )?;
    audit::append(&tx, &AuditEvent { user_id: Some(user_id), business_id: Some(business_id), action: "journal.create", entity_type: Some("journal"), entity_id: Some(&id), details: None })?;
    tx.commit()?;
    Ok(id)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JournalRow {
    pub id: String,
    pub date: String,
    pub source_type: String,
    pub narration: Option<String>,
    pub amount: i64,
    pub lines: String,
}

/// Recent transfers and manual journals.
pub fn list_journals(conn: &Connection, business_id: &str, limit: i64) -> Result<Vec<JournalRow>> {
    let mut stmt = conn.prepare(
        "SELECT e.id, e.entry_date, e.source_type, e.narration, sum(l.debit),
                group_concat(a.name || CASE WHEN l.debit > 0 THEN ' Dr' ELSE ' Cr' END, ', ')
         FROM journal_entries e JOIN journal_lines l ON l.entry_id = e.id JOIN accounts a ON a.id = l.account_id
         WHERE e.business_id = ?1 AND e.source_type IN ('transfer', 'journal', 'loan', 'loan_payment', 'cheque_bounce')
         GROUP BY e.id ORDER BY e.entry_date DESC, e.created_at DESC LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![business_id, limit.clamp(1, 500)], |r| {
        Ok(JournalRow { id: r.get(0)?, date: r.get(1)?, source_type: r.get(2)?, narration: r.get(3)?, amount: r.get(4)?, lines: r.get(5)? })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

// ---------- Cheques ----------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cheque {
    pub payment_id: String,
    pub direction: String,
    pub receipt_number: String,
    pub party_name: String,
    pub amount: i64,
    pub cheque_number: Option<String>,
    pub cheque_date: Option<String>,
    pub status: String,
}

pub fn cheques(conn: &Connection, business_id: &str) -> Result<Vec<Cheque>> {
    let mut stmt = conn.prepare(
        "SELECT p.id, p.direction, p.receipt_number, p.party_name, p.amount, p.reference, c.cheque_date, c.status
         FROM payments p JOIN cheque_status c ON c.payment_id = p.id
         WHERE p.business_id = ?1 ORDER BY CASE c.status WHEN 'open' THEN 0 ELSE 1 END, p.payment_date DESC",
    )?;
    let rows = stmt.query_map([business_id], |r| {
        Ok(Cheque {
            payment_id: r.get(0)?,
            direction: r.get(1)?,
            receipt_number: r.get(2)?,
            party_name: r.get(3)?,
            amount: r.get(4)?,
            cheque_number: r.get(5)?,
            cheque_date: r.get(6)?,
            status: r.get(7)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Marks a cheque cleared, or bounced (reverses the payment: the party owes / is owed again).
pub fn set_cheque_status(conn: &Connection, business_id: &str, user_id: &str, payment_id: &str, status: &str, note: Option<&str>) -> Result<()> {
    if !matches!(status, "cleared" | "bounced") {
        return Err(DbError::Validation("Unknown cheque status".into()));
    }
    let tx = conn.unchecked_transaction()?;
    let current: String = tx
        .query_row(
            "SELECT c.status FROM cheque_status c JOIN payments p ON p.id = c.payment_id WHERE c.payment_id = ?1 AND p.business_id = ?2",
            params![payment_id, business_id],
            |r| r.get(0),
        )
        .optional()?
        .ok_or(DbError::NotFound)?;
    if current != "open" {
        return Err(DbError::Conflict(format!("This cheque is already {current}")));
    }
    if status == "bounced" {
        let entry: String = tx.query_row(
            "SELECT id FROM journal_entries WHERE business_id = ?1 AND source_id = ?2 AND source_type IN ('payment_in', 'payment_out')",
            params![business_id, payment_id],
            |r| r.get(0),
        )?;
        let mut stmt = tx.prepare("SELECT account_id, party_id, debit, credit FROM journal_lines WHERE entry_id = ?1 ORDER BY line_no")?;
        let lines: Vec<JournalLine<(String, Option<String>)>> = stmt
            .query_map([&entry], |r| Ok(JournalLine { account: (r.get(0)?, r.get(1)?), debit: Paise(r.get(3)?), credit: Paise(r.get(2)?) }))?
            .collect::<std::result::Result<_, _>>()?;
        drop(stmt);
        let today = common::today(&tx)?.iso();
        ledger::post(
            &tx,
            &NewEntry {
                business_id,
                entry_date: &today,
                narration: Some("Cheque bounced"),
                source_type: "cheque_bounce",
                source_id: Some(payment_id),
                created_by: user_id,
                lines,
            },
        )?;
    }
    tx.execute(
        "UPDATE cheque_status SET status = ?2, note = ?3, updated_by = ?4, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE payment_id = ?1",
        params![payment_id, status, note, user_id],
    )?;
    audit::append(&tx, &AuditEvent { user_id: Some(user_id), business_id: Some(business_id), action: &format!("cheque.{status}"), entity_type: Some("payment"), entity_id: Some(payment_id), details: None })?;
    tx.commit()?;
    Ok(())
}

// ---------- Loans ----------

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LoanInput {
    pub name: String,
    pub lender: String,
    pub amount: i64,
    /// Account the loan money came into.
    pub into_account_id: String,
    pub interest_rate: u32,
    pub start_date: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Loan {
    pub account_id: String,
    pub name: String,
    pub lender: String,
    pub interest_rate: u32,
    pub start_date: String,
    pub outstanding: i64,
    pub interest_paid: i64,
}

pub fn create_loan(conn: &Connection, business_id: &str, user_id: &str, l: &LoanInput) -> Result<Loan> {
    let name = common::required_text(&l.name, "a loan name", 60)?;
    let lender = common::required_text(&l.lender, "the lender", 80)?;
    if l.amount <= 0 {
        return Err(DbError::Validation("Enter the loan amount".into()));
    }
    if l.interest_rate > 10_000 {
        return Err(DbError::Validation("Interest rate is not valid".into()));
    }
    if !is_money_account(conn, business_id, &l.into_account_id)? {
        return Err(DbError::Validation("Choose the cash or bank account that received the loan".into()));
    }
    let date = Date::parse_iso(&l.start_date)?;
    let tx = conn.unchecked_transaction()?;
    let id = new_id();
    let n: i64 = tx.query_row("SELECT count(*) FROM loans WHERE business_id = ?1", [business_id], |r| r.get(0))?;
    tx.execute(
        "INSERT INTO accounts (id, business_id, code, name, kind, system_key) VALUES (?1, ?2, ?3, ?4, 'liability', ?5)",
        params![id, business_id, format!("23{:02}", n + 1), name, format!("loan:{id}")],
    )?;
    tx.execute(
        "INSERT INTO loans (account_id, business_id, lender, interest_rate, start_date) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id, business_id, lender, l.interest_rate, date.iso()],
    )?;
    ledger::post(
        &tx,
        &NewEntry {
            business_id,
            entry_date: &date.iso(),
            narration: Some(&format!("Loan received — {lender}")),
            source_type: "loan",
            source_id: Some(&id),
            created_by: user_id,
            lines: vec![
                JournalLine { account: (l.into_account_id.clone(), None), debit: Paise(l.amount), credit: Paise::ZERO },
                JournalLine { account: (id.clone(), None), debit: Paise::ZERO, credit: Paise(l.amount) },
            ],
        },
    )?;
    audit::append(&tx, &AuditEvent { user_id: Some(user_id), business_id: Some(business_id), action: "loan.create", entity_type: Some("loan"), entity_id: Some(&id), details: None })?;
    tx.commit()?;
    loans(conn, business_id)?.into_iter().find(|x| x.account_id == id).ok_or(DbError::NotFound)
}

fn interest_account(conn: &Connection, business_id: &str) -> Result<String> {
    if let Ok(id) = ledger::account_id_by_key(conn, business_id, "loan_interest") {
        return Ok(id);
    }
    let id = new_id();
    conn.execute(
        "INSERT INTO accounts (id, business_id, code, name, kind, system_key, is_system) VALUES (?1, ?2, '5600', 'Interest on Loans', 'expense', 'loan_interest', 1)",
        params![id, business_id],
    )?;
    Ok(id)
}

/// EMI or part repayment: principal reduces the loan, interest is an expense.
pub fn pay_loan(conn: &Connection, business_id: &str, user_id: &str, loan_id: &str, principal: i64, interest: i64, from_account: &str, date: &str) -> Result<Loan> {
    if principal < 0 || interest < 0 || principal + interest == 0 {
        return Err(DbError::Validation("Enter the principal and/or interest paid".into()));
    }
    if !is_money_account(conn, business_id, from_account)? {
        return Err(DbError::Validation("Choose the account the payment was made from".into()));
    }
    let date = Date::parse_iso(date)?;
    let tx = conn.unchecked_transaction()?;
    let exists: bool = tx.query_row("SELECT EXISTS (SELECT 1 FROM loans WHERE account_id = ?1 AND business_id = ?2)", params![loan_id, business_id], |r| r.get(0))?;
    if !exists {
        return Err(DbError::NotFound);
    }
    let mut lines = vec![];
    if principal > 0 {
        lines.push(JournalLine { account: (loan_id.to_string(), None), debit: Paise(principal), credit: Paise::ZERO });
    }
    if interest > 0 {
        lines.push(JournalLine { account: (interest_account(&tx, business_id)?, None), debit: Paise(interest), credit: Paise::ZERO });
    }
    lines.push(JournalLine { account: (from_account.to_string(), None), debit: Paise::ZERO, credit: Paise(principal + interest) });
    ledger::post(
        &tx,
        &NewEntry {
            business_id,
            entry_date: &date.iso(),
            narration: Some("Loan repayment"),
            source_type: "loan_payment",
            source_id: Some(loan_id),
            created_by: user_id,
            lines,
        },
    )?;
    audit::append(&tx, &AuditEvent { user_id: Some(user_id), business_id: Some(business_id), action: "loan.payment", entity_type: Some("loan"), entity_id: Some(loan_id), details: None })?;
    tx.commit()?;
    loans(conn, business_id)?.into_iter().find(|x| x.account_id == loan_id).ok_or(DbError::NotFound)
}

pub fn loans(conn: &Connection, business_id: &str) -> Result<Vec<Loan>> {
    let mut stmt = conn.prepare(
        "SELECT a.id, a.name, l.lender, l.interest_rate, l.start_date,
                coalesce((SELECT sum(credit) - sum(debit) FROM journal_lines WHERE account_id = a.id), 0),
                coalesce((SELECT sum(jl.debit) FROM journal_lines jl JOIN journal_entries e ON e.id = jl.entry_id
                          JOIN accounts ia ON ia.id = jl.account_id
                          WHERE e.source_type = 'loan_payment' AND e.source_id = a.id AND ia.system_key = 'loan_interest'), 0)
         FROM loans l JOIN accounts a ON a.id = l.account_id WHERE l.business_id = ?1 ORDER BY l.start_date",
    )?;
    let rows = stmt.query_map([business_id], |r| {
        Ok(Loan {
            account_id: r.get(0)?,
            name: r.get(1)?,
            lender: r.get(2)?,
            interest_rate: r.get(3)?,
            start_date: r.get(4)?,
            outstanding: r.get(5)?,
            interest_paid: r.get(6)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::banking::{self, BankAccountInput};
    use crate::documents::{self, tests::{doc, line}};
    use crate::items::tests::rice;
    use crate::parties::tests::customer;
    use crate::payments::{self, PaymentInput};
    use crate::testutil::setup;
    use crate::{integrity, items, parties, reports};

    fn bank(conn: &Connection, bid: &str, uid: &str) -> String {
        banking::create_bank_account(conn, bid, uid, &BankAccountInput {
            display_name: "HDFC".into(), bank_name: None, account_number: None, ifsc: None, holder_name: None, upi_id: None,
            print_on_invoice: false, opening_balance: 0, opening_date: None,
        }).unwrap().account_id
    }

    #[test]
    fn transfer_journal_and_loan() {
        let (conn, uid, bid) = setup();
        let b = bank(&conn, &bid, &uid);
        let cash = ledger::account_id_by_key(&conn, &bid, "cash").unwrap();
        create_loan(&conn, &bid, &uid, &LoanInput { name: "Business loan".into(), lender: "SBI".into(), amount: 2_00_000_00, into_account_id: b.clone(), interest_rate: 1050, start_date: "2026-11-01".into() }).unwrap();
        transfer(&conn, &bid, &uid, &b, &cash, 50_000_00, "2026-11-02", Some("Cash withdrawal")).unwrap();
        assert!(transfer(&conn, &bid, &uid, &b, &b, 1, "2026-11-02", None).is_err());
        let loan = loans(&conn, &bid).unwrap().remove(0);
        let after = pay_loan(&conn, &bid, &uid, &loan.account_id, 10_000_00, 1_750_00, &b, "2026-11-30").unwrap();
        assert_eq!(after.outstanding, 1_90_000_00);
        assert_eq!(after.interest_paid, 1_750_00);
        let sales = ledger::account_id_by_key(&conn, &bid, "sales").unwrap();
        post_journal(&conn, &bid, &uid, "2026-11-30", "Correction", &[
            JournalLineInput { account_id: cash.clone(), party_id: None, debit: 100_00, credit: 0 },
            JournalLineInput { account_id: sales, party_id: None, debit: 0, credit: 100_00 },
        ]).unwrap();
        assert!(post_journal(&conn, &bid, &uid, "2026-11-30", "Bad", &[JournalLineInput { account_id: cash.clone(), party_id: None, debit: 1, credit: 0 }]).is_err());
        assert_eq!(list_journals(&conn, &bid, 50).unwrap().len(), 4);
        assert!(chart(&conn, &bid).unwrap().iter().any(|a| a.group == "Loans"));
        assert!(integrity::check(&conn).unwrap().is_healthy());
        assert!(reports::balance_sheet(&conn, &bid, "2099-12-31").unwrap().note.is_none());
    }

    #[test]
    fn bounced_cheque_reopens_invoice() {
        let (conn, uid, bid) = setup();
        let b = bank(&conn, &bid, &uid);
        let it = items::create(&conn, &bid, &uid, &rice()).unwrap();
        let p = parties::create(&conn, &bid, &uid, &customer("Anil")).unwrap();
        let inv = documents::create(&conn, &bid, &uid, "sale_invoice", &doc(Some(p.id.clone()), vec![line(&it.id, 1_000, 100_00)])).unwrap();
        let pay = payments::record(&conn, &bid, &uid, "in", &PaymentInput {
            party_id: p.id.clone(), payment_date: "2026-11-14".into(), amount: 105_00, mode: "cheque".into(),
            bank_account_id: Some(b), reference: Some("000123".into()), notes: None, allocations: vec![],
        }).unwrap();
        assert_eq!(documents::get(&conn, &bid, &inv.id).unwrap().balance, 0);
        assert_eq!(cheques(&conn, &bid).unwrap()[0].status, "open");
        set_cheque_status(&conn, &bid, &uid, &pay.id, "bounced", Some("Insufficient funds")).unwrap();
        assert_eq!(documents::get(&conn, &bid, &inv.id).unwrap().balance, 105_00, "invoice is unpaid again");
        assert_eq!(parties::get(&conn, &bid, &p.id).unwrap().balance, 105_00);
        assert!(set_cheque_status(&conn, &bid, &uid, &pay.id, "cleared", None).is_err());
        assert!(integrity::check(&conn).unwrap().is_healthy());
    }
}
