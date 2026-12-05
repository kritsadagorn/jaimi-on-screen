//! Jaimi's core: no UI and no OS calls.
//!
//! - [`intent`]: the local command parser (Thai and English)
//! - [`schedule`]: timers, reminders and notes the user asked for

pub mod intent;
pub mod schedule;

pub use intent::{Intent, When, parse};
pub use schedule::{Alarm, Notes, Now, Schedule};
