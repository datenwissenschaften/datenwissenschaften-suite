//! German on a German Windows, English everywhere else. The English text is the key, so a missing entry shows English.

use std::collections::HashMap;
use std::sync::OnceLock;
use windows::Win32::Globalization::GetUserDefaultUILanguage;

type Texts = HashMap<String, String>;

const SHARED: &str = include_str!("../../../shared/de.json");
const PRIMARY_LANGUAGE: u16 = 0x3ff;
const GERMAN: u16 = 0x07;

static TEXTS: OnceLock<Texts> = OnceLock::new();

/// Called once by an app's `main` with its `de.json`. Without it everything stays English, so tests never depend on the PC.
pub fn follow_windows(app: &str) {
    // SAFETY: takes no arguments and only returns the user's display language.
    if unsafe { GetUserDefaultUILanguage() } & PRIMARY_LANGUAGE == GERMAN {
        let _ = TEXTS.set(texts(app));
    }
}

/// Whether the texts are German.
pub fn is_german() -> bool {
    TEXTS.get().is_some()
}

fn texts(app: &str) -> Texts {
    let mut all: Texts = serde_json::from_str(SHARED).expect("shared/de.json");
    all.extend(serde_json::from_str::<Texts>(app).expect("de.json"));
    all
}

#[doc(hidden)]
pub fn translate(english: &str, values: &[(&str, String)]) -> String {
    fill(TEXTS.get().and_then(|t| t.get(english)).map_or(english, String::as_str), values)
}

/// One pass, so a value that itself holds `{name}` stays as it is.
fn fill(text: &str, values: &[(&str, String)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let hole = rest
            .find('}')
            .and_then(|end| values.iter().find(|(name, _)| *name == &rest[1..end]).map(|v| (end, v)));
        let (used, value) = hole.map_or((1, "{"), |(end, (_, value))| (end + 1, value.as_str()));
        out.push_str(value);
        rest = &rest[used..];
    }
    out + rest
}

/// `tr!("Close")` or `tr!("Saved {name}", name = file)`: the text in the user's language, as a `String`.
#[macro_export]
macro_rules! tr {
    ($english:literal $(, $name:ident = $value:expr)* $(,)?) => {
        $crate::translate($english, &[$((stringify!($name), $value.to_string())),*])
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_fill_their_places_once() {
        let values = [("name", "{count}".to_string()), ("count", "2".to_string())];
        assert_eq!(fill("{count} × {name} {other} {", &values), "2 × {count} {other} {");
    }

    #[test]
    fn an_app_text_joins_the_shared_ones() {
        let all = texts(r#"{"Open": "Öffnen"}"#);
        assert_eq!((all["Open"].as_str(), all["Close"].as_str()), ("Öffnen", "Schließen"));
    }

    #[test]
    fn without_follow_windows_the_text_stays_english() {
        assert_eq!(tr!("Close"), "Close");
        assert_eq!(tr!("Saved {name}", name = 3), "Saved 3");
    }
}
