//! The Gherkin suite of `tests/features`, on real files in a temporary folder.

use chrono::{DateTime, Duration, NaiveDate, Utc};
use cucumber::{given, then, when, World};
use std::path::PathBuf;
use tempfile::TempDir;
use tsugi_core::board::{self, Board, Card, Refused};
use tsugi_core::mail::{Memory, Reader};
use tsugi_core::quests::{quests, Progress, Quests};
use tsugi_core::servers::{self, Seen};
use tsugi_core::session::{session, Session};
use tsugi_core::settings::Settings;
use tsugi_core::todo::{Area, Column, Todo, Who};
use tsugi_core::{draft, flow, links};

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
    now: DateTime<Utc>,
    /// The log server's answers: failures, successes, when each server was heard.
    logs: [Vec<serde_json::Value>; 3],
    checked: Result<(), String>,
    /// The mail as it was sent, and its folder.
    letter: String,
    place: String,
    own: Vec<String>,
    memory: Memory,
    /// What Claude was asked in the last round.
    asked: Vec<String>,
    links: Vec<PathBuf>,
    session: Option<Result<Session, String>>,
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
            now: DateTime::UNIX_EPOCH,
            logs: Default::default(),
            checked: Ok(()),
            letter: String::new(),
            place: "INBOX".into(),
            own: Vec::new(),
            memory: Memory::default(),
            asked: Vec::new(),
            links: Vec::new(),
            session: None,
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
            size: None,
            due: None,
            from: None,
            waiting_for: None,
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

#[given(regex = r#"^"(.+)" for (me|claude|together) is in (\w+)$"#)]
fn for_whom(w: &mut W, title: String, who: String, name: String) {
    w.put(&Todo {
        who: serde_json::from_value(who.into()).unwrap(),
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

// ---------- Servers ----------

impl W {
    /// `HH:MM` on the day of `now`.
    fn at(&self, time: &str) -> DateTime<Utc> {
        self.now
            .date_naive()
            .and_time(chrono::NaiveTime::parse_from_str(time, "%H:%M").unwrap())
            .and_utc()
    }

    fn problem(&self, key: &str) -> Vec<Card> {
        let cards = Board::read(&self.folder()).unwrap().cards;
        cards.into_iter().filter(|c| c.todo.other.get("problem").is_some_and(|p| p == key)).collect()
    }
}

#[given(regex = r"^it is (\S+) and srv1 and srv2 send logs$")]
fn clock(w: &mut W, time: String) {
    w.now = w.today.and_hms_opt(0, 0, 0).unwrap().and_utc();
    w.now = w.at(&time);
    heard(w, "srv1".into(), time.clone());
    heard(w, "srv2".into(), time);
}

#[given(regex = r"^(\S+) was last heard at (\S+)$")]
fn heard(w: &mut W, server: String, time: String) {
    let row = serde_json::json!({ "_HOSTNAME": server, "last": w.at(&time) });
    w.logs[2].retain(|r| r["_HOSTNAME"] != row["_HOSTNAME"]);
    w.logs[2].push(row);
}

#[given(regex = r"^(\S+) on (\S+) failed (\d+) times at (\S+)$")]
#[when(regex = r"^(\S+) on (\S+) failed (\d+) times at (\S+)$")]
fn failed(w: &mut W, unit: String, server: String, times: u32, at: String) {
    let hour = w.at(&format!("{}:00", &at[..2]));
    // Counts are text in VictoriaLogs' answers.
    w.logs[0].push(serde_json::json!({ "_time": hour, "_HOSTNAME": server, "unit": unit, "n": times.to_string(), "last": w.at(&at) }));
}

#[given(regex = r#"^"(.+)" on srv1 failed (\d+) times$"#)]
fn odd(w: &mut W, unit: String, times: u32) {
    failed(w, unit, "srv1".into(), times, "13:10".into());
}

#[given(regex = r"^(\S+) on (\S+) last worked at (\S+)$")]
#[when(regex = r"^(\S+) on (\S+) last worked at (\S+)$")]
fn worked(w: &mut W, unit: String, server: String, at: String) {
    w.logs[1].push(serde_json::json!({ "_HOSTNAME": server, "unit": unit, "last": w.at(&at) }));
}

#[given(regex = r#"^the server "(.+)" is called "(.+)"$"#)]
fn called(w: &mut W, host: String, name: String) {
    w.settings.servers.names.insert(host, name);
}

#[given(regex = r"^the servers are checked( in between)?$")]
#[when(regex = r"^the servers are checked( in between)?$")]
fn check_servers(w: &mut W, between: String) {
    let lines = |rows: &Vec<serde_json::Value>| rows.iter().map(|r| format!("{r}\n")).collect::<String>();
    let answers: Vec<String> = w.logs.iter().map(lines).collect();
    let seen = Seen::read(&answers, &w.settings.servers.names).unwrap();
    w.checked = servers::apply(&w.folder(), &seen, w.today, w.now, between.is_empty());
}

#[when(regex = r"^a day and (\d+) hours pass$")]
fn pass(w: &mut W, hours: i64) {
    w.now += Duration::hours(24 + hours);
    w.today = w.now.date_naive();
    for server in ["srv1", "srv2"] {
        heard(w, server.into(), w.now.format("%H:%M").to_string());
    }
}

#[given(regex = r#"^the todo's file gets the line "(.+)"$"#)]
fn gets_line(w: &mut W, line: String) {
    let id = Board::read(&w.folder()).unwrap().cards[0].id.clone();
    let file = w.folder().join(format!("{id}.md"));
    let text = std::fs::read_to_string(&file).unwrap().replacen("title:", &format!("{line}\ntitle:"), 1);
    std::fs::write(file, text).unwrap();
}

/// Finished at 14:00 of that day, after the failure at 13:10.
#[given(regex = r"^the todo is done (\d+) days ago$")]
fn done_ago(w: &mut W, days: u64) {
    let card = Board::read(&w.folder()).unwrap().cards[0].clone();
    let day = w.today - chrono::Days::new(days);
    let todo = Todo {
        column: Column::Done,
        done: Some(day),
        ..card.todo
    };
    board::save(&w.folder(), &card.id, &card.rev, todo, w.today).unwrap();
    let file = std::fs::File::options().write(true).open(w.folder().join(format!("{}.md", card.id))).unwrap();
    file.set_modified(day.and_hms_opt(14, 0, 0).unwrap().and_utc().into()).unwrap();
}

#[given(regex = r#"^I reject the todo for "(.+)"$"#)]
fn reject_problem(w: &mut W, key: String) {
    let card = w.problem(&key).remove(0);
    let todo = Todo {
        column: Column::Done,
        rejected: Some("yes".into()),
        ..card.todo
    };
    board::save(&w.folder(), &card.id, &card.rev, todo, w.today).unwrap();
}

#[then(regex = r#"^there is one todo for "(.+)"$"#)]
fn one_problem(w: &mut W, key: String) {
    assert_eq!(w.checked, Ok(()));
    assert_eq!(Board::read(&w.folder()).unwrap().cards.len(), 1);
    w.file = format!("{}.md", w.problem(&key)[0].id);
}

#[then(regex = r"^(the check fails and )?there are (\d+) todos$")]
fn todos(w: &mut W, fails: String, count: usize) {
    assert_eq!(w.checked.is_err(), !fails.is_empty(), "{:?}", w.checked);
    assert_eq!(Board::read(&w.folder()).unwrap().cards.len(), count);
}

#[then(regex = r#"^the todo for "(.+)" is in (\w+)$"#)]
fn problem_in(w: &mut W, key: String, name: String) {
    let cards = w.problem(&key);
    assert_eq!((cards.len(), cards[0].todo.column), (1, column(&name)));
}

#[then(regex = r"^the newest is in (\w+)$")]
fn newest(w: &mut W, name: String) {
    let cards = Board::read(&w.folder()).unwrap().cards;
    assert_eq!(cards.iter().filter(|c| c.todo.column == column(&name)).count(), 1);
}

#[then(regex = r"^a check at (\S+) after one at (\S+) is (due|not due)$")]
fn is_due(_: &mut W, now: String, last: String, due: String) {
    let time = |t: String| format!("{t}:00").parse().unwrap();
    assert_eq!(servers::due(Some(time(last)), time(now)), due == "due");
}

// ---------- Mail ----------

#[given(regex = r"^my address is (\S+)$")]
fn own(w: &mut W, address: String) {
    w.own.push(address);
}

fn letter(w: &mut W, from: &str, subject: &str, kind: &str, body: &str) {
    let id = format!("{subject}{body}").bytes().fold(7u64, |n, b| n.wrapping_mul(31).wrapping_add(b.into()));
    w.letter = format!("Message-ID: <{id}@mail.example>\r\nFrom: {from}\r\nTo: me@home.example\r\nSubject: {subject}\r\nMIME-Version: 1.0\r\nContent-Type: {kind}\r\n\r\n{body}\r\n");
}

#[given(regex = r#"^a mail from "(.+)" with the subject "(.+)" that says "(.+)"$"#)]
#[when(regex = r#"^a mail from "(.+)" with the subject "(.+)" that says "(.+)"$"#)]
fn mail_says(w: &mut W, from: String, subject: String, text: String) {
    letter(w, &from, &subject, "text/plain; charset=utf-8", &text);
}

#[given(regex = r#"^a mail from "(.+)" whose page says "(.+)"$"#)]
fn mail_page(w: &mut W, from: String, page: String) {
    let parts = format!("--b\r\nContent-Type: text/plain\r\n\r\nHello\r\n--b\r\nContent-Type: text/html\r\n\r\n{page}\r\n--b--");
    letter(w, &from, "Hi", "multipart/alternative; boundary=b", &parts);
}

#[given(regex = r#"^a mail from "(.+)" with an attached mail from "(.+)"$"#)]
fn mail_inside(w: &mut W, from: String, inner: String) {
    let parts = format!(
        "--b\r\nContent-Type: text/plain\r\n\r\nHello\r\n--b\r\nContent-Type: message/rfc822\r\n\r\nFrom: {inner}\r\nSubject: Inner\r\n\r\nHello\r\n--b--"
    );
    letter(w, &from, "Hi", "multipart/mixed; boundary=b", &parts);
}

#[given(regex = r#"^a mail from "(.+)" with the lines:$"#)]
fn mail_lines(w: &mut W, from: String, step: &cucumber::gherkin::Step) {
    letter(w, &from, "Hi", "text/plain; charset=utf-8", step.docstring.as_deref().unwrap().trim());
}

#[given(regex = r#"^it lies in the folder "(.+)"$"#)]
fn mail_lies(w: &mut W, folder: String) {
    w.place = folder;
}

#[given(regex = r#"^it has the header "(.+)"$"#)]
fn mail_header(w: &mut W, header: String) {
    w.letter = format!("{header}\r\n{}", w.letter);
}

fn read_mail(w: &mut W, answer: Result<serde_json::Value, String>) -> Result<(), String> {
    let parsed = suite_mail::Letter::parse(w.letter.as_bytes()).unwrap();
    let folder = w.folder();
    let reader = Reader {
        folder: &folder,
        settings: &w.settings,
        own: &w.own,
        today: w.today,
    };
    w.asked.clear();
    let asked = &mut w.asked;
    reader.read(&parsed, &w.place, &mut w.memory, &mut |question| {
        asked.push(question.into());
        answer.clone()
    })
}

#[when("the mail is read")]
fn mail_read(w: &mut W) {
    read_mail(w, Err("not expected".into())).unwrap();
    if let [card, ..] = &Board::read(&w.folder()).unwrap().cards[..] {
        w.file = format!("{}.md", card.id);
    }
}

#[when(regex = r"^the mail is read and Claude answers (.+)$")]
fn mail_answered(w: &mut W, answer: String) {
    read_mail(w, Ok(serde_json::from_str(&answer).unwrap())).unwrap();
}

#[when("the mail is read while Claude can't be reached")]
fn mail_unreached(w: &mut W) {
    let _ = read_mail(w, Err("no connection".into()));
}

#[when("the memory is lost")]
fn memory_lost(w: &mut W) {
    w.memory = Memory::default();
}

#[then("Claude was asked nothing")]
fn asked_nothing(w: &mut W) {
    assert_eq!(w.asked, Vec::<String>::new());
}

#[then(regex = r#"^Claude (saw|did not see) "(.+)"$"#)]
fn claude_saw(w: &mut W, saw: String, text: String) {
    assert_eq!((w.asked.len(), w.asked[0].contains(&text)), (1, saw == "saw"), "{:?}", w.asked);
}

#[given(regex = r#"^there is a file "(.+)"$"#)]
fn some_file(w: &mut W, name: String) {
    let path = w.tmp.path().join(name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, "").unwrap();
}

#[when(regex = r#"^the notes say "(.+)"$"#)]
fn notes_say(w: &mut W, notes: String) {
    w.links = links::links(&w.folder(), &notes).into_iter().map(|l| l.path).collect();
}

#[when(regex = r#"^the notes name the full path of "(.+)"$"#)]
fn notes_name(w: &mut W, name: String) {
    let path = w.tmp.path().join(name);
    notes_say(w, format!("See `{}`", path.display()));
}

#[then(regex = r"^they lead to (.+)$")]
fn lead_to(w: &mut W, files: String) {
    let expected: Vec<PathBuf> = files.split(' ').filter(|f| *f != "nothing").map(|f| w.tmp.path().join(f)).collect();
    assert_eq!(w.links, expected);
}

#[then(regex = r#"^"(.+)" is (opened|shown)$"#)]
fn is_opened(_: &mut W, file: String, how: String) {
    assert_eq!(links::opens(&PathBuf::from(file)), how == "opened");
}

fn earned(w: &W) -> Quests {
    quests(&Board::read(&w.folder()).unwrap(), w.today)
}

#[given(regex = r#"^"(.+)" of size (\w+) is in (\w+)$"#)]
fn sized(w: &mut W, title: String, size: String, name: String) {
    w.put(&Todo {
        size: Some(serde_json::from_value(size.into()).unwrap()),
        ..w.todo(&title, column(&name))
    });
}

#[given(regex = r"^I finished (\d) medium quests for the server$")]
fn finished_some(w: &mut W, count: u32) {
    for n in 0..count {
        let mut todo = w.todo(&format!("Done {n}"), Column::Done);
        todo.area = Area::Server;
        w.put(&todo);
    }
}

#[given(regex = r"^I finished quests on (.+)$")]
fn finished_on(w: &mut W, days: String) {
    let today = w.today;
    for day in days.split(' ') {
        w.today = date(day);
        w.put(&w.todo(&format!("On {day}"), Column::Done));
    }
    w.today = today;
}

#[when(regex = r"^(\d+) days pass$")]
fn days_pass(w: &mut W, days: i64) {
    w.today += Duration::days(days);
    w.read("file");
}

#[then(regex = r"^(I|Claude) (?:have|has) (\d+) XP$")]
fn has_xp(w: &mut W, who: String, xp: u32) {
    let all = earned(w);
    assert_eq!(if who == "I" { all.me } else { all.claude }.xp, xp, "{all:?}");
}

#[then(regex = r#"^the board does not show "(.+)"$"#)]
fn not_shown(w: &mut W, title: String) {
    let board = Board::read(&w.folder()).unwrap().shown(w.today);
    assert!(board.cards.iter().all(|c| c.todo.title != title));
}

#[then(regex = r"^(\d+) XP are level (\d+), with (\d+) of (\d+) XP towards the next$")]
fn is_level(_: &mut W, xp: u32, level: u32, gained: u32, needed: u32) {
    assert_eq!(Progress::of(xp), Progress { xp, level, gained, needed });
}

#[then(regex = r"^my level for the (server|company) is (\d+)$")]
fn area_level(w: &mut W, area: String, level: u32) {
    let all = earned(w);
    assert_eq!(if area == "server" { all.server } else { all.company }.level, level);
}

#[then(regex = r"^I have (\d+) weeks in a row$")]
fn in_a_row(w: &mut W, weeks: u32) {
    assert_eq!(earned(w).weeks, weeks);
}

#[given(regex = r#"^"(.+)" is in (\w+) with the note "(.+)"$"#)]
fn with_note(w: &mut W, title: String, name: String, notes: String) {
    w.put(&Todo {
        notes,
        ..w.todo(&title, column(&name))
    });
}

#[given(regex = r#"^a mail asked for "(.+)" with the note "(.+)"$"#)]
fn mail_note(w: &mut W, title: String, notes: String) {
    with_note(w, title, "ready".into(), notes);
}

#[given(regex = r#"^there is a project "(.+)" with the plan "(.+)"$"#)]
fn project(w: &mut W, name: String, plan: String) {
    some_file(w, format!("{name}/.git/HEAD"));
    some_file(w, format!("{name}/{plan}"));
}

#[when(regex = r#"^a session is opened for "(.+)"$"#)]
fn open_session(w: &mut W, title: String) {
    let board = Board::read(&w.folder()).unwrap();
    let id = board.cards.iter().find(|c| c.todo.title == title).map_or("gone", |c| &c.id);
    w.session = Some(session(&board, &w.settings, id));
}

fn opened(w: &W) -> &Session {
    w.session.as_ref().unwrap().as_ref().unwrap()
}

#[then(regex = r#"^it is asked about "(.+)"$"#)]
fn asked_about(w: &mut W, title: String) {
    assert!(opened(w).prompt.starts_with(&format!("Quest: {title}\n")));
}

#[then("it is told to read the todo's file")]
fn told_file(w: &mut W) {
    let file = w.folder().join(&w.file).display().to_string();
    assert!(opened(w).prompt.contains(&file));
}

#[then(regex = r#"^it is not told "(.+)"$"#)]
fn not_told(w: &mut W, text: String) {
    assert!(!opened(w).prompt.contains(&text));
}

#[then("it starts in the todo folder")]
fn starts_there(w: &mut W) {
    assert_eq!(opened(w).folder, w.folder());
}

#[then(regex = r#"^it starts in "(.+)"$"#)]
fn starts_in(w: &mut W, name: String) {
    assert_eq!(opened(w).folder, w.tmp.path().join(name));
}

#[then("there is no session because of the client")]
fn no_client_session(w: &mut W) {
    assert!(w.session.as_ref().unwrap().as_ref().is_err_and(|e| e.contains("client")));
}

#[then("there is no session")]
fn no_session(w: &mut W) {
    assert!(w.session.as_ref().unwrap().is_err());
}

#[then("it is told to stop when another session has claimed it")]
fn told_claim(w: &mut W) {
    let prompt = &opened(w).prompt;
    assert!(prompt.contains("`claimed` is less than 4 hours old") && prompt.contains("set `claimed`"));
}
