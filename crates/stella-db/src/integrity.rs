//! Database health checks (used by "Verify data", before backups and after restores).

use rusqlite::Connection;

use crate::error::Result;

#[derive(Debug, Clone)]
pub struct IntegrityReport {
    pub sqlite_ok: bool,
    pub foreign_keys_ok: bool,
    pub unbalanced_entries: Vec<String>,
    pub audit_broken_at: Option<i64>,
}

impl IntegrityReport {
    pub fn is_healthy(&self) -> bool {
        self.sqlite_ok && self.foreign_keys_ok && self.unbalanced_entries.is_empty() && self.audit_broken_at.is_none()
    }
}

pub fn check(conn: &Connection) -> Result<IntegrityReport> {
    let ic: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    let fk_problems: i64 = {
        let mut stmt = conn.prepare("PRAGMA foreign_key_check")?;
        let mut rows = stmt.query([])?;
        let mut n = 0;
        while rows.next()?.is_some() {
            n += 1;
        }
        n
    };
    Ok(IntegrityReport {
        sqlite_ok: ic == "ok",
        foreign_keys_ok: fk_problems == 0,
        unbalanced_entries: crate::ledger::unbalanced_entries(conn)?,
        audit_broken_at: crate::audit::verify_chain(conn)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection::open_in_memory;

    #[test]
    fn fresh_database_is_healthy() {
        let conn = open_in_memory().unwrap();
        assert!(check(&conn).unwrap().is_healthy());
    }
}
