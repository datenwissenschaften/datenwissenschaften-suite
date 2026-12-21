//! Shizuka (静か, "quiet"): the adaptive fan and power manager, ported from `brain.py` and `engine.py`.
//!
//! `score = demand(CPU load) + tolerance(context)` picks a tier; the governor switches with delays;
//! feedback and manual overrides teach the model how much noise is fine where.

pub mod asking;
pub mod audio;
pub mod context;
pub mod control;
pub mod disk;
pub mod governor;
pub mod learning;
pub mod mode;
pub mod model;
pub mod settings;
pub mod tier;
