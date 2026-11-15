//! Stella's local database layer.
//!
//! - SQLCipher-encrypted SQLite (key supplied by the caller, normally from the OS keychain).
//! - Checksummed, forward-only migrations.
//! - Repositories that enforce business rules from `stella-core` inside transactions.
//!
//! No function here accepts raw SQL from callers.

pub mod accounting;
pub mod audit;
pub mod backup;
pub mod auth;
pub mod banking;
pub mod business;
mod common;
pub mod connection;
pub mod dashboard;
pub mod demo;
pub mod documents;
pub mod error;
pub mod expenses;
pub mod gstr;
pub mod integrity;
pub mod items;
pub mod ledger;
pub mod parties;
pub mod payments;
pub mod permissions;
pub mod reports;
pub mod settings;
pub mod stock;

#[cfg(test)]
mod testutil {
    use crate::{auth, business, connection, Connection};

    pub fn setup_with(registration: &str) -> (Connection, String, String) {
        let conn = connection::open_in_memory().unwrap();
        let u = auth::create_owner(&conn, "ravi", "Ravi", "s3cure-pass").unwrap();
        let mut b = business::tests::sample();
        b.gst_registration = registration.into();
        if registration == "unregistered" {
            b.gstin = None;
        }
        let biz = business::create(&conn, &u.id, &b).unwrap();
        (conn, u.id, biz.id)
    }

    /// Owner + a regular GST business in Maharashtra (27).
    pub fn setup() -> (Connection, String, String) {
        setup_with("regular")
    }
}

mod ids {
    /// Time-ordered UUIDv7, safe to generate on many devices without coordination.
    pub fn new_id() -> String {
        uuid::Uuid::now_v7().to_string()
    }
}

pub use connection::{open, open_in_memory, DbKey};
pub use error::{DbError, Result};
pub use rusqlite::Connection;
/// Re-exported for parameter binding in the app's development self-tests.
pub use rusqlite::params;
