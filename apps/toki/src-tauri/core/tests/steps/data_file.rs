use super::W;
use cucumber::{given, then, when};
use std::fs;
use toki_core::Store;

#[given(expr = "there is no file {string}")]
fn no_file(w: &mut W, rel: String) {
    assert!(!w.path(&rel).exists());
}

#[given(expr = "Toki opened the data file {string}")]
#[when(expr = "Toki opens the data file {string}")]
#[when(expr = "Toki opens the data file {string} again")]
fn open(w: &mut W, rel: String) {
    w.store = None; // closes the previous connection first
    let opened = Store::open(&w.path(&rel));
    w.store = w.attempt(opened);
}

#[then(expr = "{string} exists")]
fn exists(w: &mut W, rel: String) {
    assert!(w.path(&rel).is_file(), "{rel} is missing");
}

#[then(expr = "the data file has format version {int}")]
fn format_version(w: &mut W, version: i64) {
    assert_eq!(w.store().schema_version().unwrap(), version);
}

#[then(expr = "the data file uses journal mode {string}")]
fn journal(w: &mut W, mode: String) {
    assert_eq!(w.store().journal_mode().unwrap(), mode);
}

#[given(expr = "a data file {string} with format version {int}")]
fn versioned_file(w: &mut W, rel: String, version: i64) {
    let conn = rusqlite::Connection::open(w.path(&rel)).unwrap();
    conn.pragma_update(None, "user_version", version).unwrap();
}

#[given(expr = "an SQLite file {string} with a table {string}")]
fn foreign_file(w: &mut W, rel: String, table: String) {
    let conn = rusqlite::Connection::open(w.path(&rel)).unwrap();
    conn.execute_batch(&format!("CREATE TABLE {table} (x)")).unwrap();
}

#[given(expr = "a text file {string}")]
fn text_file(w: &mut W, rel: String) {
    let path = w.path(&rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "these are notes, not a database").unwrap();
}

#[then(expr = "opening fails with a message that mentions {string}")]
#[then(expr = "moving fails with a message that mentions {string}")]
fn fails(w: &mut W, needle: String) {
    assert!(w.failure().contains(&needle), "{}", w.failure());
}

#[when(expr = "the data file is moved to {string}")]
fn moved(w: &mut W, rel: String) {
    let target = w.path(&rel);
    let copied = w.store().copy_to(&target);
    w.attempt(copied);
}
