//! Jaimi's core: no UI and no OS calls.
//!
//! - [`intent`]: the local command parser (Thai and English)
//! - [`facts`]: what the user says about themselves in passing, and questions about it
//! - [`schedule`]: timers, reminders and notes the user asked for

pub mod facts;
pub mod intent;
pub mod lists;
pub mod schedule;

pub use intent::{Cancel, DayRef, Intent, List, Media, Repeat, When, parse};
pub use lists::Lists;
pub use schedule::{Alarm, Notes, Now, Schedule};
