//! Hours as the user types them, turned into whole quarter hours.

use crate::error::invalid;
use crate::Result;
use suite_i18n::tr;

/// The most one entry, and one day, may hold: 24 h.
pub const QUARTERS_PER_DAY: u32 = 96;

/// Budgets have no daily cap, only this sanity limit (100 000 h).
const MAX_BUDGET_QUARTERS: u32 = 400_000;

/// Parses `1:30`, `1.5`, `1,5`, `90m` or `2` into quarter hours, at most 24 h.
pub fn parse(text: &str) -> Result<u32> {
    parse_up_to(text, QUARTERS_PER_DAY, |text| tr!("\"{text}\" is more than 24 hours", text = text))
}

/// Hours typed for an entry: like [`parse`], but blank or zero mean 0, which removes it.
pub fn parse_entry(text: &str) -> Result<u32> {
    let text = text.trim();
    if text.is_empty() || as_quarters(text).is_some_and(|(num, _)| num == 0) {
        return Ok(0);
    }
    parse(text)
}

/// Like [`parse`], without the 24 h cap: for budgets.
pub fn parse_budget(text: &str) -> Result<u32> {
    parse_up_to(text, MAX_BUDGET_QUARTERS, |text| tr!("\"{text}\" is more than 100000 hours", text = text))
}

/// Quarter hours as hours with two decimals: 6 → `1.50`.
pub fn hours(quarters: u32) -> String {
    format!("{}.{:02}", quarters / 4, quarters % 4 * 25)
}

/// Hours inside a message, with the decimal sign of the user's language; reports and fields use [`hours`].
pub(crate) fn shown_hours(quarters: u32) -> String {
    hours(quarters).replace('.', &tr!("."))
}

fn parse_up_to(text: &str, max: u32, too_much: impl Fn(&str) -> String) -> Result<u32> {
    let text = text.trim();
    let Some((num, den)) = as_quarters(text) else {
        return invalid(tr!("\"{text}\" is not a duration: write 1:30, 1.5, 90m or 2", text = text));
    };
    if num % den != 0 {
        return invalid(tr!("\"{text}\" is not a whole quarter hour (0:15)", text = text));
    }
    match u32::try_from(num / den) {
        Ok(0) => invalid(tr!("\"{text}\": hours must be more than zero", text = text)),
        Ok(quarters) if quarters <= max => Ok(quarters),
        _ => invalid(too_much(text)),
    }
}

/// The amount as the fraction `num / den` of quarter hours, if the text is one.
fn as_quarters(text: &str) -> Option<(u64, u64)> {
    if let Some(minutes) = text.strip_suffix('m') {
        return Some((digits(minutes.trim_end())?, 15));
    }
    if let Some((h, m)) = text.split_once(':') {
        // Minutes are always two digits: `1:05`, never `1:5`.
        let minutes = digits(m).filter(|&minutes| m.len() == 2 && minutes < 60)?;
        return Some((digits(h)? * 60 + minutes, 15));
    }
    let (int, frac) = text.split_once(['.', ',']).unwrap_or((text, ""));
    let den = 10u64.pow(u32::try_from(frac.len()).ok().filter(|&n| n <= 6)?);
    let frac = if frac.is_empty() { 0 } else { digits(frac)? };
    Some(((digits(int)? * den + frac) * 4, den))
}

/// A plain run of up to nine ASCII digits.
fn digits(s: &str) -> Option<u64> {
    let plain = !s.is_empty() && s.len() <= 9 && s.bytes().all(|b| b.is_ascii_digit());
    plain.then(|| s.parse().ok()).flatten()
}
