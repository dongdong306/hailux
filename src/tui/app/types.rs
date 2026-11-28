use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::agent::subagent::SharedConfig;
use crate::config::ModelEntry;
use crate::mcp::SharedMcpBackends;
use crate::storage::SessionSummary;
use crate::tui::event::{self, TaskStatus};
use crate::tui::setup::SetupForm;
use crate::tui::tasks_viewer::TaskEntry;

#[derive(Debug, Clone)]
pub enum Message {
    User {
        text: String,
        plan_mode: bool,
        mentions: Vec<std::ops::Range<usize>>,
        /// Optimistic interjection bubble: rendered on delivery, carries the
        /// client_id until the `CoreEvent::UserMessage` echo. While set, the
        /// previous turn's output inserts before this bubble (see
        /// `turn_output_insert_index`); stripped on echo / turn end
        pending_interject: Option<String>,
    },
    Agent(String),
    /// Transient LLM retry notice; consecutive retries replace the previous
    /// notice in place (one line instead of one line per attempt)
    Retry(String),
    AgentStreaming(String),
    AgentThinking {
        text: String,
        think_ms: Option<u64>,
        thinking_started_at: Option<Instant>,
    },
    AgentDone {
        total_ms: u64,
        model: String,
        status: TaskStatus,
    },
    ToolCall {
        name: String,
        arguments: String,
    },
    ToolResult {
        name: String,
        result: String,
        display: Option<String>,
    },
    SubagentStep {
        summary: String,
        is_done: bool,
        agent: Option<String>,
        index: Option<usize>,
    },
    CompactMarker {
        compacted_count: usize,
        /// Messages kept verbatim after the summary; live only (history
        /// restore computes the count from rows and shows none)
        kept_count: Option<usize>,
        total_ms: Option<u64>,
    },
    CompactStreaming(String),
}

pub(super) enum PickerAction {
    None,
    Close,
    Switch(String),
    NewSession,
}

/// One row of the `@` picker popup. The mode follows the typed query: file
/// mode lists the pinned skill entry (while the query is a prefix of
/// `skill:`) plus directory hits; skill mode (`skill:` prefix) lists skills.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PickerItem {
    /// Selecting rewrites the typed `@query` to `@skill:` and switches the
    /// picker to skill mode — nothing is recorded as a mention yet
    SkillEntry,
    /// Index into `App.skills`
    Skill(usize),
    /// Absolute path (directories end with a path separator)
    File(String),
}

pub(super) enum ModelPickerAction {
    Close,
    Switch(ModelEntry),
    AddModel,
    Refresh(String),
}

pub(crate) enum AppState {
    Chat,
    SessionPicker {
        sessions: Vec<SessionSummary>,
        selected_index: usize,
        search_query: String,
        filtered_indices: Vec<usize>,
    },
    ModelPicker {
        models: Vec<ModelEntry>,
        selected_index: usize,
        refreshing: Option<String>,
        refresh_note: Option<(bool, String)>,
    },
    EffortPicker {
        selected_index: usize,
    },
    Setup(SetupForm),
    Skills {
        selected_index: usize,
    },
    SkillDetail {
        skill_index: usize,
        scroll_offset: usize,
    },
    Mcp {
        selected_index: usize,
    },
    McpDetail {
        server_index: usize,
        selected_index: usize,
    },
    McpItemDetail {
        server_index: usize,
        item_index: usize,
        scroll_offset: usize,
    },
    Tasks {
        selected_index: usize,
        entries: Vec<TaskEntry>,
    },
    QueueManager {
        selected_index: usize,
    },
    Stats {
        data: crate::tui::stats_viewer::StatsData,
        selected_index: usize,
        work_dir: Option<String>,
        projects: Vec<crate::storage::WorkDirInfo>,
        picker_index: Option<usize>,
    },
    TaskDetail {
        task_index: usize,
        scroll_offset: usize,
        messages: Vec<crate::storage::StoredMessage>,
        entries: Vec<TaskEntry>,
    },
    AskUser {
        questions: Vec<event::QuestionInfo>,
        response_tx: tokio::sync::oneshot::Sender<String>,
        current_tab: usize,
        selected: usize,
        answers: Vec<Option<String>>,
        custom_inputs: Vec<String>,
        custom_cursor: usize,
        editing_custom: bool,
        last_paste: Option<Instant>,
    },
    Permission {
        pending: Vec<PermissionPending>,
        selected: usize,
    },
}

/// Permission requests queued for the user's reply.
/// Requests from the main agent and subagents converge into one queue, grouped by
/// `subagent_name` (None = main agent, Some(name) = the corresponding subagent).
pub(crate) struct PermissionPending {
    pub request: crate::permission::PermissionRequest,
    pub response_tx: tokio::sync::oneshot::Sender<crate::permission::PermissionReply>,
    pub subagent_name: Option<String>,
}

pub(crate) struct QueuedItem {
    pub client_id: String,
    pub text: String,
    pub images: Vec<(String, crate::agent::media::Attachment)>,
    pub mention_images: Vec<crate::agent::media::Attachment>,
    pub mention_display: Vec<(String, String)>,
    /// Delivery in progress (accepted by the agent, waiting for the
    /// `CoreEvent::UserMessage` echo / `InterjectDropped` release); blocks
    /// double-interject, edit and delete
    pub in_flight: bool,
    /// Plan mode was on when the item was queued: the queue strip renders
    /// its `>` prefix in the plan badge color (display-only; send-time
    /// plan-mode semantics still come from the ambient mode)
    pub plan_mode: bool,
}

impl QueuedItem {
    pub(crate) fn all_attachments(&self) -> Vec<crate::agent::media::Attachment> {
        self.images
            .iter()
            .map(|(_, a)| a.clone())
            .chain(self.mention_images.iter().cloned())
            .collect()
    }
}

pub(crate) fn locate_mentions(text: &str, values: &[String]) -> Vec<std::ops::Range<usize>> {
    let mut ordered: Vec<&String> = values.iter().collect();
    ordered.sort_by_key(|v| std::cmp::Reverse(v.len()));
    let mut hits: Vec<std::ops::Range<usize>> = Vec::new();
    for value in ordered {
        if value.is_empty() {
            continue;
        }
        let token = format!("@{value}");
        let mut from = 0;
        while let Some(pos) = text[from..].find(&token) {
            let start = from + pos;
            let end = start + token.len();
            from = end;
            if hits.iter().any(|h| start < h.end && end > h.start) {
                continue;
            }
            hits.push(start..end);
        }
    }
    hits.sort_by_key(|h| h.start);
    hits
}

pub(crate) fn rewrite_mentions(
    text: &str,
    mentions: &[(String, String)],
) -> (String, Vec<std::ops::Range<usize>>) {
    let values: Vec<String> = mentions.iter().map(|(v, _)| v.clone()).collect();
    let hits = locate_mentions(text, &values);
    let mut out = String::with_capacity(text.len());
    let mut spans = Vec::new();
    let mut last = 0;
    for h in &hits {
        out.push_str(&text[last..h.start]);
        let token = &text[h.clone()];
        // Hits are sorted by position, not by the registration order of
        // `mentions`, and a registered value may have no hit at all (the
        // compact/spelled-out skill pairs) — the hit text is exactly `@value`,
        // so the display is looked up by token, never by index
        let name = token.strip_prefix('@').unwrap_or(token);
        let display = mentions
            .iter()
            .find(|(v, _)| v == name)
            .map(|(_, d)| d.as_str())
            .unwrap_or(name);
        let span_start = out.len();
        out.push('@');
        out.push_str(display);
        spans.push(span_start..out.len());
        last = h.end;
    }
    out.push_str(&text[last..]);
    (out, spans)
}

/// Byte ranges of image placeholders (`[Image N]`, optionally suffixed with
/// the ` #M` dedupe marker from `next_image_placeholder`) in text order.
///
/// The placeholder text is the only positional record of an attachment: it
/// survives into storage verbatim while the `attachments` column carries no
/// index. History highlighting and the pre-send renumbering both scan these
/// tokens, so they must agree on the shape.
pub(crate) fn locate_image_placeholders(text: &str) -> Vec<std::ops::Range<usize>> {
    let mut hits = Vec::new();
    let mut from = 0;
    while let Some(pos) = text[from..].find("[Image ") {
        let start = from + pos;
        match image_placeholder_len(&text[start..]) {
            Some(len) => {
                hits.push(start..start + len);
                from = start + len;
            }
            None => from = start + "[Image ".len(),
        }
    }
    hits
}

/// Byte length of an image placeholder at the start of `s`, if any.
fn image_placeholder_len(s: &str) -> Option<usize> {
    let rest = s.strip_prefix("[Image ")?;
    let digits = rest.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digits == 0 {
        return None;
    }
    let rest = rest[digits..].strip_prefix(']')?;
    let mut len = s.len() - rest.len();
    if let Some(suffix) = rest.strip_prefix(" #") {
        let more = suffix.bytes().take_while(|b| b.is_ascii_digit()).count();
        if more > 0 {
            len += 2 + more;
        }
    }
    Some(len)
}

/// Renumbers image placeholders in text order (`[Image 1]`, `[Image 2]`, ...
/// the ` #M` dedupe suffix is dropped) and reorders `images` to match, so the
/// Nth placeholder is the Nth image part the model receives. Callers append
/// mention images after the returned list. A placeholder without a matching
/// entry (hand-typed) stays verbatim and consumes no number; an attachment
/// whose placeholder is gone still ships, trailing the referenced ones under
/// its original label. Labels are unique only among the matched entries, and
/// because orphans trail, a second pass over the same text (queue edit →
/// restore → re-enqueue) resolves to the identical list.
pub(crate) fn normalize_image_placeholders(
    text: &str,
    images: Vec<(String, crate::agent::media::Attachment)>,
) -> (String, Vec<(String, crate::agent::media::Attachment)>) {
    let hits = locate_image_placeholders(text);
    if hits.is_empty() {
        return (text.to_string(), images);
    }
    let mut slots: Vec<Option<(String, crate::agent::media::Attachment)>> =
        images.into_iter().map(Some).collect();
    let mut out = String::with_capacity(text.len());
    let mut ordered = Vec::with_capacity(slots.len());
    let mut last = 0;
    for h in &hits {
        out.push_str(&text[last..h.start]);
        let token = &text[h.clone()];
        let matched = slots
            .iter_mut()
            .find(|slot| slot.as_ref().is_some_and(|(ph, _)| ph.trim() == token))
            .and_then(|slot| slot.take());
        match matched {
            Some((_, att)) => {
                let label = format!("[Image {}]", ordered.len() + 1);
                out.push_str(&label);
                ordered.push((format!("{label} "), att));
            }
            None => out.push_str(token),
        }
        last = h.end;
    }
    out.push_str(&text[last..]);
    ordered.extend(slots.into_iter().flatten());
    (out, ordered)
}

pub(crate) fn byte_range_to_char_range(
    text: &str,
    range: &std::ops::Range<usize>,
) -> std::ops::Range<usize> {
    let start = text[..range.start].chars().count();
    let len = text[range.clone()].chars().count();
    start..start + len
}

pub(crate) fn char_range_to_byte_range(
    text: &str,
    start_cp: usize,
    end_cp: usize,
) -> Option<std::ops::Range<usize>> {
    let mut boundaries: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
    boundaries.push(text.len());
    let start = boundaries.get(start_cp)?;
    let end = boundaries.get(end_cp)?;
    if start <= end {
        Some(*start..*end)
    } else {
        None
    }
}

pub struct AppSharedState {
    pub current_session: Arc<Mutex<Option<String>>>,
    pub mcp_backends: SharedMcpBackends,
    pub config: SharedConfig,
}

#[cfg(test)]
mod tests {
    use super::{locate_image_placeholders, normalize_image_placeholders, rewrite_mentions};
    use crate::agent::media::Attachment;

    fn img(tag: u8) -> Attachment {
        Attachment::from_bytes("image/png", &[0x89, b'P', tag])
    }

    #[test]
    fn locate_image_placeholders_matches_numbered_and_suffixed_tokens() {
        let text = "a [Image 1] b [Image 2] #2 c [Image x] [Image] [Image 3]d [Image 4] #x";
        let tokens: Vec<&str> = locate_image_placeholders(text)
            .iter()
            .map(|r| &text[r.clone()])
            .collect();
        assert_eq!(
            tokens,
            vec!["[Image 1]", "[Image 2] #2", "[Image 3]", "[Image 4]"]
        );
    }

    #[test]
    fn normalize_image_placeholders_renumbers_in_text_order() {
        let (a, b, c) = (img(1), img(2), img(3));
        let images = vec![
            ("[Image 1] ".to_string(), a.clone()),
            ("[Image 3] ".to_string(), b.clone()),
            ("[Image 3] #2 ".to_string(), c.clone()),
        ];
        let (out, ordered) =
            normalize_image_placeholders("[Image 3] #2 看 [Image 1] 和 [Image 3]", images);
        assert_eq!(out, "[Image 1] 看 [Image 2] 和 [Image 3]");
        let labels: Vec<&str> = ordered.iter().map(|(ph, _)| ph.as_str()).collect();
        assert_eq!(labels, vec!["[Image 1] ", "[Image 2] ", "[Image 3] "]);
        let urls: Vec<&str> = ordered.iter().map(|(_, x)| x.data_url.as_str()).collect();
        assert_eq!(
            urls,
            vec![
                c.data_url.as_str(),
                a.data_url.as_str(),
                b.data_url.as_str()
            ]
        );
    }

    #[test]
    fn normalize_image_placeholders_keeps_hand_typed_and_orphans() {
        let images = || vec![("[Image 2] ".to_string(), img(1))];
        let (out, ordered) = normalize_image_placeholders("[Image 1] 手打 vs [Image 2]", images());
        // Hand-typed `[Image 1]` has no attachment: verbatim, consumes no number
        assert_eq!(out, "[Image 1] 手打 vs [Image 1]");
        assert_eq!(ordered.len(), 1);
        assert_eq!(ordered[0].0, "[Image 1] ");

        let (out, ordered) = normalize_image_placeholders("没有占位符", images());
        assert_eq!(out, "没有占位符");
        assert_eq!(ordered.len(), 1);
        assert_eq!(ordered[0].0, "[Image 2] ");
    }

    #[test]
    fn normalize_image_placeholders_second_pass_is_stable_with_orphans() {
        // `[Image 1]`'s placeholder was deleted; `a` becomes an orphan whose
        // label collides with the relabelled `b`
        let (a, b) = (img(1), img(2));
        let images = vec![
            ("[Image 1] ".to_string(), a.clone()),
            ("[Image 2] ".to_string(), b.clone()),
        ];
        let (out, ordered) = normalize_image_placeholders("[Image 2] 看", images);
        assert_eq!(out, "[Image 1] 看");
        let labels: Vec<&str> = ordered.iter().map(|(ph, _)| ph.as_str()).collect();
        assert_eq!(labels, vec!["[Image 1] ", "[Image 1] "]);
        let urls: Vec<String> = ordered.iter().map(|(_, x)| x.data_url.clone()).collect();
        assert_eq!(urls, vec![b.data_url.clone(), a.data_url.clone()]);

        // Queue edit → restore → re-enqueue runs the pass again on its own
        // output: the matched entry wins over the trailing orphan
        let (out2, ordered2) = normalize_image_placeholders(&out, ordered);
        assert_eq!(out2, out);
        let urls2: Vec<String> = ordered2.iter().map(|(_, x)| x.data_url.clone()).collect();
        assert_eq!(urls2, urls);
    }

    #[test]
    fn queued_item_all_attachments_merges_placeholder_and_inline() {
        use super::QueuedItem;
        use crate::agent::media::Attachment;
        let placeholder_img = Attachment::from_bytes("image/png", &[0x89, b'P']);
        let inline_img = Attachment::from_bytes("image/png", b"NG");
        let item = QueuedItem {
            client_id: "c1".to_string(),
            text: "看图 [Image 1] 与 @D:/p/a.png".to_string(),
            images: vec![("[Image 1] ".to_string(), placeholder_img)],
            mention_images: vec![inline_img],
            mention_display: Vec::new(),
            in_flight: false,
            plan_mode: false,
        };
        let all = item.all_attachments();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].data_url, item.images[0].1.data_url);
        assert_eq!(all[1].data_url, item.mention_images[0].data_url);
    }

    #[test]
    fn rewrite_mentions_expanded_to_display() {
        let input = "看下 @D:\\proj\\hailux/src/main.rs 和 @D:\\proj\\hailux/README.md 谢谢";
        let pairs = vec![
            (
                "D:\\proj\\hailux/src/main.rs".to_string(),
                "src/main.rs".to_string(),
            ),
            (
                "D:\\proj\\hailux/README.md".to_string(),
                "README.md".to_string(),
            ),
        ];
        let (out, spans) = rewrite_mentions(input, &pairs);
        assert_eq!(out, "看下 @src/main.rs 和 @README.md 谢谢");
        assert_eq!(spans.len(), 2);
        assert_eq!(&out[spans[0].clone()], "@src/main.rs");
        assert_eq!(&out[spans[1].clone()], "@README.md");
    }

    #[test]
    fn rewrite_mentions_prefix_overlap_and_missing() {
        let input = "@D:/p/src/a/b/c.rs 与 @D:/p/src/a.rs 以及手动输入的 @别的";
        let pairs = vec![
            ("D:/p/src/a/b/c.rs".to_string(), "a/b/c.rs".to_string()),
            ("D:/p/src/a.rs".to_string(), "a.rs".to_string()),
            ("D:/p/src/a".to_string(), "a".to_string()),
        ];
        let (out, spans) = rewrite_mentions(input, &pairs);
        assert_eq!(out, "@a/b/c.rs 与 @a.rs 以及手动输入的 @别的");
        assert_eq!(spans.len(), 2);
        assert_eq!(&out[spans[0].clone()], "@a/b/c.rs");
        assert_eq!(&out[spans[1].clone()], "@a.rs");
    }

    #[test]
    fn rewrite_mentions_looks_display_up_by_token_not_position() {
        // Picker order differs from text order, and a registered value with
        // no hit must not shift the display of the ones that do hit
        let input = "@D:/p/src/a.rs 与 @D:/p/src/b.rs 以及 @D:/p/src/a/b/c.rs";
        let pairs = vec![
            ("D:/p/src/c.rs".to_string(), "missing.rs".to_string()),
            ("D:/p/src/b.rs".to_string(), "src/b.rs".to_string()),
            ("D:/p/src/a/b/c.rs".to_string(), "a/b/c.rs".to_string()),
            ("D:/p/src/a.rs".to_string(), "src/a.rs".to_string()),
        ];
        let (out, spans) = rewrite_mentions(input, &pairs);
        assert_eq!(out, "@src/a.rs 与 @src/b.rs 以及 @a/b/c.rs");
        assert_eq!(spans.len(), 3);
        assert_eq!(&out[spans[0].clone()], "@src/a.rs");
        assert_eq!(&out[spans[1].clone()], "@src/b.rs");
        assert_eq!(&out[spans[2].clone()], "@a/b/c.rs");
        // The same value twice in the text keeps its own display both times
        let pairs = vec![("D:/p/src/a.rs".to_string(), "src/a.rs".to_string())];
        let (out, spans) = rewrite_mentions("@D:/p/src/a.rs 和 @D:/p/src/a.rs", &pairs);
        assert_eq!(out, "@src/a.rs 和 @src/a.rs");
        assert_eq!(spans.len(), 2);
    }

    #[test]
    fn rewrite_mentions_empty() {
        let (out, spans) = rewrite_mentions("@D:/x/a.rs", &[]);
        assert_eq!(out, "@D:/x/a.rs");
        assert!(spans.is_empty());
    }
}
