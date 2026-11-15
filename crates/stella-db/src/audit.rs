//! Tamper-evident audit log: each row's hash covers its content and the previous row's hash.
//! Editing or deleting a past row (outside SQLite triggers, e.g. with a hex editor and the key)
//! breaks the chain and is detected by [`verify_chain`].

use rusqlite::{params, Connection, OptionalExtension};
use sha2::{Digest, Sha256};

use crate::error::Result;

const GENESIS: &str = "0000000000000000000000000000000000000000000000000000000000000000";

pub struct AuditEvent<'a> {
    pub user_id: Option<&'a str>,
    pub business_id: Option<&'a str>,
    pub action: &'a str,
    pub entity_type: Option<&'a str>,
    pub entity_id: Option<&'a str>,
    /// Short JSON or text. Never put passwords, PINs or keys here.
    pub details: Option<&'a str>,
}

fn row_hash(prev: &str, at: &str, e: &AuditEvent) -> String {
    let mut h = Sha256::new();
    for part in [
        prev,
        at,
        e.user_id.unwrap_or(""),
        e.business_id.unwrap_or(""),
        e.action,
        e.entity_type.unwrap_or(""),
        e.entity_id.unwrap_or(""),
        e.details.unwrap_or(""),
    ] {
        h.update((part.len() as u64).to_le_bytes());
        h.update(part.as_bytes());
    }
    hex::encode(h.finalize())
}

pub fn append(conn: &Connection, e: &AuditEvent) -> Result<()> {
    let prev: String = conn
        .query_row("SELECT hash FROM audit_log ORDER BY seq DESC LIMIT 1", [], |r| r.get(0))
        .optional()?
        .unwrap_or_else(|| GENESIS.to_string());
    let at: String = conn.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')", [], |r| r.get(0))?;
    let hash = row_hash(&prev, &at, e);
    conn.execute(
        "INSERT INTO audit_log (at, user_id, business_id, action, entity_type, entity_id, details, prev_hash, hash)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![at, e.user_id, e.business_id, e.action, e.entity_type, e.entity_id, e.details, prev, hash],
    )?;
    Ok(())
}

/// Returns the sequence number of the first broken row, or `None` if the chain is intact.
pub fn verify_chain(conn: &Connection) -> Result<Option<i64>> {
    let mut stmt = conn.prepare(
        "SELECT seq, at, user_id, business_id, action, entity_type, entity_id, details, prev_hash, hash
         FROM audit_log ORDER BY seq",
    )?;
    let mut rows = stmt.query([])?;
    let mut prev = GENESIS.to_string();
    while let Some(r) = rows.next()? {
        let seq: i64 = r.get(0)?;
        let at: String = r.get(1)?;
        let user_id: Option<String> = r.get(2)?;
        let business_id: Option<String> = r.get(3)?;
        let action: String = r.get(4)?;
        let entity_type: Option<String> = r.get(5)?;
        let entity_id: Option<String> = r.get(6)?;
        let details: Option<String> = r.get(7)?;
        let prev_hash: String = r.get(8)?;
        let hash: String = r.get(9)?;
        let e = AuditEvent {
            user_id: user_id.as_deref(),
            business_id: business_id.as_deref(),
            action: &action,
            entity_type: entity_type.as_deref(),
            entity_id: entity_id.as_deref(),
            details: details.as_deref(),
        };
        if prev_hash != prev || row_hash(&prev, &at, &e) != hash {
            return Ok(Some(seq));
        }
        prev = hash;
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection::open_in_memory;

    fn ev(action: &str) -> AuditEvent<'_> {
        AuditEvent { user_id: Some("u1"), business_id: None, action, entity_type: None, entity_id: None, details: None }
    }

    #[test]
    fn chain_verifies_and_rows_are_append_only() {
        let conn = open_in_memory().unwrap();
        append(&conn, &ev("login")).unwrap();
        append(&conn, &ev("business.create")).unwrap();
        assert_eq!(verify_chain(&conn).unwrap(), None);
        assert!(conn.execute("UPDATE audit_log SET action = 'x'", []).is_err());
        assert!(conn.execute("DELETE FROM audit_log", []).is_err());
    }

    #[test]
    fn tampering_is_detected() {
        let conn = open_in_memory().unwrap();
        append(&conn, &ev("a")).unwrap();
        append(&conn, &ev("b")).unwrap();
        append(&conn, &ev("c")).unwrap();
        // Simulate an attacker bypassing the triggers.
        conn.execute_batch("DROP TRIGGER audit_log_no_update; UPDATE audit_log SET action = 'evil' WHERE seq = 2;")
            .unwrap();
        assert_eq!(verify_chain(&conn).unwrap(), Some(2));
    }
}
