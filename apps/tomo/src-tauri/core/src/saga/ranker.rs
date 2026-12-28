//! Role 2: Claude orders the hits by how well they answer the question and says why in one line.
//! It sees the file name, date, page and a short snippet of each hit, nothing more.

use super::{Claude, Hit};
use serde::Deserialize;
use serde_json::json;
use suite_i18n::tr;

const SYSTEM: &str = "You rank search hits from a person's own PDF archive. For each hit that is relevant \
to the question, give a reason of at most 12 words saying what the page shows that matters (an amount, \
a date, a sender). Order the hits from most to least relevant, the newest first among equally relevant ones, and leave out \
irrelevant ones. \
Use the hit ids you were given.";

#[derive(Deserialize)]
struct Ranked {
    results: Vec<Reason>,
}

#[derive(Deserialize)]
struct Reason {
    id: usize,
    reason: String,
}

/// Reorders `hits` in place: Claude's choice first with its reasons, then the hits from excluded folders (not
/// sent, so Claude can't judge them), then what Claude left out as irrelevant.
pub fn rank(claude: &Claude, question: &str, hits: &mut Vec<Hit>) -> Result<(), String> {
    let listing: Vec<String> = hits
        .iter()
        .enumerate()
        .filter(|(_, h)| !h.private)
        .map(|(i, h)| {
            format!(
                "id {i}: {} | {} | page {} | {}",
                h.file,
                h.date.as_deref().unwrap_or("no date"),
                h.page,
                h.snippet
            )
        })
        .collect();
    if listing.is_empty() {
        return Ok(());
    }
    let schema = json!({
        "type": "object",
        "properties": {"results": {"type": "array", "items": {
            "type": "object",
            "properties": {"id": {"type": "integer"}, "reason": {"type": "string"}},
            "required": ["id", "reason"],
            "additionalProperties": false
        }}},
        "required": ["results"],
        "additionalProperties": false
    });
    let user = format!("Question: {question}\nHits:\n{}", listing.join("\n"));
    let ranked: Ranked = serde_json::from_value(claude.json(SYSTEM, &user, schema, 2048)?).map_err(|_| tr!("Claude's ranking was incomplete"))?;
    let mut order: Vec<usize> = Vec::new();
    for r in ranked.results {
        if r.id < hits.len() && !hits[r.id].private && !order.contains(&r.id) {
            hits[r.id].reason = r.reason;
            order.push(r.id);
        }
    }
    let mut rest: Vec<usize> = (0..hits.len()).filter(|i| !order.contains(i)).collect();
    rest.sort_by_key(|&i| !hits[i].private);
    order.extend(rest);
    let mut old: Vec<Option<Hit>> = hits.drain(..).map(Some).collect();
    hits.extend(order.into_iter().filter_map(|i| old[i].take()));
    Ok(())
}
