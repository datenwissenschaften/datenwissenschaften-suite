//! The suite's mailboxes. Fumi (文, letter), Tomo's mail section: sorts the Fastmail (JMAP, `jmap`) and iCloud (IMAP, `imap`) inboxes
//! into topic folders by the local rules (`config`), and forwards new company invoices to Xolo through
//! Fastmail (`run`), never twice (`sentlog`). Fumi is rule-based: no mail text goes
//! to an AI. Tsugi only reads: `Mailbox::recent` and `Mailbox::raw`.

pub mod config;
pub mod imap;
pub mod jmap;
pub mod letter;
pub mod run;
pub mod sentlog;

pub use config::{invoice_pdfs, Decision, How, Rules};
pub use letter::Letter;
pub use run::{run, BoxReport, Content, Forward, Header, Mailbox, Memory, Options, Outbox, Part, Report, SORTING_STOPPED};
pub use sentlog::SentLog;

/// What a refused login shows (translated by the Mail tab, which looks for it): the runtime copy in Credential Manager is stale.
pub const LOGIN_FAILED: &str = "login failed – reload from Vaultwarden";

/// `YYYY-MM-DD` (UTC midnight) or a full RFC 3339 time as a Unix time.
pub fn day(text: &str) -> Option<i64> {
    let t = text.trim();
    let full = if t.len() == 10 { format!("{t}T00:00:00Z") } else { t.to_string() };
    mail_parser::DateTime::parse_rfc3339(&full).filter(|d| d.is_valid()).map(|d| d.to_timestamp())
}

/// A Unix time as RFC 3339 in UTC (`2026-12-28T00:00:00Z`).
pub fn rfc3339(time: i64) -> String {
    mail_parser::DateTime::from_timestamp(time).to_rfc3339()
}
