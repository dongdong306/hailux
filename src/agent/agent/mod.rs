//! The agent core, split by data flow: this file holds the `Agent` (context,
//! compaction, the `chat_stream` entry), `stream.rs` the streaming loop
//! (`AgentStreamState`: tool-call rounds, cancellation, interjection drain),
//! `dispatch.rs` tool-call dispatch with ordered permission evaluation, and
//! `messages.rs` pure message construction/sanitizing.
//!
//! Transient `<system-reminder>` blocks on user messages (plan mode, `@skill:`
//! mentions, the previous run's failure) are appended to the in-memory
//! message and emitted as `PersistUserReminder` in the same order at both
//! entry points (`chat_stream` here, `drain_interjections` in `stream.rs`);
//! storage replays `runtime_meta.system_reminder`, so a rebuilt context is
//! byte-identical (prompt-cache stable).
//!
//! Plan mode: `plan_context` records that the latest user entry carries the
//! plan reminder, so the first message after leaving plan mode gets an exit
//! reminder that countermands the historical ones; it is restored from the
//! last active user row's `runtime_meta.plan_mode` on rebuild
//! (`storage::stored_plan_mode`). Compaction drops those rows from the
//! context, so no exit reminder is owed afterwards.
//!
//! After a run, `sync_messages` swaps the final streamed list (tool results
//! included) back in; `apply_compaction` replaces everything but the newest
//! `kept_rows` messages with the summary message (`request_compaction`
//! drives the summary on a cloned list, so the stored context is only
//! swapped by the caller's decision). The cut between summarized head and
//! verbatim tail comes from `messages::compaction_split` — round-aligned,
//! budgeted in estimated tokens; the summary itself is never a stored row.
//! Both surfaces ask `resolve_keep_tokens` for the budget: the configured
//! partial budget when at least two rows lie outside it, else a full
//! compaction — never a per-surface policy.

use std::collections::HashSet;
use std::error::Error;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use async_openai::{
    Client,
    config::OpenAIConfig,
    error::OpenAIError,
    types::chat::{
        ChatCompletionRequestSystemMessage, ChatCompletionRequestSystemMessageContent,
        ChatCompletionRequestUserMessage, ChatCompletionRequestUserMessageContent,
    },
};
use futures_util::StreamExt;

use super::event::{
    CompactUsage, CoreEvent, CoreEventTx, InterjectSlot, Interjection, TaskStatus,
    deliver_interjection,
};
use super::media::Attachment;
use super::models::{
    CompatibleChatCompletionRequestMessage, CompatibleCreateChatCompletionRequestArgs,
    CompatibleCreateChatCompletionStreamResponse, ReasoningEffort, SharedMessage,
};
use super::retry::{self, RetryConfig};
use super::tools::ToolRegistry;

mod dispatch;
mod messages;
mod stream;

#[cfg(test)]
mod tests;

pub use messages::{CompactionSplit, build_user_message, context_summary_message};
use messages::{
    compaction_split, ensure_tool_call_parity, is_context_summary, strip_media_for_compaction,
};
use stream::{AgentStreamState, finalize_messages, run_stream_loop};

/// Bounds the worst-case cancel latency (cancel is a polled `AtomicBool`)
pub(super) const CANCEL_POLL_INTERVAL: Duration = Duration::from_millis(50);

pub struct Agent {
    client: Client<OpenAIConfig>,
    tool_registry: ToolRegistry,
    messages: Vec<SharedMessage>,
    model: String,
    /// Usage stats are keyed by this, not `model`
    model_display: String,
    max_tokens: u32,
    supports_vision: bool,
    native_reasoning: bool,
    reasoning_effort: ReasoningEffort,
    plan_mode: bool,
    /// True when the context's latest user entry carries the plan-mode
    /// reminder. Set at message entry (`chat_stream`), consumed by the exit
    /// reminder on the first message after leaving plan mode, and restored
    /// from the last user row's `runtime_meta.plan_mode` on session rebuild.
    plan_context: bool,
    cancel: Arc<AtomicBool>,
    permission: crate::permission::PermissionManager,
    work_dir: String,
    event_hub: super::event::EventHub,
    retry: RetryConfig,
    /// Swapped per chat_stream; a stale sender fails once its run task drops
    /// the receiver. Shared with SessionManager so delivery skips the session
    /// lock the runner holds for the whole run.
    interject_slot: InterjectSlot,
    /// Last exhausted-retry stream error (transient, in-memory only): the run
    /// task writes it on failure, the next `chat_stream` consumes it as a
    /// `<system-reminder>` on the new user message. The error itself never
    /// enters the stored context as an assistant message.
    last_error: Arc<std::sync::Mutex<Option<String>>>,
    /// Names of the discovered skills: `@skill: <name>` references in a user
    /// message only produce a reminder for known names (set by the builder)
    skill_names: Arc<HashSet<String>>,
}

impl Agent {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        config: OpenAIConfig,
        model: &str,
        model_display: &str,
        max_tokens: u32,
        supports_vision: bool,
        native_reasoning: bool,
        reasoning_effort: ReasoningEffort,
        permission: crate::permission::PermissionManager,
        work_dir: &str,
        retry: RetryConfig,
    ) -> Self {
        Self {
            client: Client::with_config(config),
            tool_registry: ToolRegistry::new(),
            messages: Vec::new(),
            model: model.to_string(),
            model_display: model_display.to_string(),
            max_tokens,
            supports_vision,
            native_reasoning,
            reasoning_effort,
            plan_mode: false,
            plan_context: false,
            cancel: Arc::new(AtomicBool::new(false)),
            permission,
            work_dir: work_dir.to_string(),
            event_hub: super::event::EventHub::new(),
            retry,
            interject_slot: Arc::new(std::sync::Mutex::new(None)),
            last_error: Arc::new(std::sync::Mutex::new(None)),
            skill_names: Arc::default(),
        }
    }

    /// Register the discovered skill names (see `skill_names`).
    pub fn set_skill_names(&mut self, names: impl IntoIterator<Item = String>) {
        self.skill_names = Arc::new(names.into_iter().collect());
    }

    pub fn event_hub(&self) -> &super::event::EventHub {
        &self.event_hub
    }

    pub fn interrupt(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// Consume the pending last-run error, if any (chat_stream entry point)
    fn take_last_error(&self) -> Option<String> {
        self.last_error.lock().ok().and_then(|mut slot| slot.take())
    }

    /// Web interrupt endpoint sets this without the session lock
    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        self.cancel.clone()
    }

    pub(crate) fn interject_slot(&self) -> InterjectSlot {
        self.interject_slot.clone()
    }

    /// False = no active chat run (channel unset, receiver dropped, run
    /// cancelling, or the bounded queue is full). Delivery is best-effort:
    /// `true` only means the interjection was buffered; it is confirmed by
    /// the `CoreEvent::UserMessage` echo once actually injected, and reported
    /// via `CoreEvent::InterjectDropped` if the run ends before that.
    pub fn interject(&self, interjection: Interjection) -> bool {
        // A cancelling run never drains at a boundary again; rejecting here
        // lets the caller fall back (TUI keeps the item queued, web turns the
        // request into a normal send) instead of silently dropping it
        if self.cancel.load(Ordering::Relaxed) {
            return false;
        }
        deliver_interjection(&self.interject_slot, interjection)
    }

    pub fn set_plan_mode(&mut self, on: bool) {
        self.plan_mode = on;
    }

    pub fn plan_mode(&self) -> bool {
        self.plan_mode
    }

    /// Restored from the last user row on session rebuild (TUI resume +
    /// `ChatSession::switch_session`); see `plan_context`
    pub fn set_plan_context(&mut self, on: bool) {
        self.plan_context = on;
    }

    pub fn plan_context(&self) -> bool {
        self.plan_context
    }

    pub fn switch_model(
        &mut self,
        config: OpenAIConfig,
        model: &str,
        model_display: &str,
        max_tokens: u32,
        supports_vision: bool,
        native_reasoning: bool,
    ) {
        self.client = Client::with_config(config);
        self.model = model.to_string();
        self.model_display = model_display.to_string();
        self.max_tokens = max_tokens;
        self.supports_vision = supports_vision;
        self.native_reasoning = native_reasoning;
    }

    pub fn set_reasoning_effort(&mut self, effort: ReasoningEffort) {
        self.reasoning_effort = effort;
    }

    pub fn reasoning_effort(&self) -> ReasoningEffort {
        self.reasoning_effort
    }

    pub fn permission(&self) -> &crate::permission::PermissionManager {
        &self.permission
    }

    /// Denied by a `*` config rule = never registered: invisible to the
    /// model and not re-enableable by session-level "always" grants
    pub fn register_tool(&mut self, tool: Box<dyn super::tools::Tool>) {
        if self.permission.is_disabled(tool.permission_category()) {
            return;
        }
        self.tool_registry.register(tool);
    }

    pub fn set_system_prompt(&mut self, prompt: &str) {
        self.messages.retain(|m| {
            !matches!(
                m.as_ref(),
                CompatibleChatCompletionRequestMessage::System(_)
            )
        });
        self.messages.insert(
            0,
            Arc::new(
                ChatCompletionRequestSystemMessage {
                    content: ChatCompletionRequestSystemMessageContent::Text(prompt.to_string()),
                    name: None,
                }
                .into(),
            ),
        );
    }

    pub fn take_system_prompt(&self) -> Option<String> {
        self.messages.iter().find_map(|m| {
            if let CompatibleChatCompletionRequestMessage::System(sys) = m.as_ref() {
                match &sys.content {
                    ChatCompletionRequestSystemMessageContent::Text(t) => Some(t.clone()),
                    _ => None,
                }
            } else {
                None
            }
        })
    }

    pub fn clear_messages(&mut self) {
        self.messages.clear();
    }

    pub fn chat_stream(
        &mut self,
        session_id: &str,
        user_input: &str,
        attachments: Vec<Attachment>,
        event_tx: CoreEventTx,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.messages
            .push(Arc::new(build_user_message(user_input, &attachments)));

        // Plan reminders are persistent message context, not request-level
        // injections: every user message entering while plan mode is on
        // carries the reminder, and the first message after leaving it
        // carries an exit reminder that countermands the historical ones.
        // Both land in the row's runtime_meta via PersistUserReminder so
        // rebuilds stay byte-identical. Ordered before the failure reminder
        // below — in plan mode a retried turn may legitimately carry both.
        if self.plan_mode {
            messages::append_text_to_last_user_message(
                &mut self.messages,
                crate::prompts::PLAN_MODE,
            );
            self.plan_context = true;
            let _ = event_tx.try_send(CoreEvent::PersistUserReminder {
                session_id: session_id.to_string(),
                reminder: crate::prompts::PLAN_MODE.to_string(),
            });
        } else if self.plan_context {
            messages::append_text_to_last_user_message(
                &mut self.messages,
                crate::prompts::PLAN_MODE_EXIT,
            );
            self.plan_context = false;
            let _ = event_tx.try_send(CoreEvent::PersistUserReminder {
                session_id: session_id.to_string(),
                reminder: crate::prompts::PLAN_MODE_EXIT.to_string(),
            });
        }

        // Explicit `@skill: <name>` references: the token text is the source
        // of truth (the display-only mention metadata is never read here).
        // The reminder asks the model to load the skills itself and lands in
        // the row's runtime_meta like the plan reminders, so rebuilds stay
        // byte-identical. Same injection point and ordering as
        // `drain_interjections` for mid-run interjections.
        if let Some(reminder) = super::skill::skill_mention_reminder(user_input, &self.skill_names)
        {
            messages::append_text_to_last_user_message(&mut self.messages, &reminder);
            let _ = event_tx.try_send(CoreEvent::PersistUserReminder {
                session_id: session_id.to_string(),
                reminder,
            });
        }

        // Surface the previous run's failure as a transient system-reminder on
        // the new user message (the DB user row keeps the original text only;
        // the reminder lands in the row's runtime_meta via PersistUserReminder
        // so rebuilds reproduce the exact request bytes): the error itself no
        // longer enters the context as an assistant message. The event carries
        // session_id so consumers anchor the target row at injection time even
        // if the user switches sessions while the event sits in the queue.
        if let Some(err) = self.take_last_error() {
            let reminder = format!(
                "<system-reminder>The previous request failed after retries were exhausted and produced no output, so it left nothing in this conversation. Failure: {err}. Continue the new request normally; mention the earlier failure only if it helps the user.</system-reminder>"
            );
            messages::append_text_to_last_user_message(&mut self.messages, &reminder);
            let _ = event_tx.try_send(CoreEvent::PersistUserReminder {
                session_id: session_id.to_string(),
                reminder,
            });
        }

        let client = self.client.clone();
        let tool_registry = self.tool_registry.clone_registry();
        let messages = self.messages.clone();
        let permission = self.permission.clone();
        let work_dir = self.work_dir.clone();

        // Fresh bounded channel per run: unconsumed interjections from a
        // previous run are dropped with its receiver (and reported as
        // `InterjectDropped` by the run's exit paths); the bound keeps a
        // runaway client from buffering unbounded memory mid-run
        let (interject_tx, interject_rx) =
            tokio::sync::mpsc::channel::<Interjection>(super::event::INTERJECT_QUEUE_LIMIT);
        if let Ok(mut slot) = self.interject_slot.lock() {
            *slot = Some(interject_tx);
        }

        let mut state = AgentStreamState {
            client,
            tool_registry,
            messages,
            session_id: session_id.to_string(),
            model: self.model.clone(),
            model_display: self.model_display.clone(),
            max_tokens: self.max_tokens,
            supports_vision: self.supports_vision,
            native_reasoning: self.native_reasoning,
            reasoning_effort: self.reasoning_effort,
            plan_mode: self.plan_mode,
            permission,
            work_dir,
            retry: self.retry.clone(),
            skill_names: self.skill_names.clone(),
            interject_rx,
            delivered_interject_ids: std::collections::HashSet::new(),
        };

        let tx_clone = event_tx.clone();
        let cancel = self.cancel.clone();
        let last_error = self.last_error.clone();
        self.cancel.store(false, Ordering::Relaxed);
        tokio::spawn(async move {
            if let Err(e) = run_stream_loop(&mut state, cancel, &tx_clone).await {
                // Stash the failure for the next turn's system-reminder;
                // truncated to keep the reminder from flooding the context
                let mut err_text = e.to_string();
                let char_count = err_text.chars().count();
                if char_count > 300 {
                    err_text = err_text.chars().take(300).collect::<String>() + "…";
                }
                if let Ok(mut slot) = last_error.lock() {
                    *slot = Some(err_text);
                }
                let _ = tx_clone.try_send(CoreEvent::AgentChunk(format!("\n[Error: {}]", e)));
                finalize_messages(
                    &mut state.messages,
                    format!("[Error: {}]", e),
                    &tx_clone,
                    Vec::new(),
                    &state.model_display,
                    state.reasoning_effort,
                    TaskStatus::Error,
                );
            }
        });

        Ok(())
    }

    pub fn sync_messages(&mut self, messages: Vec<SharedMessage>) {
        self.messages = messages;
    }

    /// Test-only observation of the rebuilt context: the compaction
    /// pre-check moved to [`Self::resolve_keep_tokens`], nothing in
    /// production counts messages any more.
    #[cfg(test)]
    pub(crate) fn messages_excluding_system_count(&self) -> usize {
        self.messages
            .iter()
            .filter(|m| {
                !matches!(
                    m.as_ref(),
                    CompatibleChatCompletionRequestMessage::System(_)
                )
            })
            .count()
    }

    /// Replace the context with `[system] + [summary] + newest kept_rows
    /// messages`. The tail is carried over verbatim (images included —
    /// media stripping only ever applies to the summarized head), and
    /// `kept_rows` must be the tail length of the split
    /// [`Self::request_compaction`] derived from this very list: the
    /// in-memory tail and the rows the consumer leaves active are 1:1.
    pub fn apply_compaction(&mut self, summary: &str, kept_rows: usize) {
        let kept_rows = kept_rows.min(self.messages.len());
        let tail_start = self.messages.len() - kept_rows;
        let is_system = |m: &SharedMessage| {
            matches!(
                m.as_ref(),
                CompatibleChatCompletionRequestMessage::System(_)
            )
        };
        // System prompts and the (old) summary never belong to the tail: the
        // split already guarantees it, the filter keeps the clamp total
        let is_frame = |m: &SharedMessage| is_system(m) || is_context_summary(m);
        let mut out: Vec<SharedMessage> = self
            .messages
            .iter()
            .filter(|m| is_system(m))
            .cloned()
            .collect();
        out.push(context_summary_message(summary));
        out.extend(
            self.messages[tail_start..]
                .iter()
                .filter(|m| !is_frame(m))
                .cloned(),
        );
        self.messages = out;
    }

    /// The cut a compaction with `keep_tokens` would make on the current
    /// context (`None` = nothing lies outside the keep range). The one
    /// source both [`Self::resolve_keep_tokens`] and
    /// [`Self::request_compaction`] derive the cut from.
    pub fn compaction_split(&self, keep_tokens: u32) -> Option<CompactionSplit> {
        compaction_split(&self.messages, keep_tokens)
    }

    /// The keep budget a compaction on this context should use: the
    /// configured partial budget when at least two rows lie outside it,
    /// else `0` (a full compaction) when that would summarize at least two
    /// rows. The fallback keeps an explicit `/compact` useful on a short
    /// session and lets a single oversized round drop below the auto
    /// threshold. `None` = nothing to compact. Manual and auto compaction
    /// share this policy; a head of fewer than two rows is never summarized.
    pub fn resolve_keep_tokens(&self, keep_tokens: u32) -> Option<u32> {
        let viable = |k: u32| self.compaction_split(k).is_some_and(|s| s.head_rows >= 2);
        if viable(keep_tokens) {
            Some(keep_tokens)
        } else if viable(0) {
            Some(0)
        } else {
            None
        }
    }

    /// Summarize the head of the context (everything outside the newest
    /// `keep_tokens` — see [`compaction_split`]) into a replacement for the
    /// context. Only the head is sent to the model: the kept tail stays
    /// verbatim in the context and the request shrinks with it. On success
    /// the event carries `kept_rows`, the tail length the consumer must
    /// leave active in storage and pass to [`Self::apply_compaction`].
    pub fn request_compaction(
        &self,
        event_tx: CoreEventTx,
        session_id: String,
        keep_tokens: u32,
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        let client = self.client.clone();
        let model = self.model.clone();
        let max_tokens = self.max_tokens;

        let Some(split) = self.compaction_split(keep_tokens) else {
            return Err("没有可压缩的旧消息".into());
        };

        let conversation: Vec<SharedMessage> = self.messages[..split.tail_start]
            .iter()
            .filter(|m| {
                !matches!(
                    m.as_ref(),
                    CompatibleChatCompletionRequestMessage::System(_)
                )
            })
            .map(strip_media_for_compaction)
            .collect();
        // No tools on the compaction request, but strict providers still
        // validate tool_calls/tool pairing — a dangling sequence would 400
        // the whole /compact. The DB repair sweep only covers the tail, so
        // mid-sequence danglers must be fixed here.
        let conversation = ensure_tool_call_parity(&conversation);

        if conversation.len() < 2 {
            return Err("Not enough messages to compact".into());
        }

        let compact_system: SharedMessage = Arc::new(
            ChatCompletionRequestSystemMessage {
                content: ChatCompletionRequestSystemMessageContent::Text(
                    crate::prompts::COMPACT.to_string(),
                ),
                name: None,
            }
            .into(),
        );

        let mut compact_messages = vec![compact_system];
        compact_messages.extend(conversation);
        compact_messages.push(Arc::new(
            ChatCompletionRequestUserMessage {
                content: ChatCompletionRequestUserMessageContent::Text(
                    "请总结以上对话".to_string(),
                ),
                name: None,
            }
            .into(),
        ));

        let tx = event_tx.clone();
        // Safety contract: chat_stream and request_compaction share one
        // cancel flag and never run concurrently — compact_conversation()
        // checks is_processing in the UI layer so neither can start while
        // the other is active.
        self.cancel.store(false, Ordering::Relaxed);
        let cancel = self.cancel.clone();
        let retry_cfg = self.retry.clone();
        tokio::spawn(async move {
            let mut builder = {
                let mut b = CompatibleCreateChatCompletionRequestArgs::default();
                b.max_completion_tokens(max_tokens)
                    .model(&model)
                    .stream(true)
                    .messages(compact_messages)
                    .extra("stream_options", serde_json::json!({"include_usage": true}));
                b
            };

            // Silent retry for the compaction request (no UI reset semantics):
            // partial summaries of failed attempts are dropped; CompactError
            // is reported only when all attempts are exhausted
            let mut retry_no: u32 = 0;
            let outcome: Result<(String, Option<CompactUsage>), String> = loop {
                let request = match builder.build() {
                    Ok(r) => r,
                    Err(e) => break Err(e.to_string()),
                };

                let mut stream = match client
                    .chat()
                    .create_stream_byot::<_, CompatibleCreateChatCompletionStreamResponse>(request)
                    .await
                {
                    Ok(s) => s,
                    Err(e) => match compact_retry(&retry_cfg, &mut retry_no, e, &cancel).await {
                        Some(msg) => break Err(msg),
                        None => continue,
                    },
                };

                let mut summary = String::new();
                let mut last_usage: Option<CompactUsage> = None;
                let mut stream_err: Option<OpenAIError> = None;
                let mut cancelled = false;
                while let Some(chunk_result) = stream.next().await {
                    if cancel.load(Ordering::Relaxed) {
                        cancelled = true;
                        break;
                    }
                    match chunk_result {
                        Ok(chunk) => {
                            if let Some(usage) = &chunk.usage {
                                last_usage = Some(CompactUsage {
                                    prompt_tokens: usage.prompt_tokens,
                                    completion_tokens: usage.completion_tokens,
                                });
                            }
                            for choice in chunk.choices {
                                if let Some(content) = choice.delta.base.content {
                                    let _ = tx.try_send(CoreEvent::CompactChunk(content.clone()));
                                    summary.push_str(&content);
                                }
                            }
                        }
                        Err(e) => {
                            stream_err = Some(e);
                            break;
                        }
                    }
                }
                if cancelled {
                    break Err("压缩已取消".to_string());
                }
                if let Some(e) = stream_err {
                    match compact_retry(&retry_cfg, &mut retry_no, e, &cancel).await {
                        Some(msg) => break Err(msg),
                        None => continue,
                    }
                }
                break Ok((summary, last_usage));
            };

            match outcome {
                Ok((summary, usage)) => {
                    if summary.trim().is_empty() {
                        let _ = tx.try_send(CoreEvent::CompactError("压缩结果为空".to_string()));
                    } else {
                        let _ = tx.try_send(CoreEvent::CompactComplete {
                            summary,
                            session_id,
                            usage,
                            kept_rows: split.kept_rows,
                        });
                    }
                }
                Err(msg) => {
                    let _ = tx.try_send(CoreEvent::CompactError(msg));
                }
            }
        });

        Ok(())
    }
}

/// Retry a transient compaction error: back off and return `None` (caller
/// re-issues the request) while retryable and under the limit; otherwise
/// return the error message (non-retryable / exhausted / cancelled).
async fn compact_retry(
    cfg: &RetryConfig,
    retry_no: &mut u32,
    err: OpenAIError,
    cancel: &AtomicBool,
) -> Option<String> {
    if !retry::is_retryable(&err) || *retry_no >= cfg.max_retries {
        return Some(err.to_string());
    }
    *retry_no += 1;
    let delay = retry::backoff_delay(cfg, *retry_no);
    if !retry::sleep_cancellable(delay, cancel).await {
        return Some("压缩已取消".to_string());
    }
    None
}
