//! The Gherkin suite of `tests/features`, on real files in a temporary folder.

use chrono::NaiveDate;
use cucumber::{given, then, when, World};
use std::path::PathBuf;
use tempfile::TempDir;
use tsugi_core::board::{self, Board, Card, Refused};
use tsugi_core::settings::Settings;
use tsugi_core::todo::{Area, Column, Todo, Who};
use tsugi_core::{draft, flow};

fn main() {
    futures::executor::block_on(W::cucumber().fail_on_skipped().run_and_exit("tests/features"));
}

#[derive(Debug, World)]
#[world(init = Self::new)]
struct W {
    tmp: TempDir,
    today: NaiveDate,
    /// The board as it was last read.
    board: Option<Board>,
    opened: Option<Card>,
    /// The file the last step was about.
    file: String,
    before: Vec<u8>,
    /// The last title added.
    title: String,
    result: Result<(), Refused>,
    settings: Settings,
    /// What Flow Launcher got.
    answer: serde_json::Value,
}

fn column(name: &str) -> Column {
    serde_json::from_value(name.into()).unwrap()
}

fn date(text: &str) -> NaiveDate {
    text.parse().unwrap()
}

impl W {
    fn new() -> Self {
        let tmp = TempDir::new().unwrap();
        std::fs::create_dir(tmp.path().join("todos")).unwrap();
        let settings = Settings {
            folder: Some(tmp.path().join("todos")),
            ..Settings::default()
        };
        Self {
            settings,
            answer: serde_json::Value::Null,
            tmp,
            today: date("2027-01-04"),
            board: None,
            opened: None,
            file: String::new(),
            before: Vec::new(),
            title: String::new(),
            result: Ok(()),
        }
    }

    fn folder(&self) -> PathBuf {
        self.tmp.path().join("todos")
    }

    fn todo(&self, title: &str, column: Column) -> Todo {
        Todo {
            title: title.into(),
            column,
            who: Who::Me,
            area: Area::Company,
            source: "note".into(),
            created: self.today,
            due: None,
            from: None,
            waiting_for: None,
            done_when: None,
            approval: None,
            done: None,
            rejected: None,
            notes: String::new(),
            other: Default::default(),
        }
    }

    /// Straight into the folder, as a person or Claude would.
    fn put(&mut self, todo: &Todo) {
        let name = todo.title.to_lowercase().replace(' ', "-");
        self.file = format!("{name}.md");
        std::fs::write(self.folder().join(&self.file), todo.text()).unwrap();
        self.read("file");
    }

    fn read(&mut self, by: &str) {
        self.board = Some(board::refresh(&self.folder(), self.board.as_ref(), self.today, "2027-01-04T09:00:00Z", by).unwrap());
    }

    fn find(&mut self, title: &str) -> Card {
        let board = Board::read(&self.folder()).unwrap();
        let card = board.cards.iter().find(|c| c.todo.title == title);
        let card = card.unwrap_or_else(|| panic!("no {title} in {board:?}")).clone();
        self.file = format!("{}.md", card.id);
        card
    }

    fn change(&mut self, title: &str, edit: impl Fn(&mut Todo)) {
        let card = self.find(title);
        let mut todo = card.todo;
        edit(&mut todo);
        self.result = board::save(&self.folder(), &card.id, &card.rev, todo, self.today);
        self.read("me");
    }

    fn text(&self) -> String {
        std::fs::read_to_string(self.folder().join(&self.file)).unwrap()
    }
}

#[given(regex = r"^today is (\S+)$")]
fn today(w: &mut W, day: String) {
    w.today = date(&day);
    w.read("file");
}

#[given(regex = r"^today holds 3 todos of mine$")]
fn full(w: &mut W) {
    for n in 1..=3 {
        w.put(&w.todo(&format!("Mine {n}"), Column::Today));
    }
}

#[given(regex = r#"^"(.+)" is in (\w+)$"#)]
fn is_there(w: &mut W, title: String, name: String) {
    w.put(&w.todo(&title, column(&name)));
}

#[given(regex = r#"^"(.+)" for claude is in (\w+)$"#)]
fn for_claude(w: &mut W, title: String, name: String) {
    w.put(&Todo {
        who: Who::Claude,
        ..w.todo(&title, column(&name))
    });
}

#[given(regex = r#"^"(.+)" waits until (\S+)$"#)]
fn waits(w: &mut W, title: String, day: String) {
    w.put(&Todo {
        from: Some(date(&day)),
        ..w.todo(&title, Column::Waiting)
    });
}

#[given(regex = r#"^"(.+)" was done on (\S+)$"#)]
fn was_done(w: &mut W, title: String, day: String) {
    w.put(&Todo {
        done: Some(date(&day)),
        ..w.todo(&title, Column::Done)
    });
}

#[given(regex = r#"^I opened "(.+)"$"#)]
fn open(w: &mut W, title: String) {
    w.opened = Some(w.find(&title));
}

#[given(regex = r#"^a file "(.+)" with (.+)$"#)]
fn a_file(w: &mut W, name: String, content: String) {
    let good = w.todo("Broken", Column::Ready).text();
    let bytes = match content.as_str() {
        "no front matter" => b"just text\n".to_vec(),
        "an unknown column" => good.replace("column: ready", "column: someday").into_bytes(),
        "a nested value" => good.replace("source: note", "source:\n  - note").into_bytes(),
        "a title given twice" => good.replace("who: me", "title: Again\nwho: me").into_bytes(),
        "bytes that are not text" => vec![0xff, 0xfe, 0x00, 0x41],
        other => panic!("{other}"),
    };
    std::fs::write(w.folder().join(&name), &bytes).unwrap();
    (w.file, w.before) = (name, bytes);
}

#[given(regex = r#"^a file written by hand on Windows with quotes and the key "mood: calm"$"#)]
fn by_hand(w: &mut W) {
    let text = "\u{feff}---\ntitle: 'It''s: quoted'\n# a comment\ncolumn: \"ready\"\nwho: me\narea: private\nsource: note\ncreated: 2027-01-02\ndue:\nmood: calm\n---\n\nFirst line\n\n---\n\nLast line\n";
    std::fs::write(w.folder().join("by-hand.md"), text.replace('\n', "\r\n")).unwrap();
}

#[when(regex = r#"^I add "(.+)" to (\w+)$"#)]
fn add(w: &mut W, title: String, name: String) {
    let todo = w.todo(&title, column(&name));
    let id = board::add(&w.folder(), todo, w.today).unwrap();
    w.file = format!("{id}.md");
    w.title = title;
    w.read("me");
}

#[when(regex = r#"^I move "(.+)" to (\w+)$"#)]
fn move_to(w: &mut W, title: String, name: String) {
    w.change(&title, |t| t.column = column(&name));
}

#[when(regex = r#"^I rename "(.+)" to "(.+)"$"#)]
fn rename(w: &mut W, title: String, new: String) {
    w.change(&title, |t| t.title = new.clone());
}

#[when(regex = r#"^I reject "(.+)"$"#)]
fn reject(w: &mut W, title: String) {
    w.change(&title, |t| {
        t.column = Column::Done;
        t.rejected = Some("yes".into());
    });
}

#[given(regex = r#"^its file is changed to say "(\w+): (.+)"$"#)]
#[when(regex = r#"^its file is changed to say "(\w+): (.+)"$"#)]
fn edit_file(w: &mut W, key: String, value: String) {
    let text = w.text();
    let mut lines: Vec<&str> = text.lines().filter(|l| !l.starts_with(&format!("{key}:"))).collect();
    let line = format!("{key}: {value}");
    lines.insert(1, &line);
    std::fs::write(w.folder().join(&w.file), lines.join("\n") + "\n").unwrap();
}

#[when("the board is read")]
fn read(w: &mut W) {
    w.read("file");
}

#[when(regex = r#"^I save what I opened with the note "(.+)"$"#)]
fn save_opened(w: &mut W, note: String) {
    let card = w.opened.clone().unwrap();
    let todo = Todo { notes: note, ..card.todo };
    w.result = board::save(&w.folder(), &card.id, &card.rev, todo, w.today);
}

#[when(regex = r#"^I save a todo under the name "(.+)"$"#)]
fn save_as(w: &mut W, name: String) {
    let todo = w.todo("Outside", Column::Ready);
    w.result = board::save(&w.folder(), &name, "", todo, w.today);
}

#[given("no folder is chosen")]
fn no_folder(w: &mut W) {
    w.settings.folder = None;
}

#[given(regex = r#"^"(.+)" is a client$"#)]
fn client(w: &mut W, name: String) {
    w.settings.clients.push(name);
}

#[when(regex = r"^Flow Launcher sends (.+)$")]
fn send(w: &mut W, request: String) {
    w.answer = flow::answer(&request, &Ok(w.settings.clone()), w.today);
}

#[when(regex = r#"^Flow Launcher asks for "(.+)"$"#)]
fn ask(w: &mut W, words: String) {
    send(w, serde_json::json!({ "method": "query", "parameters": [words] }).to_string());
}

/// Enter sends back exactly the action that was offered.
#[when(regex = r#"^I press Enter on "(.+)"$"#)]
fn enter(w: &mut W, words: String) {
    ask(w, words.clone());
    send(w, w.answer["result"][0]["JsonRPCAction"].to_string());
    assert_eq!(w.answer, serde_json::json!({}));
    w.find(&words);
}

#[when(regex = r"^Claude answers (.+)$")]
fn claude(w: &mut W, answer: String) {
    let board = Board::read(&w.folder()).unwrap();
    let card = draft::open(&board, &w.settings).next().unwrap();
    if let Ok(todo) = draft::worded(&card.todo, serde_json::from_str(&answer).unwrap()) {
        board::save(&w.folder(), &card.id, &card.rev, todo, w.today).unwrap();
    }
}

#[when(regex = r#"^its file is changed to say "title: (.+)" while Claude thinks$"#)]
fn while_thinking(w: &mut W, title: String) {
    let board = Board::read(&w.folder()).unwrap();
    let card = board.cards[0].clone();
    edit_file(w, "title".into(), title);
    let answer = serde_json::json!({ "title": "Late", "who": "me", "area": "private", "due": null, "waiting_for": null, "risky": false });
    let result = board::save(&w.folder(), &card.id, &card.rev, draft::worded(&card.todo, answer).unwrap(), w.today);
    assert!(matches!(result, Err(Refused::Changed { .. })), "{result:?}");
}

#[then(regex = r#"^it offers "(.+)"$"#)]
fn offers(w: &mut W, words: String) {
    assert_eq!(w.answer["result"][0]["Title"], words);
    assert_eq!(w.answer["result"][0]["JsonRPCAction"]["parameters"][0], words);
}

#[then("it says to choose a folder")]
fn says_folder(w: &mut W) {
    assert_eq!(w.answer["result"][0]["Title"], "Choose a folder in Tsugi first");
    assert!(w.answer["result"][0]["JsonRPCAction"].is_null());
}

#[then("it gets an answer in JSON")]
fn in_json(w: &mut W) {
    assert!(w.answer.is_object());
}

#[then("the folder is empty")]
fn empty(w: &mut W) {
    assert_eq!(
        std::fs::read_dir(w.folder())
            .unwrap()
            .filter(|e| e.as_ref().unwrap().file_name() != "log.jsonl")
            .count(),
        0
    );
}

#[then(regex = r#"^only "(.+)" goes to Claude$"#)]
fn only(w: &mut W, title: String) {
    let board = Board::read(&w.folder()).unwrap();
    let sent: Vec<&str> = draft::open(&board, &w.settings).map(|c| c.todo.title.as_str()).collect();
    assert_eq!(sent, [title]);
}

#[then(regex = r#"^the file "(.+)" says "(.+)"$"#)]
fn file_says(w: &mut W, name: String, line: String) {
    w.file = name;
    says(w, line);
}

#[then(regex = r#"^its file says "(.+)"$"#)]
fn says(w: &mut W, line: String) {
    assert!(w.text().lines().any(|l| l == line), "{}", w.text());
}

#[then(regex = r#"^its file does not say "(.+)"$"#)]
fn says_not(w: &mut W, text: String) {
    assert!(!w.text().contains(&text), "{}", w.text());
}

#[then("its notes are still there")]
fn notes(w: &mut W) {
    assert!(w.text().ends_with("---\n\nFirst line\n\n---\n\nLast line\n"), "{}", w.text());
}

#[then(regex = r#"^the log's last line is "(\w+): (.+)"$"#)]
fn logged(w: &mut W, by: String, what: String) {
    let log = std::fs::read_to_string(w.folder().join("log.jsonl")).unwrap();
    let last: board::Change = serde_json::from_str(log.lines().rfind(|l| !l.contains("\"tsugi\"")).unwrap()).unwrap();
    assert_eq!((last.by, last.what), (by, what));
}

#[then(regex = r"^(\w+) holds (\d+) todos$")]
fn holds(w: &mut W, name: String, count: usize) {
    let board = Board::read(&w.folder()).unwrap();
    assert_eq!(board.cards.iter().filter(|c| c.todo.column == column(&name)).count(), count);
}

#[then(regex = r#"^"(.+)" is in (\w+)$"#)]
fn is_in(w: &mut W, title: String, name: String) {
    assert_eq!(w.find(&title).todo.column, column(&name));
}

#[then("a todo with exactly that title is in ready")]
fn exact(w: &mut W) {
    let written = w.board.as_ref().unwrap();
    assert!(written.broken.is_empty(), "{:?}", written.broken);
    assert_eq!(written.cards[0].todo.title, w.title);
}

#[then("it is refused because today is full")]
fn refused_full(w: &mut W) {
    assert_eq!(w.result, Err(Refused::Full));
}

#[then("it is refused because waiting needs a reason")]
fn refused_reason(w: &mut W) {
    assert_eq!(w.result, Err(Refused::Reason));
}

#[then("it is refused")]
fn refused(w: &mut W) {
    assert!(matches!(w.result, Err(Refused::Error { .. })), "{:?}", w.result);
}

#[then(regex = r#"^it is refused with the version that says "(.+)"$"#)]
fn refused_changed(w: &mut W, text: String) {
    let Err(Refused::Changed { current }) = &w.result else {
        panic!("{:?}", w.result)
    };
    assert!(current.todo.text().contains(&text));
}

#[then(regex = r#"^the board shows "(.+)" and not "(.+)"$"#)]
fn shows(w: &mut W, there: String, gone: String) {
    let board = w.board.clone().unwrap().shown(w.today);
    let has = |title: &str| board.cards.iter().any(|c| c.todo.title == title);
    assert!(has(&there) && !has(&gone), "{board:?}");
}

#[then("the folder still has both files")]
fn both(w: &mut W) {
    assert_eq!(Board::read(&w.folder()).unwrap().cards.len(), 2);
}

#[then(regex = r#"^"(.+)" is shown as broken$"#)]
fn broken(w: &mut W, name: String) {
    let board = w.board.as_ref().unwrap();
    assert!(board.broken.iter().any(|b| b.file == name && !b.error.is_empty()), "{board:?}");
}

#[then(regex = r#"^saving "(.+)" is refused$"#)]
fn saving_refused(w: &mut W, id: String) {
    save_as(w, id);
    refused(w);
}

#[then(regex = r#"^"(.+)" is unchanged$"#)]
fn unchanged(w: &mut W, name: String) {
    assert_eq!(std::fs::read(w.folder().join(name)).unwrap(), w.before);
}

#[then("nothing was written outside the folder")]
fn nothing_outside(w: &mut W) {
    assert_eq!(std::fs::read_dir(w.tmp.path()).unwrap().count(), 1);
    assert_eq!(std::fs::read_dir(w.folder()).unwrap().count(), 0);
}

#[then("nothing is shown as broken")]
fn none_broken(w: &mut W) {
    assert_eq!(w.board.as_ref().unwrap().broken, []);
}
