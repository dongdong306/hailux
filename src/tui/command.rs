//! TUI facade over the shared command table (`agent::command_def`): the UI
//! command list, the UI-first match precedence and the display helpers live
//! next to `CommandRegistry` so the Web backend lists and matches the same
//! commands. Behavior tests live with the implementation.

pub use crate::agent::command_def::{
    Command, CommandEntry, MatchedCommand, build_all_entries, filter_completions, match_command,
};
