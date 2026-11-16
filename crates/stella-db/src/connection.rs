//! Opening the encrypted database and running migrations.

use std::path::{Path, PathBuf};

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

/// Folder (next to the database) that holds the copies taken before each upgrade.
pub const UPGRADE_COPY_DIR: &str = "upgrade-backups";
/// How many pre-upgrade copies are kept; older ones are removed.
pub const UPGRADE_COPIES_KEPT: usize = 5;

/// Opens (or creates) the encrypted database at `path` and applies pending migrations.
///
/// If an existing database needs upgrading, an exact copy of the file is saved in
/// `upgrade-backups/` first. The copy stays encrypted with the same key. If the copy
/// cannot be saved, the upgrade is not attempted and the database is left untouched.
pub fn open(path: &Path, key: &DbKey) -> Result<Connection> {
    let conn = Connection::open(path)?;
    configure(&conn, key)?;
    let current = applied_version(&conn)?;
    if current > 0 && current < latest_schema_version() {
        save_upgrade_copy(&conn, path, current)?;
    }
    migrate(&conn)?;
    Ok(conn)
}

/// Highest applied migration, or 0 for a brand-new file.
fn applied_version(conn: &Connection) -> Result<i64> {
    let has_table: bool = conn.query_row(
        "SELECT count(*) > 0 FROM sqlite_master WHERE type = 'table' AND name = 'schema_migrations'",
        [],
        |r| r.get(0),
    )?;
    if !has_table {
        return Ok(0);
    }
    schema_version(conn)
}

/// Copies the database file before an upgrade and keeps only the newest copies.
fn save_upgrade_copy(conn: &Connection, path: &Path, current: i64) -> Result<PathBuf> {
    let fail = |e: std::io::Error| DbError::SafetyCopy(e.to_string());
    // Move everything from the write-ahead log into the main file so one file is a complete copy.
    let (busy, _, _): (i64, i64, i64) =
        conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    if busy != 0 {
        return Err(DbError::SafetyCopy("database busy".into()));
    }
    let dir = path.parent().unwrap_or(Path::new(".")).join(UPGRADE_COPY_DIR);
    std::fs::create_dir_all(&dir).map_err(fail)?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let name = format!("stella-{stamp:015}-schema{current}-before-schema{}.db", latest_schema_version());
    let target = dir.join(&name);
    let partial = dir.join(format!("{name}.partial"));
    // Copy through std file handles: on Windows they open with read/write sharing, so the copy
    // works while this connection holds the database open (plain CopyFile can be refused).
    {
        let mut src = std::fs::File::open(path).map_err(fail)?;
        let mut dst = std::fs::File::create(&partial).map_err(fail)?;
        std::io::copy(&mut src, &mut dst).map_err(fail)?;
        dst.sync_all().map_err(fail)?;
    }
    let original = std::fs::metadata(path).map_err(fail)?.len();
    let copied = std::fs::metadata(&partial).map_err(fail)?.len();
    if original != copied {
        let _ = std::fs::remove_file(&partial);
        return Err(DbError::SafetyCopy("copy is incomplete".into()));
    }
    std::fs::rename(&partial, &target).map_err(fail)?;
    prune_upgrade_copies(&dir);
    Ok(target)
}

/// Keeps the newest `UPGRADE_COPIES_KEPT` copies. Failures here never block opening.
fn prune_upgrade_copies(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut copies: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("stella-") && n.ends_with(".db"))
        })
        .collect();
    // Names start with a zero-padded timestamp, so name order is age order.
    copies.sort();
    let excess = copies.len().saturating_sub(UPGRADE_COPIES_KEPT);
    for old in &copies[..excess] {
        let _ = std::fs::remove_file(old);
    }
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
    apply_migrations(conn, MIGRATIONS)?;
    crate::permissions::sync_catalogue(conn)?;
    Ok(())
}

fn apply_migrations(conn: &Connection, migrations: &[Migration]) -> Result<()> {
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

    for m in migrations {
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

    /// Builds a file that looks like one made by an older Stella (only the first `n` migrations).
    fn old_version_file(path: &Path, key: &DbKey, n: usize) {
        let conn = Connection::open(path).unwrap();
        configure(&conn, key).unwrap();
        apply_migrations(&conn, &MIGRATIONS[..n]).unwrap();
        conn.execute("INSERT INTO app_meta (key, value) VALUES ('probe', 'OLD-DATA')", []).unwrap();
    }

    fn copies(dir: &Path) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = std::fs::read_dir(dir.join(UPGRADE_COPY_DIR))
            .map(|r| r.filter_map(|e| e.ok().map(|e| e.path())).collect())
            .unwrap_or_default();
        v.sort();
        v
    }

    #[test]
    fn upgrade_saves_a_working_copy_first() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("stella.db");
        let key = DbKey::generate().unwrap();
        let old = MIGRATIONS.len() - 1;
        old_version_file(&path, &key, old);

        let conn = open(&path, &key).unwrap();
        assert_eq!(schema_version(&conn).unwrap(), latest_schema_version());
        drop(conn);

        let saved = copies(dir.path());
        assert_eq!(saved.len(), 1, "exactly one safety copy");
        let name = saved[0].file_name().unwrap().to_str().unwrap();
        assert!(name.contains(&format!("schema{old}-before-schema{}", latest_schema_version())), "{name}");

        // The copy is still encrypted, opens with the same key, and holds the old data at the old schema.
        let bytes = std::fs::read(&saved[0]).unwrap();
        assert!(!bytes.starts_with(b"SQLite format 3"));
        let c = Connection::open(&saved[0]).unwrap();
        configure(&c, &key).unwrap();
        assert_eq!(schema_version(&c).unwrap(), old as i64);
        let v: String = c.query_row("SELECT value FROM app_meta WHERE key='probe'", [], |r| r.get(0)).unwrap();
        assert_eq!(v, "OLD-DATA");
        assert!(matches!(configure(&Connection::open(&saved[0]).unwrap(), &DbKey::generate().unwrap()), Err(DbError::BadKey)));
    }

    #[test]
    fn no_copy_for_new_or_current_database() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("stella.db");
        let key = DbKey::generate().unwrap();
        drop(open(&path, &key).unwrap()); // brand new
        drop(open(&path, &key).unwrap()); // already up to date
        assert!(copies(dir.path()).is_empty());
    }

    #[test]
    fn only_newest_copies_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("stella.db");
        let key = DbKey::generate().unwrap();
        let backups = dir.path().join(UPGRADE_COPY_DIR);
        std::fs::create_dir_all(&backups).unwrap();
        for i in 0..7 {
            std::fs::write(backups.join(format!("stella-{i:015}-schema1-before-schema2.db")), b"x").unwrap();
        }
        std::fs::write(backups.join("notes.txt"), b"keep me").unwrap();
        old_version_file(&path, &key, 1);
        drop(open(&path, &key).unwrap());

        let kept = copies(dir.path());
        let dbs: Vec<_> = kept.iter().filter(|p| p.extension().is_some_and(|e| e == "db")).collect();
        assert_eq!(dbs.len(), UPGRADE_COPIES_KEPT);
        assert!(dbs.last().unwrap().to_str().unwrap().contains("schema1-before"), "newest copy kept");
        assert!(!dbs.iter().any(|p| p.to_str().unwrap().contains("stella-000000000000000-")), "oldest removed");
        assert!(backups.join("notes.txt").exists(), "other files untouched");
    }

    #[test]
    fn debug_never_prints_key() {
        let k = DbKey::generate().unwrap();
        assert_eq!(format!("{k:?}"), "DbKey(**redacted**)");
    }
}
