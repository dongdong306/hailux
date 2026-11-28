use color_eyre::Result;

use super::{App, AppState, Message};
use crate::storage::MessageRole;
use crate::tui::event::TaskStatus;

impl App {
    pub(super) async fn load_session_messages(&mut self) -> Result<()> {
        let Some(session_id) = &self.current_session_id else {
            return Ok(());
        };

        let compact_summary = self.storage.get_compact_summary(session_id).await?;
        if let Err(e) = self.storage.repair_orphaned_tool_calls(session_id).await {
            eprintln!("[warn] repair_orphaned_tool_calls: {e}");
        }
        let stored = self.storage.load_messages(session_id).await?;
        // In-memory filter: a second query would re-parse the base64
        // attachment fields
        let active_stored: Vec<&crate::storage::StoredMessage> =
            stored.iter().filter(|m| !m.compacted).collect();

        // Restore the plan-context flag from the last active user row (same
        // rule as ChatSession::switch_session): drives the exit reminder on
        // the first message after resuming a plan-mode turn in chat mode.
        // Active rows only — compacted rows left the context, so their
        // reminders need no countermand (see stored_plan_mode).
        let plan_context = active_stored
            .iter()
            .rev()
            .find(|m| m.role == MessageRole::User)
            .map(|m| crate::storage::stored_plan_mode(m))
            .unwrap_or(false);

        let mut chat_messages = Vec::new();
        let mut display_messages = Vec::new();

        let mut tool_results: std::collections::HashMap<String, (String, Option<String>)> =
            std::collections::HashMap::new();
        for msg in &stored {
            if msg.role == MessageRole::Tool
                && let Some(id) = msg.tool_call_id.as_deref()
            {
                tool_results
                    .entry(id.to_string())
                    .or_insert((msg.content.clone(), msg.runtime_meta.clone()));
            }
        }

        let mut compact_marker_inserted = false;
        for (idx, msg) in stored.iter().enumerate() {
            if !compact_marker_inserted
                && compact_summary.is_some()
                && idx > 0
                && stored[idx - 1].compacted
                && !msg.compacted
            {
                display_messages.push(Message::CompactMarker {
                    compacted_count: idx,
                    kept_count: None,
                    total_ms: None,
                });
                compact_marker_inserted = true;
            }

            match msg.role {
                MessageRole::User => {
                    // Agent-layer synthesized tool images carry
                    // {"format":"tool-attachment"}: never render them (the
                    // TUI can't show images anyway). Legacy rows without the
                    // marker still render.
                    let is_tool_attachment = msg
                        .runtime_meta
                        .as_deref()
                        .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
                        .is_some_and(|v| {
                            v.get("format").and_then(|f| f.as_str()) == Some("tool-attachment")
                        });
                    if is_tool_attachment {
                        continue;
                    }
                    let plan_mode = msg
                        .runtime_meta
                        .as_deref()
                        .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
                        .and_then(|v| v.get("plan_mode").and_then(|v| v.as_bool()))
                        .unwrap_or(false);
                    let (text, mention_spans) =
                        mention_display(&msg.content, msg.mentions.as_deref(), &self.work_dir);
                    display_messages.push(Message::User {
                        text,
                        plan_mode,
                        mentions: mention_spans,
                        pending_interject: None,
                    });
                }
                MessageRole::Assistant => {
                    if let Some(reasoning) = msg.reasoning_content.as_ref()
                        && !reasoning.trim().is_empty()
                    {
                        display_messages.push(Message::AgentThinking {
                            text: reasoning.clone(),
                            think_ms: msg.think_ms.map(|v| v as u64),
                            thinking_started_at: None,
                        });
                    }
                    if !msg.content.is_empty() {
                        display_messages.push(Message::Agent(msg.content.clone()));
                    }
                    if let Some(tc_json) = msg.tool_calls.as_deref()
                        && let Ok(value) = serde_json::from_str::<serde_json::Value>(tc_json)
                        && let Some(arr) = value.as_array()
                    {
                        for tc in arr {
                            let id = tc.get("id").and_then(|v| v.as_str()).unwrap_or("");
                            let func = tc.get("function").or_else(|| tc.get("custom_tool"));
                            let name = func
                                .and_then(|f| f.get("name"))
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string();
                            let arguments = func
                                .and_then(|f| f.get("arguments").or_else(|| f.get("input")))
                                .map(|v| match v {
                                    serde_json::Value::String(s) => s.clone(),
                                    other => other.to_string(),
                                })
                                .unwrap_or_default();
                            if !name.is_empty() {
                                display_messages.push(Message::ToolCall {
                                    name: name.clone(),
                                    arguments,
                                });
                                if let Some((result, display)) = tool_results.remove(id) {
                                    display_messages.push(Message::ToolResult {
                                        name,
                                        result,
                                        display,
                                    });
                                }
                            }
                        }
                    }
                    if let Some(meta_str) = msg.runtime_meta.as_deref()
                        && let Ok(meta) = serde_json::from_str::<serde_json::Value>(meta_str)
                        && let Some(total_ms) = meta.get("total_ms").and_then(|v| v.as_u64())
                    {
                        let model = meta
                            .get("model")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        let status = meta
                            .get("status")
                            .and_then(|v| v.as_str())
                            .map(|s| match s {
                                "interrupted" => TaskStatus::Interrupted,
                                "error" => TaskStatus::Error,
                                _ => TaskStatus::Completed,
                            })
                            .unwrap_or(TaskStatus::Completed);
                        display_messages.push(Message::AgentDone {
                            total_ms,
                            model,
                            status,
                        });
                    }
                }
                MessageRole::Tool => {}
                MessageRole::System => {}
            }
        }

        if !compact_marker_inserted
            && compact_summary.is_some()
            && !stored.is_empty()
            && stored.iter().all(|m| m.compacted)
        {
            display_messages.push(Message::CompactMarker {
                compacted_count: stored.len(),
                kept_count: None,
                total_ms: None,
            });
        }

        for (_id, (result, display)) in tool_results {
            display_messages.push(Message::ToolResult {
                name: String::new(),
                result,
                display,
            });
        }
        self.messages = display_messages;

        for msg in active_stored {
            if msg.role == MessageRole::System {
                continue;
            }
            if let Some(chat_msg) = crate::storage::from_stored_message(msg) {
                chat_messages.push(std::sync::Arc::new(chat_msg));
            }
        }

        // Rebuild whenever there is anything to carry: active rows, or a
        // summary alone (a fully compacted session must not lose its summary
        // on restart)
        if !chat_messages.is_empty() || compact_summary.is_some() {
            let system_prompt = self.agent.take_system_prompt();

            let mut final_messages = Vec::new();
            if let Some(prompt) = &system_prompt {
                final_messages.push(std::sync::Arc::new(
                    async_openai::types::chat::ChatCompletionRequestSystemMessage {
                        content: async_openai::types::chat::ChatCompletionRequestSystemMessageContent::Text(
                            prompt.clone(),
                        ),
                        name: None,
                    }
                    .into(),
                ));
            }

            // The summary is not a row: it goes right before the active rows
            // (compaction only ever marks a prefix, so that is "after the
            // last compacted row")
            if let Some(ref summary) = compact_summary {
                final_messages.push(crate::agent::context_summary_message(summary));
            }

            final_messages.extend(chat_messages);
            self.agent.sync_messages(final_messages);
        }

        self.agent.set_plan_context(plan_context);

        self.should_auto_scroll = true;
        self.scroll_offset = 0;
        Ok(())
    }

    pub(super) async fn share_session_html(&mut self) -> Result<()> {
        let Some(session_id) = self.current_session_id.clone() else {
            self.messages.push(Message::Agent(
                "当前没有进行中的会话，先发送一条消息后再使用 /share。".to_string(),
            ));
            self.render.dirty = true;
            return Ok(());
        };

        let has_messages = self.storage.count_active_messages(&session_id).await? > 0
            || self
                .storage
                .get_compact_summary(&session_id)
                .await?
                .is_some();
        if !has_messages {
            self.messages.push(Message::Agent(
                "当前会话还没有消息，没有可分享的内容。".to_string(),
            ));
            self.render.dirty = true;
            return Ok(());
        }

        let export = match crate::share::export_session_html(&self.storage, &session_id).await {
            Ok(export) => export,
            Err(e) => {
                self.messages.push(Message::Agent(format!("导出失败: {e}")));
                self.render.dirty = true;
                return Ok(());
            }
        };

        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
        let file_name = format!("hailux-share-{stamp}-{}.html", export.slug);
        let out_path = std::path::PathBuf::from(Self::current_work_dir()?).join(file_name);
        match tokio::fs::write(&out_path, export.html).await {
            Ok(()) => {
                let display = out_path.display();
                self.messages.push(Message::Agent(format!(
                    "会话已导出: {display}（单文件 HTML，可直接发给他人在浏览器打开）"
                )));
            }
            Err(e) => {
                self.messages
                    .push(Message::Agent(format!("写入文件失败: {e}")));
            }
        }
        self.render.dirty = true;
        Ok(())
    }

    pub(super) fn current_work_dir() -> Result<String> {
        Ok(std::env::current_dir()?
            .canonicalize()?
            .display()
            .to_string())
    }

    pub async fn resume_last_session(&mut self) -> Result<bool> {
        let work_dir = Self::current_work_dir()?;
        let sessions = self.storage.list_top_level_sessions(&work_dir).await?;
        if let Some(latest) = sessions.first() {
            self.switch_to_session(&latest.id).await?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub(super) async fn open_session_picker(&mut self) -> Result<()> {
        let work_dir = Self::current_work_dir()?;
        let sessions = self.storage.list_top_level_sessions(&work_dir).await?;
        let filtered_indices = (0..sessions.len()).collect();
        self.state = AppState::SessionPicker {
            sessions,
            selected_index: 0,
            search_query: String::new(),
            filtered_indices,
        };
        Ok(())
    }

    pub(super) fn set_session_usage(&mut self, prompt_tokens: u32, completion_tokens: u32) {
        self.context_prompt_tokens = prompt_tokens;
        self.context_completion_tokens = completion_tokens;
    }

    pub(super) async fn switch_to_session(&mut self, session_id: &str) -> Result<()> {
        self.current_session_id = Some(session_id.to_string());
        if let Ok(mut guard) = self.shared.current_session.lock() {
            *guard = Some(session_id.to_string());
        }
        let (pt, ct) = self.storage.get_session_usage(session_id).await?;
        self.set_session_usage(pt as u32, ct as u32);
        self.messages.clear();
        self.tasks.records.clear();
        self.queue.clear();
        self.render.dirty = true;
        self.render.force_clear = true;
        self.render.cache.clear();
        self.input.reset();
        self.pending_pastes.clear();
        self.pending_images.clear();
        self.file_picker.reset();
        self.scroll_offset = 0;
        self.should_auto_scroll = true;
        self.agent
            .permission()
            .switch_session(session_id.to_string());
        self.load_session_messages().await?;
        self.state = AppState::Chat;
        Ok(())
    }

    pub(super) async fn create_new_session(&mut self) -> Result<()> {
        self.current_session_id = None;
        if let Ok(mut guard) = self.shared.current_session.lock() {
            *guard = None;
        }
        self.context_prompt_tokens = 0;
        self.context_completion_tokens = 0;
        self.messages.clear();
        self.tasks.records.clear();
        self.queue.clear();
        self.render.dirty = true;
        self.render.force_clear = true;
        self.render.cache.clear();
        self.input.reset();
        self.pending_pastes.clear();
        self.pending_images.clear();
        self.file_picker.reset();
        self.scroll_offset = 0;
        self.should_auto_scroll = true;
        self.agent.permission().clear_session();
        let system_prompt = self.agent.take_system_prompt();
        self.agent.clear_messages();
        if let Some(prompt) = system_prompt {
            self.agent.set_system_prompt(&prompt);
        }
        self.state = AppState::Chat;
        Ok(())
    }
}

fn mention_relative_path(abs: &str, work_dir: &str) -> String {
    let norm = |s: &str| s.replace('\\', "/");
    let wd = norm(work_dir);
    let wd = wd.trim_end_matches('/');
    let p = norm(abs);
    if wd.is_empty() {
        return p;
    }
    let prefix = format!("{wd}/");
    if p.len() >= prefix.len() && p[..prefix.len()].to_lowercase() == prefix.to_lowercase() {
        p[prefix.len()..].to_string()
    } else {
        p
    }
}

fn mention_display(
    content: &str,
    mentions_json: Option<&str>,
    work_dir: &str,
) -> (String, Vec<std::ops::Range<usize>>) {
    let Some(json) = mentions_json else {
        return (content.to_string(), Vec::new());
    };
    let Ok(list) = serde_json::from_str::<Vec<serde_json::Value>>(json) else {
        return (content.to_string(), Vec::new());
    };

    let mut replacements: Vec<(std::ops::Range<usize>, String)> = Vec::new();
    for m in &list {
        let start = m.get("start").and_then(|v| v.as_u64());
        let end = m.get("end").and_then(|v| v.as_u64());
        if let (Some(s), Some(e)) = (start, end)
            && let Some(r) = super::types::char_range_to_byte_range(content, s as usize, e as usize)
        {
            let token = &content[r.clone()];
            let abs = token.strip_prefix('@').unwrap_or(token);
            replacements.push((r, mention_relative_path(abs, work_dir)));
        }
    }
    if replacements.is_empty() {
        return (content.to_string(), Vec::new());
    }
    replacements.sort_by_key(|(r, _)| r.start);

    let mut out = String::with_capacity(content.len());
    let mut spans = Vec::new();
    let mut last = 0;
    for (r, rel) in &replacements {
        if r.start < last {
            continue;
        }
        out.push_str(&content[last..r.start]);
        let s = out.len();
        out.push('@');
        out.push_str(rel);
        spans.push(s..out.len());
        last = r.end;
    }
    out.push_str(&content[last..]);
    (out, spans)
}
