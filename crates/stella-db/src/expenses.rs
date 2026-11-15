//! Expenses and other income. Categories are ledger accounts so reports come straight from the ledger.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use stella_core::calendar::Date;
use stella_core::gst::{compute_line, supply_type, Discount, LineInput};
use stella_core::gstin::validate_gstin;
use stella_core::ledger::JournalLine;
use stella_core::{Paise, Qty, Rate};

use crate::audit::{self, AuditEvent};
use crate::banking;
use crate::common::{self, clean};
use crate::error::{DbError, Result};
use crate::ids::new_id;
use crate::ledger::{self, NewEntry};

const DEFAULT_EXPENSE: &[&str] = &[
    "Rent", "Electricity", "Salaries & Wages", "Transport & Freight", "Telephone & Internet", "Office Supplies",
    "Repairs & Maintenance", "Marketing", "Bank Charges", "Packaging",
];
const DEFAULT_INCOME: &[&str] = &["Interest Received", "Commission Received", "Scrap Sales", "Discount Received"];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: String,
    pub name: String,
    pub total: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CashEntryInput {
    /// expense | other_income
    pub entry_type: String,
    pub entry_date: String,
    pub category_id: String,
    pub party_id: Option<String>,
    pub party_name: Option<String>,
    pub party_gstin: Option<String>,
    pub description: Option<String>,
    /// Paise.
    pub amount: i64,
    pub amount_includes_tax: bool,
    /// Expenses only: GST on the supplier's bill (input tax credit).
    pub gst_rate: u32,
    pub mode: String,
    pub bank_account_id: Option<String>,
    pub reference: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CashEntry {
    pub id: String,
    pub entry_type: String,
    pub entry_number: String,
    pub entry_date: String,
    pub category_id: String,
    pub category_name: String,
    pub party_name: Option<String>,
    pub description: Option<String>,
    pub taxable: i64,
    pub tax: i64,
    pub total: i64,
    pub mode: String,
    pub status: String,
}

fn prefix(entry_type: &str) -> (&'static str, &'static str) {
    if entry_type == "expense" { ("expcat:", "EXP-") } else { ("inccat:", "INC-") }
}

pub fn ensure_default_categories(conn: &Connection, business_id: &str) -> Result<()> {
    let n: i64 = conn.query_row(
        "SELECT count(*) FROM accounts WHERE business_id = ?1 AND (system_key LIKE 'expcat:%' OR system_key LIKE 'inccat:%')",
        [business_id],
        |r| r.get(0),
    )?;
    if n > 0 {
        return Ok(());
    }
    let tx = conn.unchecked_transaction()?;
    for (i, name) in DEFAULT_EXPENSE.iter().enumerate() {
        let id = new_id();
        tx.execute(
            "INSERT INTO accounts (id, business_id, code, name, kind, system_key) VALUES (?1, ?2, ?3, ?4, 'expense', ?5)",
            params![id, business_id, format!("52{:02}", i + 1), name, format!("expcat:{id}")],
        )?;
    }
    for (i, name) in DEFAULT_INCOME.iter().enumerate() {
        let id = new_id();
        tx.execute(
            "INSERT INTO accounts (id, business_id, code, name, kind, system_key) VALUES (?1, ?2, ?3, ?4, 'income', ?5)",
            params![id, business_id, format!("42{:02}", i + 1), name, format!("inccat:{id}")],
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub fn categories(conn: &Connection, business_id: &str, entry_type: &str, from: Option<&str>, to: Option<&str>) -> Result<Vec<Category>> {
    ensure_default_categories(conn, business_id)?;
    let (pfx, _) = prefix(entry_type);
    let mut stmt = conn.prepare(
        "SELECT a.id, a.name, coalesce((SELECT sum(c.total) FROM cash_entries c WHERE c.category_id = a.id AND c.status = 'recorded'
                    AND (?3 IS NULL OR c.entry_date >= ?3) AND (?4 IS NULL OR c.entry_date <= ?4)), 0)
         FROM accounts a WHERE a.business_id = ?1 AND a.system_key LIKE ?2 AND a.archived_at IS NULL
         ORDER BY a.name COLLATE NOCASE",
    )?;
    let rows = stmt.query_map(params![business_id, format!("{pfx}%"), from, to], |r| Ok(Category { id: r.get(0)?, name: r.get(1)?, total: r.get(2)? }))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

pub fn create_category(conn: &Connection, business_id: &str, entry_type: &str, name: &str) -> Result<Category> {
    let name = common::required_text(name, "a category name", 60)?;
    let (pfx, _) = prefix(entry_type);
    let kind = if entry_type == "expense" { "expense" } else { "income" };
    let exists: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM accounts WHERE business_id = ?1 AND name = ?2 COLLATE NOCASE AND system_key LIKE ?3)",
        params![business_id, name, format!("{pfx}%")],
        |r| r.get(0),
    )?;
    if exists {
        return Err(DbError::Conflict("That category already exists".into()));
    }
    let n: i64 = conn.query_row("SELECT count(*) FROM accounts WHERE business_id = ?1", [business_id], |r| r.get(0))?;
    let id = new_id();
    conn.execute(
        "INSERT INTO accounts (id, business_id, code, name, kind, system_key) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![id, business_id, format!("9{:03}", n), name, kind, format!("{pfx}{id}")],
    )?;
    Ok(Category { id, name, total: 0 })
}

pub fn create(conn: &Connection, business_id: &str, user_id: &str, e: &CashEntryInput) -> Result<CashEntry> {
    if !matches!(e.entry_type.as_str(), "expense" | "other_income") {
        return Err(DbError::Validation("Unknown entry type".into()));
    }
    let date = Date::parse_iso(&e.entry_date)?;
    if e.amount <= 0 {
        return Err(DbError::Validation("Enter the amount".into()));
    }
    let (pfx, num_prefix) = prefix(&e.entry_type);
    let tx = conn.unchecked_transaction()?;
    let cat_ok: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM accounts WHERE id = ?1 AND business_id = ?2 AND system_key LIKE ?3)",
        params![e.category_id, business_id, format!("{pfx}%")],
        |r| r.get(0),
    )?;
    if !cat_ok {
        return Err(DbError::Validation("Choose a category".into()));
    }
    let ctx = common::business_ctx(&tx, business_id)?;
    let party_gstin = match clean(&e.party_gstin) {
        Some(g) => Some(validate_gstin(&g)?),
        None => None,
    };
    let (party_id, party_name) = match &e.party_id {
        Some(pid) => {
            common::ensure_party_in_business(&tx, business_id, pid)?;
            let n: String = tx.query_row("SELECT name FROM parties WHERE id = ?1", [pid], |r| r.get(0))?;
            (Some(pid.clone()), Some(n))
        }
        None => (None, common::optional_text(&e.party_name, "Paid to", 120)?),
    };

    let rate = if e.entry_type == "expense" { e.gst_rate } else { 0 };
    let pos = party_gstin.as_deref().map(|g| g[0..2].to_string()).unwrap_or_else(|| ctx.state_code.clone());
    let supply = supply_type(&ctx.state_code, &pos)?;
    let t = compute_line(
        &LineInput {
            qty: Qty(1000),
            unit_price: Paise(e.amount),
            price_includes_tax: e.amount_includes_tax,
            discount: Discount::None,
            gst_rate: Rate(rate),
            cess_rate: Rate::ZERO,
        },
        supply,
    )?;
    let tax = t.total_tax();
    let account = banking::payment_account(&tx, business_id, &e.mode, e.bank_account_id.as_deref())?;
    if !crate::payments::MODES.contains(&e.mode.as_str()) {
        return Err(DbError::Validation("Choose the payment mode".into()));
    }

    let id = new_id();
    let number = common::next_number(&tx, business_id, &e.entry_type, date, num_prefix)?;
    tx.execute(
        "INSERT INTO cash_entries (id, business_id, entry_type, entry_number, entry_date, category_id, party_id, party_name,
            party_gstin, description, taxable, gst_rate, cgst, sgst, utgst, igst, total, mode, account_id, reference, created_by)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21)",
        params![
            id, business_id, e.entry_type, number, date.iso(), e.category_id, party_id, party_name, party_gstin,
            common::optional_text(&e.description, "Description", 300)?, t.taxable.0, rate, t.cgst.0, t.sgst.0, t.utgst.0,
            t.igst.0, t.total.0, e.mode, account, common::optional_text(&e.reference, "Reference", 40)?, user_id
        ],
    )?;

    let acc = |k: &str| ledger::account_id_by_key(&tx, business_id, k);
    let mut lines: Vec<JournalLine<(String, Option<String>)>> = vec![];
    if e.entry_type == "expense" {
        if ctx.charges_gst() {
            lines.push(JournalLine { account: (e.category_id.clone(), None), debit: t.taxable, credit: Paise::ZERO });
            for (k, v) in [("input_cgst", t.cgst), ("input_sgst", t.sgst), ("input_utgst", t.utgst), ("input_igst", t.igst)] {
                if !v.is_zero() {
                    lines.push(JournalLine { account: (acc(k)?, None), debit: v, credit: Paise::ZERO });
                }
            }
        } else {
            lines.push(JournalLine { account: (e.category_id.clone(), None), debit: t.total, credit: Paise::ZERO });
        }
        lines.push(JournalLine { account: (account, None), debit: Paise::ZERO, credit: t.total });
    } else {
        lines.push(JournalLine { account: (account, None), debit: t.total, credit: Paise::ZERO });
        lines.push(JournalLine { account: (e.category_id.clone(), None), debit: Paise::ZERO, credit: t.total });
    }
    ledger::post(
        &tx,
        &NewEntry {
            business_id,
            entry_date: &date.iso(),
            narration: Some(&format!("{} {number}", if e.entry_type == "expense" { "Expense" } else { "Other income" })),
            source_type: &e.entry_type,
            source_id: Some(&id),
            created_by: user_id,
            lines,
        },
    )?;
    audit::append(
        &tx,
        &AuditEvent {
            user_id: Some(user_id),
            business_id: Some(business_id),
            action: &format!("{}.create", e.entry_type),
            entity_type: Some("cash_entry"),
            entity_id: Some(&id),
            details: Some(&format!("number={number} total={}", t.total.0)),
        },
    )?;
    tx.commit()?;
    let _ = tax;
    get(conn, business_id, &id)
}

pub fn get(conn: &Connection, business_id: &str, id: &str) -> Result<CashEntry> {
    conn.query_row(
        "SELECT c.id, c.entry_type, c.entry_number, c.entry_date, c.category_id, a.name, c.party_name, c.description, c.taxable,
                c.cgst + c.sgst + c.utgst + c.igst, c.total, c.mode, c.status
         FROM cash_entries c JOIN accounts a ON a.id = c.category_id WHERE c.id = ?1 AND c.business_id = ?2",
        params![id, business_id],
        map_row,
    )
    .optional()?
    .ok_or(DbError::NotFound)
}

fn map_row(r: &rusqlite::Row) -> rusqlite::Result<CashEntry> {
    Ok(CashEntry {
        id: r.get(0)?,
        entry_type: r.get(1)?,
        entry_number: r.get(2)?,
        entry_date: r.get(3)?,
        category_id: r.get(4)?,
        category_name: r.get(5)?,
        party_name: r.get(6)?,
        description: r.get(7)?,
        taxable: r.get(8)?,
        tax: r.get(9)?,
        total: r.get(10)?,
        mode: r.get(11)?,
        status: r.get(12)?,
    })
}

pub fn list(
    conn: &Connection,
    business_id: &str,
    entry_type: &str,
    category_id: Option<&str>,
    from: Option<&str>,
    to: Option<&str>,
    limit: i64,
) -> Result<Vec<CashEntry>> {
    let mut stmt = conn.prepare(
        "SELECT c.id, c.entry_type, c.entry_number, c.entry_date, c.category_id, a.name, c.party_name, c.description, c.taxable,
                c.cgst + c.sgst + c.utgst + c.igst, c.total, c.mode, c.status
         FROM cash_entries c JOIN accounts a ON a.id = c.category_id
         WHERE c.business_id = ?1 AND c.entry_type = ?2 AND (?3 IS NULL OR c.category_id = ?3)
           AND (?4 IS NULL OR c.entry_date >= ?4) AND (?5 IS NULL OR c.entry_date <= ?5)
         ORDER BY c.entry_date DESC, c.created_at DESC LIMIT ?6",
    )?;
    let rows = stmt.query_map(params![business_id, entry_type, category_id, from, to, limit.clamp(1, 1000)], map_row)?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

pub fn cancel(conn: &Connection, business_id: &str, user_id: &str, id: &str, reason: &str) -> Result<CashEntry> {
    let reason = common::required_text(reason, "a reason", 200)?;
    let tx = conn.unchecked_transaction()?;
    let e = get(&tx, business_id, id)?;
    if e.status != "recorded" {
        return Err(DbError::Conflict("Already cancelled".into()));
    }
    tx.execute("UPDATE cash_entries SET status = 'cancelled' WHERE id = ?1", [id])?;
    let entry_id: String = tx.query_row(
        "SELECT id FROM journal_entries WHERE business_id = ?1 AND source_type = ?2 AND source_id = ?3",
        params![business_id, e.entry_type, id],
        |r| r.get(0),
    )?;
    let mut stmt = tx.prepare("SELECT account_id, party_id, debit, credit FROM journal_lines WHERE entry_id = ?1 ORDER BY line_no")?;
    let lines: Vec<JournalLine<(String, Option<String>)>> = stmt
        .query_map([&entry_id], |r| Ok(JournalLine { account: (r.get(0)?, r.get(1)?), debit: Paise(r.get(3)?), credit: Paise(r.get(2)?) }))?
        .collect::<std::result::Result<_, _>>()?;
    drop(stmt);
    let today = common::today(&tx)?.iso();
    ledger::post(
        &tx,
        &NewEntry {
            business_id,
            entry_date: &today,
            narration: Some(&format!("Cancelled {} — {reason}", e.entry_number)),
            source_type: &format!("{}_cancel", e.entry_type),
            source_id: Some(id),
            created_by: user_id,
            lines,
        },
    )?;
    audit::append(
        &tx,
        &AuditEvent { user_id: Some(user_id), business_id: Some(business_id), action: &format!("{}.cancel", e.entry_type), entity_type: Some("cash_entry"), entity_id: Some(id), details: None },
    )?;
    tx.commit()?;
    get(conn, business_id, id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::setup;
    use crate::integrity;

    #[test]
    fn expense_with_gst_and_other_income() {
        let (conn, uid, bid) = setup();
        let cats = categories(&conn, &bid, "expense", None, None).unwrap();
        assert!(cats.len() >= 5);
        let rent = cats.iter().find(|c| c.name == "Rent").unwrap();
        let e = create(
            &conn,
            &bid,
            &uid,
            &CashEntryInput {
                entry_type: "expense".into(),
                entry_date: "2026-11-01".into(),
                category_id: rent.id.clone(),
                party_id: None,
                party_name: Some("Landlord".into()),
                party_gstin: None,
                description: Some("November rent".into()),
                amount: 10_000_00,
                amount_includes_tax: false,
                gst_rate: 1800,
                mode: "cash".into(),
                bank_account_id: None,
                reference: None,
            },
        )
        .unwrap();
        assert_eq!(e.entry_number, "EXP-1");
        assert_eq!(e.total, 11_800_00);
        let itc = ledger::account_id_by_key(&conn, &bid, "input_cgst").unwrap();
        assert_eq!(ledger::account_balance(&conn, &bid, &itc).unwrap(), Paise(900_00));
        assert_eq!(categories(&conn, &bid, "expense", None, None).unwrap().iter().find(|c| c.name == "Rent").unwrap().total, 11_800_00);

        let inc = categories(&conn, &bid, "other_income", None, None).unwrap();
        let i = create(
            &conn,
            &bid,
            &uid,
            &CashEntryInput {
                entry_type: "other_income".into(),
                entry_date: "2026-11-02".into(),
                category_id: inc[0].id.clone(),
                party_id: None,
                party_name: None,
                party_gstin: None,
                description: None,
                amount: 500_00,
                amount_includes_tax: false,
                gst_rate: 1800,
                mode: "cash".into(),
                bank_account_id: None,
                reference: None,
            },
        )
        .unwrap();
        assert_eq!(i.total, 500_00, "no GST on other income");
        cancel(&conn, &bid, &uid, &e.id, "duplicate").unwrap();
        let cash = ledger::account_id_by_key(&conn, &bid, "cash").unwrap();
        assert_eq!(ledger::account_balance(&conn, &bid, &cash).unwrap(), Paise(500_00));
        assert!(integrity::check(&conn).unwrap().is_healthy());
        assert!(create_category(&conn, &bid, "expense", "rent").is_err());
    }
}
