//! Subagent system: delegated tasks run in isolated sessions.
//!
//! - `discovery.rs` — subagent `AGENTS.md` frontmatter (`name`, `description`,
//!   `tools`, `skills`, `mcp`, `model`) + directory scan; the builtin `general`
//!   subagent always exists
//! - `task_tool.rs` — spec parsing and the `task` tool
//! - `runner.rs` — builds the subagent's `Agent` and runs it in a child
//!   session (`task_id` resumes an earlier one)
//!
//! Isolation: own event channel — only the final text returns to the main
//! agent, tool-call progress is forwarded to the main UI (truncated);
//! `question` and `task` are never registered for subagents; tools, skills and
//! MCP servers are filtered by the frontmatter.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

mod discovery;
mod runner;
mod task_tool;

#[cfg(test)]
mod tests;

pub use discovery::{builtin_general_subagent, discover_subagents, format_available_subagents};
pub use task_tool::TaskTool;

/// A discovered subagent configuration
#[derive(Debug, Clone)]
pub struct SubagentConfig {
    pub name: String,
    pub description: String,
    pub system_prompt: String,
    /// None = all builtin tools (except task and question); Some = only the whitelisted tools
    pub allowed_tools: Option<Vec<String>>,
    /// None = no skills loaded; Some = only the named skills are loaded
    pub allowed_skills: Option<Vec<String>>,
    /// None = no MCP tools loaded; Some = only tools of the named MCP servers
    pub allowed_mcp_servers: Option<Vec<String>>,
    pub model: Option<String>,
    #[allow(dead_code)]
    pub source_path: PathBuf,
}

/// Process-wide config handle, cloned into every subagent task (model
/// resolution reads it at build time)
pub type SharedConfig = Arc<Mutex<crate::config::Config>>;

/// Parses input of the form "@subagent: name work_content"
pub fn parse_subagent_input(input: &str) -> Option<(String, String)> {
    let trimmed = input.trim();
    let rest = trimmed.strip_prefix("@subagent:")?.trim_start();
    let (name, prompt) = rest.split_once(char::is_whitespace)?;
    let name = name.trim();
    let prompt = prompt.trim();
    if name.is_empty() || prompt.is_empty() {
        return None;
    }
    Some((name.to_string(), prompt.to_string()))
}
