//! The Fastmail side over JMAP (RFC 8620/8621): the inbox and folders, and the outbox that sends every
//! forward to Xolo (EmailSubmission), also for iCloud mail, whose parts are uploaded first.

use super::config::Xolo;
use super::run::{Content, Header, Inbox, Mailbox, Outbox, Part};
use super::{day, rfc3339, LOGIN_FAILED};
use serde_json::{json, Value};
use std::time::Duration;
use suite_i18n::tr;

pub const SESSION: &str = "https://api.fastmail.com/jmap/session";
const USING: [&str; 3] = ["urn:ietf:params:jmap:core", "urn:ietf:params:jmap:mail", "urn:ietf:params:jmap:submission"];
/// Ids per Email/get or Email/set, within Fastmail's limits.
const CHUNK: usize = 200;
/// Mail in these roles is never forwarded.
const SKIP_ROLES: [&str; 4] = ["drafts", "sent", "trash", "junk"];

#[derive(Clone, Debug)]
struct Folder {
    id: String,
    name: String,
    parent: Option<String>,
    role: Option<String>,
}

#[derive(Clone)]
pub struct Jmap {
    http: reqwest::blocking::Client,
    token: String,
    api: String,
    download: String,
    upload: String,
    account: String,
    /// The account's login name, from the session.
    pub username: String,
    keyword: String,
    folders: Vec<Folder>,
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

fn status(res: reqwest::blocking::Response) -> Result<reqwest::blocking::Response, String> {
    match res.status().as_u16() {
        200..=299 => Ok(res),
        401 | 403 => Err(LOGIN_FAILED.into()),
        s => Err(tr!("Fastmail answered {status}", status = s)),
    }
}

impl Jmap {
    /// Opens the session; a refused token is [`LOGIN_FAILED`].
    pub fn connect(session_url: &str, token: &str, keyword: &str) -> Result<Jmap, String> {
        let http = suite_claude::http(Some(Duration::from_secs(120)));
        let session: Value = status(http.get(session_url).bearer_auth(token).send().map_err(|e| format!("Fastmail: {e}"))?)?
            .json()
            .map_err(|e| tr!("Fastmail session: {error}", error = e))?;
        let s = |k: &str| session[k].as_str().unwrap_or_default().to_string();
        let account = session["primaryAccounts"]["urn:ietf:params:jmap:mail"]
            .as_str()
            .ok_or_else(|| tr!("Fastmail session: no mail account"))?
            .to_string();
        Ok(Jmap {
            http,
            token: token.to_string(),
            api: s("apiUrl"),
            download: s("downloadUrl"),
            upload: s("uploadUrl"),
            username: s("username"),
            account,
            keyword: keyword.to_string(),
            folders: Vec::new(),
        })
    }

    /// One method call; a method error is an error with its type.
    fn call(&self, method: &str, mut args: Value) -> Result<Value, String> {
        args["accountId"] = json!(self.account);
        let body = json!({"using": USING, "methodCalls": [[method, args, "0"]]});
        let res: Value = status(
            self.http
                .post(&self.api)
                .bearer_auth(&self.token)
                .json(&body)
                .send()
                .map_err(|e| format!("Fastmail: {e}"))?,
        )?
        .json()
        .map_err(|e| format!("Fastmail {method}: {e}"))?;
        let first = &res["methodResponses"][0];
        if first[0] == "error" {
            return Err(format!("Fastmail {method}: {}", first[1]["type"].as_str().unwrap_or("error")));
        }
        Ok(first[1].clone())
    }

    fn load_folders(&mut self) -> Result<(), String> {
        let list = self.call("Mailbox/get", json!({"properties": ["name", "parentId", "role"]}))?;
        let text = |v: &Value| v.as_str().map(str::to_string);
        self.folders = list["list"]
            .as_array()
            .map(|l| {
                l.iter()
                    .map(|b| Folder {
                        id: text(&b["id"]).unwrap_or_default(),
                        name: text(&b["name"]).unwrap_or_default(),
                        parent: text(&b["parentId"]),
                        role: text(&b["role"]),
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(())
    }

    fn path(&self, f: &Folder) -> String {
        match f.parent.as_ref().and_then(|p| self.folders.iter().find(|x| &x.id == p)) {
            Some(parent) => format!("{}/{}", self.path(parent), f.name),
            None => f.name.clone(),
        }
    }

    /// The folders a mail lies in.
    fn paths(&self, mail: &Value) -> String {
        let within = |f: &&Folder| mail["mailboxIds"].get(&f.id).is_some();
        self.folders.iter().filter(within).map(|f| self.path(f)).collect::<Vec<_>>().join(", ")
    }

    fn role(&self, role: &str) -> Result<String, String> {
        self.folders
            .iter()
            .find(|f| f.role.as_deref() == Some(role))
            .map(|f| f.id.clone())
            .ok_or(tr!("Fastmail has no {role} folder", role = role))
    }

    /// The id of a folder path like `Work/Jobs`, created with its parents if missing.
    fn ensure(&mut self, folder: &str) -> Result<String, String> {
        if self.folders.is_empty() {
            self.load_folders()?;
        }
        let mut parent: Option<String> = None;
        let parts: Vec<&str> = folder.split('/').collect();
        for depth in 1..=parts.len() {
            let sub = parts[..depth].join("/");
            let found = self.folders.iter().find(|f| self.path(f) == sub).map(|f| f.id.clone());
            let id = match found {
                Some(id) => id,
                None => {
                    let created = self.call("Mailbox/set", json!({"create": {"n": {"name": parts[depth - 1], "parentId": parent}}}))?;
                    let id = created["created"]["n"]["id"]
                        .as_str()
                        .ok_or(tr!("Fastmail did not create the folder {folder}", folder = sub))?
                        .to_string();
                    self.folders.push(Folder {
                        id: id.clone(),
                        name: parts[depth - 1].into(),
                        parent: parent.clone(),
                        role: None,
                    });
                    id
                }
            };
            parent = Some(id);
        }
        parent.ok_or(tr!("an empty folder name"))
    }

    fn query(&self, filter: Value) -> Result<Vec<String>, String> {
        let mut ids = Vec::new();
        loop {
            let found = self.call("Email/query", json!({"filter": filter, "position": ids.len(), "limit": 500}))?;
            let page: Vec<String> = found["ids"]
                .as_array()
                .map(|a| a.iter().filter_map(|i| i.as_str().map(str::to_string)).collect())
                .unwrap_or_default();
            if page.is_empty() {
                return Ok(ids);
            }
            ids.extend(page);
        }
    }

    fn get(&self, ids: &[String], properties: &[&str]) -> Result<Vec<Value>, String> {
        let mut out = Vec::new();
        for chunk in ids.chunks(CHUNK) {
            let got = self.call(
                "Email/get",
                json!({"ids": chunk, "properties": properties, "bodyProperties": ["blobId", "type", "name", "charset"]}),
            )?;
            out.extend(got["list"].as_array().cloned().unwrap_or_default());
        }
        Ok(out)
    }

    fn header(&self, e: &Value) -> Header {
        let from = &e["from"][0];
        Header {
            id: e["id"].as_str().unwrap_or_default().into(),
            from: from["email"].as_str().unwrap_or_default().to_lowercase(),
            name: from["name"].as_str().unwrap_or_default().into(),
            subject: e["subject"].as_str().unwrap_or_default().into(),
            received: e["receivedAt"].as_str().and_then(day).unwrap_or(0),
            folder: String::new(),
            marked: e["keywords"][&self.keyword].as_bool().unwrap_or(false),
        }
    }

    fn fetch_blob(&self, part: &Value) -> Result<Vec<u8>, String> {
        let s = |k: &str| part[k].as_str().unwrap_or_default();
        let url = self
            .download
            .replace("{accountId}", &encode(&self.account))
            .replace("{blobId}", &encode(s("blobId")))
            .replace("{name}", &encode(if s("name").is_empty() { "part" } else { s("name") }))
            .replace("{type}", &encode(if s("type").is_empty() { "application/octet-stream" } else { s("type") }));
        let res = status(
            self.http
                .get(url)
                .bearer_auth(&self.token)
                .send()
                .map_err(|e| tr!("Fastmail download: {error}", error = e))?,
        )?;
        res.bytes().map(|b| b.to_vec()).map_err(|e| tr!("Fastmail download: {error}", error = e))
    }

    fn put_blob(&self, part: &Part) -> Result<String, String> {
        let url = self.upload.replace("{accountId}", &encode(&self.account));
        let res = status(
            self.http
                .post(url)
                .bearer_auth(&self.token)
                .header("Content-Type", &part.mime)
                .body(part.bytes.clone())
                .send()
                .map_err(|e| tr!("Fastmail upload: {error}", error = e))?,
        )?;
        let v: Value = res.json().map_err(|e| tr!("Fastmail upload: {error}", error = e))?;
        v["blobId"].as_str().map(str::to_string).ok_or(tr!("Fastmail upload: no blobId"))
    }
}

impl Mailbox for Jmap {
    fn name(&self) -> &str {
        "Fastmail"
    }

    fn inbox(&mut self) -> Result<Inbox, String> {
        self.load_folders()?;
        let ids = self.query(json!({"inMailbox": self.role("inbox")?}))?;
        let headers = self.get(&ids, &["from", "subject"])?.iter().map(|e| self.header(e)).collect();
        Ok(Inbox {
            headers,
            total: ids.len(),
            fresh: true,
        })
    }

    fn move_to(&mut self, folder: &str, ids: &[String]) -> Result<(), String> {
        let target = self.ensure(folder)?;
        for chunk in ids.chunks(CHUNK) {
            let update: serde_json::Map<String, Value> = chunk.iter().map(|id| (id.clone(), json!({"mailboxIds": {target.clone(): true}}))).collect();
            let res = self.call("Email/set", json!({"update": update}))?;
            if let Some(failed) = res["notUpdated"].as_object().filter(|m| !m.is_empty()) {
                return Err(tr!("Fastmail did not move {count} mails to {folder}", count = failed.len(), folder = folder));
            }
        }
        Ok(())
    }

    fn recent(&mut self, since: i64) -> Result<Vec<Header>, String> {
        self.load_folders()?;
        let skip: Vec<&str> = self
            .folders
            .iter()
            .filter(|f| f.role.as_deref().is_some_and(|r| SKIP_ROLES.contains(&r)))
            .map(|f| f.id.as_str())
            .collect();
        let ids = self.query(json!({"after": rfc3339(since), "notKeyword": self.keyword}))?;
        Ok(self
            .get(&ids, &["from", "subject", "receivedAt", "keywords", "mailboxIds"])?
            .iter()
            .filter(|e| !e["mailboxIds"].as_object().is_some_and(|m| m.keys().any(|k| skip.contains(&k.as_str()))))
            .map(|e| Header {
                folder: self.paths(e),
                ..self.header(e)
            })
            .filter(|h| h.received >= since && !h.marked)
            .collect())
    }

    fn content(&mut self, id: &str) -> Result<Content, String> {
        let e = self
            .get(&[id.to_string()], &["attachments", "htmlBody", "textBody"])?
            .into_iter()
            .next()
            .ok_or(format!("{id}: gone"))?;
        let mut pdfs = Vec::new();
        for a in e["attachments"].as_array().into_iter().flatten() {
            let name = a["name"].as_str().unwrap_or_default();
            // A PDF can come as application/octet-stream with a .pdf name; it is sent as application/pdf.
            if a["type"] == "application/pdf" || name.to_lowercase().ends_with(".pdf") {
                pdfs.push(Part {
                    name: if name.is_empty() { "invoice.pdf".into() } else { name.into() },
                    mime: "application/pdf".into(),
                    charset: None,
                    bytes: self.fetch_blob(a)?,
                });
            }
        }
        let part = e["htmlBody"]
            .as_array()
            .and_then(|b| b.iter().find(|p| p["type"] == "text/html"))
            .or_else(|| e["textBody"].as_array().and_then(|b| b.first()));
        let body = match part {
            Some(p) => Some(Part {
                name: String::new(),
                mime: p["type"].as_str().unwrap_or("text/plain").into(),
                charset: p["charset"].as_str().map(str::to_string),
                bytes: self.fetch_blob(p)?,
            }),
            None => None,
        };
        Ok(Content { pdfs, body })
    }

    fn raw(&mut self, id: &str) -> Result<Vec<u8>, String> {
        let mail = self.get(&[id.to_string()], &["blobId"])?;
        self.fetch_blob(mail.first().ok_or(format!("{id}: gone"))?)
    }

    fn mark(&mut self, id: &str) -> Result<(), String> {
        let res = self.call("Email/set", json!({"update": {id: {format!("keywords/{}", self.keyword): true}}}))?;
        if res["updated"].as_object().is_some_and(|u| u.contains_key(id)) {
            Ok(())
        } else {
            Err(tr!("Fastmail did not set {keyword}", keyword = self.keyword))
        }
    }
}

impl Outbox for Jmap {
    fn send(&mut self, xolo: &Xolo, vendor: &str, original: &Header, pdfs: &[Part], body: Option<&Part>) -> Result<(), String> {
        let identities = self.call("Identity/get", json!({}))?;
        let identity = identities["list"]
            .as_array()
            .and_then(|l| l.iter().find(|i| i["email"].as_str().is_some_and(|e| e.eq_ignore_ascii_case(&xolo.identity))))
            .cloned()
            .ok_or(tr!("No Fastmail identity {address}", address = xolo.identity))?;
        if self.folders.is_empty() {
            self.load_folders()?;
        }
        let (drafts, sent) = (self.role("drafts")?, self.role("sent")?);
        let mut draft = json!({
            "mailboxIds": {drafts.clone(): true},
            "keywords": {"$draft": true, "$seen": true},
            "from": [{"name": identity["name"].as_str().unwrap_or_default(), "email": xolo.identity}],
            "to": [{"email": xolo.inbox}],
            "subject": format!("Invoice from {vendor}"),
        });
        match body {
            Some(b) if pdfs.is_empty() => {
                let key = if b.mime == "text/html" { "htmlBody" } else { "textBody" };
                draft[key] = json!([{"blobId": self.put_blob(b)?, "type": b.mime, "charset": b.charset}]);
            }
            _ => {
                let note = format!("{}\nFrom {}, received {}.", original.subject, original.from, &rfc3339(original.received)[..10]);
                let attachments = pdfs
                    .iter()
                    .map(|p| Ok(json!({"blobId": self.put_blob(p)?, "type": "application/pdf", "disposition": "attachment", "name": p.name})))
                    .collect::<Result<Vec<_>, String>>()?;
                draft["textBody"] = json!([{"partId": "t", "type": "text/plain"}]);
                draft["bodyValues"] = json!({"t": {"value": note}});
                draft["attachments"] = json!(attachments);
            }
        }
        let created = self.call("Email/set", json!({"create": {"x": draft}}))?;
        let email = created["created"]["x"]["id"]
            .as_str()
            .ok_or(tr!("Could not create the forward: {error}", error = created["notCreated"]))?
            .to_string();
        let submitted = self.call(
            "EmailSubmission/set",
            json!({
                "create": {"s": {"identityId": identity["id"], "emailId": email}},
                "onSuccessUpdateEmail": {"#s": {format!("mailboxIds/{drafts}"): null, format!("mailboxIds/{sent}"): true, "keywords/$draft": null}},
            }),
        )?;
        if submitted["created"]["s"].is_null() {
            return Err(tr!("Could not send the forward: {error}", error = submitted["notCreated"]));
        }
        Ok(())
    }
}
