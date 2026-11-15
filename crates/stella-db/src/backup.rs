//! Encrypted backups and safe restore.
//!
//! A backup is a complete SQLCipher database encrypted with a key derived from the user's backup
//! password (SQLCipher's PBKDF2-HMAC-SHA512 with a random per-file salt). It can be opened on any
//! computer with Stella and the password — it does not depend on this computer's keychain.

use std::path::Path;

use rusqlite::{params, Connection, OpenFlags};
use serde::Serialize;

use crate::connection::{latest_schema_version, DbKey};
use crate::error::{DbError, Result};
use crate::ids::new_id;

pub const EXTENSION: &str = "stellabackup";

fn check_password(p: &str) -> Result<()> {
    if p.chars().count() < 8 {
        return Err(DbError::Validation("Backup password must be at least 8 characters".into()));
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub created_at: String,
    pub schema_version: i64,
    pub businesses: Vec<String>,
    pub parties: i64,
    pub items: i64,
    pub documents: i64,
    pub size_bytes: u64,
}

/// Writes an encrypted copy of the whole database to `dest`.
pub fn create(conn: &Connection, dest: &Path, password: &str, user_id: Option<&str>, kind: &str) -> Result<BackupInfo> {
    check_password(password)?;
    if dest.exists() {
        std::fs::remove_file(dest).map_err(|e| DbError::Validation(format!("Cannot replace the existing file: {e}")))?;
    }
    let dest_str = dest.to_str().ok_or_else(|| DbError::Validation("Choose a different location".into()))?;
    conn.execute("ATTACH DATABASE ?1 AS bk KEY ?2", params![dest_str, password])?;
    let res = (|| -> Result<()> {
        conn.query_row("SELECT sqlcipher_export('bk')", [], |_| Ok(()))?;
        conn.execute(
            "INSERT OR REPLACE INTO bk.app_meta (key, value) VALUES ('backup_created_at', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
            [],
        )?;
        Ok(())
    })();
    conn.execute("DETACH DATABASE bk", [])?;
    res?;
    let size = std::fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
    conn.execute(
        "INSERT INTO backup_history (id, kind, file_name, size_bytes, created_by) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![new_id(), kind, dest.file_name().and_then(|f| f.to_str()).unwrap_or("backup"), size as i64, user_id],
    )?;
    inspect(dest, password)
}

fn open_backup(path: &Path, password: &str) -> Result<Connection> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    conn.pragma_update(None, "key", password)?;
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0))
        .map_err(|_| DbError::Validation("Wrong password, or this is not a Stella backup".into()))?;
    Ok(conn)
}

/// Opens a backup read-only and describes what is inside, without changing anything.
pub fn inspect(path: &Path, password: &str) -> Result<BackupInfo> {
    let conn = open_backup(path, password)?;
    let ok: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
    if ok != "ok" {
        return Err(DbError::Validation("This backup file is damaged".into()));
    }
    let schema_version: i64 = conn
        .query_row("SELECT coalesce(max(version), 0) FROM schema_migrations", [], |r| r.get(0))
        .map_err(|_| DbError::Validation("This is not a Stella backup".into()))?;
    let created_at: String = conn
        .query_row("SELECT value FROM app_meta WHERE key = 'backup_created_at'", [], |r| r.get(0))
        .unwrap_or_else(|_| "unknown".into());
    let mut stmt = conn.prepare("SELECT name FROM businesses WHERE archived_at IS NULL ORDER BY name")?;
    let businesses = stmt.query_map([], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
    let count = |t: &str| -> i64 { conn.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get(0)).unwrap_or(0) };
    Ok(BackupInfo {
        created_at,
        schema_version,
        businesses,
        parties: count("parties"),
        items: count("items"),
        documents: count("documents"),
        size_bytes: std::fs::metadata(path).map(|m| m.len()).unwrap_or(0),
    })
}

/// Re-encrypts a backup with this computer's database key into `out` (a new file).
/// The caller then swaps it in place of the live database after closing it.
pub fn prepare_restore(backup: &Path, password: &str, out: &Path, key: &DbKey) -> Result<BackupInfo> {
    let info = inspect(backup, password)?;
    if info.schema_version > latest_schema_version() {
        return Err(DbError::NewerSchema { found: info.schema_version, supported: latest_schema_version() });
    }
    if out.exists() {
        std::fs::remove_file(out).map_err(|e| DbError::Validation(e.to_string()))?;
    }
    // Work from a scratch in-memory connection: attach the backup (by password) and the new file
    // (by this computer's key), then copy everything across.
    let conn = Connection::open_in_memory()?;
    let src = backup.to_str().ok_or_else(|| DbError::Validation("Bad path".into()))?;
    let out_str = out.to_str().ok_or_else(|| DbError::Validation("Bad path".into()))?;
    conn.execute("ATTACH DATABASE ?1 AS bk KEY ?2", params![src, password])?;
    conn.execute(&format!("ATTACH DATABASE ?1 AS nw KEY \"x'{}'\"", key.to_hex()), [out_str])?;
    conn.query_row("SELECT sqlcipher_export('nw', 'bk')", [], |_| Ok(()))?;
    conn.execute("DETACH DATABASE nw", [])?;
    conn.execute("DETACH DATABASE bk", [])?;
    Ok(info)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection::open;
    use crate::{auth, business, integrity};

    #[test]
    fn backup_round_trip_with_password() {
        let dir = tempfile::tempdir().unwrap();
        let live = dir.path().join("stella.db");
        let key = DbKey::generate().unwrap();
        let conn = open(&live, &key).unwrap();
        let u = auth::create_owner(&conn, "ravi", "Ravi", "s3cure-pass").unwrap();
        business::create(&conn, &u.id, &business::tests::sample()).unwrap();

        let bk = dir.path().join("test.stellabackup");
        assert!(create(&conn, &bk, "short", None, "manual").is_err());
        let info = create(&conn, &bk, "backup-pass-1", Some(&u.id), "manual").unwrap();
        assert_eq!(info.businesses, vec!["Sharma Traders".to_string()]);
        let bytes = std::fs::read(&bk).unwrap();
        assert!(!bytes.starts_with(b"SQLite format 3"), "backup must be encrypted");
        assert!(inspect(&bk, "wrong-password").is_err());

        // Restore into a fresh file encrypted with a different computer's key.
        let other_key = DbKey::generate().unwrap();
        let restored = dir.path().join("restored.db");
        prepare_restore(&bk, "backup-pass-1", &restored, &other_key).unwrap();
        let r = open(&restored, &other_key).unwrap();
        assert_eq!(business::list_for_user(&r, &u.id).unwrap().len(), 1);
        assert!(integrity::check(&r).unwrap().is_healthy());
    }
}
