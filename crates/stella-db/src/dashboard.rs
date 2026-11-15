//! Dashboard figures and charts, computed with aggregate queries (never by loading transactions).

use rusqlite::{params, Connection};
use serde::Serialize;
use stella_core::calendar::{financial_year_for, Date};
use stella_core::Paise;

use crate::common;
use crate::error::{DbError, Result};
use crate::ledger::balance_by_key_pattern;

#[derive(Debug, Clone, Default)]
pub struct DashboardSummary {
    pub cash_in_hand: Paise,
    pub bank_balance: Paise,
    pub receivable: Paise,
    pub payable: Paise,
    pub bank_account_count: i64,
    pub stock_value: i64,
    pub low_stock_count: i64,
    pub sales_this_month: i64,
    pub sales_last_month: i64,
    pub received_this_month: i64,
}

fn sales_between(conn: &Connection, business_id: &str, from: &str, to: &str) -> Result<i64> {
    Ok(conn.query_row(
        "SELECT coalesce(sum(grand_total), 0) FROM documents
         WHERE business_id = ?1 AND doc_type = 'sale_invoice' AND status = 'issued' AND doc_date BETWEEN ?2 AND ?3",
        params![business_id, from, to],
        |r| r.get(0),
    )?)
}

fn month_bounds(d: Date) -> (Date, Date) {
    let start = Date { day: 1, ..d };
    let end = Date { day: stella_core::calendar::days_in_month(d.year, d.month), ..d };
    (start, end)
}

pub fn summary(conn: &Connection, business_id: &str) -> Result<DashboardSummary> {
    let bank_account_count = conn.query_row(
        "SELECT count(*) FROM accounts WHERE business_id = ?1 AND system_key LIKE 'bank:%' AND archived_at IS NULL",
        [business_id],
        |r| r.get(0),
    )?;
    let today = common::today(conn)?;
    let (ms, me) = month_bounds(today);
    let prev = if today.month == 1 { Date { year: today.year - 1, month: 12, day: 1 } } else { Date { month: today.month - 1, day: 1, ..today } };
    let (ps, pe) = month_bounds(prev);
    let (stock_value, low_stock_count) = crate::items::stock_summary(conn, business_id)?;
    let received_this_month = conn.query_row(
        "SELECT coalesce(sum(amount), 0) FROM payments WHERE business_id = ?1 AND direction = 'in' AND payment_date BETWEEN ?2 AND ?3",
        params![business_id, ms.iso(), me.iso()],
        |r| r.get(0),
    )?;
    Ok(DashboardSummary {
        cash_in_hand: balance_by_key_pattern(conn, business_id, "cash")?,
        bank_balance: balance_by_key_pattern(conn, business_id, "bank:%")?,
        receivable: balance_by_key_pattern(conn, business_id, "receivable")?,
        payable: balance_by_key_pattern(conn, business_id, "payable")?,
        bank_account_count,
        stock_value,
        low_stock_count,
        sales_this_month: sales_between(conn, business_id, &ms.iso(), &me.iso())?,
        sales_last_month: sales_between(conn, business_id, &ps.iso(), &pe.iso())?,
        received_this_month,
    })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrendPoint {
    /// ISO date (daily buckets) or first day of month (monthly buckets).
    pub key: String,
    pub sales: i64,
    pub received: i64,
    pub invoices: i64,
}

/// Sales and money received per bucket.
/// `period`: "week" (last 7 days), "month" (this month, daily), "year" (this financial year, monthly).
pub fn sales_trend(conn: &Connection, business_id: &str, period: &str) -> Result<Vec<TrendPoint>> {
    let today = common::today(conn)?;
    let monthly = period == "year";
    let mut keys: Vec<Date> = vec![];
    match period {
        "week" => {
            let mut d = today;
            let mut back = vec![d];
            for _ in 0..6 {
                d = prev_day(d);
                back.push(d);
            }
            back.reverse();
            keys = back;
        }
        "month" => {
            let mut d = Date { day: 1, ..today };
            while d <= today {
                keys.push(d);
                d = d.next_day();
            }
        }
        "year" => {
            let ctx = common::business_ctx(conn, business_id)?;
            let fy = financial_year_for(today, ctx.fy_start_month)?;
            for i in 0..12 {
                keys.push(fy.start.month_start_plus(i));
            }
        }
        _ => return Err(DbError::Validation("Unknown period".into())),
    }
    let (from, to) = match (keys.first(), keys.last()) {
        (Some(f), Some(l)) if monthly => (f.iso(), month_bounds(*l).1.iso()),
        (Some(f), Some(l)) => (f.iso(), l.iso()),
        _ => return Ok(vec![]),
    };
    let bucket = if monthly { "substr(%COL%, 1, 7) || '-01'" } else { "%COL%" };
    let sales_sql = format!(
        "SELECT {b}, sum(grand_total), count(*) FROM documents
         WHERE business_id = ?1 AND doc_type = 'sale_invoice' AND status = 'issued' AND doc_date BETWEEN ?2 AND ?3 GROUP BY 1",
        b = bucket.replace("%COL%", "doc_date")
    );
    let pay_sql = format!(
        "SELECT {b}, sum(amount) FROM payments
         WHERE business_id = ?1 AND direction = 'in' AND payment_date BETWEEN ?2 AND ?3 GROUP BY 1",
        b = bucket.replace("%COL%", "payment_date")
    );
    let mut points: Vec<TrendPoint> =
        keys.iter().map(|k| TrendPoint { key: k.iso(), sales: 0, received: 0, invoices: 0 }).collect();
    let mut stmt = conn.prepare(&sales_sql)?;
    let rows = stmt.query_map(params![business_id, from, to], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?)))?;
    for row in rows {
        let (k, s, n) = row?;
        if let Some(p) = points.iter_mut().find(|p| p.key == k) {
            p.sales = s;
            p.invoices = n;
        }
    }
    let mut stmt = conn.prepare(&pay_sql)?;
    let rows = stmt.query_map(params![business_id, from, to], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
    for row in rows {
        let (k, a) = row?;
        if let Some(p) = points.iter_mut().find(|p| p.key == k) {
            p.received = a;
        }
    }
    Ok(points)
}

fn prev_day(d: Date) -> Date {
    if d.day > 1 {
        Date { day: d.day - 1, ..d }
    } else if d.month > 1 {
        Date { month: d.month - 1, day: stella_core::calendar::days_in_month(d.year, d.month - 1), ..d }
    } else {
        Date { year: d.year - 1, month: 12, day: 31 }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentTxn {
    pub id: String,
    pub kind: String,
    pub number: String,
    pub date: String,
    pub party_name: String,
    pub amount: i64,
    pub status: String,
}

pub fn recent(conn: &Connection, business_id: &str, limit: i64) -> Result<Vec<RecentTxn>> {
    let mut stmt = conn.prepare(
        "SELECT id, kind, number, date, party_name, amount, status FROM (
            SELECT id, doc_type AS kind, doc_number AS number, doc_date AS date, party_name, grand_total AS amount, status, created_at
            FROM documents WHERE business_id = ?1
            UNION ALL
            SELECT id, 'payment_' || direction, receipt_number, payment_date, party_name, amount, 'recorded', created_at
            FROM payments WHERE business_id = ?1
         ) ORDER BY created_at DESC LIMIT ?2",
    )?;
    let rows = stmt.query_map(params![business_id, limit.clamp(1, 50)], |r| {
        Ok(RecentTxn {
            id: r.get(0)?,
            kind: r.get(1)?,
            number: r.get(2)?,
            date: r.get(3)?,
            party_name: r.get(4)?,
            amount: r.get(5)?,
            status: r.get(6)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overdue {
    pub document_id: String,
    pub doc_number: String,
    pub party_id: Option<String>,
    pub party_name: String,
    pub party_phone: Option<String>,
    pub due_date: String,
    pub days_overdue: i64,
    pub balance: i64,
}

/// Unpaid sale invoices past their due date (or 30 days old when no due date was set).
pub fn overdue(conn: &Connection, business_id: &str, limit: i64) -> Result<Vec<Overdue>> {
    let sql = format!(
        "SELECT d.id, d.doc_number, d.party_id, d.party_name, p.phone,
                coalesce(d.due_date, date(d.doc_date, '+30 days')) AS due,
                CAST(julianday(date('now', 'localtime')) - julianday(coalesce(d.due_date, date(d.doc_date, '+30 days'))) AS INTEGER),
                {} AS bal
         FROM documents d LEFT JOIN parties p ON p.id = d.party_id
         WHERE d.business_id = ?1 AND d.doc_type = 'sale_invoice' AND d.status = 'issued' AND d.party_id IS NOT NULL
           AND coalesce(d.due_date, date(d.doc_date, '+30 days')) < date('now', 'localtime') AND bal > 0
         ORDER BY due LIMIT ?2",
        crate::payments::OUTSTANDING_SQL
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![business_id, limit.clamp(1, 200)], |r| {
        Ok(Overdue {
            document_id: r.get(0)?,
            doc_number: r.get(1)?,
            party_id: r.get(2)?,
            party_name: r.get(3)?,
            party_phone: r.get(4)?,
            due_date: r.get(5)?,
            days_overdue: r.get(6)?,
            balance: r.get(7)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::tests::rice;
    use crate::parties::tests::customer;
    use crate::documents::tests::{doc, line};
    use crate::testutil::setup;
    use crate::{documents, items, parties};

    #[test]
    fn trend_and_summary_reflect_sales() {
        let (conn, uid, bid) = setup();
        let it = items::create(&conn, &bid, &uid, &rice()).unwrap();
        let p = parties::create(&conn, &bid, &uid, &customer("Anil")).unwrap();
        let today = common::today(&conn).unwrap().iso();
        let mut inv = doc(Some(p.id.clone()), vec![line(&it.id, 2_000, 100_00)]);
        inv.doc_date = today.clone();
        documents::create(&conn, &bid, &uid, "sale_invoice", &inv).unwrap();

        let s = summary(&conn, &bid).unwrap();
        assert_eq!(s.sales_this_month, 210_00);
        assert_eq!(s.receivable, Paise(210_00));
        assert_eq!(s.stock_value, 18_000 * 90_00 / 1000);

        let week = sales_trend(&conn, &bid, "week").unwrap();
        assert_eq!(week.len(), 7);
        assert_eq!(week.last().unwrap().key, today);
        assert_eq!(week.last().unwrap().sales, 210_00);
        let year = sales_trend(&conn, &bid, "year").unwrap();
        assert_eq!(year.len(), 12);
        assert_eq!(year.iter().map(|p| p.sales).sum::<i64>(), 210_00);
        assert!(sales_trend(&conn, &bid, "decade").is_err());
        assert_eq!(recent(&conn, &bid, 10).unwrap().len(), 1);
    }

    #[test]
    fn prev_day_wraps() {
        assert_eq!(prev_day(Date::new(2027, 1, 1).unwrap()).iso(), "2026-12-31");
        assert_eq!(prev_day(Date::new(2028, 3, 1).unwrap()).iso(), "2028-02-29");
    }
}
