//! Stella business rules. Pure functions only — no database, files, network or clock.
//! Everything here is deterministic and unit-tested so it can be reused by the desktop app,
//! future mobile apps and a future sync server.

pub mod calendar;
pub mod error;
pub mod gst;
pub mod gstin;
pub mod ledger;
pub mod money;
pub mod units;
pub mod words;

pub use error::CoreError;
pub use money::{Paise, Qty, Rate};
