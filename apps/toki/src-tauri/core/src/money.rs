//! Money in integer euro cents.

use crate::error::invalid;
use crate::Result;
use suite_i18n::tr;

/// `95`, `95.5`, `95,50` or `€ 95.50` as cents. Negative amounts and fractions of a cent are rejected.
pub fn parse_euros(text: &str) -> Result<i64> {
    let amount = text.trim().trim_matches('€').trim();
    let (int, frac) = amount.split_once(['.', ',']).unwrap_or((amount, ""));
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if int.is_empty() || int.len() > 7 || frac.len() > 2 || !digits(int) || !digits(frac) {
        return invalid(tr!("\"{text}\" is not an amount in euros: write 95 or 95.50", text = text));
    }
    let cents = format!("{frac:0<2}").parse::<i64>().unwrap_or(0);
    Ok(int.parse::<i64>().unwrap_or(0) * 100 + cents)
}

/// Cents as euros with two decimals: 9550 → `95.50`.
pub fn euros(cents: i64) -> String {
    format!("{}.{:02}", cents / 100, cents % 100)
}
