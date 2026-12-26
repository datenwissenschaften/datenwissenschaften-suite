//! Role 3: Claude answers from numbered excerpts and cites each fact as `[n]`, which the window turns
//! into links that open the file at the page.

use super::{Claude, Hit, Turn};
use serde_json::{json, Value};

const SYSTEM: &str = "You answer questions about a person's own documents, using only the numbered \
excerpts given. Cite every fact with its excerpt number in square brackets, like [2]. Answer in two or \
three sentences in the language of the question; give amounts and dates exactly as written. If the \
excerpts do not contain the answer, say so plainly and suggest what to search for instead.";

pub fn answer(claude: &Claude, question: &str, sources: &[Hit], history: &[Turn], on_text: &mut dyn FnMut(&str)) -> Result<(), String> {
    let excerpts: Vec<String> = sources
        .iter()
        .enumerate()
        .map(|(i, h)| {
            format!(
                "[{}] {} (page {}, {}):\n{}",
                i + 1,
                h.file,
                h.page,
                h.date.as_deref().unwrap_or("no date"),
                h.context
            )
        })
        .collect();
    let mut messages: Vec<Value> = Vec::new();
    // Earlier turns as plain text, so a follow-up ("and in 2024?") keeps its meaning.
    for t in history.iter().rev().take(4).rev().filter(|t| !t.answer.is_empty()) {
        messages.push(json!({"role": "user", "content": t.question}));
        messages.push(json!({"role": "assistant", "content": t.answer}));
    }
    messages.push(json!({"role": "user", "content": format!("Excerpts:\n{}\n\nQuestion: {question}", excerpts.join("\n\n"))}));
    claude.stream(SYSTEM, Value::Array(messages), on_text)
}
