//! Cash and bank accounts. Recording only: Stella never logs into a bank or moves money.

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use stella_core::calendar::Date;
use stella_core::ledger::JournalLine;
use stella_core::Paise;

use crate::audit::{self, AuditEvent};
use crate::common::{self, clean};
use crate::error::{DbError, Result};
use crate::ids::new_id;
use crate::ledger::{self, NewEntry};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BankAccountInput {
    pub display_name: String,
    pub bank_name: Option<String>,
    pub account_number: Option<String>,
    pub ifsc: Option<String>,
    pub holder_name: Option<String>,
    pub upi_id: Option<String>,
    pub print_on_invoice: bool,
    /// Paise; may be negative for an overdraft.
    #[serde(default)]
    pub opening_balance: i64,
    pub opening_date: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MoneyAccount {
    pub account_id: String,
    pub kind: String, // cash | bank
    pub name: String,
    pub bank_name: Option<String>,
    pub account_number_last4: Option<String>,
    /// Printed on invoices so customers can pay by transfer. Not a secret, but never logged.
    pub account_number: Option<String>,
    pub holder_name: Option<String>,
    pub ifsc: Option<String>,
    pub upi_id: Option<String>,
    pub balance: i64,
}

fn validate_ifsc(v: &Option<String>) -> Result<Option<String>> {
    let s = clean(v).map(|s| s.to_ascii_uppercase());
    if let Some(i) = &s {
        let b = i.as_bytes();
        let ok = b.len() == 11 && b[..4].iter().all(u8::is_ascii_alphabetic) && b[4] == b'0' && b[5..].iter().all(u8::is_ascii_alphanumeric);
        if !ok {
            return Err(DbError::Validation("IFSC must be 11 characters, like SBIN0001234".into()));
        }
    }
    Ok(s)
}

fn validate_upi(v: &Option<String>) -> Result<Option<String>> {
    let s = clean(v);
    if let Some(u) = &s {
        let ok = u.len() <= 100 && u.split_once('@').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty() && !b.contains('@'));
        if !ok {
            return Err(DbError::Validation("UPI ID should look like name@bank".into()));
        }
    }
    Ok(s)
}

pub fn create_bank_account(conn: &Connection, business_id: &str, user_id: &str, b: &BankAccountInput) -> Result<MoneyAccount> {
    let name = common::required_text(&b.display_name, "an account name", 60)?;
    let ifsc = validate_ifsc(&b.ifsc)?;
    let upi = validate_upi(&b.upi_id)?;
    let acct_no = clean(&b.account_number).map(|s| s.replace(' ', ""));
    if let Some(n) = &acct_no {
        if !(6..=20).contains(&n.len()) || !n.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err(DbError::Validation("Account number should be 6–20 letters or digits".into()));
        }
    }
    let tx = conn.unchecked_transaction()?;
    let account_id = new_id();
    let n: i64 = tx.query_row(
        "SELECT count(*) FROM accounts WHERE business_id = ?1 AND system_key LIKE 'bank:%'",
        [business_id],
        |r| r.get(0),
    )?;
    tx.execute(
        "INSERT INTO accounts (id, business_id, code, name, kind, system_key, is_system) VALUES (?1, ?2, ?3, ?4, 'asset', ?5, 0)",
        params![account_id, business_id, format!("12{:02}", n + 1), name, format!("bank:{account_id}")],
    )?;
    tx.execute(
        "INSERT INTO bank_accounts (account_id, business_id, display_name, bank_name, account_number, ifsc, holder_name, upi_id, print_on_invoice)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            account_id, business_id, name, common::optional_text(&b.bank_name, "Bank name", 80)?, acct_no, ifsc,
            common::optional_text(&b.holder_name, "Account holder", 80)?, upi, b.print_on_invoice
        ],
    )?;
    if b.opening_balance != 0 {
        let date = match clean(&b.opening_date) {
            Some(d) => Date::parse_iso(&d)?,
            None => common::today(&tx)?,
        };
        let amt = Paise(b.opening_balance.abs());
        let equity = ledger::account_id_by_key(&tx, business_id, "opening_equity")?;
        let positive = b.opening_balance > 0;
        ledger::post(
            &tx,
            &NewEntry {
                business_id,
                entry_date: &date.iso(),
                narration: Some("Opening balance"),
                source_type: "bank_opening",
                source_id: Some(&account_id),
                created_by: user_id,
                lines: vec![
                    JournalLine { account: (account_id.clone(), None), debit: if positive { amt } else { Paise::ZERO }, credit: if positive { Paise::ZERO } else { amt } },
                    JournalLine { account: (equity, None), debit: if positive { Paise::ZERO } else { amt }, credit: if positive { amt } else { Paise::ZERO } },
                ],
            },
        )?;
    }
    audit::append(
        &tx,
        &AuditEvent { user_id: Some(user_id), business_id: Some(business_id), action: "bank_account.create", entity_type: Some("account"), entity_id: Some(&account_id), details: None },
    )?;
    tx.commit()?;
    list_money_accounts(conn, business_id)?.into_iter().find(|a| a.account_id == account_id).ok_or(DbError::NotFound)
}

/// Cash in hand plus every bank account, with ledger balances.
pub fn list_money_accounts(conn: &Connection, business_id: &str) -> Result<Vec<MoneyAccount>> {
    let mut stmt = conn.prepare(
        "SELECT a.id, CASE WHEN a.system_key = 'cash' THEN 'cash' ELSE 'bank' END, a.name, b.bank_name, b.account_number, b.ifsc, b.upi_id,
                b.holder_name,
                coalesce((SELECT sum(l.debit - l.credit) FROM journal_lines l WHERE l.account_id = a.id), 0)
         FROM accounts a LEFT JOIN bank_accounts b ON b.account_id = a.id
         WHERE a.business_id = ?1 AND a.archived_at IS NULL AND (a.system_key = 'cash' OR a.system_key LIKE 'bank:%')
         ORDER BY CASE WHEN a.system_key = 'cash' THEN 0 ELSE 1 END, a.name COLLATE NOCASE",
    )?;
    let rows = stmt.query_map([business_id], |r| {
        let num: Option<String> = r.get(4)?;
        Ok(MoneyAccount {
            account_id: r.get(0)?,
            kind: r.get(1)?,
            name: r.get(2)?,
            bank_name: r.get(3)?,
            account_number_last4: num.as_ref().map(|n| n.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect()),
            account_number: num,
            holder_name: r.get(7)?,
            ifsc: r.get(5)?,
            upi_id: r.get(6)?,
            balance: r.get(8)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Resolves the ledger account for a payment: cash mode → cash in hand; otherwise the chosen bank account.
pub fn payment_account(conn: &Connection, business_id: &str, mode: &str, bank_account_id: Option<&str>) -> Result<String> {
    if mode == "cash" {
        return ledger::account_id_by_key(conn, business_id, "cash");
    }
    let id = bank_account_id.ok_or_else(|| DbError::Validation("Choose the bank account that received the money".into()))?;
    let ok: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM bank_accounts WHERE account_id = ?1 AND business_id = ?2)",
        params![id, business_id],
        |r| r.get(0),
    )?;
    if !ok {
        return Err(DbError::Validation("Choose a valid bank account".into()));
    }
    Ok(id.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::setup;

    #[test]
    fn bank_account_with_opening_balance() {
        let (conn, uid, bid) = setup();
        let a = create_bank_account(
            &conn,
            &bid,
            &uid,
            &BankAccountInput {
                display_name: "SBI Current".into(),
                bank_name: Some("State Bank of India".into()),
                account_number: Some("12345678901".into()),
                ifsc: Some("sbin0001234".into()),
                holder_name: None,
                upi_id: Some("shop@sbi".into()),
                print_on_invoice: true,
                opening_balance: 25_000_00,
                opening_date: None,
            },
        )
        .unwrap();
        assert_eq!(a.balance, 25_000_00);
        assert_eq!(a.account_number_last4.as_deref(), Some("8901"));
        assert_eq!(a.ifsc.as_deref(), Some("SBIN0001234"));
        let all = list_money_accounts(&conn, &bid).unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].kind, "cash");
        assert!(validate_ifsc(&Some("SBIN1001234".into())).is_err());
        assert!(validate_upi(&Some("no-at-sign".into())).is_err());
    }
}
