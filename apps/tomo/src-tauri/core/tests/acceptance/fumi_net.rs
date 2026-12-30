//! Steps for Fumi's two protocols: a local IMAP server (plain TCP, an in-memory store) stands in for
//! iCloud, a local JMAP server (tiny_http) for Fastmail.

use crate::{list, W};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use tomo_core::fumi::config::Xolo;
use tomo_core::fumi::imap::{Imap, ImapState};
use tomo_core::fumi::jmap::Jmap;
use tomo_core::fumi::{day, Content, Header, Mailbox, Outbox, Part};

#[derive(Default)]
pub struct Net {
    imap: Option<Arc<Mutex<Store>>>,
    imap_addr: String,
    state: ImapState,
    headers: Vec<Header>,
    candidates: Vec<Header>,
    content: Option<Content>,
    error: Option<String>,
    jmap: Option<JmapMock>,
    jmap_headers: Vec<Header>,
}

// ---------- IMAP ----------

#[derive(Clone)]
struct ImapMail {
    uid: u32,
    flags: Vec<String>,
    date: String,
    raw: Vec<u8>,
}

#[derive(Default)]
struct Folder {
    flags: String,
    next: u32,
    mails: Vec<ImapMail>,
}

#[derive(Default)]
struct Store {
    folders: BTreeMap<String, Folder>,
    can_move: bool,
    refuse: bool,
    commands: Vec<String>,
}

fn raw_mail(from: &str, subject: &str, pdf: Option<&str>) -> Vec<u8> {
    let head = format!("From: {from}\r\nSubject: {subject}\r\nMIME-Version: 1.0\r\n");
    match pdf {
        None => format!("{head}Content-Type: text/plain; charset=utf-8\r\n\r\nHello\r\n").into_bytes(),
        Some(name) => format!(
            "{head}Content-Type: multipart/mixed; boundary=\"b1\"\r\n\r\n--b1\r\nContent-Type: text/plain\r\n\r\nSee attached.\r\n\
             --b1\r\nContent-Type: application/pdf; name=\"{name}\"\r\nContent-Disposition: attachment; filename=\"{name}\"\r\n\
             Content-Transfer-Encoding: base64\r\n\r\nJVBERi0xLjQK\r\n--b1--\r\n"
        )
        .into_bytes(),
    }
}

impl Store {
    fn add(&mut self, folder: &str, mail_flags: &str, date: &str, raw: Vec<u8>) {
        let f = self
            .folders
            .entry(folder.to_string())
            .or_insert_with(|| Folder { next: 1, ..Folder::default() });
        if !mail_flags.is_empty() {
            f.flags = mail_flags.to_string();
        }
        let uid = f.next;
        f.next += 1;
        f.mails.push(ImapMail {
            uid,
            flags: Vec::new(),
            date: date.into(),
            raw,
        });
    }
}

fn uids_in(set: &str, all: &[u32]) -> Vec<u32> {
    let max = all.iter().copied().max().unwrap_or(0);
    let mut out = Vec::new();
    for part in set.split(',') {
        let (a, b) = part.split_once(':').unwrap_or((part, part));
        let n = |s: &str| if s == "*" { max } else { s.parse().unwrap_or(0) };
        let (lo, hi) = (n(a).min(n(b)), n(a).max(n(b)));
        out.extend(all.iter().copied().filter(|u| *u >= lo && *u <= hi));
    }
    out
}

/// `28-Dec-2026` (or the day of an internal date) as a comparable number.
fn day_number(text: &str) -> u32 {
    let mut p = text.split(['-', ' ']);
    let d: u32 = p.next().unwrap_or("0").trim().parse().unwrap_or(0);
    let m = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
        .iter()
        .position(|x| Some(*x) == p.next())
        .unwrap_or(0) as u32;
    let y: u32 = p.next().unwrap_or("0").parse().unwrap_or(0);
    y * 10_000 + (m + 1) * 100 + d
}

fn arg(text: &str) -> String {
    text.trim().trim_matches('"').to_string()
}

fn serve(store: Arc<Mutex<Store>>, stream: TcpStream) {
    let mut out = stream.try_clone().expect("a stream");
    let mut input = BufReader::new(stream);
    let _ = out.write_all(b"* OK fake IMAP ready\r\n");
    let mut selected = String::new();
    loop {
        let mut line = String::new();
        if input.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        let line = line.trim_end().to_string();
        let (tag, rest) = line.split_once(' ').unwrap_or((&line, ""));
        let upper = rest.to_uppercase();
        let verb = if upper.starts_with("UID ") {
            upper.splitn(3, ' ').take(2).collect::<Vec<_>>().join(" ")
        } else {
            upper.split(' ').next().unwrap_or("").to_string()
        };
        let mut s = store.lock().unwrap();
        s.commands.push(verb.clone());
        let mut reply = String::new();
        let mut ok = true;
        match verb.as_str() {
            "LOGIN" => ok = !s.refuse,
            "CAPABILITY" => reply += &format!("* CAPABILITY IMAP4rev1 UIDPLUS{}\r\n", if s.can_move { " MOVE" } else { "" }),
            "LIST" => {
                for (name, f) in &s.folders {
                    reply += &format!("* LIST ({}) \"/\" \"{name}\"\r\n", f.flags);
                }
            }
            "SELECT" | "EXAMINE" => {
                selected = arg(&rest[verb.len()..]);
                let f = s.folders.entry(selected.clone()).or_insert_with(|| Folder { next: 1, ..Folder::default() });
                reply += &format!(
                    "* {} EXISTS\r\n* OK [UIDVALIDITY 7]\r\n* OK [PERMANENTFLAGS (\\Deleted \\Seen \\*)]\r\n",
                    f.mails.len()
                );
            }
            "CREATE" => {
                let name = arg(&rest[6..]);
                s.folders.entry(name).or_insert_with(|| Folder { next: 1, ..Folder::default() });
            }
            "UID SEARCH" => {
                let crit = &rest[11..];
                let f = &s.folders[&selected];
                let all: Vec<u32> = f.mails.iter().map(|m| m.uid).collect();
                let found: Vec<u32> = if let Some(set) = crit.strip_prefix("UID ") {
                    let mut u = uids_in(set, &all);
                    if u.is_empty() {
                        u.extend(all.iter().max()); // `n:*` includes the highest UID
                    }
                    u
                } else {
                    let words: Vec<&str> = crit.split_whitespace().collect();
                    let since = day_number(words[1]);
                    let kw = words[4].to_lowercase();
                    f.mails
                        .iter()
                        .filter(|m| day_number(&m.date) >= since && !m.flags.iter().any(|x| x.to_lowercase() == kw))
                        .map(|m| m.uid)
                        .collect()
                };
                reply += &format!("* SEARCH {}\r\n", found.iter().map(u32::to_string).collect::<Vec<_>>().join(" "));
            }
            "UID FETCH" => {
                let mut words = rest[10..].splitn(2, ' ');
                let (set, items) = (words.next().unwrap_or(""), words.next().unwrap_or("").to_string());
                let f = s.folders.get_mut(&selected).expect("selected");
                let all: Vec<u32> = f.mails.iter().map(|m| m.uid).collect();
                let wanted = uids_in(set, &all);
                let mut bytes = reply.into_bytes();
                for (i, m) in f.mails.iter_mut().enumerate().filter(|(_, m)| wanted.contains(&m.uid)) {
                    if items.contains("BODY[") {
                        m.flags.push("\\Seen".into()); // only a fetch without PEEK reads the mail
                    }
                    let (section, body) = if items.contains("HEADER.FIELDS") {
                        let text = String::from_utf8_lossy(&m.raw);
                        let head: String = text
                            .lines()
                            .filter(|l| l.starts_with("From:") || l.starts_with("Subject:"))
                            .map(|l| format!("{l}\r\n"))
                            .collect();
                        ("BODY[HEADER.FIELDS (FROM SUBJECT)]", format!("{head}\r\n").into_bytes())
                    } else {
                        ("BODY[]", m.raw.clone())
                    };
                    bytes.extend(
                        format!(
                            "* {} FETCH (UID {} INTERNALDATE \"{}\" FLAGS ({}) {section} {{{}}}\r\n",
                            i + 1,
                            m.uid,
                            m.date,
                            m.flags.join(" "),
                            body.len()
                        )
                        .into_bytes(),
                    );
                    bytes.extend(body);
                    bytes.extend(b")\r\n");
                }
                let _ = out.write_all(&bytes);
                reply = String::new();
            }
            "UID STORE" => {
                let words: Vec<&str> = rest.split_whitespace().collect();
                let flags: Vec<String> = rest
                    .split_once('(')
                    .map(|(_, f)| f.trim_end_matches(')').split_whitespace().map(str::to_string).collect())
                    .unwrap_or_default();
                let f = s.folders.get_mut(&selected).expect("selected");
                let all: Vec<u32> = f.mails.iter().map(|m| m.uid).collect();
                let set = uids_in(words[2], &all);
                for m in f.mails.iter_mut().filter(|m| set.contains(&m.uid)) {
                    m.flags.extend(flags.clone());
                }
            }
            "UID COPY" | "UID MOVE" => {
                let words: Vec<&str> = rest.splitn(4, ' ').collect();
                let target = arg(words[3]);
                let f = &s.folders[&selected];
                let all: Vec<u32> = f.mails.iter().map(|m| m.uid).collect();
                let set = uids_in(words[2], &all);
                let copies: Vec<ImapMail> = f.mails.iter().filter(|m| set.contains(&m.uid)).cloned().collect();
                for c in copies {
                    let raw = c.raw.clone();
                    s.add(&target, "", &c.date, raw);
                }
                if verb == "UID MOVE" {
                    s.folders.get_mut(&selected).unwrap().mails.retain(|m| !set.contains(&m.uid));
                }
            }
            "UID EXPUNGE" => {
                let f = s.folders.get_mut(&selected).expect("selected");
                let all: Vec<u32> = f.mails.iter().map(|m| m.uid).collect();
                let set = uids_in(rest.split_whitespace().nth(2).unwrap_or(""), &all);
                f.mails.retain(|m| !(set.contains(&m.uid) && m.flags.iter().any(|x| x == "\\Deleted")));
            }
            "LOGOUT" => {
                let _ = out.write_all(format!("* BYE\r\n{tag} OK done\r\n").as_bytes());
                return;
            }
            _ => ok = false,
        }
        drop(s);
        reply += &format!("{tag} {}\r\n", if ok { "OK done" } else { "NO refused" });
        let _ = out.write_all(reply.as_bytes());
    }
}

fn start_imap(w: &mut W, can_move: bool) -> Arc<Mutex<Store>> {
    let store = Arc::new(Mutex::new(Store { can_move, ..Store::default() }));
    store.lock().unwrap().folders.insert("INBOX".into(), Folder { next: 1, ..Folder::default() });
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    w.fumi.net.imap_addr = listener.local_addr().unwrap().to_string();
    let s = store.clone();
    std::thread::spawn(move || {
        for conn in listener.incoming().flatten() {
            let s = s.clone();
            std::thread::spawn(move || serve(s, conn));
        }
    });
    w.fumi.net.imap = Some(store.clone());
    store
}

fn store(w: &W) -> std::sync::MutexGuard<'_, Store> {
    w.fumi.net.imap.as_ref().expect("an IMAP server").lock().unwrap()
}

fn connect(w: &W) -> Result<Imap<TcpStream>, String> {
    let tcp = TcpStream::connect(&w.fumi.net.imap_addr).map_err(|e| e.to_string())?;
    Imap::login(tcp, "user@example.com", "app-password", "$xolo", w.fumi.net.state)
}

#[given(regex = r"^an IMAP server (with|without) MOVE whose INBOX holds:$")]
fn imap_server(w: &mut W, with: String, step: &Step) {
    let store = start_imap(w, with == "with");
    let table = step.table.as_ref().expect("a table");
    let mut s = store.lock().unwrap();
    for row in table.rows.iter().skip(1) {
        let pdf = row.get(3).filter(|p| !p.is_empty()).map(String::as_str);
        s.add("INBOX", "", &row[2], raw_mail(&row[0], &row[1], pdf));
    }
}

#[given("an IMAP server that refuses the password")]
fn imap_refuses(w: &mut W) {
    start_imap(w, false).lock().unwrap().refuse = true;
}

#[given(regex = r#"^the IMAP folder "([^"]+)"(?: with the flag "([^"]+)")? holds a mail "([^"]+)" from (\S+)$"#)]
fn imap_folder_mail(w: &mut W, folder: String, flag: String, subject: String, date: String) {
    store(w).add(
        &folder,
        &flag,
        &format!("{date} 09:00:00 +0000"),
        raw_mail("billing@hoster.example", &subject, None),
    );
}

#[when(expr = "Fumi moves every INBOX mail to {string} over IMAP")]
fn imap_move_all(w: &mut W, folder: String) {
    let mut imap = connect(w).expect("login");
    let ids: Vec<String> = imap.inbox().expect("inbox").headers.into_iter().map(|h| h.id).collect();
    imap.move_to(&folder, &ids).expect("moved");
    imap.logout();
}

#[when(regex = r"^Fumi reads the IMAP inbox( again)?$")]
fn imap_read(w: &mut W) {
    let mut imap = connect(w).expect("login");
    w.fumi.net.headers = imap.inbox().expect("inbox").headers;
    w.fumi.net.state = imap.state();
    imap.logout();
}

#[when(expr = "the IMAP INBOX receives a mail from {string} with the subject {string}")]
fn imap_receives(w: &mut W, from: String, subject: String) {
    store(w).add("INBOX", "", "29-Dec-2026 10:00:00 +0000", raw_mail(&from, &subject, None));
}

fn candidates(w: &W, since: &str) -> Vec<Header> {
    let mut imap = connect(w).expect("login");
    let found = imap.recent(day(since).expect("a time")).expect("recent");
    imap.logout();
    found
}

#[when(expr = "Fumi lists IMAP mail received since {string}")]
fn imap_recent(w: &mut W, since: String) {
    w.fumi.net.candidates = candidates(w, &since);
}

fn candidate(w: &W, subject: &str) -> String {
    candidates(w, "2026-12-28")
        .into_iter()
        .find(|h| h.subject == subject)
        .unwrap_or_else(|| panic!("no candidate {subject}"))
        .id
}

#[when(expr = "Fumi marks the IMAP candidate {string}")]
fn imap_mark(w: &mut W, subject: String) {
    let id = candidate(w, &subject);
    let mut imap = connect(w).expect("login");
    imap.mark(&id).expect("marked");
    imap.logout();
}

#[when(expr = "Fumi reads the content of the IMAP candidate {string}")]
fn imap_content(w: &mut W, subject: String) {
    let id = candidate(w, &subject);
    let mut imap = connect(w).expect("login");
    w.fumi.net.content = Some(imap.content(&id).expect("content"));
    imap.logout();
}

#[then(expr = "the IMAP candidate {string} lies in {string} and its whole mail says {string}")]
fn imap_raw(w: &mut W, subject: String, folder: String, text: String) {
    let mut imap = connect(w).expect("login");
    let found = imap
        .recent(day("2026-12-28").unwrap())
        .expect("recent")
        .into_iter()
        .find(|h| h.subject == subject)
        .expect("a candidate");
    let raw = imap.raw(&found.id).expect("raw");
    imap.logout();
    assert_eq!((found.folder, String::from_utf8_lossy(&raw).contains(&text)), (folder, true));
}

#[when("Fumi connects over IMAP")]
fn imap_connect(w: &mut W) {
    w.fumi.net.error = connect(w).err();
}

fn quoted(text: &str) -> Vec<String> {
    text.split('"').skip(1).step_by(2).map(str::to_string).collect()
}

#[then(regex = r"^the IMAP server got (.+) in that order$")]
fn imap_order(w: &mut W, names: String) {
    let commands = store(w).commands.clone();
    let mut at = 0;
    for name in quoted(&names) {
        at += commands[at..]
            .iter()
            .position(|c| *c == name)
            .unwrap_or_else(|| panic!("{name} missing after {at}: {commands:?}"))
            + 1;
    }
}

#[then(regex = r#"^the IMAP server got "([^"]+)"$"#)]
fn imap_got(w: &mut W, name: String) {
    assert!(store(w).commands.contains(&name));
}

#[then(regex = r#"^the IMAP server never got "([^"]+)"$"#)]
fn imap_never(w: &mut W, name: String) {
    assert!(!store(w).commands.contains(&name));
}

#[then(regex = r#"^the IMAP (?:folder "([^"]+)"|INBOX) holds (\d+) mails?$"#)]
fn imap_holds(w: &mut W, folder: String, n: usize) {
    let name = if folder.is_empty() { "INBOX".to_string() } else { folder };
    assert_eq!(store(w).folders.get(&name).map_or(0, |f| f.mails.len()), n);
}

#[then(expr = "the IMAP inbox shows {string} named {string} with the subject {string}")]
fn imap_shows(w: &mut W, from: String, name: String, subject: String) {
    let h = &w.fumi.net.headers[0];
    assert_eq!(
        (h.from.as_str(), h.name.as_str(), h.subject.as_str()),
        (from.as_str(), name.as_str(), subject.as_str())
    );
}

#[then("no IMAP mail is marked as read")]
fn imap_unread(w: &mut W) {
    assert!(store(w)
        .folders
        .values()
        .flat_map(|f| &f.mails)
        .all(|m| !m.flags.contains(&"\\Seen".to_string())));
}

#[then(expr = "the IMAP inbox shows only {string}")]
fn imap_only(w: &mut W, subject: String) {
    assert_eq!(w.fumi.net.headers.iter().map(|h| h.subject.clone()).collect::<Vec<_>>(), vec![subject]);
}

#[then(expr = "the IMAP candidates are {string}")]
fn imap_candidates(w: &mut W, subjects: String) {
    let mut got: Vec<String> = w.fumi.net.candidates.iter().map(|h| h.subject.clone()).collect();
    got.sort();
    assert_eq!(got, list(&subjects));
}

#[then(expr = "the IMAP candidate {string} is marked")]
fn imap_is_marked(w: &mut W, subject: String) {
    assert!(store(w).folders["INBOX"]
        .mails
        .iter()
        .any(|m| String::from_utf8_lossy(&m.raw).contains(&subject) && m.flags.contains(&"$xolo".to_string())));
    assert!(
        candidates(w, "2026-12-28").iter().all(|h| h.subject != subject),
        "a marked mail is no candidate"
    );
}

#[then(expr = "the content has the PDF {string}")]
fn content_pdf(w: &mut W, name: String) {
    let c = w.fumi.net.content.as_ref().expect("content");
    assert_eq!(c.pdfs.iter().map(|p| p.name.clone()).collect::<Vec<_>>(), vec![name]);
    assert!(c.pdfs[0].bytes.starts_with(b"%PDF"));
}

#[then(expr = "the IMAP error says {string}")]
fn imap_error(w: &mut W, text: String) {
    assert_eq!(w.fumi.net.error.as_deref(), Some(text.as_str()));
}

// ---------- JMAP ----------

#[derive(Default)]
struct JmapState {
    identity: String,
    refuse_token: bool,
    refuse_submission: bool,
    folders: Vec<(String, String, Option<String>, Option<String>)>,
    emails: Vec<(String, String, Vec<String>)>,
    calls: Vec<String>,
    created_folders: Vec<String>,
    draft: Value,
}

struct JmapMock {
    url: String,
    state: Arc<Mutex<JmapState>>,
    server: Arc<tiny_http::Server>,
}

impl Drop for JmapMock {
    fn drop(&mut self) {
        self.server.unblock();
    }
}

fn answer(s: &mut JmapState, base: &str, method: &str, url: &str, body: &[u8]) -> (u16, Vec<u8>) {
    if s.refuse_token {
        return (401, b"{}".to_vec());
    }
    if url.ends_with("/session") {
        let session = json!({
            "apiUrl": format!("{base}/api"), "downloadUrl": format!("{base}/download/{{accountId}}/{{blobId}}/{{name}}?type={{type}}"),
            "uploadUrl": format!("{base}/upload/{{accountId}}"), "username": "me@company.example",
            "primaryAccounts": {"urn:ietf:params:jmap:mail": "A1"}
        });
        return (200, session.to_string().into_bytes());
    }
    if url.starts_with("/upload/") {
        s.calls.push("upload".into());
        return (200, json!({"blobId": format!("B{}", s.calls.len())}).to_string().into_bytes());
    }
    if url.starts_with("/download/A1/R") {
        return (200, raw_mail("Hoster <billing@hoster.example>", "Raw", None));
    }
    if url.starts_with("/download/") || method != "POST" {
        return (200, b"%PDF blob".to_vec());
    }
    let req: Value = serde_json::from_slice(body).expect("JSON");
    let (name, args) = (
        req["methodCalls"][0][0].as_str().unwrap_or_default().to_string(),
        req["methodCalls"][0][1].clone(),
    );
    let result = match name.as_str() {
        "Mailbox/get" => json!({"list": s.folders.iter().map(|(id, n, p, r)| json!({"id": id, "name": n, "parentId": p, "role": r})).collect::<Vec<_>>()}),
        "Mailbox/set" => {
            s.calls.push("Mailbox/set".into());
            let n = &args["create"]["n"];
            let id = format!("M{}", s.folders.len() + 1);
            s.created_folders.push(n["name"].as_str().unwrap_or_default().into());
            s.folders.push((
                id.clone(),
                n["name"].as_str().unwrap_or_default().into(),
                n["parentId"].as_str().map(str::to_string),
                None,
            ));
            json!({"created": {"n": {"id": id}}})
        }
        "Email/query" => {
            let inbox = args["filter"]["inMailbox"].as_str();
            let ids: Vec<&String> = s
                .emails
                .iter()
                .filter(|e| inbox.is_none_or(|i| e.2.iter().any(|m| m == i)))
                .map(|e| &e.0)
                .collect();
            let pos = args["position"].as_u64().unwrap_or(0) as usize;
            json!({"ids": ids.into_iter().skip(pos).collect::<Vec<_>>()})
        }
        "Email/get" => {
            let wanted: Vec<String> = args["ids"]
                .as_array()
                .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
                .unwrap_or_default();
            let list: Vec<Value> = s
                .emails
                .iter()
                .filter(|e| wanted.contains(&e.0))
                .map(|(id, subject, boxes)| {
                    json!({"id": id, "blobId": format!("R{id}"), "subject": subject, "from": [{"email": "billing@hoster.example", "name": "Hoster"}], "receivedAt": "2026-12-29T09:00:00Z",
                           "keywords": {}, "mailboxIds": boxes.iter().map(|b| (b.clone(), json!(true))).collect::<serde_json::Map<_, _>>(),
                           "attachments": [], "htmlBody": [], "textBody": []})
                })
                .collect();
            json!({"list": list})
        }
        "Email/set" if args.get("create").is_some() => {
            s.calls.push("Email/set create".into());
            s.draft = args["create"]["x"].clone();
            json!({"created": {"x": {"id": "D1"}}})
        }
        "Email/set" => {
            s.calls.push("Email/set update".into());
            let mut updated = serde_json::Map::new();
            for (id, change) in args["update"].as_object().cloned().unwrap_or_default() {
                if let Some(boxes) = change["mailboxIds"].as_object() {
                    if let Some(e) = s.emails.iter_mut().find(|e| e.0 == id) {
                        e.2 = boxes.keys().cloned().collect();
                    }
                }
                updated.insert(id, Value::Null);
            }
            json!({"updated": updated})
        }
        "Identity/get" => json!({"list": [{"id": "I1", "email": s.identity, "name": "Me"}]}),
        "EmailSubmission/set" => {
            s.calls.push("EmailSubmission/set".into());
            if s.refuse_submission {
                json!({"notCreated": {"s": {"type": "forbiddenToSend"}}})
            } else {
                json!({"created": {"s": {"id": "S1"}}})
            }
        }
        _ => json!({}),
    };
    (200, json!({"methodResponses": [[name, result, "0"]]}).to_string().into_bytes())
}

fn start_jmap(identity: &str) -> JmapMock {
    let server = Arc::new(tiny_http::Server::http("127.0.0.1:0").expect("a port"));
    let url = format!("http://{}", server.server_addr().to_ip().expect("an IP address"));
    let mut st = JmapState {
        identity: identity.into(),
        ..JmapState::default()
    };
    for (id, name, role) in [
        ("M1", "Inbox", Some("inbox")),
        ("M2", "Drafts", Some("drafts")),
        ("M3", "Sent", Some("sent")),
        ("M4", "Trash", Some("trash")),
        ("M5", "Spam", Some("junk")),
        ("M6", "Invoices", None),
    ] {
        st.folders.push((id.into(), name.into(), None, role.map(str::to_string)));
    }
    let state = Arc::new(Mutex::new(st));
    let (s, srv, base) = (state.clone(), server.clone(), url.clone());
    std::thread::spawn(move || {
        while let Ok(mut req) = srv.recv() {
            let mut body = Vec::new();
            let _ = req.as_reader().read_to_end(&mut body);
            let (code, out) = answer(&mut s.lock().unwrap(), &base, req.method().as_str(), req.url(), &body);
            let _ = req.respond(tiny_http::Response::from_data(out).with_status_code(code));
        }
    });
    JmapMock { url, state, server }
}

fn jmap(w: &W) -> &JmapMock {
    w.fumi.net.jmap.as_ref().expect("a JMAP server")
}

fn jstate(w: &W) -> std::sync::MutexGuard<'_, JmapState> {
    jmap(w).state.lock().unwrap()
}

fn jconnect(w: &W) -> Result<Jmap, String> {
    Jmap::connect(&format!("{}/session", jmap(w).url), "fmu1-test", "$xolo")
}

#[given(expr = "a JMAP server with the identity {string}")]
fn jmap_server(w: &mut W, identity: String) {
    w.fumi.net.jmap = Some(start_jmap(&identity));
}

#[given("a JMAP server that refuses the token")]
fn jmap_refuses(w: &mut W) {
    let mock = start_jmap("me@company.example");
    mock.state.lock().unwrap().refuse_token = true;
    w.fumi.net.jmap = Some(mock);
}

#[given("the JMAP server refuses submissions")]
fn jmap_refuses_submissions(w: &mut W) {
    jstate(w).refuse_submission = true;
}

#[given(expr = "the JMAP mail {string} is in {string}")]
fn jmap_mail(w: &mut W, subject: String, folder: String) {
    let mut s = jstate(w);
    let id = s.folders.iter().find(|f| f.1 == folder).map(|f| f.0.clone()).expect("a folder");
    let n = s.emails.len();
    s.emails.push((format!("E{n}"), subject, vec![id]));
}

#[when(expr = "Fumi sends {string} for {string} to {string} over JMAP and marks the original")]
fn jmap_send(w: &mut W, pdf: String, vendor: String, inbox: String) {
    let xolo = Xolo {
        inbox,
        identity: "me@company.example".into(),
        since: "2026-12-28".into(),
        keyword: "$xolo".into(),
        vendors: Vec::new(),
    };
    let original = Header {
        id: "E-orig".into(),
        from: "billing@hoster.example".into(),
        subject: "Your invoice 7".into(),
        received: day("2026-12-29").unwrap(),
        ..Header::default()
    };
    let part = Part {
        name: pdf,
        mime: "application/pdf".into(),
        charset: None,
        bytes: b"%PDF-1.4".to_vec(),
    };
    let mut fm = jconnect(w).expect("session");
    w.fumi.net.error = fm.send(&xolo, &vendor, &original, &[part], None).and_then(|_| fm.mark("E-orig")).err();
}

#[then(expr = "the JMAP candidate {string} lies in {string} and its whole mail says {string}")]
fn jmap_raw(w: &mut W, subject: String, folder: String, text: String) {
    let mut fm = jconnect(w).expect("session");
    let found = fm
        .recent(day("2026-12-28").unwrap())
        .expect("recent")
        .into_iter()
        .find(|h| h.subject == subject)
        .expect("a candidate");
    let raw = fm.raw(&found.id).expect("raw");
    assert_eq!((found.folder, String::from_utf8_lossy(&raw).contains(&text)), (folder, true));
}

#[then(expr = "the JMAP server got {string} in that order")]
fn jmap_order(w: &mut W, names: String) {
    let calls = jstate(w).calls.clone();
    let mut at = 0;
    for name in list(&names) {
        at += calls[at..]
            .iter()
            .position(|c| *c == name)
            .unwrap_or_else(|| panic!("{name} missing after {at}: {calls:?}"))
            + 1;
    }
}

#[then(expr = "the JMAP draft is from {string} to {string} with the subject {string}")]
fn jmap_draft(w: &mut W, from: String, to: String, subject: String) {
    let d = jstate(w).draft.clone();
    assert_eq!(
        (d["from"][0]["email"].as_str(), d["to"][0]["email"].as_str(), d["subject"].as_str()),
        (Some(from.as_str()), Some(to.as_str()), Some(subject.as_str()))
    );
    assert_eq!(d["keywords"]["$draft"], true);
}

#[then(expr = "the JMAP draft carries the attachment {string} as {string}")]
fn jmap_attachment(w: &mut W, name: String, mime: String) {
    let d = jstate(w).draft.clone();
    assert_eq!(
        (d["attachments"][0]["name"].as_str(), d["attachments"][0]["type"].as_str()),
        (Some(name.as_str()), Some(mime.as_str()))
    );
}

#[then(expr = "the JMAP send fails with {string}")]
fn jmap_fails(w: &mut W, text: String) {
    let err = w.fumi.net.error.clone().expect("an error");
    assert!(err.contains(&text), "{err}");
}

#[then(expr = "the JMAP server never got {string}")]
fn jmap_never(w: &mut W, name: String) {
    assert!(!jstate(w).calls.contains(&name));
}

#[when(expr = "Fumi lists JMAP mail received since {string}")]
fn jmap_recent(w: &mut W, since: String) {
    let mut fm = jconnect(w).expect("session");
    w.fumi.net.jmap_headers = fm.recent(day(&since).unwrap()).expect("recent");
}

#[then(expr = "the JMAP candidates are {string}")]
fn jmap_candidates(w: &mut W, subjects: String) {
    let mut got: Vec<String> = w.fumi.net.jmap_headers.iter().map(|h| h.subject.clone()).collect();
    got.sort();
    assert_eq!(got, list(&subjects));
}

#[when(expr = "Fumi moves the JMAP inbox to {string}")]
fn jmap_move(w: &mut W, folder: String) {
    let mut fm = jconnect(w).expect("session");
    let ids: Vec<String> = fm.inbox().expect("inbox").headers.into_iter().map(|h| h.id).collect();
    fm.move_to(&folder, &ids).expect("moved");
}

#[then(expr = "the JMAP server created the folders {string} in that order")]
fn jmap_created(w: &mut W, names: String) {
    assert_eq!(jstate(w).created_folders, list(&names));
}

#[then(expr = "the JMAP mail {string} is in the folder {string}")]
fn jmap_in_folder(w: &mut W, subject: String, folder: String) {
    let s = jstate(w);
    let id = s.folders.iter().find(|f| f.1 == folder).map(|f| f.0.clone()).expect("the folder");
    assert!(s.emails.iter().any(|e| e.1 == subject && e.2 == vec![id.clone()]));
}

#[when("Fumi connects over JMAP")]
fn jmap_connect(w: &mut W) {
    w.fumi.net.error = jconnect(w).err();
}

#[then(expr = "the JMAP error says {string}")]
fn jmap_error(w: &mut W, text: String) {
    assert_eq!(w.fumi.net.error.as_deref(), Some(text.as_str()));
}
