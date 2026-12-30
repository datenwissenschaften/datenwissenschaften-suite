//! Tsugi's decisions, free of any UI: what a todo file says (`todo`), the board over a folder of them (`board`) and quick
//! notes (`flow` takes them from Flow Launcher, `draft` has Claude word them),
//! and the todos of server problems (`servers`).

pub mod board;
pub mod draft;
pub mod flow;
pub mod servers;
pub mod settings;
pub mod todo;
