//! Tsugi's decisions, free of any UI: what a todo file says (`todo`), the board over a folder of them (`board`) and quick
//! notes (`flow` takes them from Flow Launcher, `draft` has Claude word them),
//! the todos of server problems (`servers`) and proposals from
//! mail (`mail`), the files that notes name (`links`), and the
//! experience that finished todos give (`quests`), and what a Claude session about one starts with (`session`).

pub mod board;
pub mod draft;
pub mod flow;
pub mod links;
pub mod mail;
pub mod quests;
pub mod servers;
pub mod session;
pub mod settings;
pub mod todo;
