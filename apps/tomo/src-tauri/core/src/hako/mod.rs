//! Hako (箱, box): the clipboard history's rules. What may be kept (never what Windows or Martin marks as
//! private), the caps, search, pins, and the sealed files in `%LOCALAPPDATA%\Tomo\hako`. The clipboard itself,
//! DPAPI and the strip window are in the app crate.

pub mod image;

use crate::settings::HakoSettings;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Text,
    Link,
    Image,
    Files,
}

/// One card. An image's PNG is sealed in its own file (`<id>.dat`); the card holds a small thumbnail.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Clip {
    pub id: u64,
    pub kind: Kind,
    /// The text or link; the file paths, one per line; empty for an image.
    pub text: String,
    /// The exe that put it on the clipboard, e.g. `chrome.exe`; empty when Windows names none.
    pub source: String,
    /// Unix seconds of the last copy.
    pub copied: u64,
    pub pinned: bool,
    /// A `data:image/png` thumbnail of an image.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumb: Option<String>,
    /// SHA-256 of the content, to find the same clip again.
    pub hash: String,
}

/// What was copied, as read from the clipboard.
pub enum Content {
    Text(String),
    /// The PNG and its thumbnail (a data URL).
    Image {
        png: Vec<u8>,
        thumb: String,
    },
    Files(Vec<String>),
}

/// The private marks Windows defines for clipboard monitors (and KeePass' older one).
#[derive(Clone, Copy, Debug, Default)]
pub struct Marks {
    /// `ExcludeClipboardContentFromMonitorProcessing` is on the clipboard.
    pub exclude_from_monitors: bool,
    /// The DWORD in `CanIncludeInClipboardHistory`, when present.
    pub history_allowed: Option<bool>,
    /// `Clipboard Viewer Ignore` is on the clipboard.
    pub viewer_ignore: bool,
}

impl Marks {
    pub fn private(&self) -> bool {
        self.exclude_from_monitors || self.history_allowed == Some(false) || self.viewer_ignore
    }
}

/// Whether a clip may be kept at all: not marked private, not from an excluded app.
pub fn may_keep(marks: Marks, source: &str, settings: &HakoSettings) -> bool {
    !marks.private() && !settings.exclude_apps.iter().any(|app| app.trim().eq_ignore_ascii_case(source.trim()))
}

/// A single http(s) address without spaces is a link.
pub fn text_kind(text: &str) -> Kind {
    let t = text.trim();
    let link = (t.starts_with("https://") || t.starts_with("http://")) && t.len() > 8 && !t.contains(char::is_whitespace);
    if link {
        Kind::Link
    } else {
        Kind::Text
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct History {
    /// Newest first.
    pub clips: Vec<Clip>,
    pub next_id: u64,
}

/// A clip added (its id) and the cards that left to make room (their image files go too).
pub struct Added {
    pub id: u64,
    pub dropped: Vec<Clip>,
}

impl History {
    /// Puts the content in front (an equal one moves there), then applies the caps. `None`: nothing to keep.
    pub fn add(&mut self, content: &Content, source: &str, now: u64, settings: &HakoSettings) -> Option<Added> {
        let (kind, text, thumb, bytes): (Kind, String, Option<String>, &[u8]) = match content {
            Content::Text(t) if t.trim().is_empty() => return None,
            Content::Text(t) => (text_kind(t), t.clone(), None, t.as_bytes()),
            Content::Image { png, thumb } => (Kind::Image, String::new(), Some(thumb.clone()), png),
            Content::Files(f) if f.is_empty() => return None,
            Content::Files(f) => (Kind::Files, f.join("\n"), None, &[]),
        };
        let hash = hex(&Sha256::new()
            .chain_update([kind as u8])
            .chain_update(if bytes.is_empty() { text.as_bytes() } else { bytes })
            .finalize());
        let clip = match self.clips.iter().position(|c| c.hash == hash) {
            Some(i) => Clip {
                copied: now,
                source: source.into(),
                ..self.clips.remove(i)
            },
            None => {
                self.next_id += 1;
                Clip {
                    id: self.next_id,
                    kind,
                    text,
                    source: source.into(),
                    copied: now,
                    pinned: false,
                    thumb,
                    hash,
                }
            }
        };
        let id = clip.id;
        self.clips.insert(0, clip);
        Some(Added {
            id,
            dropped: self.trim(settings, now),
        })
    }

    /// Drops unpinned cards older than `maxDays`, then the oldest unpinned beyond `maxItems`.
    pub fn trim(&mut self, settings: &HakoSettings, now: u64) -> Vec<Clip> {
        let oldest = now.saturating_sub(u64::from(settings.max_days) * 86_400);
        let (mut kept, mut dropped) = (Vec::new(), Vec::new());
        for clip in std::mem::take(&mut self.clips) {
            let room = kept.len() < settings.max_items as usize;
            if clip.pinned || (clip.copied >= oldest && room) {
                kept.push(clip);
            } else {
                dropped.push(clip);
            }
        }
        // Pinned cards past the cap push out unpinned ones still in.
        while kept.len() > settings.max_items as usize {
            match kept.iter().rposition(|c| !c.pinned) {
                Some(i) => dropped.push(kept.remove(i)),
                None => break,
            }
        }
        self.clips = kept;
        dropped
    }

    /// The cards to show for a search: every word must appear in the text or the source app (any case).
    /// Pinned first, then newest first.
    pub fn search(&self, query: &str) -> Vec<&Clip> {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        let hit = |c: &Clip| {
            let hay = format!("{}\n{}", c.text, c.source).to_lowercase();
            words.iter().all(|w| hay.contains(w.as_str()))
        };
        let mut found: Vec<&Clip> = self.clips.iter().filter(|c| hit(c)).collect();
        found.sort_by_key(|c| (!c.pinned, std::cmp::Reverse(c.copied)));
        found
    }

    pub fn get(&self, id: u64) -> Option<&Clip> {
        self.clips.iter().find(|c| c.id == id)
    }

    pub fn pin(&mut self, id: u64, pinned: bool) -> bool {
        self.clips.iter_mut().find(|c| c.id == id).map(|c| c.pinned = pinned).is_some()
    }

    /// Moves a card to the front, as if copied again (after Hako pasted it).
    pub fn touch(&mut self, id: u64, now: u64) {
        if let Some(i) = self.clips.iter().position(|c| c.id == id) {
            let clip = Clip {
                copied: now,
                ..self.clips.remove(i)
            };
            self.clips.insert(0, clip);
        }
    }

    pub fn delete(&mut self, id: u64) -> Option<Clip> {
        let i = self.clips.iter().position(|c| c.id == id)?;
        Some(self.clips.remove(i))
    }

    /// Removes every unpinned card, or every card.
    pub fn clear(&mut self, pinned_too: bool) -> Vec<Clip> {
        let (gone, kept) = std::mem::take(&mut self.clips).into_iter().partition(|c| pinned_too || !c.pinned);
        self.clips = kept;
        gone
    }
}

/// Seals bytes for the signed-in user only (DPAPI in the app, a stand-in in the tests).
pub trait Seal {
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, String>;
    fn open(&self, sealed: &[u8]) -> Result<Vec<u8>, String>;
}

/// The sealed files in one folder: `history.dat` and one `<id>.dat` per image.
pub struct Store<'a> {
    pub dir: PathBuf,
    pub seal: &'a dyn Seal,
}

impl Store<'_> {
    fn history_file(&self) -> PathBuf {
        self.dir.join("history.dat")
    }

    fn image_file(&self, id: u64) -> PathBuf {
        self.dir.join(format!("{id}.dat"))
    }

    /// The saved history; none yet is empty. One that doesn't unseal or parse is moved to `history.dat.bad`
    /// (kept, never overwritten by the next save) and Hako starts empty.
    pub fn load(&self) -> History {
        let file = self.history_file();
        let Ok(sealed) = std::fs::read(&file) else { return History::default() };
        match self
            .seal
            .open(&sealed)
            .and_then(|plain| serde_json::from_slice(&plain).map_err(|e| e.to_string()))
        {
            Ok(history) => history,
            Err(_) => {
                let _ = std::fs::rename(&file, file.with_extension("dat.bad"));
                History::default()
            }
        }
    }

    pub fn save(&self, history: &History) -> Result<(), String> {
        let plain = serde_json::to_vec(history).map_err(|e| e.to_string())?;
        write_atomic(&self.history_file(), &self.seal.seal(&plain)?)
    }

    pub fn save_image(&self, id: u64, png: &[u8]) -> Result<(), String> {
        write_atomic(&self.image_file(id), &self.seal.seal(png)?)
    }

    pub fn image(&self, id: u64) -> Result<Vec<u8>, String> {
        self.seal.open(&std::fs::read(self.image_file(id)).map_err(|e| e.to_string())?)
    }

    /// Deletes the image files of cards that left the history.
    pub fn forget(&self, clips: &[Clip]) {
        for clip in clips.iter().filter(|c| c.kind == Kind::Image) {
            let _ = std::fs::remove_file(self.image_file(clip.id));
        }
    }
}

fn write_atomic(file: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = file.with_extension("tmp");
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, file).map_err(|e| e.to_string())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
