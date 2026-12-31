//! Steps for Saga, the PDF search: the index on generated PDFs, the semantic index with a fake
//! embedder, and Claude's three roles against a mock.

use crate::mock::Mock;
use crate::sample;
use crate::{list, W};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tomo_core::saga::extract::Ocr;
use tomo_core::saga::index::Embedded;
use tomo_core::saga::semantic::{self, ModelFile};
use tomo_core::saga::{self, Claude, Embedder, Found, Hit, Index, PlanCache, Query, Scan, Tools, Turn};
use tomo_core::settings::{Settings, CLIENT_FOLDERS};

const KEY: &str = "sk-ant-test-0000";

#[derive(Default)]
pub struct Saga {
    dir: Option<tempfile::TempDir>,
    root: PathBuf,
    index: Option<Index>,
    scan: Scan,
    ocr: FakeOcr,
    no_ocr: bool,
    mock: Option<Mock>,
    no_claude: bool,
    today: String,
    exclude: Vec<String>,
    never: Vec<String>,
    /// Local-only roots, beside the root in the temp folder (as another drive would be).
    local: Vec<PathBuf>,
    history: Vec<Turn>,
    question: String,
    found: Option<Found>,
    answer: String,
    chunks: usize,
    sources: Option<Result<Vec<Hit>, String>>,
    plans: PlanCache,
    model_ready: bool,
    embedded: Embedded,
    model_url: String,
    fetched: Option<Result<usize, String>>,
}

/// Maps a few words in German and English to shared meanings, as a multilingual model would.
struct FakeEmbedder;

const MEANINGS: [&[&str]; 4] = [
    &["car", "vehicle", "kfz", "auto"],
    &["insurance", "coverage", "versicherung", "police", "policy"],
    &["electricity", "strom", "power"],
    &["invoice", "rechnung", "bill"],
];

impl FakeEmbedder {
    fn embed(text: &str) -> Vec<f32> {
        let words: Vec<String> = text.split(|c: char| !c.is_alphanumeric()).map(str::to_lowercase).collect();
        let mut v: Vec<f32> = MEANINGS
            .iter()
            .map(|m| words.iter().filter(|w| m.iter().any(|s| w.contains(s))).count() as f32)
            .collect();
        v.push(0.1); // never a zero vector
        semantic::normalize(v)
    }
}

impl Embedder for FakeEmbedder {
    fn id(&self) -> &str {
        "fake"
    }
    fn passages(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, String> {
        Ok(texts.iter().map(|t| Self::embed(t)).collect())
    }
    fn query(&self, text: &str) -> Result<Vec<f32>, String> {
        Ok(Self::embed(text))
    }
}

impl std::fmt::Debug for Saga {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Saga")
    }
}

/// OCR that knows the scans the test made: their image bytes give the text.
#[derive(Default)]
struct FakeOcr(HashMap<Vec<u8>, String>);

impl Ocr for FakeOcr {
    fn read(&self, image: &[u8], ext: &str) -> Option<String> {
        assert_eq!(ext, "jpg");
        self.0.get(image).cloned()
    }
}

fn s(w: &mut W) -> &mut Saga {
    &mut w.saga
}

fn file(w: &mut W, rel: &str) -> PathBuf {
    let s = s(w);
    if s.dir.is_none() {
        let dir = tempfile::tempdir().expect("a temp folder");
        s.root = dir.path().join("root");
        s.dir = Some(dir);
    }
    s.root.join(rel.replace('/', "\\"))
}

fn index(w: &mut W) -> &Index {
    s(w).index.as_ref().expect("the index was updated")
}

fn find(w: &mut W, word: &str) -> Vec<Hit> {
    index(w)
        .search(
            &Query {
                keywords: vec![word.into()],
                ..Query::default()
            },
            10,
        )
        .expect("search runs")
}

#[given("a Saga folder with the generated PDFs:")]
fn generated(w: &mut W, step: &Step) {
    let table = step.table.as_ref().expect("a table");
    for row in table.rows.iter().skip(1) {
        let path = file(w, &row[0]);
        sample::text_pdf(&path, &row[1].split(" // ").collect::<Vec<_>>());
    }
}

#[given(expr = "the long PDF {string} with {int} words about the renewal terms")]
fn long_pdf(w: &mut W, rel: String, words: usize) {
    let text: Vec<&str> = ["renewal", "terms", "apply", "to", "the", "policy"]
        .iter()
        .copied()
        .cycle()
        .take(words)
        .collect();
    sample::text_pdf(&file(w, &rel), &[&text.join(" ")]);
}

#[given("the index is updated")]
#[when("the index is updated")]
fn update(w: &mut W) {
    let s = s(w);
    let db = s.dir.as_ref().expect("a root").path().join("saga-index.sqlite");
    let mut index = match s.index.take() {
        Some(i) => i,
        None => Index::open(&db).expect("the index opens"),
    };
    let ocr = (!s.no_ocr).then_some(&s.ocr as &dyn Ocr);
    let local = local_strings(s);
    s.scan = index.update(&s.root, &local, &s.never, ocr, &|_, _| {}).expect("the update runs");
    if s.model_ready {
        s.embedded = index.embed_pending(&FakeEmbedder, &|_, _| {}).expect("embedding runs");
    }
    s.index = Some(index);
}

#[then(expr = "{int} files and {int} pages are indexed")]
fn indexed(w: &mut W, files: usize, pages: usize) {
    assert_eq!((s(w).scan.files, s(w).scan.pages), (files, pages), "{:?}", s(w).scan);
}

#[then(expr = "searching {string} finds {string} at page {int}")]
fn finds(w: &mut W, word: String, name: String, page: u32) {
    let hits = find(w, &word);
    let hit = hits.first().unwrap_or_else(|| panic!("nothing found for {word}"));
    assert_eq!((hit.file.as_str(), hit.page), (name.as_str(), page));
}

#[then(expr = "searching {string} finds nothing")]
fn finds_nothing(w: &mut W, word: String) {
    assert_eq!(find(w, &word), Vec::new());
}

#[then(expr = "{string} is dated {string}")]
fn dated(w: &mut W, name: String, date: String) {
    let stem = Path::new(&name).file_stem().expect("a name").to_string_lossy().into_owned();
    let hits = find(w, &stem);
    let hit = hits.iter().find(|h| h.file == name).unwrap_or_else(|| panic!("{name} not found"));
    assert_eq!(hit.date.as_deref(), Some(date.as_str()));
}

#[then(expr = "{int} files were read")]
fn read(w: &mut W, n: usize) {
    assert_eq!(s(w).scan.read, n);
}

#[when(expr = "{string} changes to {string}")]
fn changes(w: &mut W, rel: String, text: String) {
    let path = file(w, &rel);
    sample::text_pdf(&path, &[&text]);
    // A clock tick later, as a real edit would be.
    let later = std::fs::metadata(&path).and_then(|m| m.modified()).expect("mtime") + std::time::Duration::from_secs(5);
    std::fs::File::options()
        .write(true)
        .open(&path)
        .and_then(|f| f.set_modified(later))
        .expect("mtime set");
}

#[when(expr = "{string} is deleted")]
fn deleted(w: &mut W, rel: String) {
    std::fs::remove_file(file(w, &rel)).expect("deleted");
}

#[given(expr = "the PDF {string} needs the password {string} and says {string}")]
fn locked(w: &mut W, rel: String, password: String, text: String) {
    sample::encrypted_pdf(&file(w, &rel), &text, &password);
}

#[then(expr = "{int} file is skipped as encrypted")]
fn skipped(w: &mut W, n: usize) {
    assert_eq!(s(w).scan.encrypted, n);
}

#[given(expr = "the file {string} holds no PDF")]
fn broken(w: &mut W, rel: String) {
    std::fs::write(file(w, &rel), b"%PDF-1.4 this is not really a PDF").expect("written");
}

#[then(expr = "{int} file failed")]
fn failed(w: &mut W, n: usize) {
    assert_eq!(s(w).scan.failed, n);
}

#[given(expr = "the scanned PDF {string} whose image OCR reads as {string}")]
fn scanned(w: &mut W, rel: String, text: String) {
    let jpeg = format!("\u{FF}\u{D8} fake scan of {rel}").into_bytes();
    sample::scanned_pdf(&file(w, &rel), &jpeg);
    s(w).ocr.0.insert(jpeg, text);
}

#[given("there is no OCR")]
fn no_ocr(w: &mut W) {
    s(w).no_ocr = true;
}

fn only(w: &mut W, q: Query, name: &str) {
    let files: Vec<String> = index(w).search(&q, 10).expect("search runs").into_iter().map(|h| h.file).collect();
    assert_eq!(files, vec![name.to_string()]);
}

#[then(expr = "searching {string} from {string} to {string} finds only {string}")]
fn only_dated(w: &mut W, word: String, from: String, to: String, name: String) {
    only(
        w,
        Query {
            keywords: vec![word],
            date_from: from,
            date_to: to,
            ..Query::default()
        },
        &name,
    );
}

#[then(expr = "searching {string} in the folder {string} finds only {string}")]
fn only_folder(w: &mut W, word: String, folder: String, name: String) {
    only(
        w,
        Query {
            keywords: vec![word],
            folders: vec![folder],
            ..Query::default()
        },
        &name,
    );
}

#[when(expr = "the root moves to {string}")]
fn root_moves(w: &mut W, sub: String) {
    let s = s(w);
    s.root = s.root.join(sub);
}

// ---------------------------------------------------------------- Claude

fn mock(w: &mut W) -> &Mock {
    s(w).mock.get_or_insert_with(Mock::start)
}

fn claude(w: &mut W) -> Option<Claude> {
    if s(w).no_claude {
        return None;
    }
    let url = mock(w).url.clone();
    Some(Claude::new(&url, KEY.into()))
}

fn requests(w: &mut W) -> Vec<crate::mock::Recorded> {
    s(w).mock.as_ref().map(|m| m.requests.lock().unwrap().clone()).unwrap_or_default()
}

#[given(expr = "today is {string}")]
fn today(w: &mut W, date: String) {
    s(w).today = date;
}

#[given("Claude plans:")]
fn plans(w: &mut W, step: &Step) {
    mock(w).script.lock().unwrap().plan = step.docstring.clone();
}

#[given(expr = "Claude ranks the hits with the reason {string}")]
fn ranks(w: &mut W, reason: String) {
    mock(w).script.lock().unwrap().reason = Some(reason);
}

#[given(expr = "Claude finds only {string} relevant")]
fn finds_relevant(w: &mut W, name: String) {
    mock(w).script.lock().unwrap().relevant = Some(name);
}

#[given(expr = "Claude answers {string}")]
fn answers(w: &mut W, text: String) {
    mock(w).script.lock().unwrap().answer = Some(text);
}

#[given("Claude is not set up")]
fn not_set_up(w: &mut W) {
    s(w).no_claude = true;
}

#[given(expr = "Claude fails with the status {int}")]
fn fails(w: &mut W, status: u16) {
    mock(w).script.lock().unwrap().fail = Some(status);
}

#[given("Claude declines to answer")]
fn declines(w: &mut W) {
    mock(w).script.lock().unwrap().refuse = true;
}

fn under_root(w: &mut W, folders: &str) -> Vec<String> {
    let root = s(w).root.clone();
    list(folders)
        .iter()
        .map(|f| root.join(f.replace('/', "\\")).to_string_lossy().into_owned())
        .collect()
}

#[given(expr = "the folders {string} are excluded from Claude")]
fn exclude(w: &mut W, folders: String) {
    s(w).exclude = under_root(w, &folders);
}

#[given(expr = "the folders {string} are never indexed")]
#[when(expr = "the folders {string} are never indexed")]
fn never(w: &mut W, folders: String) {
    s(w).never = under_root(w, &folders);
}

#[given(expr = "the folder {string} links to an outside folder whose PDF says {string}")]
fn junction(w: &mut W, rel: String, text: String) {
    let link = file(w, &rel);
    let outside = s(w).dir.as_ref().expect("a temp folder").path().join("outside");
    sample::text_pdf(&outside.join("vault.pdf"), &[&text]);
    std::fs::create_dir_all(link.parent().expect("a parent")).expect("the parent folder");
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(&link)
        .arg(&outside)
        .output()
        .expect("mklink runs");
    assert!(made.status.success(), "{made:?}");
}

#[then(expr = "only {string} have vectors")]
fn only_vectors(w: &mut W, names: String) {
    let query = FakeEmbedder.query("anything").expect("a vector");
    let mut files: Vec<String> = index(w)
        .semantic(&query, &Query::default(), 1000)
        .expect("semantic search runs")
        .into_iter()
        .map(|h| h.file)
        .collect();
    files.sort();
    let mut want = list(&names);
    want.sort();
    assert_eq!(files, want);
}

#[given(expr = "I asked {string} before")]
fn asked_before(w: &mut W, question: String) {
    s(w).history.push(Turn {
        question,
        answer: String::new(),
    });
}

#[when(expr = "I ask {string}")]
fn ask(w: &mut W, question: String) {
    let claude = claude(w);
    let s = s(w);
    let local = local_strings(s);
    let tools = Tools {
        index: s.index.as_ref().expect("an index"),
        claude: claude.as_ref(),
        embedder: s.model_ready.then_some(&FakeEmbedder as &dyn Embedder),
        plans: &s.plans,
        exclude: &s.exclude,
        never_index: &s.never,
        local_only: &local,
    };
    let found = saga::find(&tools, &question, &s.history, &s.today);
    s.question = question;
    s.found = Some(found);
}

#[when("I ask for the answer")]
fn ask_answer(w: &mut W) {
    let claude = claude(w).expect("Claude is set up");
    let s = s(w);
    let hits = s.found.as_ref().expect("a search").hits.clone();
    let (mut text, mut chunks) = (String::new(), 0);
    // As the app does: everything kept from Claude, local-only roots included.
    let kept = [s.exclude.clone(), local_strings(s)].concat();
    let sources = saga::answer(&claude, &s.question, &hits, &s.history, &kept, &mut |t| {
        text.push_str(t);
        chunks += 1;
    });
    (s.answer, s.chunks, s.sources) = (text, chunks, Some(sources));
}

fn local_strings(s: &Saga) -> Vec<String> {
    s.local.iter().map(|p| p.to_string_lossy().into_owned()).collect()
}

fn local_root(w: &mut W) -> PathBuf {
    s(w).local.first().cloned().expect("a local-only folder")
}

#[given(expr = "the local-only folder {string} with the generated PDFs:")]
fn local_folder(w: &mut W, name: String, step: &Step) {
    let _ = file(w, "x");
    let dir = s(w).dir.as_ref().expect("a temp folder").path().join(name);
    for row in step.table.as_ref().expect("a table").rows.iter().skip(1) {
        sample::text_pdf(&dir.join(row[0].replace('/', "\\")), &row[1].split(" // ").collect::<Vec<_>>());
    }
    s(w).local.push(dir);
}

#[given(expr = "the local-only folder holds the generated PDF {string} saying {string}")]
fn local_pdf(w: &mut W, rel: String, text: String) {
    sample::text_pdf(&local_root(w).join(rel.replace('/', "\\")), &[&text]);
}

#[given(expr = "the folder {string} in the local-only folder is never indexed")]
fn local_never(w: &mut W, rel: String) {
    let folder = local_root(w).join(rel.replace('/', "\\"));
    s(w).never.push(folder.to_string_lossy().into_owned());
}

/// Renamed away, as locking a Cryptomator vault takes its drive away.
#[given("the local-only folder is gone")]
#[when("the local-only folder is gone")]
fn local_gone(w: &mut W) {
    let dir = local_root(w);
    std::fs::rename(&dir, dir.with_extension("locked")).expect("renamed away");
}

#[when("the local-only folder is back")]
fn local_back(w: &mut W) {
    let dir = local_root(w);
    std::fs::rename(dir.with_extension("locked"), &dir).expect("renamed back");
}

/// The page sends hits back with the answer request; their flags must not matter.
#[when("the page marks every hit as sendable")]
fn page_marks(w: &mut W) {
    for hit in &mut s(w).found.as_mut().expect("a search").hits {
        (hit.private, hit.local) = (false, false);
    }
}

#[then(expr = "{string} is among the results marked local only")]
fn among_local(w: &mut W, name: String) {
    let hits = hits(w);
    let hit = hits.iter().find(|h| h.file == name).unwrap_or_else(|| panic!("{name} not among {hits:?}"));
    assert!(hit.local && hit.private, "{hit:?}");
    assert_eq!(hit.reason, saga::LOCAL_REASON);
}

#[then("no result is from the local-only folder")]
fn none_local(w: &mut W) {
    let local = local_strings(s(w));
    let hits = hits(w);
    assert!(!hits.is_empty(), "the search found nothing at all");
    assert!(hits.iter().all(|h| !saga::excluded(&h.path, &local) && !h.local), "{hits:?}");
}

/// The folder's path (also as JSON escapes it) and name, and every file name and stem in it.
#[then("no request to Claude contained anything from the local-only folder")]
fn nothing_local_sent(w: &mut W) {
    let root = local_root(w);
    let path = root.to_string_lossy().into_owned();
    let mut needles = vec![path.replace('\\', "\\\\"), path];
    needles.push(root.file_name().expect("a name").to_string_lossy().into_owned());
    for e in walkdir::WalkDir::new(&root)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
    {
        needles.push(e.file_name().to_string_lossy().into_owned());
        needles.push(e.path().file_stem().expect("a stem").to_string_lossy().into_owned());
    }
    let all = requests(w);
    assert!(!all.is_empty(), "Claude was asked nothing");
    for r in &all {
        for n in &needles {
            assert!(!r.raw.contains(n.as_str()), "a request contained {n}: {}", r.raw);
        }
    }
}

fn hits(w: &mut W) -> Vec<Hit> {
    s(w).found.as_ref().expect("a search").hits.clone()
}

#[then(expr = "the first result is {string} at page {int}")]
fn first_result(w: &mut W, name: String, page: u32) {
    let hits = hits(w);
    let first = hits.first().expect("a result");
    assert_eq!((first.file.as_str(), first.page), (name.as_str(), page));
}

#[then(expr = "{string} is not among the results")]
fn not_among(w: &mut W, name: String) {
    assert!(hits(w).iter().all(|h| h.file != name));
}

#[then(expr = "Claude was asked with the model {string} and saw {string}")]
fn asked_with(w: &mut W, model: String, text: String) {
    let first = requests(w).into_iter().next().expect("a request");
    assert_eq!(first.body["model"], model.as_str());
    assert!(first.raw.contains(&text), "{}", first.raw);
}

#[then(expr = "every result has the reason {string}")]
fn every_reason(w: &mut W, reason: String) {
    let hits = hits(w);
    assert!(!hits.is_empty() && hits.iter().all(|h| h.reason == reason), "{hits:?}");
}

#[then(expr = "Claude saw at most {int} words of each hit")]
fn few_words(w: &mut W, max: usize) {
    let rank = requests(w)
        .into_iter()
        .find(|r| r.body["output_config"]["format"]["schema"]["properties"].get("results").is_some())
        .expect("a ranking request");
    let user = rank.body["messages"][0]["content"].as_str().unwrap_or_default().to_string();
    for line in user.lines().filter(|l| l.starts_with("id ")) {
        let snippet = line.rsplit(" | ").next().unwrap_or_default();
        assert!(snippet.split_whitespace().count() <= max, "{line}");
    }
}

#[then(expr = "the answer streams in as {string}")]
fn streams(w: &mut W, text: String) {
    assert_eq!(s(w).answer, text);
    assert!(s(w).chunks > 1, "the answer came in one piece");
}

#[then(expr = "source {int} is {string} at page {int}")]
fn source(w: &mut W, n: usize, name: String, page: u32) {
    let sources = s(w).sources.clone().expect("an answer").expect("sources");
    let hit = &sources[n - 1];
    assert_eq!((hit.file.as_str(), hit.page), (name.as_str(), page));
}

#[then(expr = "the answer was asked with the model {string} as a stream")]
fn answer_model(w: &mut W, model: String) {
    let r = requests(w).into_iter().find(|r| r.body["stream"] == true).expect("a streamed request");
    assert_eq!(r.body["model"], model.as_str());
}

#[then(expr = "Claude saw {string}")]
fn saw(w: &mut W, text: String) {
    assert!(requests(w).iter().any(|r| r.raw.contains(&text)));
}

#[then(expr = "{string} is among the results")]
fn among(w: &mut W, name: String) {
    let hits = hits(w);
    assert!(hits.iter().any(|h| h.file == name), "{name} not among {hits:?}");
}

#[then(expr = "{string} is among the results with the reason {string}")]
fn among_with(w: &mut W, name: String, reason: String) {
    let hits = hits(w);
    let hit = hits.iter().find(|h| h.file == name).unwrap_or_else(|| panic!("{name} not among {hits:?}"));
    assert_eq!(hit.reason, reason);
}

#[then(expr = "no request to Claude contained {string} or {string}")]
fn never_sent(w: &mut W, a: String, b: String) {
    let all = requests(w);
    assert!(!all.is_empty());
    assert!(all.iter().all(|r| !r.raw.contains(&a) && !r.raw.contains(&b)));
}

#[then("no request reached Claude")]
fn no_request(w: &mut W) {
    assert!(requests(w).is_empty());
}

#[then(expr = "the note says {string}")]
fn note(w: &mut W, text: String) {
    let note = s(w).found.as_ref().and_then(|f| f.note.clone()).unwrap_or_default();
    assert!(note.contains(&text), "{note}");
}

#[then(expr = "the answer fails with {string}")]
fn answer_fails(w: &mut W, text: String) {
    let err = s(w).sources.clone().expect("an answer").expect_err("a failure");
    assert!(err.contains(&text), "{err}");
}

#[then(expr = "every request to Claude had the headers {string} and {string}")]
fn headers(w: &mut W, key: String, version: String) {
    let (vname, vvalue) = version.split_once(": ").expect("name: value");
    let all = requests(w);
    assert!(!all.is_empty());
    for r in all {
        assert!(r.headers.iter().any(|(n, v)| n == &key && v == KEY));
        assert!(r.headers.iter().any(|(n, v)| n == vname && v == vvalue));
    }
}

#[then("no request body contained the key")]
fn key_not_in_body(w: &mut W) {
    assert!(requests(w).iter().all(|r| !r.raw.contains(KEY)));
}

// ---------------------------------------------------------------- settings

fn settings(w: &W) -> Settings {
    w.tomo.clone().expect("settings read").expect("valid settings")
}

#[then(expr = "Saga's folder for the home {string} is {string}")]
fn saga_root(w: &mut W, home: String, root: String) {
    assert_eq!(settings(w).saga.root(Path::new(&home)), PathBuf::from(root));
}

#[then("no folder is excluded from Claude")]
fn none_excluded(w: &mut W) {
    assert!(settings(w).saga.exclude_from_claude.is_empty());
}

#[then(expr = "{string} is excluded from Claude")]
fn is_excluded(w: &mut W, path: String) {
    assert!(saga::excluded(&path, &settings(w).saga.exclude_from_claude));
}

#[then(expr = "{string} is not excluded from Claude")]
fn not_excluded(w: &mut W, path: String) {
    assert!(!saga::excluded(&path, &settings(w).saga.exclude_from_claude));
}

#[then("no folder is local only")]
fn none_local_only(w: &mut W) {
    assert!(settings(w).saga.local_only_roots.is_empty());
}

fn home() -> &'static Path {
    Path::new(r"C:\Users\someone")
}

#[then(expr = "{string} is local only")]
fn is_local_only(w: &mut W, path: String) {
    assert!(saga::excluded(&path, &settings(w).saga.local_only(home())));
}

#[then(expr = "{string} is not local only")]
fn not_local_only(w: &mut W, path: String) {
    assert!(!saga::excluded(&path, &settings(w).saga.local_only(home())));
}

#[then(expr = "{string} is kept from Claude")]
fn is_kept(w: &mut W, path: String) {
    assert!(saga::excluded(&path, &settings(w).saga.kept_from_claude(home())));
}

#[then("the client folders are never indexed")]
fn client_folders(w: &mut W) {
    assert_eq!(settings(w).saga.exclude_from_index, CLIENT_FOLDERS.map(String::from).to_vec());
}

fn never_indexed(w: &W, path: &str) -> bool {
    saga::excluded(path, &settings(w).saga.never_index(Path::new(r"C:\Users\someone")))
}

#[then(expr = "{string} is never indexed")]
fn is_never_indexed(w: &mut W, path: String) {
    assert!(never_indexed(w, &path));
}

#[then(expr = "{string} is indexed")]
fn is_indexed(w: &mut W, path: String) {
    assert!(!never_indexed(w, &path));
}

#[then("Saga's settings survive a save and load")]
fn saga_round_trip(w: &mut W) {
    let s = settings(w);
    assert_eq!(Settings::from_json(Some(&s.to_json())).expect("valid").saga, s.saga);
}

#[then(expr = "opening {string} at page {int} runs Kami with {string} and {string}")]
fn kami(_w: &mut W, path: String, page: u32, a: String, b: String) {
    assert_eq!(saga::kami_args(Path::new(&path), page), vec![a, b]);
}

// ---------------------------------------------------------------- expansion, semantic index, model

#[given(expr = "the generated PDF {string} says {string}")]
fn one_pdf(w: &mut W, rel: String, text: String) {
    sample::text_pdf(&file(w, &rel), &[&text]);
}

#[given(expr = "{int} generated policies for a Kfz-Versicherung")]
fn policies(w: &mut W, n: usize) {
    for i in 1..=n {
        sample::text_pdf(&file(w, &format!("Car/Policy {i}.pdf")), &["Ihre Kfz-Versicherung"]);
    }
}

#[given(expr = "{int} generated invoices for hosting")]
fn invoices(w: &mut W, n: usize) {
    for i in 1..=n {
        sample::text_pdf(
            &file(w, &format!("Business/Invoices/Invoice {i}.pdf")),
            &[&format!("Invoice {i} for hosting, EUR {i}0.00")],
        );
    }
}

#[then(expr = "Claude planned {int} time(s)")]
fn planned(w: &mut W, n: usize) {
    let plans = requests(w)
        .iter()
        .filter(|r| r.body["output_config"]["format"]["schema"]["properties"].get("keywords").is_some())
        .count();
    assert_eq!(plans, n);
}

#[then(expr = "the answer read {int} pages")]
fn answer_pages(w: &mut W, n: usize) {
    let r = requests(w).into_iter().find(|r| r.body["stream"] == true).expect("a streamed request");
    let text = r.body["messages"]
        .as_array()
        .and_then(|m| m.last())
        .and_then(|m| m["content"].as_str())
        .unwrap_or_default()
        .to_string();
    assert_eq!(text.lines().filter(|l| l.starts_with('[')).count(), n, "{text}");
}

#[given("the model is ready")]
fn model_ready(w: &mut W) {
    s(w).model_ready = true;
}

#[then(expr = "the results are in the order {string}")]
fn in_order(w: &mut W, names: String) {
    let files: Vec<String> = hits(w).iter().map(|h| h.file.clone()).collect();
    assert_eq!(files, list(&names));
}

#[then(expr = "there are {int} results")]
fn result_count(w: &mut W, n: usize) {
    assert_eq!(hits(w).len(), n);
}

#[then(expr = "Claude ranked {int} hits")]
fn ranked(w: &mut W, n: usize) {
    let shown = requests(w)
        .iter()
        .find(|r| r.body["output_config"]["format"]["schema"]["properties"].get("results").is_some())
        .and_then(|r| {
            r.body["messages"][0]["content"]
                .as_str()
                .map(|t| t.lines().filter(|l| l.starts_with("id ")).count())
        });
    assert_eq!(shown, Some(n));
}

#[then("there are no results")]
fn no_results(w: &mut W) {
    assert_eq!(hits(w), Vec::new());
}

#[then(expr = "{int} documents were embedded")]
fn embedded(w: &mut W, n: usize) {
    assert_eq!(s(w).embedded.docs, n);
}

#[then(expr = "a page of {int} words gives {int} chunks")]
fn chunked(_w: &mut W, words: usize, n: usize) {
    let page = vec!["word"; words].join(" ");
    let chunks = semantic::chunks(&page);
    assert_eq!(chunks.len(), n);
    assert!(chunks.iter().all(|c| c.split_whitespace().count() <= 280));
}

#[then(expr = "fusing the word hits {string} with the semantic hits {string} gives {string}")]
fn fused(_w: &mut W, words: String, meaning: String, expected: String) {
    let hits = |names: &str| list(names).into_iter().map(|p| Hit { path: p, ..Hit::default() }).collect::<Vec<_>>();
    let (a, b) = (hits(&words), hits(&meaning));
    let order: Vec<String> = semantic::fuse(&[(1.0, &a), (1.0, &b)], 10).into_iter().map(|h| h.path).collect();
    assert_eq!(order, list(&expected));
}

/// The test's model: one file, "model.onnx", whose content must be "hello".
const MODEL: [ModelFile; 1] = [ModelFile {
    name: "model.onnx",
    sha256: "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824",
    size: 5,
}];

#[given(expr = "a model server with the file {string} saying {string}")]
fn model_server(w: &mut W, _name: String, body: String) {
    let server = tiny_http::Server::http("127.0.0.1:0").expect("model server starts");
    let _ = file(w, "x");
    s(w).model_url = format!("http://{}", server.server_addr().to_ip().expect("an IP"));
    // Serves every request until the test process ends.
    std::thread::spawn(move || {
        for req in server.incoming_requests() {
            let _ = req.respond(tiny_http::Response::from_string(body.clone()));
        }
    });
}

fn model_dir(w: &mut W) -> PathBuf {
    s(w).dir.as_ref().expect("a temp folder").path().join("models")
}

#[when("the model is fetched")]
fn fetch_model(w: &mut W) {
    let dir = model_dir(w);
    let url = s(w).model_url.clone();
    s(w).fetched = Some(semantic::ensure_model(&dir, &url, &MODEL, &|_, _| {}));
}

#[then(expr = "{int} model files were downloaded")]
fn downloaded(w: &mut W, n: usize) {
    assert_eq!(s(w).fetched.clone().expect("a fetch"), Ok(n));
}

#[then(expr = "fetching fails with {string}")]
fn fetch_fails(w: &mut W, text: String) {
    let err = s(w).fetched.clone().expect("a fetch").expect_err("a failure");
    assert!(err.contains(&text), "{err}");
}

#[then(expr = "the model folder has no {string}")]
fn no_model_file(w: &mut W, name: String) {
    let dir = model_dir(w);
    assert!(!dir.join(&name).exists() && !dir.join(format!("{name}.part")).exists());
}

#[given(expr = "Kami is installed for {string}")]
fn kami_installed(w: &mut W, who: String) {
    let dir = tempfile::tempdir().expect("a temp folder");
    for place in who.split(", ").filter(|p| *p != "nobody") {
        std::fs::create_dir_all(dir.path().join(place).join("Kami")).unwrap();
        std::fs::write(dir.path().join(place).join(r"Kami\DatenwissenschaftenKami.exe"), "").unwrap();
    }
    w.saga.dir = Some(dir);
}

#[then(expr = "hits open in the Kami for {string}")]
fn kami_opens(w: &mut W, who: String) {
    let dir = w.saga.dir.as_ref().unwrap().path();
    let kami = saga::kami(&dir.join("all users"), &dir.join("this user"));
    assert_eq!(kami, dir.join(who).join(r"Kami\DatenwissenschaftenKami.exe"));
}
