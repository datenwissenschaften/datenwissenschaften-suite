//! The one error type. `Invalid` messages break a rule and are shown to the user as they are.

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Invalid(String),
    #[error("{path} was written by a newer Toki (data format {found}, this Toki knows {known}). Update Toki to open it.")]
    NewerSchema { path: String, found: i64, known: i64 },
    #[error("{path} is not a Toki data file")]
    Foreign { path: String },
    #[error("{path} could not be opened: {reason}")]
    Open { path: String, reason: String },
    #[error("the data file could not be read or written: {0}")]
    Db(#[from] rusqlite::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn invalid<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(message.into()))
}
