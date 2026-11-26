use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;

use super::super::protocol::{
    CreateSessionRequest, InterjectRequest, InterruptRequest, SessionInfo, ValidateWorkdirRequest,
    WorkdirInfo,
};
use super::super::state::WebServerState;
use super::{err500, resolve_dir, strip_verbatim};
use crate::agent::event::Interjection;
use crate::agent::{INIT_PLAN_MODE_MESSAGE, PromptExpansion};

#[derive(Deserialize)]
pub(super) struct SessionsQuery {
    work_dir: Option<String>,
    /// all=true: list every top-level session across work dirs (sidebar
    /// groups by directory)
    #[serde(default)]
    all: bool,
}

pub(super) async fn list_sessions(
    State(state): State<Arc<WebServerState>>,
    Query(q): Query<SessionsQuery>,
) -> Response {
    // One snapshot of the running set, to mark the sidebar live indicator
    let running_ids = state.buses.running_ids();
    if q.all {
        return match state.manager.storage().list_all_top_level_sessions().await {
            Ok(list) => Json(
                list.into_iter()
                    .map(|(s, dir)| SessionInfo {
                        running: running_ids.contains(&s.id),
                        id: s.id,
                        title: s.title,
                        model: s.model,
                        updated_at: s.updated_at,
                        work_dir: strip_verbatim(&dir),
                    })
                    .collect::<Vec<_>>(),
            )
            .into_response(),
            Err(e) => err500(e),
        };
    }

    // The storage layer matches work_dir variants (with/without the `\\?\`
    // prefix), so a single query suffices
    let requested = q
        .work_dir
        .unwrap_or_else(|| state.default_work_dir.display().to_string());
    match state
        .manager
        .storage()
        .list_top_level_sessions(&requested)
        .await
    {
        Ok(sessions) => Json(
            sessions
                .into_iter()
                .map(|s| SessionInfo {
                    running: running_ids.contains(&s.id),
                    id: s.id,
                    title: s.title,
                    model: s.model,
                    updated_at: s.updated_at,
                    work_dir: strip_verbatim(&requested),
                })
                .collect::<Vec<_>>(),
        )
        .into_response(),
        Err(e) => err500(e),
    }
}

pub(super) async fn create_session(
    State(state): State<Arc<WebServerState>>,
    Json(req): Json<CreateSessionRequest>,
) -> Response {
    let dir = resolve_dir(&state, req.work_dir.as_deref());
    let resolved = state.manager.resolved();
    let dir_str = dir.display().to_string();
    // Reuse the latest session while it is still blank (empty title = never
    // messaged) to avoid stacking empty sessions; pure storage ops — no
    // ChatSession instance needed
    let reuse = match state
        .manager
        .storage()
        .list_top_level_sessions(&dir_str)
        .await
    {
        Ok(list) => list.first().filter(|s| s.title.is_empty()).cloned(),
        Err(_) => None,
    };
    if let Some(latest) = reuse {
        return Json(SessionInfo {
            running: false,
            id: latest.id,
            title: String::new(),
            model: latest.model,
            updated_at: latest.updated_at,
            work_dir: strip_verbatim(&dir_str),
        })
        .into_response();
    }
    match state
        .manager
        .storage()
        .create_session(&resolved.display, &dir_str)
        .await
    {
        Ok(id) => Json(SessionInfo {
            running: false,
            id,
            title: String::new(),
            model: resolved.display.clone(),
            updated_at: String::new(),
            work_dir: strip_verbatim(&dir_str),
        })
        .into_response(),
        Err(e) => err500(e),
    }
}

pub(super) async fn get_session(
    State(state): State<Arc<WebServerState>>,
    Path(id): Path<String>,
) -> Response {
    match state.manager.storage().load_messages(&id).await {
        Ok(messages) => {
            // Plus the compaction-summary marker (frontend renders the divider)
            let summary = state
                .manager
                .storage()
                .get_compact_summary(&id)
                .await
                .ok()
                .flatten();
            // Subscribe cursor baseline: the durable watermark (history covers
            // everything <= head_seq); no bus = the server never ran a turn
            // for this session, head_seq stays 0
            let bus = state.buses.get(&id);
            #[derive(serde::Serialize)]
            struct SessionDetail {
                messages: Vec<crate::storage::StoredMessage>,
                #[serde(skip_serializing_if = "Option::is_none")]
                compact_summary: Option<String>,
                epoch: u64,
                head_seq: u64,
                running: bool,
            }
            Json(SessionDetail {
                messages,
                compact_summary: summary,
                epoch: bus.as_ref().map(|b| b.epoch()).unwrap_or(state.epoch),
                head_seq: bus.as_ref().map(|b| b.durable_seq()).unwrap_or(0),
                running: bus.is_some_and(|b| b.is_running()),
            })
            .into_response()
        }
        Err(e) => err500(e),
    }
}

/// Export a session as a self-contained HTML share file (reuses the `share`
/// module, same source as the TUI's /share). Content-Disposition pairs an
/// ASCII fallback name with a UTF-8 extension name (RFC 5987) to avoid
/// non-ASCII title encoding ambiguity across browsers.
pub(super) async fn export_session(
    State(state): State<Arc<WebServerState>>,
    Path(id): Path<String>,
) -> Response {
    match crate::share::export_session_html(state.manager.storage(), &id).await {
        Ok(export) => {
            let ascii_fallback = format!(
                "hailux-share-{}.html",
                id.chars().take(8).collect::<String>()
            );
            let utf8_name = format!("hailux-share-{}.html", percent_encode(&export.slug));
            let resp = axum::response::Response::builder()
                .header("Content-Type", "text/html; charset=utf-8")
                .header(
                    "Content-Disposition",
                    format!(
                        "attachment; filename=\"{ascii_fallback}\"; filename*=UTF-8''{utf8_name}"
                    ),
                )
                .body(axum::body::Body::from(export.html));
            match resp {
                Ok(r) => r,
                Err(e) => err500(color_eyre::eyre::eyre!(e.to_string())),
            }
        }
        Err(e) => err500(e),
    }
}

/// Percent-encode everything outside the RFC 3986 unreserved set, for the
/// filename* extension parameter.
pub(super) fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for byte in s.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

pub(super) async fn delete_session(
    State(state): State<Arc<WebServerState>>,
    Path(id): Path<String>,
) -> Response {
    // Evict the in-memory instance and flip its cancel flag first (a running
    // task is interrupted immediately), then delete the DB row. The registry
    // key is the session_id — no owner-dir lookup needed.
    state.manager.remove_session(&id);
    match state.manager.storage().delete_session(&id).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => err500(e),
    }
}

pub(super) async fn list_workdirs(State(state): State<Arc<WebServerState>>) -> Response {
    match state.manager.list_work_dirs().await {
        Ok(dirs) => Json(
            dirs.into_iter()
                .map(|d| WorkdirInfo {
                    path: strip_verbatim(&d.work_dir),
                })
                .collect::<Vec<_>>(),
        )
        .into_response(),
        Err(e) => err500(e),
    }
}

/// Server startup dir (canonical, verbatim prefix stripped) — the
/// frontend's initial project directory
pub(super) async fn get_default_workdir(State(state): State<Arc<WebServerState>>) -> Response {
    Json(WorkdirInfo {
        path: strip_verbatim(&state.default_work_dir.display().to_string()),
    })
    .into_response()
}

pub(super) async fn validate_workdir(Json(req): Json<ValidateWorkdirRequest>) -> Response {
    let path = std::path::Path::new(&req.path);
    if !path.is_dir() {
        return (StatusCode::NOT_FOUND, format!("目录不存在: {}", req.path)).into_response();
    }
    let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let s = canonical.to_string_lossy().to_string();
    let s = s.strip_prefix(r"\\?\").map(|x| x.to_string()).unwrap_or(s);
    Json(WorkdirInfo { path: s }).into_response()
}

// ── File mention search (@ completion) ───────────────────────

#[derive(Deserialize)]
pub(super) struct FilesQuery {
    q: String,
    work_dir: Option<String>,
}

pub(super) async fn search_files(
    State(state): State<Arc<WebServerState>>,
    Query(q): Query<FilesQuery>,
) -> Response {
    let dir = resolve_dir(&state, q.work_dir.as_deref());
    let keyword = q.q.to_lowercase();
    let root = dir.clone();

    let result = tokio::task::spawn_blocking(move || -> Vec<String> {
        let walker = ignore::WalkBuilder::new(&root)
            .hidden(false)
            .git_ignore(true)
            .git_exclude(true)
            .filter_entry(|e| {
                let name = e.file_name().to_string_lossy().to_lowercase();
                let ignored = crate::agent::IGNORED_DIRS.contains(&name.as_str())
                    || name == "node_modules"
                    || name == "target";
                !ignored
            })
            .build();
        let mut hits = Vec::new();
        for entry in walker.flatten() {
            let Ok(rel) = entry.path().strip_prefix(&root) else {
                continue;
            };
            let rel = rel.to_string_lossy().replace('\\', "/");
            if rel.is_empty() {
                continue;
            }
            let is_dir = entry.file_type().is_some_and(|ft| ft.is_dir());
            let rel = if is_dir { format!("{rel}/") } else { rel };
            if keyword.is_empty() || rel.to_lowercase().contains(&keyword) {
                hits.push(rel);
            }
        }
        hits.sort();
        hits.truncate(50);
        hits
    })
    .await;

    match result {
        Ok(files) => Json(files).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

// ── Runtime controls ─────────────────────────────────────────

pub(super) async fn interrupt(
    State(state): State<Arc<WebServerState>>,
    Json(req): Json<InterruptRequest>,
) -> Response {
    // Precise interrupt: locate the instance by session_id only (no session
    // lock; the cancel flag flips immediately)
    let Some(session_id) = req.session_id.as_deref() else {
        return (
            StatusCode::BAD_REQUEST,
            "缺少 session_id，无法定位要中断的会话",
        )
            .into_response();
    };
    if state.manager.interrupt_session(session_id) {
        StatusCode::OK.into_response()
    } else {
        // No instance = nothing running (a run always builds its instance
        // first; a stray interrupt on an idle instance is reset by the agent
        // at the next run start)
        (
            StatusCode::NOT_FOUND,
            "该会话没有运行中的任务（或服务器尚未加载它）",
        )
            .into_response()
    }
}

/// Mid-run interjection (POST /api/interject). The message waits in a per-run
/// channel and enters the agent context at the next loop boundary — the
/// current LLM stream / tool execution is never interrupted. Echoed back as
/// `UserMessage` (with client_id) once actually injected, so the submitting
/// tab removes its queued item only then. 409 = no active chat run.
pub(super) async fn interject(
    State(state): State<Arc<WebServerState>>,
    Json(req): Json<InterjectRequest>,
) -> Response {
    // Input validation: an empty message would poison the healthy run with a
    // content-less user turn; an empty client_id breaks the echo contract
    if req.client_id.trim().is_empty() {
        return (StatusCode::BAD_REQUEST, "client_id 不能为空").into_response();
    }
    if req.message.trim().is_empty() {
        return (StatusCode::BAD_REQUEST, "插话内容不能为空").into_response();
    }
    let attachments = match super::super::runner::convert_attachments(&req.attachments) {
        Ok(a) => a,
        Err(e) => return (StatusCode::BAD_REQUEST, e).into_response(),
    };
    // Prompt-style slash commands (/init, custom commands) expand here, at
    // submission time through the shared entry (plan-mode /init guard
    // included): the run task holds the session lock for its whole duration,
    // so ChatSession's registry is unreachable — scan the session's work_dir
    // live instead (same source as GET /api/commands and the run's own
    // re-scan). Plan mode is server-global (the run syncs it at its entry),
    // so the global flag is the run's effective value unless toggled mid-run.
    let expansion = match state
        .manager
        .storage()
        .get_session_work_dir(&req.session_id)
        .await
    {
        // A failed scan must not un-register `/init` — that would let the
        // plan-mode guard slip — so fall back to the builtins
        Ok(Some(dir)) => {
            let dir = std::path::Path::new(&dir);
            crate::agent::CommandRegistry::discover(dir)
                .unwrap_or_else(|_| crate::agent::CommandRegistry::builtins_only(dir))
                .expand_for_send(&req.message, state.manager.global_plan())
        }
        _ => PromptExpansion::NotACommand,
    };
    if expansion == PromptExpansion::InitBlockedInPlanMode {
        return (StatusCode::CONFLICT, INIT_PLAN_MODE_MESSAGE).into_response();
    }
    // The echo still shows the raw `/cmd` text; only the injected content is
    // expanded. Mention offsets are computed against the raw text; a rendered
    // template shifts them — drop them instead of emitting wrong ranges
    // (align with TUI interject_one).
    let (content, mentions) = match expansion {
        PromptExpansion::Rendered(rendered) => (rendered, Vec::new()),
        _ => (
            req.message.clone(),
            req.mentions
                .into_iter()
                .map(|m| crate::agent::event::Mention {
                    start: m.start,
                    end: m.end,
                    kind: m.kind,
                })
                .collect(),
        ),
    };
    let interjection = Interjection {
        client_id: req.client_id,
        content,
        attachments,
        mentions,
    };
    if state.manager.try_interject(&req.session_id, interjection) {
        StatusCode::OK.into_response()
    } else {
        // No instance / slot unset / receiver dropped (run over or compaction
        // run active — compaction does not open an interject channel) /
        // cancelling / bounded queue full (limit: 10 pending interjections)
        (
            StatusCode::CONFLICT,
            "该会话没有正在运行的对话任务，无法插话",
        )
            .into_response()
    }
}
