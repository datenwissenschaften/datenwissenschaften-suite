//! Toki's rules for hours, rates, budgets and reports, kept in one SQLite file. Nothing here
//! needs a window, so the acceptance suite (`tests/features`) exercises it directly.
//!
//! Units: hours are integer quarter hours (1 quarter = 0.25 h), money is integer euro cents.

mod error;
mod store;

pub mod budget;
pub mod company;
pub mod customers;
pub mod dashboard;
pub mod duration;
pub mod entries;
pub mod money;
pub mod month;
pub mod projects;
pub mod rates;
pub mod report;
pub mod tasks;
pub mod week;

pub use error::{Error, Result};
pub use store::{Store, SCHEMA_VERSION};
