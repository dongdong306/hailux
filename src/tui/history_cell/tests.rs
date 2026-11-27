use super::ask_user_render::parse_ask_user_pairs;
use super::diff::{MAX_DISPLAY_DIFF_LINES, render_diff_from_json};
use super::task_cells::{task_items_from_args, task_outcomes_from_result};
use super::{HistoryCell, TaskStep, TaskToolCell, UserMessageCell, format_seconds};

fn spans_text(line: &ratatui::text::Line<'_>) -> String {
    line.spans.iter().map(|s| s.content.as_ref()).collect()
}

#[test]
fn user_message_cell_pending_marks_sending() {
    let cell = UserMessageCell {
        text: "hi".into(),
        plan_mode: false,
        mentions: vec![],
        images: vec![],
        pending: true,
    };
    let pending_key = cell.cache_key();
    let texts: Vec<String> = cell.display_lines(40).iter().map(spans_text).collect();
    assert_eq!(texts.first().map(String::as_str), Some("> hi"));
    assert_eq!(texts.last().map(String::as_str), Some("  [发送中]"));

    let plain = UserMessageCell {
        pending: false,
        ..cell
    };
    assert_ne!(pending_key, plain.cache_key());
}

#[test]
fn user_message_cell_colors_image_placeholders_and_mentions() {
    use super::{CHAT_FG, CHAT_FILE_MENTION, CHAT_IMAGE};
    let text = "看 [Image 1] 与 @src/a.rs 再看 [Image 2] #2".to_string();
    let mention_at = text.find("@src/a.rs").unwrap();
    let mentions = std::iter::once(mention_at..mention_at + "@src/a.rs".len()).collect::<Vec<_>>();
    let images = super::super::app::types::locate_image_placeholders(&text);
    let cell = UserMessageCell {
        text,
        plan_mode: false,
        mentions,
        images,
        pending: false,
    };
    let lines = cell.display_lines(80);
    assert_eq!(lines.len(), 1);
    let fgs: Vec<(String, Option<ratatui::style::Color>)> = lines[0]
        .spans
        .iter()
        .map(|s| (s.content.to_string(), s.style.fg))
        .collect();
    assert_eq!(
        fgs,
        vec![
            ("> ".into(), Some(CHAT_FG)),
            ("看 ".into(), Some(CHAT_FG)),
            ("[Image 1]".into(), Some(CHAT_IMAGE)),
            (" 与 ".into(), Some(CHAT_FG)),
            ("@src/a.rs".into(), Some(CHAT_FILE_MENTION)),
            (" 再看 ".into(), Some(CHAT_FG)),
            ("[Image 2] #2".into(), Some(CHAT_IMAGE)),
        ]
    );
    // Image ranges participate in the render cache key
    let keyed = cell.cache_key();
    let no_images = UserMessageCell {
        images: vec![],
        ..cell
    };
    assert_ne!(keyed, no_images.cache_key());
}

#[test]
fn user_message_cell_colors_skill_mentions_by_token_prefix() {
    use super::{CHAT_FG, CHAT_FILE_MENTION, CHAT_SKILL_MENTION};
    let text = "@skill: pdf 和 @src/a.rs".to_string();
    let skill_at = text.find("@skill: pdf").unwrap();
    let file_at = text.find("@src/a.rs").unwrap();
    let cell = UserMessageCell {
        text,
        plan_mode: false,
        mentions: vec![
            skill_at..skill_at + "@skill: pdf".len(),
            file_at..file_at + "@src/a.rs".len(),
        ],
        images: vec![],
        pending: false,
    };
    let fgs: Vec<(String, Option<ratatui::style::Color>)> = cell.display_lines(80)[0]
        .spans
        .iter()
        .map(|s| (s.content.to_string(), s.style.fg))
        .collect();
    assert_eq!(
        fgs,
        vec![
            ("> ".into(), Some(CHAT_FG)),
            ("@skill: pdf".into(), Some(CHAT_SKILL_MENTION)),
            (" 和 ".into(), Some(CHAT_FG)),
            ("@src/a.rs".into(), Some(CHAT_FILE_MENTION)),
        ]
    );
}

#[test]
fn user_message_cell_pending_dims_highlighted_spans() {
    use super::{CHAT_FILE_MENTION, CHAT_IMAGE};
    use ratatui::style::Modifier;
    let cell = UserMessageCell {
        text: "[Image 1] @a.rs".into(),
        plan_mode: false,
        mentions: vec![10..15],
        images: vec![0..9],
        pending: true,
    };
    let lines = cell.display_lines(40);
    let highlighted: Vec<_> = lines[0]
        .spans
        .iter()
        .filter(|s| s.style.fg == Some(CHAT_IMAGE) || s.style.fg == Some(CHAT_FILE_MENTION))
        .collect();
    assert_eq!(highlighted.len(), 2);
    assert!(
        highlighted
            .iter()
            .all(|s| s.style.add_modifier.contains(Modifier::DIM))
    );
}

#[test]
fn task_cell_running_single_agent_shows_recent_steps() {
    let cell = TaskToolCell {
        arguments: serde_json::json!({
            "tasks": [{"subagent": "general", "description": "d", "prompt": "p"}]
        })
        .to_string(),
        result: None,
        steps: vec![
            TaskStep {
                agent: Some("general".into()),
                summary: "Read a.rs".into(),
                is_done: true,
                index: Some(0),
            },
            TaskStep {
                agent: Some("general".into()),
                summary: "Grep x".into(),
                is_done: true,
                index: Some(0),
            },
            TaskStep {
                agent: Some("general".into()),
                summary: "Shell build".into(),
                is_done: false,
                index: Some(0),
            },
        ],
    };
    let texts: Vec<String> = cell.display_lines(100).iter().map(spans_text).collect();
    assert_eq!(texts.len(), 4);
    assert!(texts[0].contains("Delegating"));
    assert!(texts[0].contains("general"));
    assert!(texts[1].contains("├ ✓ Read a.rs"));
    assert!(texts[2].contains("├ ✓ Grep x"));
    assert!(texts[3].contains("└ ● Shell build"));
}

#[test]
fn task_cell_running_multi_agent_latest_action_per_agent() {
    let cell = TaskToolCell {
        arguments: serde_json::json!({
            "tasks": [
                {"subagent": "general", "description": "g", "prompt": "p"},
                {"subagent": "reviewer", "description": "r", "prompt": "p"}
            ]
        })
        .to_string(),
        result: None,
        steps: vec![
            TaskStep {
                agent: Some("general".into()),
                summary: "Read a.rs".into(),
                is_done: true,
                index: Some(0),
            },
            TaskStep {
                agent: Some("general".into()),
                summary: "Shell build".into(),
                is_done: false,
                index: Some(0),
            },
        ],
    };
    let texts: Vec<String> = cell.display_lines(100).iter().map(spans_text).collect();
    assert_eq!(texts.len(), 3);
    assert!(texts[1].contains("general"));
    assert!(texts[1].contains("Shell build"));
    // reviewer has no steps → shows description
    assert!(texts[2].contains("reviewer"));
    assert!(texts[2].contains("r"));
}

#[test]
fn subagent_step_summary_includes_verb_prefix() {
    let read_args = serde_json::json!({"file_path": "src/main.rs"}).to_string();
    assert_eq!(
        super::subagent_step_summary("read", &read_args),
        "Read src/main.rs"
    );
    let grep_args = serde_json::json!({"pattern": "TODO", "path": "src"}).to_string();
    assert_eq!(
        super::subagent_step_summary("grep", &grep_args),
        "Searched \"TODO\" in src"
    );
    let shell_args = serde_json::json!({"command_string": "cargo build"}).to_string();
    assert_eq!(
        super::subagent_step_summary("shell", &shell_args),
        "Ran cargo build"
    );
}

#[test]
fn task_items_prefers_description_over_prompt() {
    let args = serde_json::json!({
        "tasks": [
            {"subagent": "general", "description": "find todos", "prompt": "long prompt"},
            {"subagent": "reviewer", "prompt": "review this code please"}
        ]
    });
    let items = task_items_from_args(&args);
    assert_eq!(items[0], ("general".into(), "find todos".into()));
    assert_eq!(items[1].0, "reviewer");
    assert_eq!(items[1].1, "review this code please");
}

#[test]
fn task_items_empty_args_fallback() {
    let items = task_items_from_args(&serde_json::json!({}));
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].0, "subagent");
}

#[test]
fn task_outcomes_wrapped_and_failed_blocks() {
    let result = "<tasks count=\"3\">\n\
            <task subagent=\"general\" task_id=\"id-1\" state=\"completed\">\n\
            <task_result>\nfirst line\nsecond line\n</task_result>\n</task>\n\
            <task subagent=\"reviewer\" state=\"failed\">\n\
            <error>\nboom\n</error>\n</task>\n\
            <task subagent=\"researcher\" task_id=\"id-3\" state=\"completed\">\n\
            <task_result>\n\n</task_result>\n</task>\n\
            </tasks>";
    let outcomes = task_outcomes_from_result(result);
    assert_eq!(outcomes.len(), 3);
    assert!(outcomes[0].ok);
    assert_eq!(outcomes[0].first_line, "first line");
    assert!(!outcomes[1].ok);
    assert_eq!(outcomes[1].first_line, "boom");
    assert!(outcomes[2].ok);
    assert_eq!(outcomes[2].first_line, "(no output)");
}

#[test]
fn task_outcomes_single_unwrapped_block() {
    let result = "<task subagent=\"general\" task_id=\"id-1\" state=\"completed\">\n<task_result>\nhello\n</task_result>\n</task>";
    let outcomes = task_outcomes_from_result(result);
    assert_eq!(outcomes.len(), 1);
    assert!(outcomes[0].ok);
    assert_eq!(outcomes[0].first_line, "hello");
}

fn line_texts(lines: &[ratatui::text::Line<'_>]) -> Vec<String> {
    lines
        .iter()
        .map(|l| {
            l.spans
                .iter()
                .map(|s| s.content.as_ref())
                .collect::<String>()
        })
        .collect()
}

#[test]
fn renders_hunk_format_diff() {
    let json = serde_json::json!({
        "format": "diff",
        "path": "src/main.rs",
        "additions": 1,
        "deletions": 1,
        "old_lines": 10,
        "new_lines": 10,
        "is_new_file": false,
        "truncated": false,
        "hunks": [{
            "old_start": 2,
            "new_start": 2,
            "changes": [[" ", "a"], ["-", "b"], ["+", "B"], [" ", "c"]]
        }]
    })
    .to_string();
    let lines = render_diff_from_json(&json, 100);
    let texts = line_texts(&lines);
    assert!(
        texts
            .iter()
            .any(|t| t.contains("main.rs") && t.contains("(+1 -1)"))
    );
    // Line numbers advance consecutively starting from old_start/new_start=2:
    // context(a)=2 → delete(b)=old 3 → insert(B)=new 3 → context(c)=new 4
    assert!(texts.iter().any(|t| t.contains("-b")));
    assert!(texts.iter().any(|t| t.contains("+B")));
    let del = texts.iter().find(|t| t.contains("-b")).unwrap();
    assert_eq!(del.trim_end(), "     3 -b");
    let ins = texts.iter().find(|t| t.contains("+B")).unwrap();
    assert_eq!(ins.trim_end(), "     3 +B");
}

#[test]
fn renders_hunk_format_new_file() {
    let json = serde_json::json!({
        "format": "diff",
        "path": "new.txt",
        "additions": 3,
        "deletions": 0,
        "old_lines": 0,
        "new_lines": 3,
        "is_new_file": true,
        "hunks": [{
            "old_start": null,
            "new_start": 1,
            "changes": [["+", "x"], ["+", "y"]]
        }]
    })
    .to_string();
    let lines = render_diff_from_json(&json, 100);
    let texts = line_texts(&lines);
    assert!(texts.iter().any(|t| t.contains("(+3 new file)")));
    // New-file lines: no old line numbers, numbering advances from new_start=1
    let first = texts.iter().find(|t| t.contains("+x")).unwrap();
    assert!(
        first.contains("1"),
        "new file line numbers start at 1: {first}"
    );
}

#[test]
fn renders_hunk_format_display_cap() {
    // Storage is unlimited, but rendering shows at most MAX_DISPLAY_DIFF_LINES lines
    let changes: Vec<serde_json::Value> = (0..60)
        .map(|i| serde_json::json!(["+", format!("line{i}")]))
        .collect();
    let json = serde_json::json!({
        "format": "diff",
        "path": "big.txt",
        "additions": 60,
        "deletions": 0,
        "old_lines": 0,
        "new_lines": 60,
        "is_new_file": true,
        "hunks": [{"old_start": null, "new_start": 1, "changes": changes}]
    })
    .to_string();
    let lines = render_diff_from_json(&json, 100);
    let texts = line_texts(&lines);
    let shown = texts.iter().filter(|t| t.contains("+line")).count();
    assert_eq!(shown, MAX_DISPLAY_DIFF_LINES);
    assert!(texts.iter().any(|t| t.contains("truncated")));
}

#[test]
fn renders_legacy_format_diff() {
    // Legacy format (no format field): existing data still goes through full old/new
    // text + on-the-fly TextDiff
    let json = serde_json::json!({
        "old": "a\nb\nc\n",
        "new": "a\nB\nc\n",
        "path": "legacy.rs",
    })
    .to_string();
    let lines = render_diff_from_json(&json, 100);
    let texts = line_texts(&lines);
    assert!(texts.iter().any(|t| t.contains("legacy.rs")));
    assert!(texts.iter().any(|t| t.contains("-b")));
    assert!(texts.iter().any(|t| t.contains("+B")));
}

#[test]
fn format_seconds_zero() {
    assert_eq!(format_seconds(0), "0.0");
}

#[test]
fn format_seconds_exact_second() {
    assert_eq!(format_seconds(1000), "1.0");
}

#[test]
fn format_seconds_subsecond() {
    assert_eq!(format_seconds(550), "0.6");
}

#[test]
fn format_seconds_large() {
    assert_eq!(format_seconds(12_345), "12.3");
}

#[test]
fn parse_ask_user_pairs_escape_roundtrip() {
    // ask_escape escaping (`\` and `"`) → parse_ask_user_pairs restores losslessly
    let cases = [
        ("简单问题", "D:\\project\\hailux"),
        ("含引号 \" 和反斜杠 \\", "尾部反斜杠\\"),
        ("路径", "C:\\Users\\name\\"),
    ];
    for (q, a) in cases {
        let formatted = format!(
            "\"{}\"=\"{}\"",
            super::super::ask_user::ask_escape(q),
            super::super::ask_user::ask_escape(a)
        );
        let pairs = parse_ask_user_pairs(&formatted);
        assert_eq!(
            pairs,
            vec![(q.to_string(), a.to_string())],
            "input: {formatted}"
        );
    }
}

#[test]
fn parse_ask_user_pairs_multiple_and_legacy() {
    // Multiple pairs joined by commas + legacy format (only \" escaping) compat
    let s = "\"q1\"=\"a1\", \"q2\"=\"Unanswered\", \"say \\\"hi\\\"\"=\"ok\"";
    assert_eq!(
        parse_ask_user_pairs(s),
        vec![
            ("q1".to_string(), "a1".to_string()),
            ("q2".to_string(), "Unanswered".to_string()),
            ("say \"hi\"".to_string(), "ok".to_string()),
        ]
    );
}

#[test]
fn parse_ask_user_pairs_custom_answer_roundtrip() {
    // format_ask_reply's [Custom input] marker survives the pair parser verbatim,
    // including answers containing quotes/backslashes
    use crate::agent::event::{QuestionInfo, QuestionOption};
    let q = QuestionInfo {
        question: "Visual style?".to_string(),
        header: "Style".to_string(),
        options: vec![QuestionOption {
            label: "Minimal".to_string(),
            description: String::new(),
        }],
    };
    let reply = super::super::ask_user::format_ask_reply(
        &[q],
        &[Some("dark \\ \"neon\" theme".to_string())],
    );
    assert_eq!(
        parse_ask_user_pairs(&reply),
        vec![(
            "Visual style?".to_string(),
            "[Custom input] dark \\ \"neon\" theme".to_string(),
        )]
    );
}
