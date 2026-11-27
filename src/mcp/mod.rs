//! MCP client (`rmcp`): `config.rs` reads `~/.hailux/mcp.toml` (stdio and
//! http transports; writes a commented sample on first run), `client.rs`
//! connects in the background and registers the servers' tools.
//! `SharedMcpBackends` is shared with the subagent `task` tool so subagents
//! can be granted a filtered subset of servers.

pub mod client;
pub mod config;

pub use client::{
    McpConnection, McpServerStatus, McpTool, McpToolBackend, SharedMcpBackends,
    connect_mcp_servers, create_placeholder_statuses,
};
