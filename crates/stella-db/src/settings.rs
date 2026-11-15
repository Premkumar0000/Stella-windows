//! Business preferences, numbering prefixes and staff accounts.

use std::collections::BTreeMap;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use stella_core::calendar::financial_year_for;

use crate::audit::{self, AuditEvent};
use crate::auth;
use crate::common;
use crate::error::{DbError, Result};
use crate::ids::new_id;

/// Allowed preference keys and their maximum length.
const KEYS: &[(&str, usize)] = &[
    ("invoice_terms", 1000),
    ("invoice_footer", 300),
    ("signature_name", 80),
    ("print_bank_account", 64),
    ("invoice_theme", 20),
    ("paper_size", 10),
    ("show_upi_qr", 5),
];

pub fn get_all(conn: &Connection, business_id: &str) -> Result<BTreeMap<String, String>> {
    let mut stmt = conn.prepare("SELECT key, value FROM business_settings WHERE business_id = ?1")?;
    let rows = stmt.query_map([business_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

pub fn set(conn: &Connection, business_id: &str, user_id: &str, key: &str, value: &str) -> Result<()> {
    let value = value.trim();
    let tx = conn.unchecked_transaction()?;
    if let Some(doc_type) = key.strip_prefix("prefix:") {
        crate::documents::kind(doc_type)?;
        let ok = value.len() <= 8 && value.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '/'));
        if !ok {
            return Err(DbError::Validation("Prefix can have up to 8 letters, numbers, - or /".into()));
        }
        // Apply to the current financial year's series too (numbers already issued keep their prefix).
        let ctx = common::business_ctx(&tx, business_id)?;
        let fy = financial_year_for(common::today(&tx)?, ctx.fy_start_month)?.label();
        tx.execute(
            "UPDATE document_series SET prefix = ?4 WHERE business_id = ?1 AND doc_type = ?2 AND fy_label = ?3",
            params![business_id, doc_type, fy, value],
        )?;
    } else {
        let max = KEYS.iter().find(|(k, _)| *k == key).map(|(_, m)| *m).ok_or_else(|| DbError::Validation("Unknown setting".into()))?;
        if value.chars().count() > max {
            return Err(DbError::Validation(format!("Must be at most {max} characters")));
        }
    }
    tx.execute(
        "INSERT INTO business_settings (business_id, key, value) VALUES (?1, ?2, ?3)
         ON CONFLICT (business_id, key) DO UPDATE SET value = excluded.value, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
        params![business_id, key, value],
    )?;
    audit::append(
        &tx,
        &AuditEvent { user_id: Some(user_id), business_id: Some(business_id), action: "settings.update", entity_type: Some("setting"), entity_id: Some(key), details: None },
    )?;
    tx.commit()?;
    Ok(())
}

/// Stores the business logo (PNG or JPEG, up to 512 KB). The type is checked from the file's bytes.
pub fn set_logo(conn: &Connection, business_id: &str, user_id: &str, bytes: &[u8]) -> Result<()> {
    if bytes.len() > 512 * 1024 {
        return Err(DbError::Validation("Logo must be smaller than 512 KB".into()));
    }
    let mime = if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else {
        return Err(DbError::Validation("Logo must be a PNG or JPEG image".into()));
    };
    conn.execute(
        "INSERT INTO business_logos (business_id, mime, data) VALUES (?1, ?2, ?3)
         ON CONFLICT (business_id) DO UPDATE SET mime = excluded.mime, data = excluded.data, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
        params![business_id, mime, bytes],
    )?;
    audit::append(conn, &AuditEvent { user_id: Some(user_id), business_id: Some(business_id), action: "business.logo", entity_type: Some("business"), entity_id: Some(business_id), details: None })?;
    Ok(())
}

pub fn get_logo(conn: &Connection, business_id: &str) -> Result<Option<(String, Vec<u8>)>> {
    Ok(conn.query_row("SELECT mime, data FROM business_logos WHERE business_id = ?1", [business_id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
}

pub fn remove_logo(conn: &Connection, business_id: &str) -> Result<()> {
    conn.execute("DELETE FROM business_logos WHERE business_id = ?1", [business_id])?;
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StaffUser {
    pub id: String,
    pub username: String,
    pub display_name: String,
    pub is_owner: bool,
    pub status: String,
    pub role_key: Option<String>,
    pub role_name: Option<String>,
    pub last_login_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleInfo {
    pub id: String,
    pub key: Option<String>,
    pub name: String,
    pub permissions: Vec<String>,
}

pub fn roles(conn: &Connection, business_id: &str) -> Result<Vec<RoleInfo>> {
    let mut stmt = conn.prepare("SELECT id, builtin_key, name FROM roles WHERE business_id = ?1 ORDER BY rowid")?;
    let base: Vec<(String, Option<String>, String)> =
        stmt.query_map([business_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<std::result::Result<_, _>>()?;
    let mut out = vec![];
    for (id, key, name) in base {
        let mut p = conn.prepare("SELECT permission_key FROM role_permissions WHERE role_id = ?1 ORDER BY permission_key")?;
        let permissions = p.query_map([&id], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
        out.push(RoleInfo { id, key, name, permissions });
    }
    Ok(out)
}

pub fn users(conn: &Connection, business_id: &str) -> Result<Vec<StaffUser>> {
    let mut stmt = conn.prepare(
        "SELECT u.id, u.username, u.display_name, u.is_owner, u.status, r.builtin_key, r.name, u.last_login_at
         FROM users u LEFT JOIN user_business_roles ubr ON ubr.user_id = u.id AND ubr.business_id = ?1
         LEFT JOIN roles r ON r.id = ubr.role_id
         WHERE u.is_owner = 1 OR ubr.business_id IS NOT NULL
         ORDER BY u.is_owner DESC, u.display_name COLLATE NOCASE",
    )?;
    let rows = stmt.query_map([business_id], |r| {
        Ok(StaffUser {
            id: r.get(0)?,
            username: r.get(1)?,
            display_name: r.get(2)?,
            is_owner: r.get(3)?,
            status: r.get(4)?,
            role_key: r.get(5)?,
            role_name: r.get(6)?,
            last_login_at: r.get(7)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewStaff {
    pub username: String,
    pub display_name: String,
    pub password: String,
    pub role_key: String,
}

fn role_id(conn: &Connection, business_id: &str, role_key: &str) -> Result<String> {
    if role_key == "owner" {
        return Err(DbError::Validation("There can be only one owner".into()));
    }
    conn.query_row("SELECT id FROM roles WHERE business_id = ?1 AND builtin_key = ?2", params![business_id, role_key], |r| r.get(0))
        .optional()?
        .ok_or_else(|| DbError::Validation("Choose a role".into()))
}

pub fn add_user(conn: &Connection, business_id: &str, actor: &str, s: &NewStaff) -> Result<StaffUser> {
    let username = auth::validate_username(&s.username)?;
    let name = common::required_text(&s.display_name, "the person's name", 80)?;
    auth::validate_password(&s.password)?;
    let tx = conn.unchecked_transaction()?;
    let rid = role_id(&tx, business_id, &s.role_key)?;
    let taken: bool = tx.query_row("SELECT EXISTS (SELECT 1 FROM users WHERE username = ?1)", [&username], |r| r.get(0))?;
    if taken {
        return Err(DbError::Conflict("That username is taken".into()));
    }
    let id = new_id();
    tx.execute(
        "INSERT INTO users (id, username, display_name, password_hash) VALUES (?1, ?2, ?3, ?4)",
        params![id, username, name, auth::hash_secret(&s.password)?],
    )?;
    tx.execute("INSERT INTO user_business_roles (user_id, business_id, role_id) VALUES (?1, ?2, ?3)", params![id, business_id, rid])?;
    audit::append(
        &tx,
        &AuditEvent { user_id: Some(actor), business_id: Some(business_id), action: "user.add", entity_type: Some("user"), entity_id: Some(&id), details: Some(&format!("role={}", s.role_key)) },
    )?;
    tx.commit()?;
    users(conn, business_id)?.into_iter().find(|u| u.id == id).ok_or(DbError::NotFound)
}

fn guard_not_owner(conn: &Connection, user_id: &str) -> Result<()> {
    let owner: bool = conn.query_row("SELECT is_owner FROM users WHERE id = ?1", [user_id], |r| r.get(0)).map_err(|_| DbError::NotFound)?;
    if owner {
        return Err(DbError::Validation("The owner account cannot be changed here".into()));
    }
    Ok(())
}

pub fn set_role(conn: &Connection, business_id: &str, actor: &str, user_id: &str, role_key: &str) -> Result<()> {
    guard_not_owner(conn, user_id)?;
    let tx = conn.unchecked_transaction()?;
    let rid = role_id(&tx, business_id, role_key)?;
    tx.execute(
        "INSERT INTO user_business_roles (user_id, business_id, role_id) VALUES (?1, ?2, ?3)
         ON CONFLICT (user_id, business_id) DO UPDATE SET role_id = excluded.role_id",
        params![user_id, business_id, rid],
    )?;
    audit::append(&tx, &AuditEvent { user_id: Some(actor), business_id: Some(business_id), action: "user.set_role", entity_type: Some("user"), entity_id: Some(user_id), details: Some(&format!("role={role_key}")) })?;
    tx.commit()?;
    Ok(())
}

pub fn set_status(conn: &Connection, business_id: &str, actor: &str, user_id: &str, active: bool) -> Result<()> {
    guard_not_owner(conn, user_id)?;
    let tx = conn.unchecked_transaction()?;
    tx.execute("UPDATE users SET status = ?2 WHERE id = ?1", params![user_id, if active { "active" } else { "disabled" }])?;
    audit::append(&tx, &AuditEvent { user_id: Some(actor), business_id: Some(business_id), action: if active { "user.enable" } else { "user.disable" }, entity_type: Some("user"), entity_id: Some(user_id), details: None })?;
    tx.commit()?;
    Ok(())
}

pub fn reset_password(conn: &Connection, business_id: &str, actor: &str, user_id: &str, new_password: &str) -> Result<()> {
    guard_not_owner(conn, user_id)?;
    auth::validate_password(new_password)?;
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "UPDATE users SET password_hash = ?2, failed_attempts = 0, locked_until = NULL WHERE id = ?1",
        params![user_id, auth::hash_secret(new_password)?],
    )?;
    audit::append(&tx, &AuditEvent { user_id: Some(actor), business_id: Some(business_id), action: "user.reset_password", entity_type: Some("user"), entity_id: Some(user_id), details: None })?;
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::setup;
    use crate::{documents, permissions};

    #[test]
    fn staff_and_settings() {
        let (conn, uid, bid) = setup();
        let s = add_user(&conn, &bid, &uid, &NewStaff { username: "sita".into(), display_name: "Sita".into(), password: "counter-1".into(), role_key: "salesperson".into() }).unwrap();
        assert_eq!(s.role_key.as_deref(), Some("salesperson"));
        assert!(permissions::require(&conn, &s.id, &bid, "sales.create").is_ok());
        assert!(permissions::require(&conn, &s.id, &bid, "reports.view_profit").is_err());
        set_role(&conn, &bid, &uid, &s.id, "accountant").unwrap();
        assert!(permissions::require(&conn, &s.id, &bid, "reports.view_profit").is_ok());
        set_status(&conn, &bid, &uid, &s.id, false).unwrap();
        assert!(auth::login(&conn, "sita", "counter-1", 0).is_err());
        assert!(set_status(&conn, &bid, &uid, &uid, false).is_err(), "owner is protected");
        assert_eq!(users(&conn, &bid).unwrap().len(), 2);

        set(&conn, &bid, &uid, "invoice_terms", "Goods once sold will not be taken back.").unwrap();
        assert!(set(&conn, &bid, &uid, "unknown", "x").is_err());
        set(&conn, &bid, &uid, "prefix:sale_invoice", "INV/").unwrap();
        assert!(set(&conn, &bid, &uid, "prefix:sale_invoice", "BAD PREFIX!").is_err());
        let it = crate::items::create(&conn, &bid, &uid, &crate::items::tests::rice()).unwrap();
        let mut d = documents::tests::doc(None, vec![documents::tests::line(&it.id, 1_000, 100_00)]);
        d.doc_date = common::today(&conn).unwrap().iso();
        d.received = Some(documents::ReceivedInput { amount: 105_00, mode: "cash".into(), bank_account_id: None, reference: None });
        assert_eq!(documents::create(&conn, &bid, &uid, "sale_invoice", &d).unwrap().doc_number, "INV/1");
        assert_eq!(get_all(&conn, &bid).unwrap().len(), 2);
    }
}
