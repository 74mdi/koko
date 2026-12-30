//! Koko client core: everything a client does except draw pixels.
//! Protocol, REST + WebSocket, auth, reconnect and resume, outbox, SQLite cache with FTS5,
//! unread and mention logic, and notification decisions. UIs call it and listen to `Event`s.
mod cache;
mod core;
pub mod markdown;
pub mod refusal;
pub mod update;
mod rest;

pub use crate::core::{mentions, Core, CoreError, Event, EventStream, MemberInfo, Recv, SessionInfo};
pub use refusal::Refusal;
pub use cache::OutboxItem;
pub use koko_protocol::{Attachment, ChannelInfo, Message, Role, ServerIcon, ServerInfo, State, ICON_FONTS};
