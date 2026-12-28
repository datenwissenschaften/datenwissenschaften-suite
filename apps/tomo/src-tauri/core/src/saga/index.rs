//! The index: one SQLite file with a row per PDF (`docs`) and an FTS5 row per page (`pages`). An update
//! compares mtime and size with the files under the root, reads only what changed (on a few threads)
//! and drops what is gone. Readers open their own connection (WAL), so a search never waits for it.
//! `chunks` holds the semantic index: about 280 words per row with their vector, filled after the text
//! (`embed_pending`) and searched by brute-force cosine (`semantic`).

use super::extract::{self, Ocr, Outcome};
use super::semantic::{self, Embedder};
use rusqlite::{params, params_from_iter, Connection};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::{Instant, UNIX_EPOCH};
use suite_i18n::tr;

const SCHEMA: &str = "
PRAGMA journal_mode = WAL;
CREATE TABLE IF NOT EXISTS docs (
  id INTEGER PRIMARY KEY, path TEXT NOT NULL UNIQUE, mtime INTEGER NOT NULL, size INTEGER NOT NULL,
  title TEXT, date TEXT, page_count INTEGER NOT NULL DEFAULT 0, status TEXT NOT NULL,
  embedded TEXT);
CREATE TABLE IF NOT EXISTS chunks (doc INTEGER NOT NULL, page INTEGER NOT NULL, text TEXT NOT NULL, vec BLOB NOT NULL);
CREATE INDEX IF NOT EXISTS chunks_doc ON chunks (doc);
CREATE VIRTUAL TABLE IF NOT EXISTS pages USING fts5(name, body, doc UNINDEXED, page UNINDEXED,
  tokenize = 'unicode61 remove_diacritics 2');
";
/// Files written per transaction: progress survives a quit, and searches see new files soon.
const BATCH: usize = 25;

pub struct Index {
    db: Connection,
}

/// What an update did.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Scan {
    pub files: usize,
    pub pages: usize,
    pub read: usize,
    pub removed: usize,
    pub encrypted: usize,
    pub failed: usize,
    pub ocr_pages: usize,
    /// Dropbox files not on this PC: reading them would download them.
    pub online_only: usize,
    pub ms: u128,
}

#[derive(Clone, Debug, Default)]
pub struct Query {
    pub keywords: Vec<String>,
    pub date_from: String,
    pub date_to: String,
    pub folders: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, serde::Deserialize)]
pub struct Hit {
    pub path: String,
    pub file: String,
    pub title: String,
    pub date: Option<String>,
    pub page: u32,
    /// About 24 words around the match, matches marked «like this». Sent to the ranker.
    pub snippet: String,
    /// About 64 words: what the answerer reads.
    pub context: String,
    #[serde(default)]
    pub reason: String,
    /// In a folder kept from Claude.
    #[serde(default)]
    pub private: bool,
    /// In a local-only folder: always private too, shown with a "local only" badge.
    #[serde(default)]
    pub local: bool,
}

struct Found {
    path: PathBuf,
    mtime: i64,
    size: i64,
}

impl Index {
    pub fn open(file: &Path) -> Result<Index, String> {
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| tr!("Saga index folder: {error}", error = e))?;
        }
        let db = Connection::open(file).map_err(|e| tr!("Saga index: {error}", error = e))?;
        db.busy_timeout(std::time::Duration::from_secs(5)).map_err(|e| e.to_string())?;
        db.execute_batch(SCHEMA).map_err(|e| tr!("Saga index: {error}", error = e))?;
        Ok(Index { db })
    }

    /// Files and pages in the index.
    pub fn counts(&self) -> (usize, usize) {
        self.db
            .query_row("SELECT count(*), coalesce(sum(page_count), 0) FROM docs WHERE status = 'ok'", [], |r| {
                Ok((r.get::<_, i64>(0)? as usize, r.get::<_, i64>(1)? as usize))
            })
            .unwrap_or((0, 0))
    }

    /// Brings the index in line with the PDFs under `root` and the `local_only` roots, never entering the
    /// `never` folders: rows from before a folder was added there leave like those of deleted files, and so
    /// do those of a local-only root that is gone (a locked vault). `progress` gets (done, to read).
    pub fn update(
        &mut self,
        root: &Path,
        local_only: &[String],
        never: &[String],
        ocr: Option<&dyn Ocr>,
        progress: &dyn Fn(usize, usize),
    ) -> Result<Scan, String> {
        let started = Instant::now();
        let mut scan = Scan::default();
        let roots: Vec<&Path> = std::iter::once(root).chain(local_only.iter().map(Path::new)).collect();
        let mut found: Vec<Found> = roots.iter().flat_map(|r| walk(r, never, &mut scan)).collect();
        // Nested roots find a file twice.
        found.sort_by(|a, b| a.path.cmp(&b.path));
        found.dedup_by(|a, b| a.path == b.path);
        let known: HashMap<String, (i64, i64, i64)> = {
            let mut stmt = self.db.prepare("SELECT path, id, mtime, size FROM docs").map_err(|e| e.to_string())?;
            let rows = stmt
                .query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?, r.get(3)?))))
                .map_err(|e| e.to_string())?;
            rows.filter_map(Result::ok).collect()
        };
        let seen: std::collections::HashSet<String> = found.iter().map(|f| key(&f.path)).collect();
        let gone: Vec<i64> = known.iter().filter(|(p, _)| !seen.contains(*p)).map(|(_, (id, ..))| *id).collect();
        let todo: Vec<&Found> = found
            .iter()
            .filter(|f| known.get(&key(&f.path)).is_none_or(|&(_, mtime, size)| mtime != f.mtime || size != f.size))
            .collect();

        let tx = self.db.transaction().map_err(|e| e.to_string())?;
        for id in &gone {
            remove(&tx, *id)?;
        }
        tx.commit().map_err(|e| e.to_string())?;
        scan.removed = gone.len();

        // Readers on a few threads, one writer here. Half the cores at most, so Shizuka stays quiet.
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, 4);
        let next = AtomicUsize::new(0);
        let (send, receive) = mpsc::channel();
        std::thread::scope(|s| -> Result<(), String> {
            for _ in 0..threads {
                let (send, todo, next) = (send.clone(), &todo, &next);
                s.spawn(move || {
                    while let Some(f) = todo.get(next.fetch_add(1, Ordering::Relaxed)) {
                        if send.send((*f, extract::extract(&f.path, ocr))).is_err() {
                            break;
                        }
                    }
                });
            }
            drop(send);
            let mut tx = self.db.transaction().map_err(|e| e.to_string())?;
            for (done, (f, outcome)) in receive.into_iter().enumerate() {
                store(&tx, &roots, f, outcome, &mut scan)?;
                scan.read += 1;
                if (done + 1) % BATCH == 0 {
                    tx.commit().map_err(|e| e.to_string())?;
                    tx = self.db.transaction().map_err(|e| e.to_string())?;
                    progress(done + 1, todo.len());
                }
            }
            tx.commit().map_err(|e| e.to_string())
        })?;
        progress(todo.len(), todo.len());
        (scan.files, scan.pages) = self.counts();
        scan.encrypted = self.status_count("encrypted");
        scan.failed = self.status_count("failed");
        scan.ms = started.elapsed().as_millis();
        Ok(scan)
    }

    fn status_count(&self, status: &str) -> usize {
        self.db
            .query_row("SELECT count(*) FROM docs WHERE status = ?1", [status], |r| r.get::<_, i64>(0))
            .map_or(0, |n| n as usize)
    }

    /// The best page of each matching document, best documents first, at most `limit` documents.
    /// Filters that leave nothing are dropped, since a planner can guess a date or folder wrong.
    pub fn search(&self, q: &Query, limit: usize) -> Result<Vec<Hit>, String> {
        let Some(matcher) = fts_query(&q.keywords) else { return Ok(Vec::new()) };
        let hits = self.run(&matcher, q, limit)?;
        if hits.is_empty() && (!q.date_from.is_empty() || !q.date_to.is_empty() || !q.folders.is_empty()) {
            return self.run(&matcher, &Query::default(), limit);
        }
        Ok(hits)
    }

    fn run(&self, matcher: &str, q: &Query, limit: usize) -> Result<Vec<Hit>, String> {
        let mut sql = String::from(
            "SELECT d.path, coalesce(d.title, ''), d.date, pages.page,
                    snippet(pages, 1, '«', '»', '…', 24), snippet(pages, 1, '', '', '…', 64)
             FROM pages JOIN docs d ON d.id = pages.doc
             WHERE pages MATCH ?1",
        );
        let mut args: Vec<String> = vec![matcher.to_string()];
        sql += &filters(q, &mut args);
        // bm25 is negative, the lowest is the best: a document of today gains up to a tenth.
        sql += &format!(" ORDER BY bm25(pages, 4.0, 1.0) * (1.0 + 0.1 * {FRESH}) LIMIT 200");
        let mut stmt = self.db.prepare(&sql).map_err(|e| tr!("Search: {error}", error = e))?;
        let rows = stmt
            .query_map(params_from_iter(args.iter()), |r| {
                let path: String = r.get(0)?;
                Ok(Hit {
                    file: Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                    path,
                    title: r.get(1)?,
                    date: r.get(2)?,
                    page: r.get(3)?,
                    snippet: r.get(4)?,
                    context: r.get(5)?,
                    ..Hit::default()
                })
            })
            .map_err(|e| tr!("Search: {error}", error = e))?;
        let mut hits: Vec<Hit> = Vec::new();
        for hit in rows.filter_map(Result::ok) {
            if !hits.iter().any(|h| h.path == hit.path) {
                hits.push(hit);
                if hits.len() == limit {
                    break;
                }
            }
        }
        Ok(hits)
    }

    /// Embeds the pages of every document not yet embedded with `embedder`'s model, one document per
    /// transaction (a quit loses at most one). Vectors from another model are dropped first.
    pub fn embed_pending(&mut self, embedder: &dyn Embedder, progress: &dyn Fn(usize, usize)) -> Result<Embedded, String> {
        let started = Instant::now();
        let model = embedder.id();
        let todo: Vec<i64> = {
            let mut stmt = self
                .db
                .prepare("SELECT id FROM docs WHERE status = 'ok' AND coalesce(embedded, '') <> ?1")
                .map_err(|e| e.to_string())?;
            let rows = stmt.query_map([model], |r| r.get(0)).map_err(|e| e.to_string())?;
            rows.filter_map(Result::ok).collect()
        };
        let mut done = Embedded::default();
        for (i, id) in todo.iter().enumerate() {
            let pages: Vec<(u32, String)> = {
                let mut stmt = self
                    .db
                    .prepare_cached("SELECT page, body FROM pages WHERE doc = ?1 ORDER BY page")
                    .map_err(|e| e.to_string())?;
                let rows = stmt.query_map([id], |r| Ok((r.get(0)?, r.get(1)?))).map_err(|e| e.to_string())?;
                rows.filter_map(Result::ok).collect()
            };
            let pieces: Vec<(u32, String)> = pages
                .iter()
                .flat_map(|(page, body)| semantic::chunks(body).into_iter().map(move |c| (*page, c)))
                .collect();
            let texts: Vec<String> = pieces.iter().map(|(_, t)| t.clone()).collect();
            let vectors = if texts.is_empty() { Vec::new() } else { embedder.passages(&texts)? };
            let tx = self.db.transaction().map_err(|e| e.to_string())?;
            tx.execute("DELETE FROM chunks WHERE doc = ?1", [id]).map_err(|e| e.to_string())?;
            {
                let mut insert = tx
                    .prepare_cached("INSERT INTO chunks (doc, page, text, vec) VALUES (?1, ?2, ?3, ?4)")
                    .map_err(|e| e.to_string())?;
                for ((page, text), v) in pieces.iter().zip(&vectors) {
                    insert.execute(params![id, page, text, semantic::to_blob(v)]).map_err(|e| e.to_string())?;
                }
            }
            tx.execute("UPDATE docs SET embedded = ?1 WHERE id = ?2", params![model, id])
                .map_err(|e| e.to_string())?;
            tx.commit().map_err(|e| e.to_string())?;
            done.docs += 1;
            done.chunks += vectors.len();
            done.pages += pages.len();
            progress(i + 1, todo.len());
        }
        done.ms = started.elapsed().as_millis();
        Ok(done)
    }

    /// Chunks in the index, and how many documents still wait for their vectors.
    pub fn semantic_counts(&self, model: &str) -> (usize, usize) {
        let chunks = self.db.query_row("SELECT count(*) FROM chunks", [], |r| r.get::<_, i64>(0)).unwrap_or(0);
        let waiting = self
            .db
            .query_row("SELECT count(*) FROM docs WHERE status = 'ok' AND coalesce(embedded, '') <> ?1", [model], |r| {
                r.get::<_, i64>(0)
            })
            .unwrap_or(0);
        (chunks as usize, waiting as usize)
    }

    /// The best chunk of each document by cosine similarity to `query` (vectors are normalised, so a
    /// dot product), best first. Brute force over every vector: about 20k chunks take milliseconds.
    pub fn semantic(&self, query: &[f32], q: &Query, limit: usize) -> Result<Vec<Hit>, String> {
        let hits = self.nearest(query, q, limit)?;
        if hits.is_empty() && (!q.date_from.is_empty() || !q.date_to.is_empty() || !q.folders.is_empty()) {
            return self.nearest(query, &Query::default(), limit);
        }
        Ok(hits)
    }

    fn nearest(&self, query: &[f32], q: &Query, limit: usize) -> Result<Vec<Hit>, String> {
        let mut args: Vec<String> = Vec::new();
        let sql = format!(
            "SELECT c.rowid, c.doc, c.vec, {FRESH} FROM chunks c JOIN docs d ON d.id = c.doc WHERE 1 = 1{}",
            filters(q, &mut args)
        );
        let mut stmt = self.db.prepare(&sql).map_err(|e| tr!("Semantic search: {error}", error = e))?;
        let rows = stmt
            .query_map(params_from_iter(args.iter()), |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, Vec<u8>>(2)?, r.get::<_, f32>(3)?))
            })
            .map_err(|e| tr!("Semantic search: {error}", error = e))?;
        // The best chunk per document.
        let mut best: HashMap<i64, (f32, i64)> = HashMap::new();
        for (rowid, doc, blob, fresh) in rows.filter_map(Result::ok) {
            let score = semantic::dot(query, &semantic::from_blob(&blob)) + 0.01 * fresh;
            let slot = best.entry(doc).or_insert((f32::MIN, rowid));
            if score > slot.0 {
                *slot = (score, rowid);
            }
        }
        let mut ranked: Vec<(f32, i64)> = best.into_values().collect();
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
        ranked.truncate(limit);
        let mut fetch = self
            .db
            .prepare_cached("SELECT d.path, coalesce(d.title, ''), d.date, c.page, c.text FROM chunks c JOIN docs d ON d.id = c.doc WHERE c.rowid = ?1")
            .map_err(|e| e.to_string())?;
        let mut hits = Vec::new();
        for (_, rowid) in ranked {
            let hit = fetch
                .query_row([rowid], |r| {
                    let (path, text): (String, String) = (r.get(0)?, r.get(4)?);
                    Ok(Hit {
                        file: Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                        path,
                        title: r.get(1)?,
                        date: r.get(2)?,
                        page: r.get(3)?,
                        snippet: semantic::words(&text, 24),
                        context: semantic::words(&text, 100),
                        ..Hit::default()
                    })
                })
                .map_err(|e| e.to_string())?;
            hits.push(hit);
        }
        Ok(hits)
    }
}

/// How new `docs d` is, as SQL: 1 today, half after three years. It breaks near-ties, so the newest of similar documents
/// comes first and a better match stays ahead.
const FRESH: &str = "(1.0 / (1.0 + max(0, julianday('now') - coalesce(julianday(d.date), julianday(d.mtime, 'unixepoch'), 0)) / 1095.0))";

/// The date and folder filters of `q` as SQL on `docs d`, their values appended to `args`.
fn filters(q: &Query, args: &mut Vec<String>) -> String {
    let mut sql = String::new();
    let dated = "coalesce(d.date, date(d.mtime, 'unixepoch'))";
    if !q.date_from.is_empty() {
        args.push(q.date_from.clone());
        sql += &format!(" AND {dated} >= ?{}", args.len());
    }
    if !q.date_to.is_empty() {
        args.push(q.date_to.clone());
        sql += &format!(" AND {dated} <= ?{}", args.len());
    }
    let folders: Vec<&String> = q.folders.iter().filter(|f| !f.trim().is_empty()).collect();
    if !folders.is_empty() {
        let mut any = Vec::new();
        for f in folders {
            args.push(format!("%{}%", f.trim().to_lowercase().replace('/', "\\")));
            any.push(format!("lower(d.path) LIKE ?{}", args.len()));
        }
        sql += &format!(" AND ({})", any.join(" OR "));
    }
    sql
}

/// What an embedding run did.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Embedded {
    pub docs: usize,
    pub pages: usize,
    pub chunks: usize,
    pub ms: u128,
}

/// The key a file is stored under: its path as the walk found it.
fn key(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// Not into the `never` folders, and not along links or junctions (walkdir's default), so a mounted
/// Cryptomator vault is never entered.
fn walk(root: &Path, never: &[String], scan: &mut Scan) -> Vec<Found> {
    walkdir::WalkDir::new(root)
        .into_iter()
        .filter_entry(|e| !super::excluded(&e.path().to_string_lossy(), never))
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file() && e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("pdf")))
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            if online_only(&meta) {
                scan.online_only += 1;
                return None;
            }
            let mtime = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
            Some(Found {
                path: e.into_path(),
                mtime,
                size: meta.len() as i64,
            })
        })
        .collect()
}

#[cfg(windows)]
fn online_only(meta: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    // FILE_ATTRIBUTE_OFFLINE, _RECALL_ON_OPEN, _RECALL_ON_DATA_ACCESS
    meta.file_attributes() & (0x1000 | 0x4_0000 | 0x40_0000) != 0
}

#[cfg(not(windows))]
fn online_only(_meta: &std::fs::Metadata) -> bool {
    false
}

fn remove(tx: &Connection, id: i64) -> Result<(), String> {
    tx.execute("DELETE FROM pages WHERE doc = ?1", [id]).map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM chunks WHERE doc = ?1", [id]).map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM docs WHERE id = ?1", [id]).map_err(|e| e.to_string())?;
    Ok(())
}

fn store(tx: &Connection, roots: &[&Path], f: &Found, outcome: Outcome, scan: &mut Scan) -> Result<(), String> {
    let path = key(&f.path);
    if let Ok(id) = tx.query_row("SELECT id FROM docs WHERE path = ?1", [&path], |r| r.get::<_, i64>(0)) {
        remove(tx, id)?;
    }
    let (status, title, date, pages) = match outcome {
        Outcome::Read(x) => {
            scan.ocr_pages += x.ocr_pages;
            let stem = f.path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let name = f.path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let date = extract::guess_date(&name, x.pages.first().map_or("", String::as_str));
            ("ok", Some(x.title.unwrap_or(stem)), date, x.pages)
        }
        Outcome::Encrypted => ("encrypted", None, None, Vec::new()),
        Outcome::Failed(_) => ("failed", None, None, Vec::new()),
    };
    tx.execute(
        "INSERT INTO docs (path, mtime, size, title, date, page_count, status) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![path, f.mtime, f.size, title, date, pages.len() as i64, status],
    )
    .map_err(|e| e.to_string())?;
    let id = tx.last_insert_rowid();
    // Folder and file names are searchable too ("insurance", "2024").
    let rel = roots
        .iter()
        .find_map(|r| f.path.strip_prefix(r).ok())
        .unwrap_or(&f.path)
        .to_string_lossy()
        .replace(['\\', '/', '_', '-'], " ");
    let name = format!("{} {rel}", title.unwrap_or_default());
    let mut insert = tx
        .prepare_cached("INSERT INTO pages (name, body, doc, page) VALUES (?1, ?2, ?3, ?4)")
        .map_err(|e| e.to_string())?;
    for (i, body) in pages.iter().enumerate() {
        insert.execute(params![name, body, id, i as i64 + 1]).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// An FTS5 query: any of the keywords, each word quoted (no operator injection), longer words also as
/// prefixes (renewal → renewals), several words of one keyword as a phrase.
fn fts_query(keywords: &[String]) -> Option<String> {
    let terms: Vec<String> = keywords
        .iter()
        .filter_map(|k| {
            let words: Vec<&str> = k.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
            match words.as_slice() {
                [] => None,
                [w] if w.chars().count() >= 4 => Some(format!("\"{w}\"*")),
                [w] => Some(format!("\"{w}\"")),
                many => Some(format!("\"{}\"", many.join(" "))),
            }
        })
        .collect();
    (!terms.is_empty()).then(|| terms.join(" OR "))
}
