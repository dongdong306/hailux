//! Ratatui TUI (crossterm backend).
//!
//! - `app/` — the application state machine (see its module docs)
//! - `input.rs` — the input buffer with atomic elements (pastes, `@` mentions,
//!   image placeholders); `chat_widget.rs` — the chat area
//! - `history_cell/` — history rendering units by cell type (message / tool /
//!   task / todo / diff / ask-user)
//! - `ask_user.rs` — the question panel: takes over the input slot rather than
//!   opening a modal, so the history above stays scrollable
//! - `command.rs` — re-export facade over `agent::command_def`
//! - `terminal.rs` — terminal init/restore + panic hook
//! - the rest render panels: model picker, session picker, skills / stats /
//!   mcp / tasks viewers, setup, markdown, permission dialog, clipboard

pub mod app;
mod ask_user;
mod chat_widget;
mod clipboard;
mod command;
pub mod event;
mod history_cell;
mod input;
mod markdown;
mod mcp_viewer;
mod model_picker;
mod permission_dialog;
pub mod session_picker;
mod setup;
pub mod skills_viewer;
pub mod stats_viewer;
pub mod tasks_viewer;
pub mod terminal;

pub use app::App;
#[allow(unused_imports)]
pub use app::AppSharedState;
pub use event::AppEvent;
