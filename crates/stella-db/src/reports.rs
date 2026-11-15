//! Business reports. Each returns a generic table so the UI can show, print and export any of them.
//! All figures come from SQL aggregates over the ledger, documents and stock movements.

use rusqlite::{params, Connection};
use serde::Serialize;
use serde_json::{json, Value};

use crate::error::{DbError, Result};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Column {
    pub key: &'static str,
    pub label: &'static str,
    /// text | money | qty | date | percent
    pub kind: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub title: String,
    pub subtitle: Option<String>,
    pub columns: Vec<Column>,
    pub rows: Vec<Vec<Value>>,
    pub totals: Option<Vec<Value>>,
    /// Rows to render as section headings / subtotal lines (indexes into `rows`).
    pub emphasis: Vec<usize>,
    pub note: Option<String>,
}

const fn col(key: &'static str, label: &'static str, kind: &'static str) -> Column {
    Column { key, label, kind }
}

fn range_text(from: &str, to: &str) -> Option<String> {
    Some(format!("{from} to {to}"))
}

fn query_rows(conn: &Connection, sql: &str, p: &[&dyn rusqlite::ToSql], ncols: usize) -> Result<Vec<Vec<Value>>> {
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map(p, |r| {
        let mut out = Vec::with_capacity(ncols);
        for i in 0..ncols {
            let v: rusqlite::types::Value = r.get(i)?;
            out.push(match v {
                rusqlite::types::Value::Null => Value::Null,
                rusqlite::types::Value::Integer(n) => json!(n),
                rusqlite::types::Value::Real(f) => json!(f),
                rusqlite::types::Value::Text(t) => json!(t),
                rusqlite::types::Value::Blob(_) => Value::Null,
            });
        }
        Ok(out)
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

fn sum_col(rows: &[Vec<Value>], i: usize) -> i64 {
    rows.iter().filter_map(|r| r.get(i).and_then(Value::as_i64)).sum()
}

fn totals_for(rows: &[Vec<Value>], cols: &[Column], label_at: usize) -> Vec<Value> {
    cols.iter()
        .enumerate()
        .map(|(i, c)| {
            if i == label_at {
                json!("Total")
            } else if c.kind == "money" {
                json!(sum_col(rows, i))
            } else {
                Value::Null
            }
        })
        .collect()
}

/// Sale invoices or purchase bills with tax split and payment status.
pub fn register(conn: &Connection, business_id: &str, doc_type: &str, from: &str, to: &str) -> Result<Report> {
    let title = match doc_type {
        "sale_invoice" => "Sale report",
        "purchase_bill" => "Purchase report",
        "sale_return" => "Credit notes (sale returns)",
        "purchase_return" => "Debit notes (purchase returns)",
        _ => return Err(DbError::Validation("Unknown register".into())),
    };
    let cols = vec![
        col("date", "Date", "date"),
        col("number", "Number", "text"),
        col("party", "Party", "text"),
        col("gstin", "GSTIN", "text"),
        col("taxable", "Taxable", "money"),
        col("tax", "GST", "money"),
        col("total", "Total", "money"),
        col("balance", "Balance due", "money"),
        col("status", "Status", "text"),
    ];
    let rows = query_rows(
        conn,
        &format!(
            "SELECT d.doc_date, d.doc_number, d.party_name, d.party_gstin, d.taxable, d.cgst + d.sgst + d.utgst + d.igst + d.cess,
                    d.grand_total,
                    CASE WHEN d.status = 'issued' AND d.doc_type IN ('sale_invoice', 'purchase_bill') THEN max(0, {}) ELSE 0 END,
                    d.status
             FROM documents d WHERE d.business_id = ?1 AND d.doc_type = ?2 AND d.doc_date BETWEEN ?3 AND ?4
             ORDER BY d.doc_date, d.created_at",
            crate::payments::OUTSTANDING_SQL
        ),
        &[&business_id, &doc_type, &from, &to],
        9,
    )?;
    // Cancelled documents are listed but excluded from totals.
    let live: Vec<Vec<Value>> = rows.iter().filter(|r| r[8] == json!("issued")).cloned().collect();
    let totals = totals_for(&live, &cols, 2);
    Ok(Report { title: title.into(), subtitle: range_text(from, to), columns: cols, rows, totals: Some(totals), emphasis: vec![], note: Some("Cancelled documents are shown but not counted in totals.".into()) })
}

/// Every transaction in date order with money in/out.
pub fn day_book(conn: &Connection, business_id: &str, from: &str, to: &str) -> Result<Report> {
    let cols = vec![
        col("date", "Date", "date"),
        col("type", "Type", "text"),
        col("number", "Number", "text"),
        col("party", "Party / details", "text"),
        col("total", "Amount", "money"),
        col("in", "Money in", "money"),
        col("out", "Money out", "money"),
    ];
    let rows = query_rows(
        conn,
        "SELECT date, type, number, party, total, money_in, money_out FROM (
            SELECT doc_date AS date, CASE doc_type WHEN 'sale_invoice' THEN 'Sale' WHEN 'purchase_bill' THEN 'Purchase'
                   WHEN 'sale_return' THEN 'Credit note' WHEN 'purchase_return' THEN 'Debit note' WHEN 'estimate' THEN 'Estimate'
                   WHEN 'sale_order' THEN 'Sale order' WHEN 'purchase_order' THEN 'Purchase order' ELSE 'Delivery challan' END AS type,
                   doc_number AS number, party_name || CASE WHEN status = 'cancelled' THEN ' (cancelled)' ELSE '' END AS party,
                   grand_total AS total, 0 AS money_in, 0 AS money_out, created_at
            FROM documents WHERE business_id = ?1 AND doc_date BETWEEN ?2 AND ?3
            UNION ALL
            SELECT payment_date, CASE direction WHEN 'in' THEN 'Payment in' ELSE 'Payment out' END, receipt_number, party_name,
                   amount, CASE direction WHEN 'in' THEN amount ELSE 0 END, CASE direction WHEN 'out' THEN amount ELSE 0 END, created_at
            FROM payments WHERE business_id = ?1 AND payment_date BETWEEN ?2 AND ?3
            UNION ALL
            SELECT c.entry_date, CASE c.entry_type WHEN 'expense' THEN 'Expense' ELSE 'Other income' END, c.entry_number,
                   a.name || coalesce(' — ' || c.party_name, '') || CASE WHEN c.status = 'cancelled' THEN ' (cancelled)' ELSE '' END,
                   c.total,
                   CASE WHEN c.entry_type = 'other_income' AND c.status = 'recorded' THEN c.total ELSE 0 END,
                   CASE WHEN c.entry_type = 'expense' AND c.status = 'recorded' THEN c.total ELSE 0 END, c.created_at
            FROM cash_entries c JOIN accounts a ON a.id = c.category_id WHERE c.business_id = ?1 AND c.entry_date BETWEEN ?2 AND ?3
         ) ORDER BY date, created_at",
        &[&business_id, &from, &to],
        7,
    )?;
    let mut totals = vec![json!("Total"), Value::Null, Value::Null, Value::Null, Value::Null, json!(sum_col(&rows, 5)), json!(sum_col(&rows, 6))];
    totals[0] = json!("Total");
    Ok(Report { title: "Day book".into(), subtitle: range_text(from, to), columns: cols, rows, totals: Some(totals), emphasis: vec![], note: None })
}

/// Ledger statement for one party with a running balance.
pub fn party_statement(conn: &Connection, business_id: &str, party_id: &str, from: &str, to: &str) -> Result<Report> {
    let name: String = conn
        .query_row("SELECT name FROM parties WHERE id = ?1 AND business_id = ?2", params![party_id, business_id], |r| r.get(0))
        .map_err(|_| DbError::NotFound)?;
    let opening: i64 = conn.query_row(
        "SELECT coalesce(sum(l.debit - l.credit), 0) FROM journal_lines l JOIN journal_entries e ON e.id = l.entry_id
         WHERE l.business_id = ?1 AND l.party_id = ?2 AND e.entry_date < ?3",
        params![business_id, party_id, from],
        |r| r.get(0),
    )?;
    let cols = vec![
        col("date", "Date", "date"),
        col("details", "Details", "text"),
        col("debit", "Debit (they owe)", "money"),
        col("credit", "Credit (paid / returned)", "money"),
        col("balance", "Balance", "money"),
    ];
    let lines = query_rows(
        conn,
        "SELECT e.entry_date, coalesce(e.narration, e.source_type), sum(l.debit), sum(l.credit)
         FROM journal_lines l JOIN journal_entries e ON e.id = l.entry_id
         WHERE l.business_id = ?1 AND l.party_id = ?2 AND e.entry_date BETWEEN ?3 AND ?4
         GROUP BY e.id ORDER BY e.entry_date, e.created_at",
        &[&business_id, &party_id, &from, &to],
        4,
    )?;
    let mut bal = opening;
    let mut rows = vec![vec![json!(from), json!("Opening balance"), Value::Null, Value::Null, json!(opening)]];
    for l in lines {
        let dr = l[2].as_i64().unwrap_or(0);
        let cr = l[3].as_i64().unwrap_or(0);
        bal += dr - cr;
        rows.push(vec![l[0].clone(), l[1].clone(), json!(dr), json!(cr), json!(bal)]);
    }
    let dr: i64 = rows.iter().skip(1).filter_map(|r| r[2].as_i64()).sum();
    let cr: i64 = rows.iter().skip(1).filter_map(|r| r[3].as_i64()).sum();
    Ok(Report {
        title: format!("Party statement — {name}"),
        subtitle: range_text(from, to),
        columns: cols,
        rows,
        totals: Some(vec![json!("Closing balance"), Value::Null, json!(dr), json!(cr), json!(bal)]),
        emphasis: vec![0],
        note: Some("Positive balance: the party owes you. Negative: you owe the party.".into()),
    })
}

/// Receivable and payable by party.
pub fn all_parties(conn: &Connection, business_id: &str) -> Result<Report> {
    let cols = vec![
        col("name", "Party", "text"),
        col("type", "Type", "text"),
        col("phone", "Phone", "text"),
        col("receivable", "To receive", "money"),
        col("payable", "To pay", "money"),
    ];
    let rows = query_rows(
        conn,
        &format!(
            "SELECT p.name, p.party_type, p.phone, max(coalesce(b.bal, 0), 0), max(-coalesce(b.bal, 0), 0)
             FROM parties p LEFT JOIN ({}) b ON b.party_id = p.id
             WHERE p.business_id = ?1 AND p.archived_at IS NULL ORDER BY p.name COLLATE NOCASE",
            crate::parties::BALANCE_SQL
        ),
        &[&business_id],
        5,
    )?;
    let totals = totals_for(&rows, &cols, 0);
    Ok(Report { title: "All parties".into(), subtitle: None, columns: cols, rows, totals: Some(totals), emphasis: vec![], note: None })
}

/// Stock quantity and value per item (valued at purchase price).
pub fn stock_summary(conn: &Connection, business_id: &str, low_only: bool) -> Result<Report> {
    let cols = vec![
        col("item", "Item", "text"),
        col("category", "Category", "text"),
        col("qty", "Quantity", "qty"),
        col("unit", "Unit", "text"),
        col("purchase", "Purchase price", "money"),
        col("value", "Stock value", "money"),
        col("sale", "Sale price", "money"),
        col("low", "Low stock at", "qty"),
    ];
    let rows = query_rows(
        conn,
        "SELECT i.name, i.category, coalesce(s.qty, 0), i.unit_code, i.purchase_price,
                CASE WHEN coalesce(s.qty, 0) > 0 THEN (coalesce(s.qty, 0) * i.purchase_price + 500) / 1000 ELSE 0 END,
                i.sale_price, i.low_stock_qty
         FROM items i LEFT JOIN (SELECT item_id, sum(qty) AS qty FROM stock_movements WHERE business_id = ?1 GROUP BY item_id) s
              ON s.item_id = i.id
         WHERE i.business_id = ?1 AND i.archived_at IS NULL AND i.track_stock = 1
           AND (?2 = 0 OR (i.low_stock_qty IS NOT NULL AND coalesce(s.qty, 0) <= i.low_stock_qty))
         ORDER BY i.name COLLATE NOCASE",
        &[&business_id, &low_only],
        8,
    )?;
    let mut totals = vec![Value::Null; cols.len()];
    totals[0] = json!("Total");
    totals[5] = json!(sum_col(&rows, 5));
    Ok(Report {
        title: if low_only { "Low stock".into() } else { "Stock summary".into() },
        subtitle: None,
        columns: cols,
        rows,
        totals: Some(totals),
        emphasis: vec![],
        note: Some("Valued at each item's current purchase price (excluding GST).".into()),
    })
}

/// Quantity and value sold (or purchased) per item.
pub fn item_wise(conn: &Connection, business_id: &str, side: &str, from: &str, to: &str) -> Result<Report> {
    let (doc, ret, title) = match side {
        "sale" => ("sale_invoice", "sale_return", "Item-wise sales"),
        "purchase" => ("purchase_bill", "purchase_return", "Item-wise purchases"),
        _ => return Err(DbError::Validation("Unknown side".into())),
    };
    let cols = vec![
        col("item", "Item", "text"),
        col("hsn", "HSN/SAC", "text"),
        col("qty", "Net quantity", "qty"),
        col("unit", "Unit", "text"),
        col("taxable", "Taxable value", "money"),
        col("tax", "GST", "money"),
        col("total", "Total", "money"),
    ];
    let rows = query_rows(
        conn,
        "SELECT l.item_name, l.hsn_sac, sum(CASE d.doc_type WHEN ?2 THEN l.qty ELSE -l.qty END), l.unit_code,
                sum(CASE d.doc_type WHEN ?2 THEN l.taxable ELSE -l.taxable END),
                sum(CASE d.doc_type WHEN ?2 THEN 1 ELSE -1 END * (l.cgst + l.sgst + l.utgst + l.igst + l.cess)),
                sum(CASE d.doc_type WHEN ?2 THEN l.total ELSE -l.total END)
         FROM document_lines l JOIN documents d ON d.id = l.document_id
         WHERE d.business_id = ?1 AND d.doc_type IN (?2, ?3) AND d.status = 'issued' AND d.doc_date BETWEEN ?4 AND ?5
         GROUP BY l.item_name, l.unit_code ORDER BY 5 DESC",
        &[&business_id, &doc, &ret, &from, &to],
        7,
    )?;
    let totals = totals_for(&rows, &cols, 0);
    Ok(Report { title: title.into(), subtitle: range_text(from, to), columns: cols, rows, totals: Some(totals), emphasis: vec![], note: Some("Net of returns.".into()) })
}

/// Expense or other income by category.
pub fn cash_entry_report(conn: &Connection, business_id: &str, entry_type: &str, from: &str, to: &str) -> Result<Report> {
    let cols = vec![col("category", "Category", "text"), col("count", "Entries", "text"), col("taxable", "Amount", "money"), col("tax", "GST", "money"), col("total", "Total", "money")];
    let rows = query_rows(
        conn,
        "SELECT a.name, count(*), sum(c.taxable), sum(c.cgst + c.sgst + c.utgst + c.igst), sum(c.total)
         FROM cash_entries c JOIN accounts a ON a.id = c.category_id
         WHERE c.business_id = ?1 AND c.entry_type = ?2 AND c.status = 'recorded' AND c.entry_date BETWEEN ?3 AND ?4
         GROUP BY a.id ORDER BY 5 DESC",
        &[&business_id, &entry_type, &from, &to],
        5,
    )?;
    let totals = totals_for(&rows, &cols, 0);
    Ok(Report {
        title: if entry_type == "expense" { "Expense report".into() } else { "Other income report".into() },
        subtitle: range_text(from, to),
        columns: cols,
        rows,
        totals: Some(totals),
        emphasis: vec![],
        note: None,
    })
}

/// Natural balance movement of accounts in a period, by system key pattern.
fn period_total(conn: &Connection, business_id: &str, where_key: &str, from: &str, to: &str, credit_normal: bool) -> Result<i64> {
    let sign = if credit_normal { "l.credit - l.debit" } else { "l.debit - l.credit" };
    Ok(conn.query_row(
        &format!(
            "SELECT coalesce(sum({sign}), 0) FROM journal_lines l JOIN journal_entries e ON e.id = l.entry_id
             JOIN accounts a ON a.id = l.account_id
             WHERE l.business_id = ?1 AND e.entry_date BETWEEN ?2 AND ?3 AND ({where_key})"
        ),
        params![business_id, from, to],
        |r| r.get(0),
    )?)
}

/// Stock value at the end of a date, at current purchase prices.
fn stock_value_on(conn: &Connection, business_id: &str, date: &str) -> Result<i64> {
    Ok(conn.query_row(
        "SELECT coalesce(sum(CASE WHEN q > 0 THEN (q * i.purchase_price + 500) / 1000 ELSE 0 END), 0)
         FROM items i JOIN (SELECT item_id, sum(qty) AS q FROM stock_movements WHERE business_id = ?1 AND movement_date <= ?2 GROUP BY item_id) s
              ON s.item_id = i.id
         WHERE i.business_id = ?1 AND i.track_stock = 1",
        params![business_id, date],
        |r| r.get(0),
    )?)
}

fn day_before(date: &str) -> Result<String> {
    let d = stella_core::calendar::Date::parse_iso(date)?;
    let prev = if d.day > 1 {
        stella_core::calendar::Date { day: d.day - 1, ..d }
    } else if d.month > 1 {
        stella_core::calendar::Date { month: d.month - 1, day: stella_core::calendar::days_in_month(d.year, d.month - 1), ..d }
    } else {
        stella_core::calendar::Date { year: d.year - 1, month: 12, day: 31 }
    };
    Ok(prev.iso())
}

/// Profit and loss for a period (periodic inventory: opening stock + purchases − closing stock).
pub fn profit_loss(conn: &Connection, business_id: &str, from: &str, to: &str) -> Result<Report> {
    let sales = period_total(conn, business_id, "a.system_key = 'sales'", from, to, true)?;
    let purchases = period_total(conn, business_id, "a.system_key = 'purchases'", from, to, false)?;
    // Opening stock = stock held before the period + opening stock entered during it (at purchase price).
    let opening_entered: i64 = conn.query_row(
        "SELECT coalesce(sum((m.qty * i.purchase_price + 500) / 1000), 0) FROM stock_movements m JOIN items i ON i.id = m.item_id
         WHERE m.business_id = ?1 AND m.source_type = 'opening' AND m.movement_date BETWEEN ?2 AND ?3",
        params![business_id, from, to],
        |r| r.get(0),
    )?;
    let opening_stock = stock_value_on(conn, business_id, &day_before(from)?)? + opening_entered;
    let closing_stock = stock_value_on(conn, business_id, to)?;
    let cogs = opening_stock + purchases - closing_stock;
    let gross = sales - cogs;
    let mut rows: Vec<Vec<Value>> = vec![];
    let mut emphasis = vec![];
    let mut push = |label: &str, amount: Option<i64>, emph: bool, rows: &mut Vec<Vec<Value>>| {
        if emph {
            emphasis.push(rows.len());
        }
        rows.push(vec![json!(label), amount.map_or(Value::Null, |a| json!(a))]);
    };
    push("Sales (net of returns)", Some(sales), false, &mut rows);
    push("Opening stock", Some(opening_stock), false, &mut rows);
    push("Add: Purchases (net of returns)", Some(purchases), false, &mut rows);
    push("Less: Closing stock", Some(-closing_stock), false, &mut rows);
    push("Cost of goods sold", Some(cogs), true, &mut rows);
    push("Gross profit", Some(gross), true, &mut rows);

    let other_income: Vec<Vec<Value>> = query_rows(
        conn,
        "SELECT a.name, sum(l.credit - l.debit) FROM journal_lines l JOIN journal_entries e ON e.id = l.entry_id
         JOIN accounts a ON a.id = l.account_id
         WHERE l.business_id = ?1 AND e.entry_date BETWEEN ?2 AND ?3 AND a.kind = 'income' AND a.system_key <> 'sales'
         GROUP BY a.id HAVING sum(l.credit - l.debit) <> 0 ORDER BY a.name",
        &[&business_id, &from, &to],
        2,
    )?;
    let expenses: Vec<Vec<Value>> = query_rows(
        conn,
        "SELECT a.name, sum(l.debit - l.credit) FROM journal_lines l JOIN journal_entries e ON e.id = l.entry_id
         JOIN accounts a ON a.id = l.account_id
         WHERE l.business_id = ?1 AND e.entry_date BETWEEN ?2 AND ?3 AND a.kind = 'expense' AND a.system_key <> 'purchases'
         GROUP BY a.id HAVING sum(l.debit - l.credit) <> 0 ORDER BY a.name",
        &[&business_id, &from, &to],
        2,
    )?;
    let oi: i64 = sum_col(&other_income, 1);
    let ex: i64 = sum_col(&expenses, 1);
    push("Other income", None, true, &mut rows);
    for r in &other_income {
        rows.push(vec![json!(format!("    {}", r[0].as_str().unwrap_or(""))), r[1].clone()]);
    }
    push("Expenses", None, true, &mut rows);
    for r in &expenses {
        rows.push(vec![json!(format!("    {}", r[0].as_str().unwrap_or(""))), r[1].clone()]);
    }
    let net = gross + oi - ex;
    Ok(Report {
        title: "Profit & loss".into(),
        subtitle: range_text(from, to),
        columns: vec![col("line", "Particulars", "text"), col("amount", "Amount", "money")],
        rows,
        totals: Some(vec![json!(if net >= 0 { "Net profit" } else { "Net loss" }), json!(net)]),
        emphasis,
        note: Some("Stock is valued at current purchase prices. Amounts exclude GST.".into()),
    })
}

/// Balance sheet as on a date. Balances by construction (see docs: periodic stock adjustment).
pub fn balance_sheet(conn: &Connection, business_id: &str, as_of: &str) -> Result<Report> {
    let bal = |sql_where: &str, credit_normal: bool| -> Result<i64> {
        period_total(conn, business_id, sql_where, "0000-01-01", as_of, credit_normal)
    };
    let cash = bal("a.system_key = 'cash'", false)?;
    let bank = bal("a.system_key LIKE 'bank:%'", false)?;
    let receivable = bal("a.system_key = 'receivable'", false)?;
    let itc = bal("a.system_key LIKE 'input_%'", false)?;
    let fixed = bal("a.system_key = 'fixed_assets'", false)?;
    let inventory_ledger = bal("a.system_key = 'inventory'", false)?;
    let closing_stock = stock_value_on(conn, business_id, as_of)?;
    let payable = bal("a.system_key = 'payable'", true)?;
    let output_tax = bal("a.system_key LIKE 'output_%'", true)?;
    let loans = bal("a.system_key = 'loans' OR a.system_key LIKE 'loan:%'", true)?;
    // Anything not shown on its own line, so the statement always covers every account.
    let other_assets = bal(
        "a.kind = 'asset' AND coalesce(a.system_key, '') NOT IN ('cash', 'receivable', 'fixed_assets', 'inventory')
         AND coalesce(a.system_key, '') NOT LIKE 'bank:%' AND coalesce(a.system_key, '') NOT LIKE 'input_%'",
        false,
    )?;
    let other_liabilities = bal(
        "a.kind = 'liability' AND coalesce(a.system_key, '') NOT IN ('payable', 'loans')
         AND coalesce(a.system_key, '') NOT LIKE 'loan:%' AND coalesce(a.system_key, '') NOT LIKE 'output_%'",
        true,
    )?;
    let capital = bal("a.kind = 'equity'", true)?;
    let income = bal("a.kind = 'income'", true)?;
    let expense = bal("a.kind = 'expense'", false)?;
    let profit = income - expense + closing_stock - inventory_ledger;

    // Net GST: show the liability net of input credit.
    let gst_net = output_tax - itc;
    let mut rows: Vec<Vec<Value>> = vec![];
    let mut emphasis = vec![];
    fn head(t: &str, rows: &mut Vec<Vec<Value>>, emphasis: &mut Vec<usize>) {
        emphasis.push(rows.len());
        rows.push(vec![json!(t), Value::Null]);
    }
    let line = |t: &str, v: i64| vec![json!(format!("    {t}")), json!(v)];
    head("Assets", &mut rows, &mut emphasis);
    rows.push(line("Cash in hand", cash));
    rows.push(line("Bank accounts", bank));
    rows.push(line("Accounts receivable", receivable));
    rows.push(line("Closing stock", closing_stock));
    if gst_net < 0 {
        rows.push(line("GST input credit (net)", -gst_net));
    }
    if fixed != 0 {
        rows.push(line("Fixed assets", fixed));
    }
    if other_assets != 0 {
        rows.push(line("Other assets", other_assets));
    }
    let assets = cash + bank + receivable + closing_stock + fixed + other_assets + if gst_net < 0 { -gst_net } else { 0 };
    rows.push(vec![json!("Total assets"), json!(assets)]);
    emphasis.push(rows.len() - 1);
    head("Liabilities & capital", &mut rows, &mut emphasis);
    rows.push(line("Accounts payable", payable));
    if gst_net > 0 {
        rows.push(line("GST payable (net)", gst_net));
    }
    if loans != 0 {
        rows.push(line("Loans", loans));
    }
    if other_liabilities != 0 {
        rows.push(line("Other liabilities", other_liabilities));
    }
    rows.push(line("Capital & opening balances", capital));
    rows.push(line("Profit to date", profit));
    let liab = payable + loans + other_liabilities + capital + profit + if gst_net > 0 { gst_net } else { 0 };
    rows.push(vec![json!("Total liabilities & capital"), json!(liab)]);
    emphasis.push(rows.len() - 1);
    Ok(Report {
        title: "Balance sheet".into(),
        subtitle: Some(format!("As on {as_of}")),
        columns: vec![col("line", "Particulars", "text"), col("amount", "Amount", "money")],
        rows,
        totals: None,
        emphasis,
        note: if assets == liab { None } else { Some("Totals do not match — run Verify data.".into()) },
    })
}

pub fn trial_balance(conn: &Connection, business_id: &str, as_of: &str) -> Result<Report> {
    let cols = vec![col("code", "Code", "text"), col("account", "Account", "text"), col("debit", "Debit", "money"), col("credit", "Credit", "money")];
    let rows = query_rows(
        conn,
        "SELECT a.code, a.name, max(sum(l.debit) - sum(l.credit), 0), max(sum(l.credit) - sum(l.debit), 0)
         FROM journal_lines l JOIN journal_entries e ON e.id = l.entry_id JOIN accounts a ON a.id = l.account_id
         WHERE l.business_id = ?1 AND e.entry_date <= ?2 GROUP BY a.id HAVING sum(l.debit) <> sum(l.credit) ORDER BY a.code",
        &[&business_id, &as_of],
        4,
    )?;
    let totals = totals_for(&rows, &cols, 1);
    Ok(Report { title: "Trial balance".into(), subtitle: Some(format!("As on {as_of}")), columns: cols, rows, totals: Some(totals), emphasis: vec![], note: None })
}

/// Cash and bank movement for a period, by source.
pub fn cash_flow(conn: &Connection, business_id: &str, from: &str, to: &str) -> Result<Report> {
    let money = "(a.system_key = 'cash' OR a.system_key LIKE 'bank:%')";
    let opening = period_total(conn, business_id, money, "0000-01-01", &day_before(from)?, false)?;
    let flows = query_rows(
        conn,
        &format!(
            "SELECT CASE e.source_type WHEN 'payment_in' THEN 'Received from customers' WHEN 'payment_out' THEN 'Paid to suppliers'
                    WHEN 'expense' THEN 'Expenses' WHEN 'expense_cancel' THEN 'Expenses' WHEN 'other_income' THEN 'Other income'
                    WHEN 'other_income_cancel' THEN 'Other income' WHEN 'bank_opening' THEN 'Opening balances'
                    ELSE 'Other' END AS src,
                    sum(CASE WHEN l.debit > 0 THEN l.debit ELSE 0 END), sum(CASE WHEN l.credit > 0 THEN l.credit ELSE 0 END)
             FROM journal_lines l JOIN journal_entries e ON e.id = l.entry_id JOIN accounts a ON a.id = l.account_id
             WHERE l.business_id = ?1 AND e.entry_date BETWEEN ?2 AND ?3 AND {money}
             GROUP BY src ORDER BY src"
        ),
        &[&business_id, &from, &to],
        3,
    )?;
    let mut rows = vec![vec![json!("Opening cash & bank"), Value::Null, Value::Null, json!(opening)]];
    let mut net = opening;
    for f in flows {
        let i = f[1].as_i64().unwrap_or(0);
        let o = f[2].as_i64().unwrap_or(0);
        net += i - o;
        rows.push(vec![f[0].clone(), json!(i), json!(o), json!(i - o)]);
    }
    Ok(Report {
        title: "Cash flow".into(),
        subtitle: range_text(from, to),
        columns: vec![col("source", "Source", "text"), col("in", "Money in", "money"), col("out", "Money out", "money"), col("net", "Net", "money")],
        rows,
        totals: Some(vec![json!("Closing cash & bank"), Value::Null, Value::Null, json!(net)]),
        emphasis: vec![0],
        note: None,
    })
}

/// Cash book / bank book: every movement on one cash or bank account with a running balance.
pub fn account_book(conn: &Connection, business_id: &str, account_id: &str, from: &str, to: &str) -> Result<Report> {
    let name: String = conn
        .query_row(
            "SELECT name FROM accounts WHERE id = ?1 AND business_id = ?2 AND (system_key = 'cash' OR system_key LIKE 'bank:%')",
            params![account_id, business_id],
            |r| r.get(0),
        )
        .map_err(|_| DbError::Validation("Choose a cash or bank account".into()))?;
    let opening: i64 = conn.query_row(
        "SELECT coalesce(sum(l.debit - l.credit), 0) FROM journal_lines l JOIN journal_entries e ON e.id = l.entry_id
         WHERE l.account_id = ?1 AND e.entry_date < ?2",
        params![account_id, from],
        |r| r.get(0),
    )?;
    let lines = query_rows(
        conn,
        "SELECT e.entry_date, coalesce(e.narration, e.source_type), l.debit, l.credit
         FROM journal_lines l JOIN journal_entries e ON e.id = l.entry_id
         WHERE l.account_id = ?1 AND e.entry_date BETWEEN ?2 AND ?3 ORDER BY e.entry_date, e.created_at",
        &[&account_id, &from, &to],
        4,
    )?;
    let mut bal = opening;
    let mut rows = vec![vec![json!(from), json!("Opening balance"), Value::Null, Value::Null, json!(opening)]];
    for l in lines {
        let i = l[2].as_i64().unwrap_or(0);
        let o = l[3].as_i64().unwrap_or(0);
        bal += i - o;
        rows.push(vec![l[0].clone(), l[1].clone(), json!(i), json!(o), json!(bal)]);
    }
    let tin: i64 = rows.iter().skip(1).filter_map(|r| r[2].as_i64()).sum();
    let tout: i64 = rows.iter().skip(1).filter_map(|r| r[3].as_i64()).sum();
    Ok(Report {
        title: format!("{name} — account book"),
        subtitle: range_text(from, to),
        columns: vec![col("date", "Date", "date"), col("details", "Details", "text"), col("in", "Money in", "money"), col("out", "Money out", "money"), col("balance", "Balance", "money")],
        rows,
        totals: Some(vec![json!("Closing balance"), Value::Null, json!(tin), json!(tout), json!(bal)]),
        emphasis: vec![0],
        note: None,
    })
}

/// Batches with stock that expire within `days` (or have expired).
pub fn expiring(conn: &Connection, business_id: &str, days: i64) -> Result<Report> {
    let rows = query_rows(
        conn,
        "SELECT i.name, b.batch_no, b.expiry_date, q.qty, i.unit_code,
                CAST(julianday(b.expiry_date) - julianday(date('now', 'localtime')) AS INTEGER)
         FROM item_batches b JOIN items i ON i.id = b.item_id
         JOIN (SELECT batch_id, sum(qty) AS qty FROM stock_movements WHERE batch_id IS NOT NULL GROUP BY batch_id) q ON q.batch_id = b.id
         WHERE b.business_id = ?1 AND b.expiry_date IS NOT NULL AND q.qty > 0
           AND b.expiry_date <= date('now', 'localtime', '+' || ?2 || ' days')
         ORDER BY b.expiry_date",
        &[&business_id, &days],
        6,
    )?;
    let rows = rows
        .into_iter()
        .map(|mut r| {
            let d = r[5].as_i64().unwrap_or(0);
            r[5] = json!(if d < 0 { format!("Expired {} days ago", -d) } else { format!("{d} days left") });
            r
        })
        .collect();
    Ok(Report {
        title: "Expiring stock".into(),
        subtitle: Some(format!("Expired or expiring within {days} days")),
        columns: vec![col("item", "Item", "text"), col("batch", "Batch", "text"), col("expiry", "Expiry", "date"), col("qty", "Quantity", "qty"), col("unit", "Unit", "text"), col("status", "Status", "text")],
        rows,
        totals: None,
        emphasis: vec![],
        note: None,
    })
}

/// Stock per godown and item.
pub fn godown_stock(conn: &Connection, business_id: &str) -> Result<Report> {
    let def = crate::stock::default_warehouse(conn, business_id)?;
    let rows = query_rows(
        conn,
        "SELECT w.name, i.name, s.qty, i.unit_code, (s.qty * i.purchase_price + 500) / 1000
         FROM (SELECT coalesce(warehouse_id, ?2) AS wh, item_id, sum(qty) AS qty FROM stock_movements WHERE business_id = ?1 GROUP BY 1, 2) s
         JOIN warehouses w ON w.id = s.wh JOIN items i ON i.id = s.item_id
         WHERE s.qty <> 0 ORDER BY w.is_default DESC, w.name, i.name",
        &[&business_id, &def],
        5,
    )?;
    let cols = vec![col("godown", "Godown", "text"), col("item", "Item", "text"), col("qty", "Quantity", "qty"), col("unit", "Unit", "text"), col("value", "Value", "money")];
    let totals = totals_for(&rows, &cols, 0);
    Ok(Report { title: "Godown-wise stock".into(), subtitle: None, columns: cols, rows, totals: Some(totals), emphasis: vec![], note: None })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::documents::tests::{doc, line};
    use crate::items::tests::rice;
    use crate::parties::tests::customer;
    use crate::testutil::setup;
    use crate::{documents, items, parties};

    #[test]
    fn reports_tie_out() {
        let (conn, uid, bid) = setup();
        let it = items::create(&conn, &bid, &uid, &rice()).unwrap(); // 20 @ 90 opening
        let p = parties::create(&conn, &bid, &uid, &customer("Anil")).unwrap();
        let mut s = customer("Rao");
        s.party_type = "supplier".into();
        let s = parties::create(&conn, &bid, &uid, &s).unwrap();
        documents::create(&conn, &bid, &uid, "purchase_bill", &doc(Some(s.id.clone()), vec![line(&it.id, 10_000, 90_00)])).unwrap();
        documents::create(&conn, &bid, &uid, "sale_invoice", &doc(Some(p.id.clone()), vec![line(&it.id, 5_000, 120_00)])).unwrap();

        let reg = register(&conn, &bid, "sale_invoice", "2026-04-01", "2027-03-31").unwrap();
        assert_eq!(reg.rows.len(), 1);
        assert_eq!(reg.totals.as_ref().unwrap()[6], json!(630_00));

        let pl = profit_loss(&conn, &bid, "2026-04-01", "2027-03-31").unwrap();
        // Sales 600; COGS = opening 1800 + purchases 900 − closing (25 × 90 = 2250) = 450 (5 sold × 90).
        let net = pl.totals.as_ref().unwrap()[1].as_i64().unwrap();
        assert_eq!(net, 150_00);

        let bs = balance_sheet(&conn, &bid, "2027-03-31").unwrap();
        assert!(bs.note.is_none(), "balance sheet must balance");
        let tb = trial_balance(&conn, &bid, "2027-03-31").unwrap();
        let t = tb.totals.unwrap();
        assert_eq!(t[2], t[3], "trial balance debits = credits");

        let st = party_statement(&conn, &bid, &p.id, "2026-04-01", "2027-03-31").unwrap();
        assert_eq!(st.totals.unwrap()[4], json!(630_00));
        assert_eq!(stock_summary(&conn, &bid, false).unwrap().rows[0][2], json!(25_000));
        assert_eq!(item_wise(&conn, &bid, "sale", "2026-04-01", "2027-03-31").unwrap().rows[0][2], json!(5_000));
        assert_eq!(day_book(&conn, &bid, "2026-04-01", "2027-03-31").unwrap().rows.len(), 2);
        assert_eq!(all_parties(&conn, &bid).unwrap().rows.len(), 2);
        cash_flow(&conn, &bid, "2026-04-01", "2027-03-31").unwrap();
    }
}
