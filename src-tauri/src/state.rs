//! Application state: one database connection and the signed-in session.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use stella_db::auth::UserInfo;
use stella_db::Connection;

use crate::api::ApiError;

/// Lock the screen after this much inactivity. The UI locks earlier on its own timer;
/// this is the backend's enforcement in case the UI is bypassed.
pub const IDLE_LOCK: Duration = Duration::from_secs(10 * 60);

pub struct Session {
    pub user: UserInfo,
    pub business_id: Option<String>,
    pub locked: bool,
    pub last_activity: Instant,
}

pub enum DbState {
    Ready(Connection),
    Failed { code: &'static str, message: String },
}

pub struct AppState {
    pub db: Mutex<DbState>,
    pub session: Mutex<Option<Session>>,
    /// Location of the live database file (inside the per-user app data folder).
    pub db_path: Mutex<Option<std::path::PathBuf>>,
    /// Backup file chosen in the native dialog, awaiting restore. Never supplied by the UI.
    pub pending_restore: Mutex<Option<std::path::PathBuf>>,
}

impl AppState {
    pub fn with_db<T>(&self, f: impl FnOnce(&Connection) -> Result<T, ApiError>) -> Result<T, ApiError> {
        let guard = self.db.lock().map_err(|_| ApiError::internal())?;
        match &*guard {
            DbState::Ready(conn) => f(conn),
            DbState::Failed { code, message } => Err(ApiError::new(code, message.clone())),
        }
    }

    /// Returns the active, unlocked session and refreshes its activity timer.
    /// Locks the session if it has been idle too long.
    pub fn active_session<T>(&self, f: impl FnOnce(&mut Session) -> Result<T, ApiError>) -> Result<T, ApiError> {
        let mut guard = self.session.lock().map_err(|_| ApiError::internal())?;
        let s = guard.as_mut().ok_or_else(|| ApiError::new("not_signed_in", "Please sign in"))?;
        if !s.locked && s.last_activity.elapsed() > IDLE_LOCK {
            s.locked = true;
        }
        if s.locked {
            return Err(ApiError::new("locked", "Stella is locked. Unlock to continue."));
        }
        s.last_activity = Instant::now();
        f(s)
    }

    pub fn now_unix() -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    }
}
