//! Signing the built PDF with the owner's signing service: where the signed copy goes, the
//! request body the service takes, and what Sumi says when the service refuses.

use crate::access::{is_inside, normalize};
use std::path::{Path, PathBuf};
use suite_i18n::tr;

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum SignError {
    #[error("{}", tr!("Path outside the open folder: {path}", path = .0.display()))]
    Outside(PathBuf),
    #[error("{}", tr!("Only a PDF can be signed: {path}", path = .0.display()))]
    NotPdf(PathBuf),
}

/// The signed copy of `pdf`: a `signed` folder beside the PDF's folder
/// (`_build/output/x.pdf` → `_build/signed/x.pdf`), or in the project root for a PDF that lies there.
/// Only PDFs inside the open project are signed.
pub fn signed_path(root: &Path, pdf: &Path) -> Result<PathBuf, SignError> {
    let (root, pdf) = (normalize(root), normalize(pdf));
    if !is_inside(&root, &pdf) {
        return Err(SignError::Outside(pdf));
    }
    let is_pdf = pdf.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
    let (Some(name), Some(dir), true) = (pdf.file_name(), pdf.parent(), is_pdf) else {
        return Err(SignError::NotPdf(pdf));
    };
    let base = if dir == root { dir } else { dir.parent().unwrap_or(dir) };
    Ok(base.join("signed").join(name))
}

/// A multipart/form-data body with the PDF as the field `file`, as the service's `/api/sign` takes it.
pub fn form(boundary: &str, file_name: &str, pdf: &[u8]) -> Vec<u8> {
    let name = file_name.replace(['"', '\r', '\n'], "_");
    let head = format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: application/pdf\r\n\r\n");
    [head.as_bytes(), pdf, format!("\r\n--{boundary}--\r\n").as_bytes()].concat()
}

/// What Sumi shows when the service doesn't answer with a signed PDF: its reason (`{"detail": …}`)
/// where it gives one, a hint to the token for 401.
pub fn refusal(status: u16, body: &str) -> String {
    if status == 401 {
        return tr!("Not signed: the signing service refused the token (Settings → Signing).");
    }
    let detail = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| v.get("detail").and_then(|d| d.as_str()).map(str::to_owned));
    match detail {
        Some(reason) => tr!("Not signed: {reason}", reason = reason),
        None => tr!("Not signed: the signing service answered {status}.", status = status),
    }
}
