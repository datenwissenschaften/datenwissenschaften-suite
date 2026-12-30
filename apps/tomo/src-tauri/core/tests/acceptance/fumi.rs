//! Steps for Fumi's rules, the Xolo decision and whole runs over in-memory mailboxes.

use crate::{list, W};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use std::collections::BTreeMap;
use tomo_core::fumi::config::Xolo;
use tomo_core::fumi::run::Inbox;
use tomo_core::fumi::{day, invoice_pdfs, run, Content, Header, How, Mailbox, Memory, Options, Outbox, Part, Report, Rules, SentLog};

#[derive(Default)]
pub struct Fumi {
    rules: Option<Result<Rules, String>>,
    cutoff: Option<String>,
    case: Case,
    boxes: BTreeMap<String, Fake>,
    out: FakeOut,
    log: SentLog,
    memory: Memory,
    report: Option<Report>,
    pub net: crate::fumi_net::Net,
}

impl std::fmt::Debug for Fumi {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("Fumi")
    }
}

#[derive(Default)]
struct Case {
    from: String,
    subject: String,
    received: String,
    pdf: bool,
    keyword: bool,
}

struct Mail {
    header: Header,
    folder: String,
    pdfs: Vec<String>,
}

#[derive(Default)]
struct Fake {
    name: String,
    mails: Vec<Mail>,
    moved: usize,
    marked: usize,
    fail_mark: bool,
    /// Refuses one move once this many mails were moved.
    fail_move_at: Option<usize>,
}

impl Mailbox for Fake {
    fn name(&self) -> &str {
        &self.name
    }

    fn inbox(&mut self) -> Result<Inbox, String> {
        let headers: Vec<Header> = self.mails.iter().filter(|m| m.folder == "INBOX").map(|m| m.header.clone()).collect();
        Ok(Inbox {
            total: headers.len(),
            headers,
            fresh: true,
        })
    }

    fn move_to(&mut self, folder: &str, ids: &[String]) -> Result<(), String> {
        if self.fail_move_at.take_if(|n| self.moved >= *n).is_some() {
            return Err("the connection broke".into());
        }
        for m in self.mails.iter_mut().filter(|m| ids.contains(&m.header.id)) {
            m.folder = folder.to_string();
            self.moved += 1;
        }
        Ok(())
    }

    fn recent(&mut self, since: i64) -> Result<Vec<Header>, String> {
        Ok(self
            .mails
            .iter()
            .filter(|m| m.header.received >= since && !m.header.marked)
            .map(|m| m.header.clone())
            .collect())
    }

    fn raw(&mut self, _: &str) -> Result<Vec<u8>, String> {
        Err("Fumi reads no whole mail".into())
    }

    fn content(&mut self, id: &str) -> Result<Content, String> {
        let m = self.mails.iter().find(|m| m.header.id == id).ok_or("gone")?;
        let part = |name: &str, mime: &str, bytes: String| Part {
            name: name.into(),
            mime: mime.into(),
            charset: None,
            bytes: bytes.into_bytes(),
        };
        Ok(Content {
            // The same name means the same file, in either mailbox.
            pdfs: m.pdfs.iter().map(|n| part(n, "application/pdf", format!("%PDF {n}"))).collect(),
            body: Some(part("", "text/html", format!("<p>{}</p>", m.header.subject))),
        })
    }

    fn mark(&mut self, id: &str) -> Result<(), String> {
        if self.fail_mark {
            return Err("the server refused".into());
        }
        let m = self.mails.iter_mut().find(|m| m.header.id == id).ok_or("gone")?;
        m.header.marked = true;
        self.marked += 1;
        Ok(())
    }
}

#[derive(Default)]
struct FakeOut {
    sent: Vec<(String, Vec<String>)>,
    fail_once: bool,
}

impl Outbox for FakeOut {
    fn send(&mut self, xolo: &Xolo, vendor: &str, _original: &Header, pdfs: &[Part], body: Option<&Part>) -> Result<(), String> {
        assert_eq!(xolo.inbox, "books@xolo.example");
        if std::mem::take(&mut self.fail_once) {
            return Err("submission refused".into());
        }
        let parts = if pdfs.is_empty() && body.is_some() {
            vec!["mail body".into()]
        } else {
            pdfs.iter().map(|p| p.name.clone()).collect()
        };
        self.sent.push((format!("Invoice from {vendor}"), parts));
        Ok(())
    }
}

pub fn rules(w: &W) -> &Rules {
    w.fumi.rules.as_ref().expect("rules given").as_ref().expect("rules valid")
}

fn time(text: &str) -> i64 {
    day(text).unwrap_or_else(|| panic!("not a time: {text}"))
}

#[given("the Fumi rules:")]
fn given_rules(w: &mut W, step: &Step) {
    w.fumi.rules = Some(Rules::from_toml(step.docstring.as_deref().unwrap_or_default()));
}

#[then(expr = "mail from {string} named {string} with the subject {string} goes to {string}")]
fn goes_to(w: &mut W, address: String, name: String, subject: String, folder: String) {
    assert_eq!(rules(w).classify(&address, &name, &subject).unwrap_or("none"), folder, "{address} | {subject}");
}

#[then(expr = "the Fumi folders are {string}")]
fn folders(w: &mut W, names: String) {
    assert_eq!(rules(w).folders(), list(&names));
}

#[then(expr = "the Fumi rules are refused with {string}")]
fn refused(w: &mut W, text: String) {
    let err = w.fumi.rules.as_ref().expect("rules given").as_ref().err().expect("refused").clone();
    assert!(err.contains(&text), "{err}");
}

#[given(expr = "a mail from {string} with the subject {string} received at {string}")]
fn a_mail(w: &mut W, from: String, subject: String, received: String) {
    w.fumi.case = Case {
        from,
        subject,
        received,
        ..Case::default()
    };
}

#[given(regex = r"^the mail (has a PDF|has no PDF)$")]
fn mail_pdf(w: &mut W, what: String) {
    w.fumi.case.pdf = what == "has a PDF";
}

#[given(regex = r"^the mail (has the keyword|has no keyword)$")]
fn mail_keyword(w: &mut W, what: String) {
    w.fumi.case.keyword = what == "has the keyword";
}

#[given(expr = "the Xolo cutoff is {string}")]
fn cutoff(w: &mut W, since: String) {
    w.fumi.cutoff = Some(since);
}

#[then(expr = "Fumi decides {string}")]
fn decides(w: &mut W, expected: String) {
    let c = &w.fumi.case;
    let since = w.fumi.cutoff.as_deref().map(time).or(rules(w).since()).expect("a cutoff");
    let got = match rules(w).decide(&c.from, &c.subject, c.keyword, time(&c.received), c.pdf, since) {
        None => "nothing".to_string(),
        Some(d) if d.hold.is_some() => format!("{} on hold", d.vendor),
        Some(d) => format!("{} as {}", d.vendor, if d.how == How::Pdf { "pdf" } else { "body" }),
    };
    assert_eq!(got, expected, "{} | {}", c.from, c.subject);
}

#[then(expr = "of the PDFs {string} Fumi sends {string}")]
fn sends_pdfs(_w: &mut W, pdfs: String, sent: String) {
    let names = list(&pdfs);
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    assert_eq!(invoice_pdfs(&refs), list(&sent));
}

fn fake<'a>(w: &'a mut W, name: &str) -> &'a mut Fake {
    w.fumi.boxes.entry(name.to_string()).or_insert_with(|| Fake {
        name: name.to_string(),
        ..Fake::default()
    })
}

fn add(w: &mut W, mailbox: &str, folder: &str, from: &str, subject: &str, received: i64, pdfs: Vec<String>) {
    let b = fake(w, mailbox);
    let id = format!("{mailbox}-{}", b.mails.len());
    b.mails.push(Mail {
        header: Header {
            id,
            from: from.into(),
            name: String::new(),
            subject: subject.into(),
            received,
            marked: false,
            ..Header::default()
        },
        folder: folder.into(),
        pdfs,
    });
}

#[given(expr = "the {word} inbox holds:")]
fn inbox_holds(w: &mut W, mailbox: String, step: &Step) {
    let table = step.table.as_ref().expect("a table");
    for row in table.rows.iter().skip(1) {
        add(w, &mailbox, "INBOX", &row[0], &row[1], time("2026-12-27"), Vec::new());
    }
}

#[given(expr = "{word} has a mail from {string} with the subject {string} received at {string} with the PDFs {string}")]
fn has_mail(w: &mut W, mailbox: String, from: String, subject: String, received: String, pdfs: String) {
    // Outside the inbox, so the sort counts stay about the inbox table.
    add(w, &mailbox, "Archive", &from, &subject, time(&received), list(&pdfs));
}

#[given("sending fails once")]
fn sending_fails(w: &mut W) {
    w.fumi.out.fail_once = true;
}

#[given(expr = "the {word} inbox holds {int} mails from {string}")]
fn inbox_holds_many(w: &mut W, mailbox: String, n: usize, from: String) {
    for i in 0..n {
        add(w, &mailbox, "INBOX", &from, &format!("Mail {i}"), time("2026-12-27"), Vec::new());
    }
}

#[given(expr = "the connection to {word} breaks after {int} moved mails")]
fn move_breaks(w: &mut W, mailbox: String, n: usize) {
    fake(w, &mailbox).fail_move_at = Some(n);
}

#[then(expr = "the {word} run reports the problem {string}")]
fn run_problem(w: &mut W, mailbox: String, problem: String) {
    assert_eq!(report(w, &mailbox).errors, [problem]);
}

#[given(expr = "marking fails on {word}")]
fn marking_fails(w: &mut W, mailbox: String) {
    fake(w, &mailbox).fail_mark = true;
}

#[when(regex = r"^Fumi runs with moving (on|off) and forwarding (on|off)$")]
fn runs(w: &mut W, sort: String, forward: String) {
    let f = &mut w.fumi;
    let rules = f.rules.as_ref().expect("rules given").as_ref().expect("rules valid");
    for name in ["Fastmail", "iCloud"] {
        f.boxes.entry(name.into()).or_insert_with(|| Fake {
            name: name.into(),
            ..Fake::default()
        });
    }
    let (fm, ic) = {
        let mut it = f.boxes.iter_mut();
        let (a, b) = (it.next().expect("Fastmail").1, it.next().expect("iCloud").1);
        if a.name == "Fastmail" {
            (a, b)
        } else {
            (b, a)
        }
    };
    let opts = Options {
        sort: sort == "on",
        forward: forward == "on",
        now: time("2026-12-30"),
    };
    let mut boxes: [&mut dyn Mailbox; 2] = [fm, ic];
    f.report = Some(run(rules, &mut boxes, Some(&mut f.out), &mut f.log, &mut f.memory, &opts));
}

fn report<'a>(w: &'a W, mailbox: &str) -> &'a tomo_core::fumi::BoxReport {
    w.fumi
        .report
        .as_ref()
        .expect("a run")
        .mailboxes
        .iter()
        .find(|b| b.name == mailbox)
        .unwrap_or_else(|| panic!("no report for {mailbox}"))
}

#[then(regex = r#"^(\w+) (would move|moved) (\d+) to "([^"]+)"$"#)]
fn moved(w: &mut W, mailbox: String, how: String, n: usize, folder: String) {
    let r = report(w, &mailbox);
    assert_eq!(r.sorted, how == "moved");
    assert_eq!(r.moved.get(&folder).copied().unwrap_or(0), n, "{:?}", r.moved);
    if how == "moved" {
        assert_eq!(w.fumi.boxes[&mailbox].mails.iter().filter(|m| m.folder == folder).count(), n);
    }
}

#[then(regex = r"^(\d+) mails? stays? in the (\w+) inbox$")]
fn stays(w: &mut W, n: usize, mailbox: String) {
    assert_eq!(report(w, &mailbox).left, n);
}

#[then(expr = "{word} would forward {string} from {string}")]
fn would_forward(w: &mut W, mailbox: String, parts: String, from: String) {
    let r = report(w, &mailbox);
    assert!(
        r.forwards.iter().any(|f| f.state == "would send" && f.parts == list(&parts) && f.from == from),
        "{:?}",
        r.forwards
    );
}

#[then("nothing was moved, sent or marked")]
fn nothing_changed(w: &mut W) {
    assert!(w.fumi.out.sent.is_empty());
    assert!(w.fumi.boxes.values().all(|b| b.moved == 0 && b.marked == 0));
    assert!(w.fumi.log.is_empty());
}

#[then("Xolo receives nothing")]
fn receives_nothing(w: &mut W) {
    assert!(w.fumi.out.sent.is_empty(), "{:?}", w.fumi.out.sent);
}

#[then(expr = "Xolo receives {string} with {string}")]
fn receives(w: &mut W, subject: String, parts: String) {
    assert!(w.fumi.out.sent.contains(&(subject, list(&parts))), "{:?}", w.fumi.out.sent);
}

#[then(regex = r"^Xolo received (\d+) mails?$")]
fn received_n(w: &mut W, n: usize) {
    assert_eq!(w.fumi.out.sent.len(), n);
}

#[then(regex = r#"^the (\w+) mail "([^"]+)" is (marked|not marked)$"#)]
fn is_marked(w: &mut W, mailbox: String, subject: String, state: String) {
    let m = w.fumi.boxes[&mailbox].mails.iter().find(|m| m.header.subject == subject).expect("the mail");
    assert_eq!(m.header.marked, state == "marked");
}

#[then(regex = r"^the sent-log holds (\d+) entr(y|ies)$")]
fn log_holds(w: &mut W, n: usize) {
    assert_eq!(w.fumi.log.len(), n);
}

#[then(expr = "{word} lists {string} as {string}")]
fn lists_as(w: &mut W, mailbox: String, subject: String, state: String) {
    let r = report(w, &mailbox);
    assert!(r.forwards.iter().any(|f| f.subject == subject && f.state == state), "{:?}", r.forwards);
}

#[then(expr = "the {word} report has an error with {string}")]
fn has_error(w: &mut W, mailbox: String, text: String) {
    let r = report(w, &mailbox);
    assert!(r.errors.iter().any(|e| e.contains(&text)), "{:?}", r.errors);
}

#[then(expr = "the run stops with {string}")]
fn stops(w: &mut W, text: String) {
    let stopped = w.fumi.report.as_ref().expect("a run").stopped.clone().expect("stopped");
    assert!(stopped.contains(&text), "{stopped}");
}
