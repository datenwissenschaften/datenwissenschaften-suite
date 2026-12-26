//! Text per page from a PDF's text layer, with OCR for pages that have none, and a document date
//! guessed from the file name or the text.

use lopdf::Document;
use regex::Regex;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// Reads the text in an image (the bytes of a JPEG or JPEG 2000 file).
pub trait Ocr: Sync {
    fn read(&self, image: &[u8], ext: &str) -> Option<String>;
}

pub struct Extracted {
    pub title: Option<String>,
    pub pages: Vec<String>,
    /// Pages whose text came from OCR.
    pub ocr_pages: usize,
}

pub enum Outcome {
    Read(Extracted),
    /// Needs a password: never indexed.
    Encrypted,
    Failed(String),
}

pub fn extract(path: &Path, ocr: Option<&dyn Ocr>) -> Outcome {
    // lopdf panics on some malformed files; one bad PDF must not end the scan.
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| read(path, ocr))) {
        Ok(outcome) => outcome,
        Err(_) => Outcome::Failed("the PDF reader crashed on this file".into()),
    }
}

fn read(path: &Path, ocr: Option<&dyn Ocr>) -> Outcome {
    let doc = match Document::load(path) {
        Ok(doc) => doc,
        Err(lopdf::Error::InvalidPassword) => return Outcome::Encrypted,
        Err(e) => return Outcome::Failed(e.to_string()),
    };
    // lopdf opens an owner-password-only PDF with the empty password; one that stays encrypted needs a password.
    if doc.is_encrypted() {
        return Outcome::Encrypted;
    }
    let mut ocr_pages = 0;
    let pages = doc
        .get_pages()
        .into_iter()
        .map(|(number, id)| {
            let text = clean(&doc.extract_text(&[number]).unwrap_or_default());
            if !text.is_empty() {
                return text;
            }
            match ocr.and_then(|o| page_image(&doc, id).and_then(|(bytes, ext)| o.read(&bytes, ext))) {
                Some(t) if !clean(&t).is_empty() => {
                    ocr_pages += 1;
                    clean(&t)
                }
                _ => String::new(),
            }
        })
        .collect();
    let title = doc
        .trailer
        .get(b"Info")
        .and_then(|o| o.as_reference())
        .and_then(|id| doc.get_dictionary(id))
        .and_then(|info| info.get(b"Title"))
        .ok()
        .and_then(|t| lopdf::decode_text_string(t).ok())
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty());
    Outcome::Read(Extracted { title, pages, ocr_pages })
}

fn clean(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The page's largest image, if it is one Tesseract reads as it is.
// shortcut: JPEG and JPEG 2000 only (most scanner and phone scans); Flate, CCITT and JBIG2 scans stay
// unread, upgrade by decoding them to PNG/TIFF with the `image` crate when such scans turn up.
fn page_image(doc: &Document, page: lopdf::ObjectId) -> Option<(Vec<u8>, &'static str)> {
    let images = doc.get_page_images(page).ok()?;
    let img = images.iter().max_by_key(|i| i.width * i.height)?;
    let ext = match img.filters.as_deref()?.last()?.as_str() {
        "DCTDecode" => "jpg",
        "JPXDecode" => "jp2",
        _ => return None,
    };
    Some((img.content.to_vec(), ext))
}

/// Tesseract (English), found on the PATH or in its default install folder.
pub struct Tesseract {
    exe: PathBuf,
}

impl Tesseract {
    pub fn find() -> Option<Tesseract> {
        let on_path = std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).map(|d| d.join("tesseract.exe")).collect::<Vec<_>>())
            .unwrap_or_default();
        let installed = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
            .iter()
            .filter_map(std::env::var_os)
            .flat_map(|d| {
                [
                    PathBuf::from(&d).join(r"Tesseract-OCR\tesseract.exe"),
                    PathBuf::from(d).join(r"Programs\Tesseract-OCR\tesseract.exe"),
                ]
            });
        on_path.into_iter().chain(installed).find(|p| p.is_file()).map(|exe| Tesseract { exe })
    }
}

impl Ocr for Tesseract {
    fn read(&self, image: &[u8], ext: &str) -> Option<String> {
        let file = std::env::temp_dir().join(format!("tomo-ocr-{}-{:?}.{ext}", std::process::id(), std::thread::current().id()));
        std::fs::write(&file, image).ok()?;
        let mut cmd = std::process::Command::new(&self.exe);
        cmd.arg(&file).args(["stdout", "-l", "eng", "--psm", "3"]);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let out = cmd.output();
        let _ = std::fs::remove_file(&file);
        out.ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
    }
}

static ISO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b((?:19|20)\d\d)[-_. ]?(0[1-9]|1[0-2])[-_. ]?(0[1-9]|[12]\d|3[01])\b").expect("valid"));
static YEAR_MONTH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b((?:19|20)\d\d)[-_.](0[1-9]|1[0-2])\b").expect("valid"));
static DOTTED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(0?[1-9]|[12]\d|3[01])\.(0?[1-9]|1[0-2])\.((?:19|20)\d\d)\b").expect("valid"));
static WORDS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(0?[1-9]|[12]\d|3[01])\.? (jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]* ((?:19|20)\d\d)\b").expect("valid"));
const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];

/// `YYYY-MM-DD` from the file name (`2025-03-14 …`, `20250314`, `2025-03`), else the first date in
/// the text (`2025-03-14`, `14.03.2025`, `14 March 2025`).
pub fn guess_date(file_name: &str, text: &str) -> Option<String> {
    let iso = |re: &Regex, s: &str| re.captures(s).map(|c| format!("{}-{}-{}", &c[1], &c[2], &c[3]));
    let dotted = |s: &str| DOTTED.captures(s).map(|c| format!("{}-{:0>2}-{:0>2}", &c[3], &c[2], &c[1]));
    let words = |s: &str| {
        WORDS.captures(s).and_then(|c| {
            let m = MONTHS.iter().position(|m| c[2].eq_ignore_ascii_case(m))? + 1;
            Some(format!("{}-{m:02}-{:0>2}", &c[3], &c[1]))
        })
    };
    iso(&ISO, file_name)
        .or_else(|| YEAR_MONTH.captures(file_name).map(|c| format!("{}-{}-01", &c[1], &c[2])))
        .or_else(|| dotted(file_name))
        .or_else(|| {
            // The first date in the text, whichever form it has.
            [
                iso(&ISO, text).map(|d| (ISO.find(text).map_or(0, |m| m.start()), d)),
                dotted(text).map(|d| (DOTTED.find(text).map_or(0, |m| m.start()), d)),
                words(text).map(|d| (WORDS.find(text).map_or(0, |m| m.start()), d)),
            ]
            .into_iter()
            .flatten()
            .min_by_key(|(at, _)| *at)
            .map(|(_, d)| d)
        })
}
