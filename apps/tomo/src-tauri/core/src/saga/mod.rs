//! Saga (探), the PDF search: a local index of the PDFs under a folder (`index`, `extract`) with a
//! semantic index beside it (`semantic`), and Claude in three roles (`planner`, `ranker`, `answerer`)
//! over raw HTTP (`claude`). Each role degrades to local search when Claude is missing or fails.
//! Snippets from folders excluded from Claude and from local-only roots never leave the machine.

pub mod answerer;
pub mod extract;
pub mod index;
pub mod planner;
pub mod ranker;
pub mod semantic;

pub use index::{Hit, Index, Query, Scan};
pub use planner::{Plan, PlanCache};
pub use semantic::Embedder;
pub use suite_claude as claude;
pub use suite_claude::Claude;
use suite_i18n::tr;

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The reason a hit from an excluded folder shows instead of Claude's; the window translates both by the hit's flags.
pub const PRIVATE_REASON: &str = "Not sent to Claude (excluded folder)";
/// The reason a hit from a local-only folder shows; the window adds a "local only" badge.
pub const LOCAL_REASON: &str = "Not sent to Claude (local-only folder)";
/// How many documents a search returns.
const RESULTS: usize = 10;
/// How many documents the ranker picks them from.
const CANDIDATES: usize = 20;
/// How many documents each list (words, expansion, semantic) brings to the fusion.
const POOL: usize = 30;
/// Nearness in meaning counts half: that list is always full, however far off its documents are, and would
/// otherwise bury what the words and Claude's expansion match exactly.
const MEANING_WEIGHT: f64 = 0.5;
/// How many pages an answer reads.
const ANSWER_PAGES: usize = 5;

/// An earlier question in the same thread, with Claude's answer if there was one.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Turn {
    pub question: String,
    #[serde(default)]
    pub answer: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Found {
    pub plan: Plan,
    pub hits: Vec<Hit>,
    /// Why Claude did not help this time (no key, an error), shown under the results.
    pub note: Option<String>,
}

/// Whether `path` is one of the `exclude` folders or lies in one (case-insensitive, whole folder names).
pub fn excluded(path: &str, exclude: &[String]) -> bool {
    let norm = |p: &str| p.replace('/', "\\").trim_end_matches('\\').to_lowercase();
    let path = norm(path);
    exclude
        .iter()
        .map(|e| norm(e))
        .filter(|e| !e.is_empty())
        .any(|e| path.strip_prefix(&e).is_some_and(|rest| rest.is_empty() || rest.starts_with('\\')))
}

/// Kami as installed for all users (`%ProgramFiles%`), else for this one (`%LOCALAPPDATA%`).
pub fn kami(all_users: &Path, this_user: &Path) -> PathBuf {
    let [all, own] = [all_users, this_user].map(|dir| dir.join(r"Kami\DatenwissenschaftenKami.exe"));
    if own.is_file() && !all.is_file() {
        own
    } else {
        all
    }
}

/// Kami's command line for a hit: `--page=N` first, so an older Kami (which ignores flags) still opens the file.
pub fn kami_args(path: &Path, page: u32) -> Vec<String> {
    vec![format!("--page={page}"), path.to_string_lossy().into_owned()]
}

/// What a search can use. Only the index is required: without Claude it searches the question's
/// words, without the embedder it skips the semantic list.
pub struct Tools<'a> {
    pub index: &'a Index,
    pub claude: Option<&'a Claude>,
    pub embedder: Option<&'a dyn Embedder>,
    pub plans: &'a PlanCache,
    /// Folders kept from Claude.
    pub exclude: &'a [String],
    /// Folders never indexed (expanded). The next update drops their rows; until then search drops their hits.
    pub never_index: &'a [String],
    /// Local-only roots (expanded): indexed, but never sent to Claude.
    pub local_only: &'a [String],
}

/// Plans the query (Claude, or the words of the question), searches three ways (the question's words,
/// Claude's expansion, the semantic index), fuses the lists and lets Claude rank and explain the top.
/// Never fails for Claude's sake: the note says what was missing.
pub fn find(tools: &Tools, question: &str, history: &[Turn], today: &str) -> Found {
    let mut note = None;
    let plan = match tools.claude.map(|c| planner::plan(c, tools.plans, question, history, today)) {
        Some(Ok(plan)) => plan,
        Some(Err(e)) => {
            note = Some(e);
            Plan::local(question)
        }
        None => {
            note = Some(tr!("Claude is not set up: searching the words of your question."));
            Plan::local(question)
        }
    };
    let mut fail = |e: String| {
        note.get_or_insert(e);
        Vec::new()
    };
    let mut words = tools.index.search(&plan.query(), POOL).unwrap_or_else(&mut fail);
    let mut expanded = tools.index.search(&plan.expanded(), POOL).unwrap_or_else(&mut fail);
    let mut semantic = match tools.embedder.map(|e| e.query(question)) {
        Some(Ok(v)) => tools.index.semantic(&v, &plan.query(), POOL).unwrap_or_else(&mut fail),
        Some(Err(e)) => fail(e),
        None => Vec::new(),
    };
    // A local-only root that is gone (a locked vault) shows nothing, even before the next update drops it.
    let gone: Vec<String> = tools.local_only.iter().filter(|r| !Path::new(r).is_dir()).cloned().collect();
    for list in [&mut words, &mut expanded, &mut semantic] {
        list.retain(|h| !excluded(&h.path, tools.never_index) && !excluded(&h.path, &gone));
    }
    let mut hits = semantic::fuse(&[(1.0, &words), (1.0, &expanded), (MEANING_WEIGHT, &semantic)], CANDIDATES);
    for hit in &mut hits {
        // Private keeps a hit out of the ranker; local-only hits are private whatever `exclude` says.
        hit.local = excluded(&hit.path, tools.local_only);
        hit.private = hit.local || excluded(&hit.path, tools.exclude);
        if hit.local {
            hit.reason = LOCAL_REASON.into();
        } else if hit.private {
            hit.reason = PRIVATE_REASON.into();
        }
    }
    if let (Some(c), false) = (tools.claude, hits.is_empty()) {
        if let Err(e) = ranker::rank(c, question, &mut hits) {
            note.get_or_insert(e);
        }
    }
    hits.truncate(RESULTS);
    Found { plan, hits, note }
}

/// Streams Claude's answer from the snippets of the best five `hits` through `on_text` and returns the sources its
/// `[n]` citations point to (source 1 is the first). Hits from excluded folders are left out here,
/// whatever the caller marked, since the caller is the page.
pub fn answer(claude: &Claude, question: &str, hits: &[Hit], history: &[Turn], exclude: &[String], on_text: &mut dyn FnMut(&str)) -> Result<Vec<Hit>, String> {
    let sources: Vec<Hit> = hits.iter().filter(|h| !excluded(&h.path, exclude)).take(ANSWER_PAGES).cloned().collect();
    if sources.is_empty() {
        return Err(tr!("No document that Claude may read matches. Try other words."));
    }
    answerer::answer(claude, question, &sources, history, on_text)?;
    Ok(sources)
}
