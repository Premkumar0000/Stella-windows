//! Replacing the live database with a backup, safely.
//!
//! 1. The backup is validated and re-encrypted with this computer's key into a new file.
//! 2. The live database is checkpointed, closed and kept as `stella.db.before-restore-<time>`.
//! 3. The new file takes its place and is opened (older backups are migrated forward).
//! 4. If anything fails, the original file is put back.

use std::path::Path;

use crate::api::{ApiError, ApiResult};
use crate::keystore;
use crate::state::{AppState, DbState};

pub fn restore(state: &AppState, backup_path: &Path, password: &str) -> ApiResult<()> {
    let db_path = state.db_path.lock().map_err(|_| ApiError::internal())?.clone().ok_or_else(ApiError::internal)?;
    let dir = db_path.parent().ok_or_else(ApiError::internal)?.to_path_buf();
    let key = keystore::load().map_err(|_| ApiError::new("keystore", "Could not read the security key"))?;
    let staging = dir.join("stella.restoring.db");
    stella_db::backup::prepare_restore(backup_path, password, &staging, &key)?;

    let mut guard = state.db.lock().map_err(|_| ApiError::internal())?;
    if let DbState::Ready(conn) = &*guard {
        let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
    }
    // Close the live connection.
    *guard = DbState::Failed { code: "restoring", message: "Restoring a backup…".into() };

    let stamp = AppState::now_unix();
    let safety = dir.join(format!("stella.db.before-restore-{stamp}"));
    let fail = |msg: &str| ApiError::new("restore_failed", msg.to_string());
    std::fs::rename(&db_path, &safety).map_err(|_| fail("Could not set aside the current data. Nothing was changed."))?;
    for ext in ["-wal", "-shm"] {
        let _ = std::fs::remove_file(dir.join(format!("stella.db{ext}")));
    }
    if std::fs::rename(&staging, &db_path).is_err() {
        let _ = std::fs::rename(&safety, &db_path);
        *guard = reopen(&db_path, &key);
        return Err(fail("Could not put the backup in place. Your current data was kept."));
    }
    match stella_db::open(&db_path, &key) {
        Ok(conn) => {
            let healthy = stella_db::integrity::check(&conn).map(|r| r.sqlite_ok && r.foreign_keys_ok).unwrap_or(false);
            if !healthy {
                drop(conn);
                let _ = std::fs::remove_file(&db_path);
                let _ = std::fs::rename(&safety, &db_path);
                *guard = reopen(&db_path, &key);
                return Err(fail("The restored data failed integrity checks. Your previous data was put back."));
            }
            *guard = DbState::Ready(conn);
            Ok(())
        }
        Err(e) => {
            let _ = std::fs::remove_file(&db_path);
            let _ = std::fs::rename(&safety, &db_path);
            *guard = reopen(&db_path, &key);
            Err(ApiError::new(e.code(), format!("Restore failed: {} Your previous data was put back.", e.user_message())))
        }
    }
}

fn reopen(path: &Path, key: &stella_db::DbKey) -> DbState {
    match stella_db::open(path, key) {
        Ok(c) => DbState::Ready(c),
        Err(e) => DbState::Failed { code: e.code(), message: e.user_message() },
    }
}
