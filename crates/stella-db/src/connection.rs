//! Opening the encrypted database and running migrations.

use std::path::Path;

use rusqlite::{Connection, OptionalExtension};
use sha2::{Digest, Sha256};

use crate::error::{DbError, Result};

struct Migration {
    version: i64,
    name: &'static str,
    sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[
    Migration { version: 1, name: "foundation", sql: include_str!("../migrations/0001_foundation.sql") },
    Migration {
        version: 2,
        name: "parties_items_sales",
        sql: include_str!("../migrations/0002_parties_items_sales.sql"),
    },
    Migration {
        version: 3,
        name: "documents_expenses_settings",
        sql: include_str!("../migrations/0003_documents_expenses_settings.sql"),
    },
    Migration {
        version: 4,
        name: "stock_banking_extras",
        sql: include_str!("../migrations/0004_stock_banking_extras.sql"),
    },
];

pub fn latest_schema_version() -> i64 {
    MIGRATIONS.last().map(|m| m.version).unwrap_or(0)
}

/// A 256-bit database key. Kept out of logs and `Debug` output.
pub struct DbKey([u8; 32]);

impl DbKey {
    pub fn from_bytes(b: [u8; 32]) -> Self {
        DbKey(b)
    }

    pub fn generate() -> Result<Self> {
        let mut b = [0u8; 32];
        getrandom::fill(&mut b).map_err(|e| DbError::Crypto(e.to_string()))?;
        Ok(DbKey(b))
    }

    pub fn to_hex(&self) -> String {
        hex::encode(self.0)
    }

    pub fn from_hex(s: &str) -> Result<Self> {
        let v = hex::decode(s).map_err(|_| DbError::BadKey)?;
        let arr: [u8; 32] = v.try_into().map_err(|_| DbError::BadKey)?;
        Ok(DbKey(arr))
    }
}

impl std::fmt::Debug for DbKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DbKey(**redacted**)")
    }
}

fn configure(conn: &Connection, key: &DbKey) -> Result<()> {
    // Raw 256-bit key: SQLCipher skips its own KDF for x'...' keys.
    conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", key.to_hex()))?;
    // Fails here if the key is wrong or the file is not a SQLCipher database.
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0))
        .map_err(|_| DbError::BadKey)?;
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
         PRAGMA journal_mode = WAL;
         PRAGMA synchronous = FULL;
         PRAGMA secure_delete = ON;
         PRAGMA busy_timeout = 5000;",
    )?;
    Ok(())
}

/// Opens (or creates) the encrypted database at `path` and applies pending migrations.
pub fn open(path: &Path, key: &DbKey) -> Result<Connection> {
    let conn = Connection::open(path)?;
    configure(&conn, key)?;
    migrate(&conn)?;
    Ok(conn)
}

/// In-memory encrypted database for tests.
pub fn open_in_memory() -> Result<Connection> {
    let conn = Connection::open_in_memory()?;
    configure(&conn, &DbKey::generate()?)?;
    migrate(&conn)?;
    Ok(conn)
}

fn checksum(sql: &str) -> String {
    hex::encode(Sha256::digest(sql.as_bytes()))
}

pub fn migrate(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version    INTEGER PRIMARY KEY,
            name       TEXT NOT NULL,
            checksum   TEXT NOT NULL,
            applied_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
        ) STRICT;",
    )?;

    let current: i64 = conn.query_row("SELECT coalesce(max(version), 0) FROM schema_migrations", [], |r| r.get(0))?;
    if current > latest_schema_version() {
        return Err(DbError::NewerSchema { found: current, supported: latest_schema_version() });
    }

    for m in MIGRATIONS {
        let applied: Option<String> = conn
            .query_row("SELECT checksum FROM schema_migrations WHERE version = ?1", [m.version], |r| r.get(0))
            .optional()?;
        match applied {
            Some(sum) if sum == checksum(m.sql) => continue,
            Some(_) => return Err(DbError::MigrationTampered(m.version)),
            None => {
                let tx = conn.unchecked_transaction()?;
                tx.execute_batch(m.sql)?;
                tx.execute(
                    "INSERT INTO schema_migrations (version, name, checksum) VALUES (?1, ?2, ?3)",
                    rusqlite::params![m.version, m.name, checksum(m.sql)],
                )?;
                tx.commit()?;
            }
        }
    }
    crate::permissions::sync_catalogue(conn)?;
    Ok(())
}

pub fn schema_version(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row("SELECT coalesce(max(version), 0) FROM schema_migrations", [], |r| r.get(0))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_apply_and_are_idempotent() {
        let conn = open_in_memory().unwrap();
        assert_eq!(schema_version(&conn).unwrap(), latest_schema_version());
        migrate(&conn).unwrap();
        assert_eq!(schema_version(&conn).unwrap(), latest_schema_version());
    }

    #[test]
    fn file_is_encrypted_and_wrong_key_fails() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("stella.db");
        let key = DbKey::generate().unwrap();
        {
            let conn = open(&path, &key).unwrap();
            conn.execute("INSERT INTO app_meta (key, value) VALUES ('probe', 'SECRET-MARKER-123')", []).unwrap();
            conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").unwrap();
        }
        let bytes = std::fs::read(&path).unwrap();
        assert!(!bytes.starts_with(b"SQLite format 3"), "file header must not be plaintext");
        assert!(!bytes.windows(17).any(|w| w == b"SECRET-MARKER-123"), "plaintext leaked to disk");

        let wrong = DbKey::generate().unwrap();
        assert!(matches!(open(&path, &wrong), Err(DbError::BadKey)));

        let conn = open(&path, &DbKey::from_hex(&key.to_hex()).unwrap()).unwrap();
        let v: String = conn.query_row("SELECT value FROM app_meta WHERE key='probe'", [], |r| r.get(0)).unwrap();
        assert_eq!(v, "SECRET-MARKER-123");
    }

    #[test]
    fn newer_schema_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("stella.db");
        let key = DbKey::generate().unwrap();
        {
            let conn = open(&path, &key).unwrap();
            conn.execute("INSERT INTO schema_migrations (version, name, checksum) VALUES (999, 'future', 'x')", []).unwrap();
        }
        assert!(matches!(open(&path, &key), Err(DbError::NewerSchema { found: 999, .. })));
    }

    #[test]
    fn debug_never_prints_key() {
        let k = DbKey::generate().unwrap();
        assert_eq!(format!("{k:?}"), "DbKey(**redacted**)");
    }
}
