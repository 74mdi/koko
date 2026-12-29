//! The few things that differ between Windows, macOS and Linux: where config lives, starting with the
//! computer, desktop notifications, and the offset between UTC and the machine's own clock. Dependencies are kept
//! to the two the OS calls need and nothing else.

pub mod autostart;
pub mod notify;
pub mod open;
pub mod paths;
pub mod time;
