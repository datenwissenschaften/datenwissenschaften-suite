//! Calendar months as the dashboard and reports use them.

use crate::error::invalid;
use crate::Result;
use chrono::{Months, NaiveDate};
use suite_i18n::tr;

/// `2026-03` as the first day of that month.
pub fn parse(text: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(&format!("{}-01", text.trim()), "%Y-%m-%d").or_else(|_| invalid(tr!("\"{text}\" is not a month (YYYY-MM)", text = text)))
}

/// The last day of the month that starts on `first`.
pub fn last_day(first: NaiveDate) -> NaiveDate {
    first
        .checked_add_months(Months::new(1))
        .and_then(|next| next.pred_opt())
        .unwrap_or(NaiveDate::MAX)
}

/// `March 2026`, always in English.
pub fn label(first: NaiveDate) -> String {
    first.format("%B %Y").to_string()
}
