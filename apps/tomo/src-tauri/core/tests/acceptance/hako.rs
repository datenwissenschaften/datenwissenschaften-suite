//! Steps for Hako, the clipboard history (`hako.feature`, and its settings in `settings.feature`).

use crate::{list, W};
use cucumber::{given, then, when};
use tomo_core::hako::{Content, History, Marks, Seal, Store};
use tomo_core::settings::HakoSettings;

/// A test PNG: only its bytes matter here.
const IMAGE: &[u8] = b"\x89PNG\r\n\x1a\n test image bytes";

#[derive(Debug, Default)]
pub struct Hako {
    settings: HakoSettings,
    history: History,
    dir: Option<tempfile::TempDir>,
}

/// A stand-in for DPAPI: reversible, and nothing readable survives it. A file sealed for "another user"
/// carries another tag and does not open.
struct TestSeal;

impl Seal for TestSeal {
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        Ok([b"me:".as_slice(), &plain.iter().map(|b| b ^ 0x5a).collect::<Vec<u8>>()].concat())
    }
    fn open(&self, sealed: &[u8]) -> Result<Vec<u8>, String> {
        let body = sealed.strip_prefix(b"me:".as_slice()).ok_or("sealed for another user")?;
        Ok(body.iter().map(|b| b ^ 0x5a).collect())
    }
}

impl Hako {
    fn store(&mut self) -> Store<'static> {
        let dir = self.dir.get_or_insert_with(|| tempfile::tempdir().expect("a temp folder")).path().to_path_buf();
        Store { dir, seal: &TestSeal }
    }

    fn copy(&mut self, source: &str, content: Content, marks: Marks, minute: u64) {
        if !tomo_core::hako::may_keep(marks, source, &self.settings) {
            return;
        }
        let store = self.store();
        if let Content::Image { png, .. } = &content {
            let added = self.history.add(&content, source, minute * 60, &self.settings).expect("kept");
            store.save_image(added.id, png).expect("image saved");
            store.forget(&added.dropped);
        } else if let Some(added) = self.history.add(&content, source, minute * 60, &self.settings) {
            store.forget(&added.dropped);
        }
    }

    fn id(&self, text: &str) -> u64 {
        self.history
            .clips
            .iter()
            .find(|c| c.text == text)
            .unwrap_or_else(|| panic!("no card {text}"))
            .id
    }
}

fn shown(clips: &[&tomo_core::hako::Clip]) -> String {
    let names: Vec<String> = clips
        .iter()
        .map(|c| if c.text.is_empty() { "an image".into() } else { c.text.replace('\n', ", ") })
        .collect();
    names.join(", ")
}

#[given(expr = "Hako with at most {int} clips for {int} days")]
fn caps(w: &mut W, items: u32, days: u32) {
    w.hako.settings.max_items = items;
    w.hako.settings.max_days = days;
}

#[given(expr = "the apps {string} are excluded")]
fn excluded(w: &mut W, apps: String) {
    w.hako.settings.exclude_apps = list(&apps);
}

#[when(expr = "{string} copies the text {string} at minute {int}")]
fn copies_text(w: &mut W, source: String, text: String, minute: u64) {
    w.hako.copy(&source, Content::Text(text), Marks::default(), minute);
}

#[when(expr = "{string} copies the text {string} at day {int}")]
fn copies_text_day(w: &mut W, source: String, text: String, day: u64) {
    w.hako.copy(&source, Content::Text(text), Marks::default(), day * 24 * 60);
}

#[when(expr = "{string} copies the text {string} marked {string} at minute {int}")]
fn copies_marked(w: &mut W, source: String, text: String, mark: String, minute: u64) {
    let marks = match mark.as_str() {
        "ExcludeClipboardContentFromMonitorProcessing" => Marks {
            exclude_from_monitors: true,
            ..Marks::default()
        },
        "CanIncludeInClipboardHistory=0" => Marks {
            history_allowed: Some(false),
            ..Marks::default()
        },
        "CanIncludeInClipboardHistory=1" => Marks {
            history_allowed: Some(true),
            ..Marks::default()
        },
        "Clipboard Viewer Ignore" => Marks {
            viewer_ignore: true,
            ..Marks::default()
        },
        other => panic!("no mark {other}"),
    };
    w.hako.copy(&source, Content::Text(text), marks, minute);
}

#[when(expr = "{string} copies an image at minute {int}")]
fn copies_image(w: &mut W, source: String, minute: u64) {
    let content = Content::Image {
        png: IMAGE.to_vec(),
        thumb: "data:image/png;base64,AAAA".into(),
    };
    w.hako.copy(&source, content, Marks::default(), minute);
}

#[when(expr = "{string} copies the files {string} at minute {int}")]
fn copies_files(w: &mut W, source: String, files: String, minute: u64) {
    w.hako.copy(&source, Content::Files(list(&files)), Marks::default(), minute);
}

#[when(expr = "I pin {string}")]
fn pin(w: &mut W, text: String) {
    let id = w.hako.id(&text);
    assert!(w.hako.history.pin(id, true));
}

#[when(expr = "I delete {string}")]
fn delete(w: &mut W, text: String) {
    let id = w.hako.id(&text);
    let gone = w.hako.history.delete(id).expect("deleted");
    w.hako.store().forget(&[gone]);
}

#[when("I clear the history")]
fn clear(w: &mut W) {
    w.hako.history.clear(false);
}

#[when("I clear the history including pinned cards")]
fn clear_all(w: &mut W) {
    w.hako.history.clear(true);
}

#[when("Hako saves its history")]
fn save(w: &mut W) {
    let history = w.hako.history.clone();
    w.hako.store().save(&history).expect("saved");
}

#[when("Hako starts again")]
fn restart(w: &mut W) {
    w.hako.history = w.hako.store().load();
}

#[given("a history file sealed for another user")]
fn foreign(w: &mut W) {
    let file = w.hako.store().dir.join("history.dat");
    std::fs::write(file, b"them:not for you").expect("written");
}

#[then(expr = "the history is {string}")]
fn history_is(w: &mut W, expected: String) {
    assert_eq!(shown(&w.hako.history.search("")), expected);
}

#[then("the history is empty")]
fn history_empty(w: &mut W) {
    assert!(w.hako.history.clips.is_empty(), "{:?}", w.hako.history.clips);
}

#[then(expr = "the history has {int} cards")]
fn history_count(w: &mut W, n: usize) {
    assert_eq!(w.hako.history.clips.len(), n);
}

#[then(expr = "the newest card is a {string} from {string} copied at minute {int}")]
fn newest(w: &mut W, kind: String, source: String, minute: u64) {
    let clip = &w.hako.history.clips[0];
    assert_eq!(serde_json::to_value(clip.kind).unwrap(), kind.as_str());
    assert_eq!((clip.source.as_str(), clip.copied), (source.as_str(), minute * 60));
}

#[then(expr = "searching {string} finds {string}")]
fn searching(w: &mut W, query: String, expected: String) {
    assert_eq!(shown(&w.hako.history.search(&query)), expected);
}

#[then(expr = "no file in Hako's folder contains {string} or the image")]
fn sealed(w: &mut W, text: String) {
    let dir = w.hako.store().dir;
    let files: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
    assert!(files.len() >= 2, "history and image files: {files:?}");
    for file in files {
        let bytes = std::fs::read(&file).unwrap();
        let has = |needle: &[u8]| bytes.windows(needle.len()).any(|w| w == needle);
        assert!(!has(text.as_bytes()) && !has(IMAGE), "{} is readable", file.display());
    }
}

#[then("the image of the newest card reads back unchanged")]
fn image_back(w: &mut W) {
    let id = w.hako.history.clips[0].id;
    assert_eq!(w.hako.store().image(id).expect("image"), IMAGE);
}

#[then(expr = "the unreadable file is kept as {string}")]
fn kept_bad(w: &mut W, name: String) {
    assert!(w.hako.store().dir.join(name).exists());
}

#[then(expr = "Hako keeps at most {int} clips for {int} days and skips {string}")]
fn defaults(w: &mut W, items: u32, days: u32, apps: String) {
    let s = w.tomo.clone().expect("settings read").unwrap_or_default().hako;
    assert_eq!((s.max_items, s.max_days, s.exclude_apps), (items, days, list(&apps)));
}
