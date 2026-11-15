//! Shared validation and lookups used by several repositories.

use rusqlite::{params, Connection, OptionalExtension};
use stella_core::calendar::{financial_year_for, Date};

use crate::error::{DbError, Result};

pub fn clean(o: &Option<String>) -> Option<String> {
    o.as_ref().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

pub fn required_text(v: &str, what: &str, max: usize) -> Result<String> {
    let t = v.trim();
    if t.is_empty() || t.chars().count() > max {
        return Err(DbError::Validation(format!("Enter {what} (up to {max} characters)")));
    }
    Ok(t.to_string())
}

pub fn optional_text(v: &Option<String>, what: &str, max: usize) -> Result<Option<String>> {
    let c = clean(v);
    if let Some(t) = &c {
        if t.chars().count() > max {
            return Err(DbError::Validation(format!("{what} must be at most {max} characters")));
        }
    }
    Ok(c)
}

pub fn phone(v: &Option<String>) -> Result<Option<String>> {
    let p = clean(v).map(|p| p.replace([' ', '-'], ""));
    if let Some(p) = &p {
        let digits = p.strip_prefix("+91").unwrap_or(p);
        if digits.len() != 10 || !digits.chars().all(|c| c.is_ascii_digit()) {
            return Err(DbError::Validation("Phone must be a 10-digit Indian number".into()));
        }
    }
    Ok(p)
}

pub fn email(v: &Option<String>) -> Result<Option<String>> {
    let e = clean(v);
    if let Some(e) = &e {
        let ok = e.len() <= 254 && e.split_once('@').is_some_and(|(u, d)| !u.is_empty() && d.contains('.'));
        if !ok {
            return Err(DbError::Validation("Email address is not valid".into()));
        }
    }
    Ok(e)
}

pub fn non_negative(v: i64, what: &str) -> Result<i64> {
    if v < 0 {
        return Err(DbError::Validation(format!("{what} cannot be negative")));
    }
    Ok(v)
}

pub struct BusinessCtx {
    pub state_code: String,
    pub gst_registration: String,
    pub fy_start_month: u8,
}

impl BusinessCtx {
    /// Only regular GST registrations charge GST on sales.
    pub fn charges_gst(&self) -> bool {
        self.gst_registration == "regular"
    }
}

pub fn business_ctx(conn: &Connection, business_id: &str) -> Result<BusinessCtx> {
    conn.query_row(
        "SELECT state_code, gst_registration, fy_start_month FROM businesses WHERE id = ?1 AND archived_at IS NULL",
        [business_id],
        |r| Ok(BusinessCtx { state_code: r.get(0)?, gst_registration: r.get(1)?, fy_start_month: r.get(2)? }),
    )
    .optional()?
    .ok_or(DbError::NotFound)
}

/// Local date of this computer, as SQLite sees it.
pub fn today(conn: &Connection) -> Result<Date> {
    let s: String = conn.query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))?;
    Ok(Date::parse_iso(&s)?)
}

/// Allocates the next number in a series (no gaps; runs inside the caller's transaction).
pub fn next_number(conn: &Connection, business_id: &str, doc_type: &str, date: Date, default_prefix: &str) -> Result<String> {
    let ctx = business_ctx(conn, business_id)?;
    let fy = financial_year_for(date, ctx.fy_start_month)?.label();
    // A prefix chosen in Settings applies to new series.
    let custom: Option<String> = conn
        .query_row(
            "SELECT value FROM business_settings WHERE business_id = ?1 AND key = ?2",
            params![business_id, format!("prefix:{doc_type}")],
            |r| r.get(0),
        )
        .optional()?;
    let default_prefix = custom.as_deref().unwrap_or(default_prefix);
    conn.execute(
        "INSERT INTO document_series (business_id, doc_type, fy_label, prefix) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT DO NOTHING",
        params![business_id, doc_type, fy, default_prefix],
    )?;
    let (prefix, n): (String, i64) = conn.query_row(
        "UPDATE document_series SET next_number = next_number + 1
         WHERE business_id = ?1 AND doc_type = ?2 AND fy_label = ?3
         RETURNING prefix, next_number - 1",
        params![business_id, doc_type, fy],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(format!("{prefix}{n}"))
}

pub fn ensure_party_in_business(conn: &Connection, business_id: &str, party_id: &str) -> Result<()> {
    let ok: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM parties WHERE id = ?1 AND business_id = ?2 AND archived_at IS NULL)",
        params![party_id, business_id],
        |r| r.get(0),
    )?;
    if ok {
        Ok(())
    } else {
        Err(DbError::NotFound)
    }
}
