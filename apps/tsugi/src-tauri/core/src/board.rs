//! The board over a folder with one file per todo. The person, Claude and Tsugi all write there, so every write names
//! the version it was made from and is refused when the file has changed since.

use crate::todo::{Column, Todo};
use chrono::{Days, NaiveDate};
use serde::{Deserialize, Serialize};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{ErrorKind, Write};
use std::path::Path;
use suite_i18n::tr;

/// The person's places in Today.
pub const PLACES: usize = 3;
/// Done todos stay on the board for this many days, and in the folder for good.
const DONE_DAYS: u64 = 7;
const MAX_BYTES: u64 = 256 * 1024;
const LOG: &str = "log.jsonl";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Card {
    /// The file's name without `.md`.
    pub id: String,
    /// The version that was read.
    pub rev: String,
    pub todo: Todo,
}

/// A file that can't be read as a todo. It is shown and never written.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Broken {
    pub file: String,
    pub error: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Board {
    pub cards: Vec<Card>,
    pub broken: Vec<Broken>,
}

/// Why a change was not made. Nothing was written then.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Refused {
    /// The file changed after `rev` was read; this is what it says now.
    Changed {
        current: Box<Card>,
    },
    /// All places in Today are taken.
    Full,
    /// Waiting needs someone or a day to wait for.
    Reason,
    Error {
        message: String,
    },
}

impl From<String> for Refused {
    fn from(message: String) -> Self {
        Refused::Error { message }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub at: String,
    /// `me` on the board, `file` for anyone who edited the file, `tsugi` for what a day brought.
    pub by: String,
    pub id: String,
    pub what: String,
}

fn rev(text: &str) -> String {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

fn card(file: &Path, id: &str) -> Result<Card, String> {
    let size = std::fs::metadata(file).map_err(|e| e.to_string())?.len();
    if size > MAX_BYTES {
        return Err(tr!("the file is too big"));
    }
    let text = std::fs::read_to_string(file).map_err(|e| e.to_string())?;
    Ok(Card {
        id: id.into(),
        rev: rev(&text),
        todo: Todo::parse(&text)?,
    })
}

impl Board {
    /// Every todo in the folder, by its deadline or the day it waits for, then the oldest first.
    pub fn read(folder: &Path) -> Result<Board, String> {
        let failed = |e: std::io::Error| tr!("{folder} can't be read: {error}", folder = folder.display(), error = e);
        let mut board = Board::default();
        for entry in std::fs::read_dir(folder).map_err(failed)? {
            let path = entry.map_err(failed)?.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let Some(id) = name.strip_suffix(".md").filter(|id| *id != "CLAUDE" && path.is_file()) else {
                continue;
            };
            match card(&path, id) {
                Ok(card) => board.cards.push(card),
                Err(error) => board.broken.push(Broken { file: name, error }),
            }
        }
        board
            .cards
            .sort_by_key(|c| (c.todo.due.or(c.todo.from).unwrap_or(NaiveDate::MAX), c.todo.created, c.id.clone()));
        board.broken.sort_by(|a, b| a.file.cmp(&b.file));
        Ok(board)
    }

    pub fn card(&self, id: &str) -> Option<&Card> {
        self.cards.iter().find(|c| c.id == id)
    }

    /// Without what was done more than a week ago; the newest done first.
    pub fn shown(mut self, today: NaiveDate) -> Board {
        let since = today - Days::new(DONE_DAYS);
        self.cards.retain(|c| c.todo.done.is_none_or(|day| day > since));
        self.cards.sort_by_key(|c| c.todo.done.map(std::cmp::Reverse));
        self
    }

    /// What changed from `self` to `new`.
    pub fn changes(&self, new: &Board, at: &str, by: &str) -> Vec<Change> {
        let change = |id: &str, what: String| Change {
            at: at.into(),
            by: by.into(),
            id: id.into(),
            what,
        };
        let name = |column: Column| format!("{column:?}").to_lowercase();
        let gone = self.cards.iter().filter(|c| new.card(&c.id).is_none());
        let there = new.cards.iter().filter_map(|c| match self.card(&c.id) {
            None => Some(change(&c.id, format!("added to {}", name(c.todo.column)))),
            Some(old) if old.todo.column != c.todo.column => Some(change(&c.id, format!("{} to {}", name(old.todo.column), name(c.todo.column)))),
            Some(old) if old.todo != c.todo => Some(change(&c.id, "edited".into())),
            Some(_) => None,
        });
        gone.map(|c| change(&c.id, "removed".into())).chain(there).collect()
    }
}

/// Reads the folder, settles it and logs what changed since `before` was read.
pub fn refresh(folder: &Path, before: Option<&Board>, today: NaiveDate, at: &str, by: &str) -> Result<Board, String> {
    let mut board = Board::read(folder)?;
    let mut changes = before.map_or_else(Vec::new, |b| b.changes(&board, at, by));
    if settle(folder, &board, today) {
        let settled = Board::read(folder)?;
        changes.extend(board.changes(&settled, at, "tsugi"));
        board = settled;
    }
    log(folder, &changes).map_err(|e| tr!("the log can't be written: {error}", error = e))?;
    Ok(board)
}

/// Moves todos whose day has come, and dates the ones someone marked done in the file. One that can't be written now
/// is tried again at the next read.
pub fn settle(folder: &Path, board: &Board, today: NaiveDate) -> bool {
    let mut any = false;
    for card in &board.cards {
        let mut todo = card.todo.clone();
        todo.settle(today);
        any |= todo != card.todo && save(folder, &card.id, &card.rev, todo, today).is_ok();
    }
    any
}

pub fn save(folder: &Path, id: &str, from_rev: &str, mut todo: Todo, today: NaiveDate) -> Result<(), Refused> {
    let board = Board::read(folder)?;
    // Only a name that was read from the folder is ever written to.
    let current = board.card(id).ok_or_else(|| tr!("this todo is gone or its file is broken"))?;
    if current.rev != from_rev {
        return Err(Refused::Changed {
            current: Box::new(current.clone()),
        });
    }
    todo.settle(today);
    check(&board, Some(current), &todo)?;
    let new = folder.join(format!("{id}.md.new"));
    let write = std::fs::write(&new, todo.text()).and_then(|()| std::fs::rename(&new, folder.join(format!("{id}.md"))));
    write.map_err(|e| {
        let _ = std::fs::remove_file(&new);
        tr!("{file} can't be saved: {error}", file = id, error = e).into()
    })
}

/// Writes a new todo and returns its id, made of the day and the title.
pub fn add(folder: &Path, mut todo: Todo, today: NaiveDate) -> Result<String, Refused> {
    todo.settle(today);
    check(&Board::read(folder)?, None, &todo)?;
    let name = format!("{today}-{}", slug(&todo.title));
    for n in 1..100 {
        let id = if n == 1 { name.clone() } else { format!("{name}-{n}") };
        let file = std::fs::File::create_new(folder.join(format!("{id}.md")));
        match file.and_then(|mut f| f.write_all(todo.text().as_bytes())) {
            Ok(()) => return Ok(id),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(tr!("{file} can't be saved: {error}", file = id, error = e).into()),
        }
    }
    Err(tr!("there are too many todos with this title").into())
}

fn check(board: &Board, before: Option<&Card>, todo: &Todo) -> Result<(), Refused> {
    if todo.title.trim().is_empty() {
        return Err(tr!("the todo needs a title").into());
    }
    let named = todo.waiting_for.as_ref().is_some_and(|w| !w.trim().is_empty());
    if todo.column == Column::Waiting && !named && todo.from.is_none() {
        return Err(Refused::Reason);
    }
    let had_one = before.is_some_and(|c| c.todo.takes_a_place());
    if todo.takes_a_place() && !had_one && board.cards.iter().filter(|c| c.todo.takes_a_place()).count() >= PLACES {
        return Err(Refused::Full);
    }
    Ok(())
}

fn slug(title: &str) -> String {
    let mut slug = String::new();
    for c in title.to_lowercase().chars() {
        match c {
            'ä' => slug += "ae",
            'ö' => slug += "oe",
            'ü' => slug += "ue",
            'ß' => slug += "ss",
            c if c.is_ascii_alphanumeric() => slug.push(c),
            _ if slug.ends_with('-') || slug.is_empty() => {}
            _ => slug.push('-'),
        }
        if slug.len() >= 48 {
            break;
        }
    }
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() { "todo" } else { slug }.into()
}

/// One JSON line per change, next to the todos.
fn log(folder: &Path, changes: &[Change]) -> std::io::Result<()> {
    if changes.is_empty() {
        return Ok(());
    }
    let mut lines = String::new();
    for change in changes {
        lines += &serde_json::to_string(change)?;
        lines.push('\n');
    }
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(folder.join(LOG))?;
    file.write_all(lines.as_bytes())
}
