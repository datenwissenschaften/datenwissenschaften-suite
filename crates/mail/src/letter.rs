//! One whole mail, taken apart for Tsugi's reader. Everything in it is the text of strangers.

use mail_parser::decoders::html::html_to_text;
use mail_parser::{Message, MessageParser, MimeHeaders, PartType};

#[derive(Clone, Debug, Default)]
pub struct Letter {
    /// The Message-ID; empty when the mail has none.
    pub id: String,
    /// The sender's address, lower case.
    pub from: String,
    pub name: String,
    pub subject: String,
    /// The text, or the page as text when there is none.
    pub text: String,
    /// Sent to many or by a machine: newsletters, lists, automatic answers.
    pub bulk: bool,
    /// Everything that can name someone: all headers, every text and page with what it quotes, mails inside the mail
    /// and the names of attachments. Only for checks on this computer.
    pub all: String,
}

impl Letter {
    pub fn parse(raw: &[u8]) -> Option<Letter> {
        let mail = MessageParser::default().parse(raw)?;
        let from = mail.from().and_then(|a| a.first());
        let header = |name: &str| mail.header_raw(name).unwrap_or_default().trim().to_lowercase();
        let automatic = !matches!(header("Auto-Submitted").as_str(), "" | "no");
        let many = ["bulk", "list", "junk"].contains(&header("Precedence").as_str());
        let mut all = String::new();
        everything(&mail, &mut all);
        Some(Letter {
            id: mail.message_id().unwrap_or_default().into(),
            from: from.and_then(|a| a.address()).unwrap_or_default().to_lowercase(),
            name: from.and_then(|a| a.name()).unwrap_or_default().into(),
            subject: mail.subject().unwrap_or_default().into(),
            text: mail.body_text(0).unwrap_or_default().into_owned(),
            bulk: automatic || many || !header("List-Unsubscribe").is_empty() || !header("List-Id").is_empty(),
            all,
        })
    }
}

fn everything(mail: &Message, all: &mut String) {
    let mut add = |text: &str| {
        all.push_str(text);
        all.push('\n');
    };
    // Names in headers are often encoded: the raw lines alone would hide them.
    for (_, line) in mail.headers_raw() {
        add(line);
    }
    add(mail.subject().unwrap_or_default());
    for list in [mail.from(), mail.sender(), mail.reply_to(), mail.to(), mail.cc(), mail.bcc()]
        .into_iter()
        .flatten()
    {
        for person in list.iter() {
            add(person.name().unwrap_or_default());
            add(person.address().unwrap_or_default());
        }
    }
    for part in &mail.parts {
        add(part.attachment_name().unwrap_or_default());
        match &part.body {
            PartType::Text(text) => add(text),
            PartType::Html(page) => {
                add(page);
                add(&html_to_text(page));
            }
            _ => {}
        }
    }
    for inner in mail.parts.iter().filter_map(|p| p.message()) {
        everything(inner, all);
    }
}
