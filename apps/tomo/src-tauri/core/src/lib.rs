//! Tomo's decisions (Fumi: mail rules and protocols too; Hako: the clipboard history), free of any window and of the Windows API, so the acceptance suite
//! (`tests/features`) exercises them directly. The app crate reads the sensors and applies the results.

pub mod fumi;
pub mod hako;
pub mod ichi;
pub mod kanade;
pub mod panel;
pub mod saga;
pub mod settings;
pub mod shizuka;
pub mod update;
pub mod utf8;
