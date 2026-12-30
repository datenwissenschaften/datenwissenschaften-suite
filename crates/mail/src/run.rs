//! One Fumi run over any mailbox: sort the inbox, then forward new invoices to Xolo through the outbox.
//! Sending comes first, then the sent-log, then the mark on the original: an invoice is never lost, and a
//! failed mark stops the run while the sent-log still keeps the invoice from going twice.

use super::config::{How, Xolo};
use super::sentlog::{sha256, SentLog};
use super::{invoice_pdfs, rfc3339, Rules};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use suite_i18n::tr;

/// How far back forwarding looks (and never before `xolo.since`), so a run stays small as mail piles up.
pub const LOOKBACK: i64 = 45 * 86_400;

/// Mails per move command. iCloud copies slowly: with 500 the answer came after the read timeout, although the
/// copies were made, and the next run copied them again.
const BATCH: usize = 100;

/// How a sorting problem starts in the report; Tomo's log shows these in full and the Mail tab translates it.
pub const SORTING_STOPPED: &str = "Sorting stopped: ";

#[derive(Clone, Debug, Default)]
pub struct Header {
    pub id: String,
    /// The sender's address, lower case.
    pub from: String,
    pub name: String,
    pub subject: String,
    /// Where it lies; only `Mailbox::recent` fills it.
    pub folder: String,
    /// Unix time (UTC).
    pub received: i64,
    /// Carries the Xolo keyword.
    pub marked: bool,
}

/// The inbox as a mailbox reads it: `headers` may be only the mail not read before (`fresh` is then false).
#[derive(Debug, Default)]
pub struct Inbox {
    pub headers: Vec<Header>,
    pub total: usize,
    pub fresh: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Part {
    pub name: String,
    pub mime: String,
    pub charset: Option<String>,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, Default)]
pub struct Content {
    pub pdfs: Vec<Part>,
    /// The HTML part, or the text part when there is none.
    pub body: Option<Part>,
}

pub trait Mailbox {
    fn name(&self) -> &str;
    fn inbox(&mut self) -> Result<Inbox, String>;
    /// Moves inbox mail to `folder`, creating it (and its parents) if missing.
    fn move_to(&mut self, folder: &str, ids: &[String]) -> Result<(), String>;
    /// Mail received from `since` on in every folder but Drafts, Sent, Trash and Junk, without the keyword.
    fn recent(&mut self, since: i64) -> Result<Vec<Header>, String>;
    fn content(&mut self, id: &str) -> Result<Content, String>;
    /// The whole mail as it was sent, without marking it as read.
    fn raw(&mut self, id: &str) -> Result<Vec<u8>, String>;
    /// Sets the Xolo keyword on the original.
    fn mark(&mut self, id: &str) -> Result<(), String>;
}

/// Sends to Xolo (Fastmail, also for iCloud mail).
pub trait Outbox {
    fn send(&mut self, xolo: &Xolo, vendor: &str, original: &Header, pdfs: &[Part], body: Option<&Part>) -> Result<(), String>;
}

/// What a run keeps for the next one: per mailbox, the mail classified but not moved yet (dry runs), so an
/// IMAP inbox is read in full only once per Tomo session. Reset when the rules change.
// shortcut: kept in memory only, so after a restart the iCloud inbox is read in full once more; persist it if that hurts.
#[derive(Debug, Default)]
pub struct Memory {
    rules: u64,
    pending: HashMap<String, BTreeMap<String, Vec<String>>>,
}

#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Move mail (off: a dry run that only reports).
    pub sort: bool,
    /// Send to Xolo (off: a dry run that only reports).
    pub forward: bool,
    pub now: i64,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub mailboxes: Vec<BoxReport>,
    /// Why the run stopped early (a mark failed after a send).
    pub stopped: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BoxReport {
    pub name: String,
    /// The moves were made (else: would move).
    pub sorted: bool,
    pub moved: BTreeMap<String, usize>,
    pub left: usize,
    pub forwards: Vec<Forward>,
    pub errors: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Forward {
    pub date: String,
    pub from: String,
    pub subject: String,
    pub vendor: String,
    /// The PDF names, or "mail body".
    pub parts: Vec<String>,
    /// "sent", "would send", "already sent", "failed" or "held: <reason>"; the Mail tab translates them.
    pub state: String,
}

/// Sorts and forwards each mailbox in turn. `out` is Fastmail; without it nothing can be sent.
pub fn run(rules: &Rules, boxes: &mut [&mut dyn Mailbox], mut out: Option<&mut dyn Outbox>, log: &mut SentLog, memory: &mut Memory, opts: &Options) -> Report {
    if memory.rules != rules.fingerprint() {
        *memory = Memory {
            rules: rules.fingerprint(),
            ..Memory::default()
        };
    }
    let mut report = Report::default();
    // Content a dry run would send, so a duplicate shows in a dry run too.
    let mut would = HashSet::new();
    for mb in boxes.iter_mut() {
        let mut r = BoxReport {
            name: mb.name().to_string(),
            sorted: opts.sort,
            ..BoxReport::default()
        };
        if let Err(e) = sort(rules, &mut **mb, memory, opts.sort, &mut r) {
            r.errors.push(format!("{SORTING_STOPPED}{e}"));
        }
        let stop = forward(
            rules,
            &mut **mb,
            out.as_mut().map(|o| &mut **o as &mut dyn Outbox),
            log,
            &mut would,
            opts,
            &mut r,
        );
        report.mailboxes.push(r);
        if let Err(e) = stop {
            report.stopped = Some(e);
            break;
        }
    }
    report
}

fn sort(rules: &Rules, mb: &mut dyn Mailbox, memory: &mut Memory, apply: bool, r: &mut BoxReport) -> Result<(), String> {
    let inbox = mb.inbox()?;
    let pending = memory.pending.entry(mb.name().to_string()).or_default();
    if inbox.fresh {
        pending.clear();
    }
    for h in &inbox.headers {
        if let Some(folder) = rules.classify(&h.from, &h.name, &h.subject) {
            pending.entry(folder.to_string()).or_default().push(h.id.clone());
        }
    }
    r.left = inbox.total;
    // Counted batch by batch, so a move that breaks off reports and forgets only what was really moved.
    for (folder, ids) in pending.iter_mut() {
        let all = ids.len();
        let mut done = if apply { 0 } else { all };
        while done < all {
            let n = ids.len().min(BATCH);
            if let Err(e) = mb.move_to(folder, &ids[..n]) {
                count(r, folder, done);
                return Err(e);
            }
            ids.drain(..n);
            done += n;
        }
        count(r, folder, done);
    }
    if apply {
        pending.clear();
    }
    Ok(())
}

fn count(r: &mut BoxReport, folder: &str, n: usize) {
    if n > 0 {
        r.moved.insert(folder.to_string(), n);
        r.left = r.left.saturating_sub(n);
    }
}

fn forward(
    rules: &Rules,
    mb: &mut dyn Mailbox,
    out: Option<&mut dyn Outbox>,
    log: &mut SentLog,
    would: &mut HashSet<String>,
    opts: &Options,
    r: &mut BoxReport,
) -> Result<(), String> {
    let (Some(xolo), Some(cutoff)) = (rules.xolo(), rules.since()) else {
        return Ok(());
    };
    let mut mails = match mb.recent(cutoff.max(opts.now - LOOKBACK)) {
        Ok(m) => m,
        Err(e) => {
            r.errors.push(e);
            return Ok(());
        }
    };
    mails.sort_by_key(|h| h.received);
    let mut out = out;
    for h in mails {
        // Sender, subject and date first: only a vendor's invoice is worth downloading.
        if rules.decide(&h.from, &h.subject, h.marked, h.received, true, cutoff).is_none() {
            continue;
        }
        let content = match mb.content(&h.id) {
            Ok(c) => c,
            Err(e) => {
                r.errors.push(format!("{}: {e}", h.subject));
                continue;
            }
        };
        let Some(d) = rules.decide(&h.from, &h.subject, h.marked, h.received, !content.pdfs.is_empty(), cutoff) else {
            continue;
        };
        let date = rfc3339(h.received)[..10].to_string();
        let mut item = Forward {
            date: date.clone(),
            from: h.from.clone(),
            subject: h.subject.clone(),
            vendor: d.vendor.clone(),
            ..Forward::default()
        };
        let (pdfs, body): (Vec<&_>, _) = match d.how {
            How::Pdf => {
                let names: Vec<&str> = content.pdfs.iter().map(|p| p.name.as_str()).collect();
                let keep = invoice_pdfs(&names);
                (content.pdfs.iter().filter(|p| keep.contains(&p.name.as_str())).collect(), None)
            }
            How::Body => (Vec::new(), content.body.as_ref()),
        };
        item.parts = if d.how == How::Body {
            vec!["mail body".into()]
        } else {
            pdfs.iter().map(|p| p.name.clone()).collect()
        };
        if let Some(reason) = &d.hold {
            item.state = format!("held: {reason}");
            r.forwards.push(item);
            continue;
        }
        let hashes: Vec<String> = pdfs.iter().map(|p| &p.bytes).chain(body.map(|b| &b.bytes)).map(|b| sha256(b)).collect();
        if hashes.is_empty() {
            continue;
        }
        if hashes.iter().all(|x| log.contains(x) || would.contains(x)) {
            item.state = "already sent".into();
            r.forwards.push(item);
            if opts.forward {
                if let Err(e) = mb.mark(&h.id) {
                    r.errors
                        .push(tr!("Could not mark the duplicate {subject}: {error}", subject = h.subject, error = e));
                }
            }
            continue;
        }
        if !opts.forward {
            item.state = "would send".into();
            would.extend(hashes);
            r.forwards.push(item);
            continue;
        }
        let Some(sender) = out.as_deref_mut() else {
            r.errors.push(tr!("{subject}: Fastmail is not available to send it", subject = h.subject));
            continue;
        };
        let pdf_parts: Vec<_> = pdfs.into_iter().cloned().collect();
        if let Err(e) = sender.send(xolo, &d.vendor, &h, &pdf_parts, body) {
            item.state = "failed".into();
            r.forwards.push(item);
            r.errors.push(tr!(
                "Could not send “{subject}” from {sender} to Xolo: {error}",
                subject = h.subject,
                sender = h.from,
                error = e
            ));
            continue;
        }
        for x in &hashes {
            if let Err(e) = log.add(x, &d.vendor, &date, mb.name()) {
                r.errors.push(e);
            }
        }
        item.state = "sent".into();
        r.forwards.push(item);
        if let Err(e) = mb.mark(&h.id) {
            return Err(tr!(
                "Sent “{subject}” from {sender} ({date}) to Xolo but could not mark it in {mailbox}: {error}. Fumi stopped; the sent-log keeps it from going twice.",
                subject = h.subject,
                sender = h.from,
                date = date,
                mailbox = mb.name(),
                error = e
            ));
        }
    }
    Ok(())
}
