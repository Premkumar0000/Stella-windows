use stella_core::CoreError;

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("{0}")]
    Core(#[from] CoreError),
    #[error("{0}")]
    Validation(String),
    #[error("not found")]
    NotFound,
    #[error("{0}")]
    Conflict(String),
    #[error("username or password is incorrect")]
    InvalidCredentials,
    #[error("too many failed attempts; try again in {0} seconds")]
    LockedOut(i64),
    #[error("this user account is disabled")]
    UserDisabled,
    #[error("you do not have permission to do this")]
    PermissionDenied,
    #[error("the database could not be unlocked (wrong key or not a Stella database)")]
    BadKey,
    #[error("this database was created by a newer version of Stella (schema {found}, this app supports {supported})")]
    NewerSchema { found: i64, supported: i64 },
    #[error("migration {0} has changed since it was applied")]
    MigrationTampered(i64),
    #[error("security error: {0}")]
    Crypto(String),
    #[error("could not save a safety copy before upgrading: {0}")]
    SafetyCopy(String),
}

pub type Result<T> = std::result::Result<T, DbError>;

impl DbError {
    /// Stable machine-readable code for the UI. Internal details are never sent to the UI.
    pub fn code(&self) -> &'static str {
        match self {
            DbError::Sqlite(_) => "database",
            DbError::Core(_) | DbError::Validation(_) => "validation",
            DbError::NotFound => "not_found",
            DbError::Conflict(_) => "conflict",
            DbError::InvalidCredentials => "invalid_credentials",
            DbError::LockedOut(_) => "locked_out",
            DbError::UserDisabled => "user_disabled",
            DbError::PermissionDenied => "permission_denied",
            DbError::BadKey => "bad_key",
            DbError::NewerSchema { .. } => "newer_schema",
            DbError::MigrationTampered(_) => "migration_tampered",
            DbError::Crypto(_) => "security",
            DbError::SafetyCopy(_) => "upgrade_backup",
        }
    }

    /// Message safe to show to users (no SQL or file paths).
    pub fn user_message(&self) -> String {
        match self {
            DbError::Sqlite(_) => "Something went wrong while saving. Your data was not changed.".into(),
            DbError::Crypto(_) => "A security check failed. Your data was not changed.".into(),
            DbError::SafetyCopy(_) => "Stella could not save a safety copy of your data before updating it, so it \
                                       did not update. Your data was not changed. Free some disk space and open \
                                       Stella again."
                .into(),
            other => other.to_string(),
        }
    }
}
