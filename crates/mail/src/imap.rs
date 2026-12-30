//! The iCloud side: a small IMAP4rev1 client (RFC 3501) for what Fumi needs, over rustls. Reads with
//! EXAMINE and `BODY.PEEK`, so nothing is marked read; moves with `UID MOVE` (RFC 6851) or, as on iCloud,
//! `UID COPY` + `\Deleted` + `UID EXPUNGE` (UIDPLUS) of just the moved UIDs.

use super::run::{Content, Header, Inbox, Mailbox, Part};
use super::LOGIN_FAILED;
use mail_parser::{MessageParser, MimeHeaders};
use regex::Regex;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use suite_i18n::tr;

/// Folders forwarding never looks at: the special-use flags, and iCloud's names for them.
const SKIP_FLAGS: [&str; 5] = ["\\sent", "\\trash", "\\junk", "\\drafts", "\\noselect"];
const SKIP_NAMES: [&str; 8] = ["sent messages", "deleted messages", "junk", "drafts", "trash", "sent", "spam", "notes"];
/// UIDs per command, so no command line grows past what servers accept.
const CHUNK: usize = 500;

/// What one session hands the next: the inbox UIDs below `next_uid` are classified already.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImapState {
    pub validity: u32,
    pub next_uid: u32,
}

/// One untagged response, with its literals taken out of the text (`{lit}` marks where they were).
#[derive(Debug, Default)]
struct Resp {
    text: String,
    literals: Vec<Vec<u8>>,
}

pub struct Imap<S: Read + Write> {
    io: BufReader<S>,
    tag: u32,
    caps: Vec<String>,
    /// Name and lower-cased flags of every folder.
    folders: Vec<(String, Vec<String>)>,
    delimiter: String,
    keyword: String,
    state: ImapState,
    /// The selected folder and whether it is writable.
    selected: Option<(String, bool)>,
    /// PERMANENTFLAGS of the selected folder allow custom keywords.
    keywords: bool,
    exists: usize,
    validity: u32,
}

/// One FETCH response: UID, internal date, lower-cased flags, the first literal (the body section).
type Fetched = (u32, i64, Vec<String>, Vec<u8>);

pub type TlsStream = rustls::StreamOwned<rustls::ClientConnection, TcpStream>;

/// Connects with TLS (the Windows certificate store) and logs in.
pub fn connect(host: &str, port: u16, user: &str, password: &str, keyword: &str, state: ImapState) -> Result<Imap<TlsStream>, String> {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    use rustls_platform_verifier::ConfigVerifierExt;
    let config = rustls::ClientConfig::with_platform_verifier().map_err(|e| format!("TLS: {e}"))?;
    let addr = (host, port)
        .to_socket_addrs()
        .map_err(|e| format!("{host}: {e}"))?
        .next()
        .ok_or(tr!("{host}: no address", host = host))?;
    let tcp = TcpStream::connect_timeout(&addr, Duration::from_secs(20)).map_err(|e| format!("{host}: {e}"))?;
    tcp.set_read_timeout(Some(Duration::from_secs(120))).map_err(|e| e.to_string())?;
    let name = rustls::pki_types::ServerName::try_from(host.to_string()).map_err(|e| format!("{host}: {e}"))?;
    let conn = rustls::ClientConnection::new(Arc::new(config), name).map_err(|e| format!("TLS: {e}"))?;
    Imap::login(rustls::StreamOwned::new(conn, tcp), user, password, keyword, state)
}

fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// `1:3,7,9:12`, for sorted UIDs.
fn uid_set(uids: &[u32]) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut i = 0;
    while i < uids.len() {
        let mut j = i;
        while j + 1 < uids.len() && uids[j + 1] == uids[j] + 1 {
            j += 1;
        }
        parts.push(if i == j { uids[i].to_string() } else { format!("{}:{}", uids[i], uids[j]) });
        i = j + 1;
    }
    parts.join(",")
}

fn re(pattern: &'static str, cell: &'static OnceLock<Regex>) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("a valid pattern"))
}

/// `28-Dec-2026 00:30:00 +0100` as a Unix time.
fn internal_date(text: &str) -> Option<i64> {
    mail_parser::DateTime::parse_rfc822(&text.trim().replacen('-', " ", 2))
        .filter(|d| d.is_valid())
        .map(|d| d.to_timestamp())
}

/// A Unix time as an IMAP date (`28-Dec-2026`).
fn imap_day(time: i64) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let d = mail_parser::DateTime::from_timestamp(time);
    format!("{:02}-{}-{}", d.day, MONTHS[(d.month as usize).clamp(1, 12) - 1], d.year)
}

/// From (address, name) and Subject of a header block, decoded (RFC 2047).
fn from_subject(raw: &[u8]) -> (String, String, String) {
    let Some(msg) = MessageParser::default().parse_headers(raw) else {
        return Default::default();
    };
    let from = msg.from().and_then(|a| a.first());
    (
        from.and_then(|a| a.address()).unwrap_or_default().to_lowercase(),
        from.and_then(|a| a.name()).unwrap_or_default().to_string(),
        msg.subject().unwrap_or_default().to_string(),
    )
}

fn split_id(id: &str) -> Result<(&str, u32), String> {
    let (folder, uid) = id.rsplit_once('\n').ok_or(format!("not an IMAP id: {id}"))?;
    Ok((folder, uid.parse().map_err(|_| format!("not an IMAP id: {id}"))?))
}

impl<S: Read + Write> Imap<S> {
    /// Reads the greeting, logs in and lists the folders. A refused login is [`LOGIN_FAILED`].
    pub fn login(stream: S, user: &str, password: &str, keyword: &str, state: ImapState) -> Result<Imap<S>, String> {
        let mut imap = Imap {
            io: BufReader::new(stream),
            tag: 0,
            caps: Vec::new(),
            folders: Vec::new(),
            delimiter: "/".into(),
            keyword: keyword.to_string(),
            state,
            selected: None,
            keywords: false,
            exists: 0,
            validity: 0,
        };
        let greeting = imap.read()?;
        if !greeting.text.starts_with("* OK") && !greeting.text.starts_with("* PREAUTH") {
            return Err(format!("IMAP greeting: {}", greeting.text));
        }
        // shortcut: LOGIN with a quoted string, enough for app-specific passwords (ASCII); use AUTHENTICATE PLAIN for others.
        imap.command(&format!("LOGIN {} {}", quote(user), quote(password))).map_err(|e| {
            if e.starts_with("NO") || e.starts_with("BAD") {
                LOGIN_FAILED.to_string()
            } else {
                e
            }
        })?;
        let caps = imap.command("CAPABILITY")?;
        imap.caps = caps
            .iter()
            .filter_map(|r| r.text.strip_prefix("* CAPABILITY "))
            .flat_map(|c| c.split(' '))
            .map(|c| c.to_uppercase())
            .collect();
        imap.list()?;
        Ok(imap)
    }

    /// The state for the next session.
    pub fn state(&self) -> ImapState {
        self.state
    }

    pub fn logout(mut self) {
        let _ = self.command("LOGOUT");
    }

    /// One response line, with any `{n}` literals read in full.
    fn read(&mut self) -> Result<Resp, String> {
        let mut resp = Resp::default();
        loop {
            let mut line = Vec::new();
            let n = self.io.read_until(b'\n', &mut line).map_err(|e| format!("IMAP: {e}"))?;
            if n == 0 {
                return Err(tr!("IMAP: the server closed the connection"));
            }
            let text = String::from_utf8_lossy(&line).trim_end_matches(['\r', '\n']).to_string();
            let literal = text
                .strip_suffix('}')
                .and_then(|t| t.rsplit_once('{'))
                .and_then(|(head, size)| Some((head.to_string(), size.trim_end_matches('+').parse::<usize>().ok()?)));
            match literal {
                Some((head, size)) => {
                    let mut buf = vec![0; size];
                    self.io.read_exact(&mut buf).map_err(|e| format!("IMAP: {e}"))?;
                    resp.text += &head;
                    resp.text += "{lit}";
                    resp.literals.push(buf);
                }
                None => {
                    resp.text += &text;
                    return Ok(resp);
                }
            }
        }
    }

    /// Sends one command and returns its untagged responses; a NO or BAD is an error with the server's text.
    fn command(&mut self, cmd: &str) -> Result<Vec<Resp>, String> {
        self.tag += 1;
        let tag = format!("F{}", self.tag);
        let w = self.io.get_mut();
        w.write_all(format!("{tag} {cmd}\r\n").as_bytes())
            .and_then(|_| w.flush())
            .map_err(|e| format!("IMAP: {e}"))?;
        let mut out = Vec::new();
        loop {
            let resp = self.read()?;
            if let Some(status) = resp.text.strip_prefix(&format!("{tag} ")) {
                return if status.starts_with("OK") { Ok(out) } else { Err(status.to_string()) };
            }
            out.push(resp);
        }
    }

    fn list(&mut self) -> Result<(), String> {
        static LIST: OnceLock<Regex> = OnceLock::new();
        let rx = re(r#"^\* LIST \(([^)]*)\) (NIL|"(?:[^"\\]|\\.)*") (.+)$"#, &LIST);
        let mut folders = Vec::new();
        for r in self.command("LIST \"\" \"*\"")? {
            let Some(c) = rx.captures(&r.text) else { continue };
            if let Some(d) = c[2].strip_prefix('"').and_then(|d| d.strip_suffix('"')) {
                self.delimiter = d.replace("\\\\", "\\");
            }
            // shortcut: names are taken as written (modified UTF-7 is not decoded); Fumi's folders are ASCII.
            let name = match (r.literals.first(), &c[3]) {
                (Some(lit), "{lit}") => String::from_utf8_lossy(lit).into_owned(),
                (_, n) => n.trim_matches('"').replace("\\\"", "\"").replace("\\\\", "\\"),
            };
            folders.push((name, c[1].split_whitespace().map(str::to_lowercase).collect()));
        }
        self.folders = folders;
        Ok(())
    }

    /// EXAMINE (read-only) or SELECT a folder, unless it is selected already in that mode.
    fn open(&mut self, folder: &str, write: bool) -> Result<(), String> {
        if self.selected.as_ref().is_some_and(|(f, w)| f == folder && (*w || !write)) {
            return Ok(());
        }
        let verb = if write { "SELECT" } else { "EXAMINE" };
        let resps = self.command(&format!("{verb} {}", quote(folder)))?;
        static EXISTS: OnceLock<Regex> = OnceLock::new();
        static VALIDITY: OnceLock<Regex> = OnceLock::new();
        let (ex, va) = (re(r"^\* (\d+) EXISTS", &EXISTS), re(r"\[UIDVALIDITY (\d+)\]", &VALIDITY));
        self.exists = resps.iter().find_map(|r| ex.captures(&r.text)?[1].parse().ok()).unwrap_or(0);
        self.validity = resps.iter().find_map(|r| va.captures(&r.text)?[1].parse().ok()).unwrap_or(0);
        self.keywords = resps.iter().any(|r| r.text.contains("[PERMANENTFLAGS") && r.text.contains("\\*"));
        self.selected = Some((folder.to_string(), write));
        Ok(())
    }

    fn search(&mut self, criteria: &str) -> Result<Vec<u32>, String> {
        let mut uids: Vec<u32> = self
            .command(&format!("UID SEARCH {criteria}"))?
            .iter()
            .filter_map(|r| r.text.strip_prefix("* SEARCH"))
            .flat_map(|s| s.split_whitespace().filter_map(|u| u.parse().ok()).collect::<Vec<u32>>())
            .collect();
        uids.sort_unstable();
        Ok(uids)
    }

    /// FETCH responses as (uid, internal date, flags, first literal).
    fn fetch(&mut self, uids: &[u32], items: &str) -> Result<Vec<Fetched>, String> {
        static UID: OnceLock<Regex> = OnceLock::new();
        static DATE: OnceLock<Regex> = OnceLock::new();
        static FLAGS: OnceLock<Regex> = OnceLock::new();
        let (u, d, f) = (
            re(r"\bUID (\d+)", &UID),
            re(r#"INTERNALDATE "([^"]+)""#, &DATE),
            re(r"FLAGS \(([^)]*)\)", &FLAGS),
        );
        let mut out = Vec::new();
        for chunk in uids.chunks(CHUNK) {
            for mut r in self.command(&format!("UID FETCH {} ({items})", uid_set(chunk)))? {
                if !r.text.contains(" FETCH ") {
                    continue;
                }
                let Some(uid) = u.captures(&r.text).and_then(|c| c[1].parse().ok()) else {
                    continue;
                };
                let date = d.captures(&r.text).and_then(|c| internal_date(&c[1])).unwrap_or(0);
                let flags = f
                    .captures(&r.text)
                    .map(|c| c[1].split_whitespace().map(str::to_lowercase).collect())
                    .unwrap_or_default();
                let body = if r.literals.is_empty() { Vec::new() } else { r.literals.swap_remove(0) };
                out.push((uid, date, flags, body));
            }
        }
        Ok(out)
    }

    fn headers(&mut self, folder: &str, uids: &[u32]) -> Result<Vec<Header>, String> {
        let keyword = self.keyword.to_lowercase();
        Ok(self
            .fetch(uids, "UID INTERNALDATE FLAGS BODY.PEEK[HEADER.FIELDS (FROM SUBJECT)]")?
            .into_iter()
            .map(|(uid, received, flags, raw)| {
                let (from, name, subject) = from_subject(&raw);
                Header {
                    id: format!("{folder}\n{uid}"),
                    folder: folder.into(),
                    from,
                    name,
                    subject,
                    received,
                    marked: flags.contains(&keyword),
                }
            })
            .collect())
    }

    /// The server's name for a folder path like `Work/Jobs`.
    fn server_name(&self, folder: &str) -> String {
        folder.replace('/', &self.delimiter)
    }

    fn ensure(&mut self, folder: &str) -> Result<String, String> {
        let parts: Vec<&str> = folder.split('/').collect();
        for depth in 1..=parts.len() {
            let name = self.server_name(&parts[..depth].join("/"));
            if !self.folders.iter().any(|(f, _)| f.eq_ignore_ascii_case(&name)) {
                self.command(&format!("CREATE {}", quote(&name)))?;
                self.folders.push((name, Vec::new()));
            }
        }
        Ok(self.server_name(folder))
    }
}

impl<S: Read + Write> Mailbox for Imap<S> {
    fn name(&self) -> &str {
        "iCloud"
    }

    fn inbox(&mut self) -> Result<Inbox, String> {
        self.open("INBOX", false)?;
        let fresh = self.validity != self.state.validity || self.state.next_uid == 0;
        if fresh {
            self.state = ImapState {
                validity: self.validity,
                next_uid: 1,
            };
        }
        let next = self.state.next_uid;
        // `n:*` always includes the highest UID, even below n.
        let uids: Vec<u32> = self.search(&format!("UID {next}:*"))?.into_iter().filter(|u| *u >= next).collect();
        let headers = self.headers("INBOX", &uids)?;
        if let Some(last) = uids.last() {
            self.state.next_uid = last + 1;
        }
        Ok(Inbox {
            headers,
            total: self.exists,
            fresh,
        })
    }

    fn move_to(&mut self, folder: &str, ids: &[String]) -> Result<(), String> {
        let target = self.ensure(folder)?;
        let mut by_folder: std::collections::BTreeMap<&str, Vec<u32>> = Default::default();
        for id in ids {
            let (f, uid) = split_id(id)?;
            by_folder.entry(f).or_default().push(uid);
        }
        let has = |caps: &[String], c: &str| caps.iter().any(|x| x == c);
        for (source, mut uids) in by_folder {
            uids.sort_unstable();
            self.open(source, true)?;
            for chunk in uids.chunks(CHUNK) {
                let set = uid_set(chunk);
                if has(&self.caps, "MOVE") {
                    self.command(&format!("UID MOVE {set} {}", quote(&target)))?;
                } else if has(&self.caps, "UIDPLUS") {
                    self.command(&format!("UID COPY {set} {}", quote(&target)))?;
                    self.command(&format!("UID STORE {set} +FLAGS.SILENT (\\Deleted)"))?;
                    self.command(&format!("UID EXPUNGE {set}"))?;
                } else {
                    // A plain EXPUNGE would also remove mail deleted by hand elsewhere.
                    return Err(tr!("The IMAP server has neither MOVE nor UIDPLUS: Fumi does not move mail there."));
                }
            }
        }
        Ok(())
    }

    fn recent(&mut self, since: i64) -> Result<Vec<Header>, String> {
        let folders: Vec<String> = self
            .folders
            .iter()
            .filter(|(name, flags)| !flags.iter().any(|f| SKIP_FLAGS.contains(&f.as_str())) && !SKIP_NAMES.contains(&name.to_lowercase().as_str()))
            .map(|(n, _)| n.clone())
            .collect();
        let mut out = Vec::new();
        for folder in folders {
            self.open(&folder, false)?;
            // SINCE compares days in the server's zone: search a day earlier, compare the exact time here.
            let uids = self.search(&format!("SINCE {} NOT KEYWORD {}", imap_day(since - 86_400), self.keyword))?;
            out.extend(self.headers(&folder, &uids)?.into_iter().filter(|h| h.received >= since && !h.marked));
        }
        Ok(out)
    }

    fn content(&mut self, id: &str) -> Result<Content, String> {
        let raw = self.raw(id)?;
        let msg = MessageParser::default().parse(&raw).ok_or_else(|| tr!("unreadable mail"))?;
        let pdfs = msg
            .attachments()
            .filter_map(|a| {
                let name = a.attachment_name().unwrap_or_default().to_string();
                (a.is_content_type("application", "pdf") || name.to_lowercase().ends_with(".pdf")).then(|| Part {
                    name: if name.is_empty() { "invoice.pdf".into() } else { name },
                    mime: "application/pdf".into(),
                    charset: None,
                    bytes: a.contents().to_vec(),
                })
            })
            .collect();
        let body = msg
            .body_html(0)
            .map(|h| ("text/html", h))
            .or_else(|| msg.body_text(0).map(|t| ("text/plain", t)))
            .map(|(mime, text)| Part {
                name: String::new(),
                mime: mime.into(),
                charset: Some("utf-8".into()),
                bytes: text.as_bytes().to_vec(),
            });
        Ok(Content { pdfs, body })
    }

    fn raw(&mut self, id: &str) -> Result<Vec<u8>, String> {
        let (folder, uid) = split_id(id)?;
        self.open(folder, false)?;
        let mail = self.fetch(&[uid], "UID BODY.PEEK[]")?.into_iter().next();
        mail.map(|f| f.3).ok_or(format!("{id}: gone"))
    }

    fn mark(&mut self, id: &str) -> Result<(), String> {
        let (folder, uid) = split_id(id)?;
        self.open(folder, true)?;
        if !self.keywords {
            // The server keeps no custom keywords: the sent-log is the only record.
            return Ok(());
        }
        self.command(&format!("UID STORE {uid} +FLAGS.SILENT ({})", self.keyword)).map(drop)
    }
}
