//! Core LLM interaction layer, shared by the TUI and the Web backend.
//!
//! - `agent/` — the agent core (see its module docs): `Agent`, the streaming
//!   loop, tool dispatch with permission evaluation, message construction
//! - `models.rs` — DeepSeek-compatible request/message types on top of
//!   async-openai (`reasoning_content`, BYOT streaming); the context is a
//!   `Vec<SharedMessage>` (Arc per message, so list clones are pointer copies)
//! - `tools/` — the `Tool` trait, `ToolRegistry` (OpenAI function-calling
//!   schema) and one module per tool
//! - `event.rs` — the `CoreEvent` contract from the agent to its consumers
//! - `skill.rs` — SKILL.md discovery (progressive loading: summaries in the
//!   system prompt, the body via the `skill` tool) and `@skill:` mentions
//! - `subagent/` — delegated tasks in isolated sessions
//! - `command_def.rs` — the slash-command table and prompt expansion
//! - `agents_md.rs` — AGENTS.md discovery for the system prompt
//! - `media.rs` — image attachments as data URLs
//! - `retry.rs` — transient-error retry around one LLM request
//! - `utils.rs` — mtime comparison and the shared frontmatter parser
//!
//! `Agent` values are built by `lib.rs::build_agent_base` (or the subagent
//! runner): tool registration, skill registration and `set_skill_names` belong
//! in the builders, nowhere else.

/// Directory names always excluded when walking directories (not relying on the .gitignore mechanism)
pub const IGNORED_DIRS: &[&str] = &[".git"];

#[allow(clippy::module_inception)]
mod agent;
pub mod agents_md;
pub mod command_def;
pub mod event;
pub mod media;
pub mod models;
pub mod retry;
pub mod skill;
pub mod subagent;
mod tools;
mod utils;

pub use agent::Agent;
pub use agent::{CompactionSplit, build_user_message, context_summary_message};
pub use command_def::{
    CommandRegistry, INIT_PLAN_MODE_MESSAGE, PromptExpansion, parse_slash_input,
};
pub use event::{CoreEvent, CoreEventRx, CoreEventTx, create_core_event_channel};
pub use media::Attachment;
pub use models::ReasoningEffort;
pub use skill::SkillTool;
#[allow(unused_imports)]
pub use subagent::{SubagentConfig, TaskTool};
#[cfg(windows)]
pub use tools::prewarm_shell_description;
pub use tools::{
    EditTool, GlobTool, GrepTool, QuestionTool, ReadTool, ShellTool, TodoWriteTool, Tool,
    ToolExecuteError, WebFetchTool, WriteTool,
};
