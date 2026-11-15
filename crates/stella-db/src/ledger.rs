//! Posting journal entries and reading balances. Every financial module posts through here.

use rusqlite::{params, Connection, OptionalExtension};
use stella_core::calendar::Date;
use stella_core::ledger::{natural_balance, validate_entry, AccountType, JournalLine};
use stella_core::Paise;

use crate::error::{DbError, Result};
use crate::ids::new_id;

pub struct NewEntry<'a> {
    pub business_id: &'a str,
    pub entry_date: &'a str,
    pub narration: Option<&'a str>,
    pub source_type: &'a str,
    pub source_id: Option<&'a str>,
    pub created_by: &'a str,
    /// (account_id, party_id, debit, credit)
    pub lines: Vec<JournalLine<(String, Option<String>)>>,
}

pub fn account_id_by_key(conn: &Connection, business_id: &str, system_key: &str) -> Result<String> {
    conn.query_row(
        "SELECT id FROM accounts WHERE business_id = ?1 AND system_key = ?2",
        params![business_id, system_key],
        |r| r.get(0),
    )
    .optional()?
    .ok_or(DbError::NotFound)
}

/// Validates and inserts an entry. Callers must already be inside a transaction together with
/// the document that caused it, so the document and its accounting succeed or fail together.
pub fn post(conn: &Connection, e: &NewEntry) -> Result<String> {
    validate_entry(&e.lines)?;
    Date::parse_iso(e.entry_date)?;
    for l in &e.lines {
        let ok: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM accounts WHERE id = ?1 AND business_id = ?2 AND archived_at IS NULL)",
            params![l.account.0, e.business_id],
            |r| r.get(0),
        )?;
        if !ok {
            return Err(DbError::Validation("Entry uses an account from another business".into()));
        }
    }
    let id = new_id();
    conn.execute(
        "INSERT INTO journal_entries (id, business_id, entry_date, narration, source_type, source_id, created_by)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![id, e.business_id, e.entry_date, e.narration, e.source_type, e.source_id, e.created_by],
    )?;
    let mut stmt = conn.prepare(
        "INSERT INTO journal_lines (id, entry_id, business_id, line_no, account_id, party_id, debit, credit)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    )?;
    for (i, l) in e.lines.iter().enumerate() {
        stmt.execute(params![new_id(), id, e.business_id, i as i64 + 1, l.account.0, l.account.1, l.debit.0, l.credit.0])?;
    }
    Ok(id)
}

/// Balance of one account in its natural direction.
pub fn account_balance(conn: &Connection, business_id: &str, account_id: &str) -> Result<Paise> {
    let (kind, dr, cr): (String, i64, i64) = conn.query_row(
        "SELECT a.kind, coalesce(sum(l.debit), 0), coalesce(sum(l.credit), 0)
         FROM accounts a LEFT JOIN journal_lines l ON l.account_id = a.id
         WHERE a.id = ?1 AND a.business_id = ?2 GROUP BY a.id",
        params![account_id, business_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let kind = AccountType::parse(&kind).ok_or(DbError::NotFound)?;
    Ok(natural_balance(kind, Paise(dr), Paise(cr)))
}

/// Sum of natural balances of accounts whose system_key matches a SQL LIKE pattern.
pub fn balance_by_key_pattern(conn: &Connection, business_id: &str, pattern: &str) -> Result<Paise> {
    let mut stmt = conn.prepare(
        "SELECT a.kind, coalesce(sum(l.debit), 0), coalesce(sum(l.credit), 0)
         FROM accounts a LEFT JOIN journal_lines l ON l.account_id = a.id
         WHERE a.business_id = ?1 AND a.system_key LIKE ?2 GROUP BY a.id",
    )?;
    let rows = stmt.query_map(params![business_id, pattern], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?))
    })?;
    let mut total = Paise::ZERO;
    for row in rows {
        let (kind, dr, cr) = row?;
        let kind = AccountType::parse(&kind).ok_or(DbError::NotFound)?;
        total = total.checked_add(natural_balance(kind, Paise(dr), Paise(cr)))?;
    }
    Ok(total)
}

/// IDs of entries whose debits and credits do not match (should always be empty).
pub fn unbalanced_entries(conn: &Connection) -> Result<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT entry_id FROM journal_lines GROUP BY entry_id HAVING sum(debit) <> sum(credit) OR count(*) < 2",
    )?;
    let rows = stmt.query_map([], |r| r.get(0))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::create_owner;
    use crate::business;
    use crate::connection::open_in_memory;

    fn line(acc: &str, dr: i64, cr: i64) -> JournalLine<(String, Option<String>)> {
        JournalLine { account: (acc.to_string(), None), debit: Paise(dr), credit: Paise(cr) }
    }

    #[test]
    fn post_and_balance_and_immutability() {
        let conn = open_in_memory().unwrap();
        let u = create_owner(&conn, "ravi", "Ravi", "s3cure-pass").unwrap();
        let b = business::create(&conn, &u.id, &business::tests::sample()).unwrap();
        let cash = account_id_by_key(&conn, &b.id, "cash").unwrap();
        let equity = account_id_by_key(&conn, &b.id, "opening_equity").unwrap();

        let tx = conn.unchecked_transaction().unwrap();
        let id = post(
            &tx,
            &NewEntry {
                business_id: &b.id,
                entry_date: "2026-11-14",
                narration: Some("Opening cash"),
                source_type: "opening_balance",
                source_id: None,
                created_by: &u.id,
                lines: vec![line(&cash, 5_000_00, 0), line(&equity, 0, 5_000_00)],
            },
        )
        .unwrap();
        tx.commit().unwrap();

        assert_eq!(account_balance(&conn, &b.id, &cash).unwrap(), Paise(5_000_00));
        assert_eq!(balance_by_key_pattern(&conn, &b.id, "cash").unwrap(), Paise(5_000_00));
        assert!(unbalanced_entries(&conn).unwrap().is_empty());

        assert!(conn.execute("UPDATE journal_lines SET debit = 1 WHERE entry_id = ?1", [&id]).is_err());
        assert!(conn.execute("DELETE FROM journal_entries WHERE id = ?1", [&id]).is_err());
    }

    #[test]
    fn rejects_unbalanced_and_cross_business() {
        let conn = open_in_memory().unwrap();
        let u = create_owner(&conn, "ravi", "Ravi", "s3cure-pass").unwrap();
        let b1 = business::create(&conn, &u.id, &business::tests::sample()).unwrap();
        let mut s2 = business::tests::sample();
        s2.gst_registration = "unregistered".into();
        s2.gstin = None;
        let b2 = business::create(&conn, &u.id, &s2).unwrap();
        let cash1 = account_id_by_key(&conn, &b1.id, "cash").unwrap();
        let eq1 = account_id_by_key(&conn, &b1.id, "opening_equity").unwrap();
        let eq2 = account_id_by_key(&conn, &b2.id, "opening_equity").unwrap();

        let mk = |lines| NewEntry {
            business_id: &b1.id,
            entry_date: "2026-11-14",
            narration: None,
            source_type: "manual",
            source_id: None,
            created_by: &u.id,
            lines,
        };
        assert!(post(&conn, &mk(vec![line(&cash1, 100, 0), line(&eq1, 0, 99)])).is_err());
        assert!(post(&conn, &mk(vec![line(&cash1, 100, 0), line(&eq2, 0, 100)])).is_err());
    }
}
