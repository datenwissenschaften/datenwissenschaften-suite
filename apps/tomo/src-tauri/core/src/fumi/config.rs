//! Fumi's rules: the local `fumi.toml` (folders, Xolo vendors, accounts), compiled once per run. Nothing
//! personal is built in; without the file Fumi does nothing.

use regex::Regex;
use serde::Deserialize;
use suite_i18n::tr;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub fastmail: Account,
    #[serde(default)]
    pub icloud: Account,
    pub sorting: Sorting,
    pub xolo: Option<Xolo>,
}

/// Where a login lives: the Vaultwarden item it is loaded from, and for IMAP the server.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Account {
    #[serde(default)]
    pub vault_item: String,
    #[serde(default)]
    pub host: String,
    #[serde(default)]
    pub port: u16,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sorting {
    pub invoice_folder: String,
    pub invoice: String,
    pub not_invoice: String,
    /// Replies and forwards: subject rules never sort them.
    pub conversation: String,
    #[serde(default)]
    pub relay: Vec<Rule>,
    #[serde(default)]
    pub senders: Vec<Sender>,
    #[serde(default)]
    pub domains: Vec<Rule>,
    #[serde(default)]
    pub subjects: Vec<Rule>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub folder: String,
    #[serde(rename = "match")]
    pub patterns: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sender {
    pub folder: String,
    pub address: String,
    #[serde(default)]
    pub text: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Xolo {
    pub inbox: String,
    pub identity: String,
    /// `YYYY-MM-DD`, UTC: only mail received from then on is forwarded.
    pub since: String,
    #[serde(default = "keyword")]
    pub keyword: String,
    #[serde(default)]
    pub vendors: Vec<Vendor>,
}

fn keyword() -> String {
    "$xolo".into()
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vendor {
    pub name: String,
    /// Matches the full sender address.
    pub sender: String,
    /// Empty: the invoice rule.
    #[serde(default)]
    pub subject: String,
    /// The mail body is the invoice (sent as the body when there is no PDF).
    #[serde(default)]
    pub body: bool,
    /// Not empty: never forwarded, for this reason.
    #[serde(default)]
    pub hold: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Pdf,
    Body,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decision {
    pub vendor: String,
    pub how: How,
    /// Why this vendor is on hold; it is then never sent.
    pub hold: Option<String>,
}

struct CompiledVendor {
    name: String,
    sender: Regex,
    subject: Option<Regex>,
    body: bool,
    hold: String,
}

/// The compiled rules. `config` keeps the raw file for the accounts and the Xolo addresses.
pub struct Rules {
    pub config: Config,
    invoice: Regex,
    not_invoice: Regex,
    conversation: Regex,
    relay: Vec<(String, Regex)>,
    senders: Vec<(String, Regex, Regex)>,
    domains: Vec<(String, Regex)>,
    subjects: Vec<(String, Regex)>,
    vendors: Vec<CompiledVendor>,
    since: Option<i64>,
    fingerprint: u64,
}

fn re(pattern: &str, what: &str) -> Result<Regex, String> {
    Regex::new(pattern).map_err(|e| tr!("Fumi rules, {place}: {error}", place = what, error = e))
}

fn joined(rules: &[Rule], kind: &str, wrap: impl Fn(&str) -> String) -> Result<Vec<(String, Regex)>, String> {
    rules
        .iter()
        .map(|r| {
            Ok((
                r.folder.clone(),
                re(&wrap(&r.patterns.join("|")), &tr!("{kind} for {folder}", kind = kind, folder = r.folder))?,
            ))
        })
        .collect()
}

impl Rules {
    /// Parses and compiles `fumi.toml`; unknown keys and broken patterns are refused with where they are.
    pub fn from_toml(text: &str) -> Result<Rules, String> {
        let config: Config = toml::from_str(text).map_err(|e| tr!("Fumi rules: {error}", error = e.message()))?;
        let s = &config.sorting;
        let vendors = config.xolo.as_ref().map_or(Ok(Vec::new()), |x| {
            x.vendors
                .iter()
                .map(|v| {
                    Ok(CompiledVendor {
                        name: v.name.clone(),
                        sender: re(&v.sender, &tr!("Xolo vendor {name}", name = v.name))?,
                        subject: (!v.subject.is_empty())
                            .then(|| re(&v.subject, &tr!("Xolo vendor {name}", name = v.name)))
                            .transpose()?,
                        body: v.body,
                        hold: v.hold.trim().to_string(),
                    })
                })
                .collect::<Result<Vec<_>, String>>()
        })?;
        let since = config
            .xolo
            .as_ref()
            .map(|x| super::day(&x.since).ok_or(tr!("Fumi rules: xolo.since {date} is not YYYY-MM-DD", date = x.since)))
            .transpose()?;
        Ok(Rules {
            invoice: re(&s.invoice, "invoice")?,
            not_invoice: re(&s.not_invoice, "not_invoice")?,
            conversation: re(&s.conversation, "conversation")?,
            relay: joined(&s.relay, "relay", str::to_string)?,
            senders: s
                .senders
                .iter()
                .map(|r| {
                    Ok((
                        r.folder.clone(),
                        re(&r.address, &tr!("sender for {folder}", folder = r.folder))?,
                        re(&r.text, &tr!("sender for {folder}", folder = r.folder))?,
                    ))
                })
                .collect::<Result<_, String>>()?,
            // A domain pattern starts at a domain part: `ups\.com` matches mail.ups.com, not moqups.com.
            domains: joined(&s.domains, "domain", |p| format!("(?:^|[.-])(?:{p})"))?,
            subjects: joined(&s.subjects, "subject", str::to_string)?,
            vendors,
            since,
            fingerprint: {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                text.hash(&mut h);
                h.finish()
            },
            config,
        })
    }

    /// The folder for a mail, or `None` to leave it in the inbox. First match wins.
    pub fn classify(&self, address: &str, name: &str, subject: &str) -> Option<&str> {
        let address = address.to_lowercase();
        let subject = subject.to_lowercase();
        let text = format!("{} {subject}", name.to_lowercase());
        let domain = address.rsplit('@').next().unwrap_or_default();
        if self.invoice.is_match(&subject) && !self.not_invoice.is_match(&subject) {
            return Some(&self.config.sorting.invoice_folder);
        }
        if domain == "privaterelay.appleid.com" {
            return self.relay.iter().find(|(_, p)| p.is_match(&text)).map(|(f, _)| f.as_str());
        }
        if let Some((folder, ..)) = self.senders.iter().find(|(_, a, t)| a.is_match(&address) && t.is_match(&text)) {
            return Some(folder);
        }
        if let Some((folder, _)) = self.domains.iter().find(|(_, p)| p.is_match(domain)) {
            return Some(folder);
        }
        if self.conversation.is_match(&subject) {
            return None;
        }
        self.subjects.iter().find(|(_, p)| p.is_match(&subject)).map(|(f, _)| f.as_str())
    }

    /// Every folder the rules can sort into, the invoice folder first, each once.
    pub fn folders(&self) -> Vec<String> {
        let mut out = vec![self.config.sorting.invoice_folder.clone()];
        let named = self
            .relay
            .iter()
            .map(|(f, _)| f)
            .chain(self.senders.iter().map(|(f, ..)| f))
            .chain(self.domains.iter().map(|(f, _)| f));
        for f in named.chain(self.subjects.iter().map(|(f, _)| f)) {
            if !out.contains(f) {
                out.push(f.clone());
            }
        }
        out
    }

    /// Changes whenever the rules file does, so remembered classifications are dropped.
    pub fn fingerprint(&self) -> u64 {
        self.fingerprint
    }

    pub fn xolo(&self) -> Option<&Xolo> {
        self.config.xolo.as_ref()
    }

    /// The cutoff (`xolo.since`) as a Unix time.
    pub fn since(&self) -> Option<i64> {
        self.since
    }

    /// Whether to forward a mail to Xolo, and how. Nothing for mail already marked, received before
    /// `since`, with a `not_invoice` subject, from a sender off the list, or without the invoice it needs.
    pub fn decide(&self, address: &str, subject: &str, marked: bool, received: i64, has_pdf: bool, since: i64) -> Option<Decision> {
        let address = address.to_lowercase();
        let subject = subject.to_lowercase();
        if marked || received < since || self.not_invoice.is_match(&subject) {
            return None;
        }
        let v = self
            .vendors
            .iter()
            .find(|v| v.sender.is_match(&address) && v.subject.as_ref().unwrap_or(&self.invoice).is_match(&subject))?;
        let how = if has_pdf {
            How::Pdf
        } else if v.body {
            How::Body
        } else {
            return None;
        };
        Some(Decision {
            vendor: v.name.clone(),
            how,
            hold: (!v.hold.is_empty()).then(|| v.hold.clone()),
        })
    }
}

/// Stripe-style mails carry the invoice and a receipt for one payment; Xolo needs one. Several PDFs: only
/// those named invoice or Rechnung, or all when none is.
pub fn invoice_pdfs<'a>(names: &[&'a str]) -> Vec<&'a str> {
    let named: Vec<&str> = names
        .iter()
        .copied()
        .filter(|n| ["invoice", "rechnung"].iter().any(|w| n.to_lowercase().contains(w)))
        .collect();
    if named.is_empty() {
        names.to_vec()
    } else {
        named
    }
}
