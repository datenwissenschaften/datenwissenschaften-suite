//! Builds the PATH that build processes get. Windows hands a process the PATH of whoever
//! launched it, which is stale when pandoc or TeX were installed later.

/// Joins PATH lists in order, dropping empty and repeated entries (case-insensitive,
/// trailing backslash ignored).
pub fn merge(lists: &[&str]) -> String {
    let mut seen = std::collections::HashSet::new();
    lists
        .iter()
        .flat_map(|l| l.split(';'))
        .map(str::trim)
        .filter(|e| !e.is_empty() && seen.insert(e.trim_end_matches('\\').to_lowercase()))
        .collect::<Vec<_>>()
        .join(";")
}

/// Replaces `%NAME%` with the value `lookup` gives; unknown names stay as they are.
pub fn expand(value: &str, lookup: impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let mut rest = value;
    while let Some(start) = rest.find('%') {
        let Some(len) = rest[start + 1..].find('%') else { break };
        let name = &rest[start + 1..start + 1 + len];
        out.push_str(&rest[..start]);
        match lookup(name) {
            Some(v) if !name.is_empty() => out.push_str(&v),
            _ => out.push_str(&rest[start..start + len + 2]),
        }
        rest = &rest[start + len + 2..];
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_keeps_first_spelling_and_drops_repeats() {
        assert_eq!(merge(&["C:\\A;c:\\a\\;;", " C:\\B ", "C:\\A"]), "C:\\A;C:\\B");
    }

    #[test]
    fn expand_replaces_known_names_only() {
        let lookup = |n: &str| (n == "HOME").then(|| "C:\\Users\\m".to_string());
        assert_eq!(expand("%HOME%\\bin;%NOPE%;50%", lookup), "C:\\Users\\m\\bin;%NOPE%;50%");
    }
}
