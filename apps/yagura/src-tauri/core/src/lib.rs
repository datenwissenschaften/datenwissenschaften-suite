//! Yagura's decisions without a window: read the evidence folder (never write to it), say how old everything is,
//! what needs attention and what is in the certification scope. The folder's contract is in
//! `docs/yagura-implementation-plan.md`. Everything in the folder is untrusted data.

pub mod alerts;
pub mod contract;
pub mod folder;
pub mod handbook;
pub mod iso;
pub mod names;
pub mod proof;
pub mod settings;
pub mod translate;
pub mod view;

/// The address to open for a link found in evidence: https only, without a user name that could disguise the host.
pub fn link(text: &str) -> Result<String, String> {
    let url = url::Url::parse(text).map_err(|_| suite_i18n::tr!("not a link"))?;
    if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() {
        return Err(suite_i18n::tr!("only https links are opened"));
    }
    Ok(url.into())
}
