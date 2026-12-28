//! The one error type. `Invalid` messages break a rule and are shown to the user as they are.

use suite_i18n::tr;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Invalid(String),
    #[error("{}", tr!("{path} was written by a newer Toki (data format {found}, this Toki knows {known}). Update Toki to open it.", path = path, found = found, known = known))]
    NewerSchema { path: String, found: i64, known: i64 },
    #[error("{}", tr!("{path} is not a Toki data file", path = path))]
    Foreign { path: String },
    #[error("{}", tr!("{path} could not be opened: {reason}", path = path, reason = reason))]
    Open { path: String, reason: String },
    #[error("{}", tr!("the data file could not be read or written: {error}", error = .0))]
    Db(#[from] rusqlite::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn invalid<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(message.into()))
}
