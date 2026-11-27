use ratatui::prelude::*;
use std::collections::hash_map::DefaultHasher;
use std::hash::Hash;
use unicode_width::UnicodeWidthStr;

use crate::tui::event::TaskStatus;
use crate::tui::markdown;

use super::{
    CHAT_FG, CHAT_FILE_MENTION, CHAT_IMAGE, CHAT_SKILL_MENTION, HistoryCell, PLAN_BADGE,
    SENDING_TAG, finish_hasher, wrap_text,
};

/// Session header card: rounded border showing model name and working directory
pub(crate) struct SessionHeaderCell {
    pub model_name: String,
    pub version: String,
    pub directory: String,
}

impl HistoryCell for SessionHeaderCell {
    fn cache_key(&self) -> u64 {
        let mut h = DefaultHasher::new();
        self.model_name.hash(&mut h);
        self.version.hash(&mut h);
        self.directory.hash(&mut h);
        finish_hasher(h)
    }

    fn display_lines(&self, width: u16) -> Vec<Line<'static>> {
        let max_inner = 56.min(width as usize).saturating_sub(4);
        let mut lines = Vec::new();

        let title = format!(" >_ hailux {}", self.version);
        let model_line = format!(" model:    {}", self.model_name);
        let dir_display = if self.directory.chars().count() > max_inner - 12 {
            let cut = max_inner - 15;
            let chars: Vec<char> = self.directory.chars().collect();
            let start = chars.len().saturating_sub(cut);
            let truncated: String = chars[start..].iter().collect();
            format!("...{}", truncated)
        } else {
            self.directory.clone()
        };
        let dir_line = format!(" directory: {}", dir_display);

        let title_w = UnicodeWidthStr::width(title.as_str());
        let model_w = UnicodeWidthStr::width(model_line.as_str());
        let dir_w = UnicodeWidthStr::width(dir_line.as_str());

        let inner_w = [title_w, model_w, dir_w]
            .into_iter()
            .max()
            .unwrap()
            .max(max_inner);

        let border_top = format!("╭{}╮", "─".repeat(inner_w + 2));
        let border_bot = format!("╰{}╯", "─".repeat(inner_w + 2));

        let dim = Style::default().fg(Color::Gray);
        let bold = Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD);

        lines.push(Line::from(Span::styled(border_top, dim)));
        lines.push(Line::from(vec![
            Span::styled("│ ", dim),
            Span::styled(title.clone(), bold),
            Span::styled(format!(" {}│", " ".repeat(inner_w - title_w)), dim),
        ]));
        lines.push(Line::from(vec![
            Span::styled("│ ", dim),
            Span::styled(model_line.clone(), Style::default().fg(Color::White)),
            Span::styled(format!(" {}│", " ".repeat(inner_w - model_w)), dim),
        ]));
        lines.push(Line::from(vec![
            Span::styled("│ ", dim),
            Span::styled(dir_line.clone(), Style::default().fg(Color::White)),
            Span::styled(format!(" {}│", " ".repeat(inner_w - dir_w)), dim),
        ]));
        lines.push(Line::from(Span::styled(border_bot, dim)));

        lines
    }
}

/// User message: "> " prefix + white text; mention and image-placeholder
/// ranges rendered in their highlight colors
pub(crate) struct UserMessageCell {
    pub text: String,
    pub plan_mode: bool,
    pub mentions: Vec<std::ops::Range<usize>>,
    /// Byte ranges of `[Image N]` placeholders — the text is the only
    /// positional record of attachments (see `locate_image_placeholders`)
    pub images: Vec<std::ops::Range<usize>>,
    /// Optimistic interjection bubble not yet confirmed by the echo:
    /// dimmed text plus a trailing [发送中] marker line
    pub pending: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Highlight {
    Mention,
    SkillMention,
    Image,
}

impl Highlight {
    fn color(self) -> Color {
        match self {
            Highlight::Mention => CHAT_FILE_MENTION,
            Highlight::SkillMention => CHAT_SKILL_MENTION,
            Highlight::Image => CHAT_IMAGE,
        }
    }
}

/// Storage keeps mention ranges only; an `@skill: <name>` token carries its
/// kind in the text itself, so the range's prefix decides the color
const SKILL_MENTION_PREFIX: &str = "@skill:";

impl UserMessageCell {
    fn highlight_at(&self, off: usize) -> Option<Highlight> {
        if let Some(r) = self.mentions.iter().find(|r| off >= r.start && off < r.end) {
            let is_skill = self.text[r.clone()].starts_with(SKILL_MENTION_PREFIX);
            return Some(if is_skill {
                Highlight::SkillMention
            } else {
                Highlight::Mention
            });
        }
        let within = |ranges: &[std::ops::Range<usize>]| {
            ranges.iter().any(|r| off >= r.start && off < r.end)
        };
        if within(&self.images) {
            Some(Highlight::Image)
        } else {
            None
        }
    }

    fn wrap_with_highlights(&self, max_width: u16) -> Vec<Vec<(&str, Option<Highlight>)>> {
        let mut lines: Vec<Vec<(&str, Option<Highlight>)>> = vec![Vec::new()];
        let mut cur_w: u16 = 0;
        let mut chunk_start = 0usize;
        let mut chunk_highlight = self.highlight_at(0);
        for (off, ch) in self.text.char_indices() {
            let highlight = self.highlight_at(off);
            let ch_w = unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0) as u16;
            let wrap = cur_w + ch_w > max_width && cur_w > 0;
            if highlight != chunk_highlight || wrap {
                lines
                    .last_mut()
                    .expect("至少存在一行")
                    .push((&self.text[chunk_start..off], chunk_highlight));
                chunk_start = off;
                chunk_highlight = highlight;
            }
            if wrap {
                lines.push(Vec::new());
                cur_w = 0;
            }
            cur_w += ch_w;
        }
        if chunk_start < self.text.len() {
            lines
                .last_mut()
                .expect("至少存在一行")
                .push((&self.text[chunk_start..], chunk_highlight));
        }
        lines
    }
}

impl HistoryCell for UserMessageCell {
    fn cache_key(&self) -> u64 {
        let mut h = DefaultHasher::new();
        self.text.hash(&mut h);
        self.plan_mode.hash(&mut h);
        self.mentions.hash(&mut h);
        self.images.hash(&mut h);
        self.pending.hash(&mut h);
        finish_hasher(h)
    }

    fn display_lines(&self, width: u16) -> Vec<Line<'static>> {
        let prefix = "> ";
        let prefix_w = UnicodeWidthStr::width(prefix) as u16;
        let content_w = width.saturating_sub(prefix_w);

        let bar_color = if self.plan_mode { PLAN_BADGE } else { CHAT_FG };
        // Pending bubbles read as "not yet delivered": dim instead of bold,
        // highlighted spans included
        let emphasis = if self.pending {
            Modifier::DIM
        } else {
            Modifier::BOLD
        };
        let prefix_style = Style::default().fg(bar_color).add_modifier(emphasis);
        let text_style = Style::default().fg(CHAT_FG).add_modifier(emphasis);

        let mut lines = Vec::new();
        for (i, chunks) in self.wrap_with_highlights(content_w).into_iter().enumerate() {
            let mut spans = Vec::new();
            if i == 0 {
                spans.push(Span::styled(prefix.to_string(), prefix_style));
            } else {
                spans.push(Span::raw("  "));
            }
            for (chunk, highlight) in chunks {
                let style = match highlight {
                    Some(h) => Style::default().fg(h.color()).add_modifier(emphasis),
                    None => text_style,
                };
                spans.push(Span::styled(chunk.to_string(), style));
            }
            lines.push(Line::from(spans));
        }
        if self.pending {
            lines.push(Line::from(Span::styled(
                SENDING_TAG.to_string(),
                Style::default().fg(Color::DarkGray),
            )));
        }
        lines
    }
}

/// Assistant message (Markdown rendering)
pub(crate) struct AgentMarkdownCell {
    pub text: String,
}

impl HistoryCell for AgentMarkdownCell {
    fn cache_key(&self) -> u64 {
        let mut h = DefaultHasher::new();
        self.text.hash(&mut h);
        finish_hasher(h)
    }

    fn display_lines(&self, width: u16) -> Vec<Line<'static>> {
        let content_w = width.saturating_sub(2);
        let md_lines = markdown::render_markdown(&self.text, content_w);

        let mut lines = Vec::new();
        for (i, md_line) in md_lines.iter().enumerate() {
            let mut spans = Vec::new();
            if i == 0 {
                spans.push(Span::styled("• ", Style::default().fg(Color::DarkGray)));
            } else {
                spans.push(Span::raw("  ".to_string()));
            }
            spans.extend(md_line.spans.iter().cloned());
            lines.push(Line::from(spans));
        }
        if lines.is_empty() {
            lines.push(Line::from(""));
        }
        lines
    }
}

/// Help tooltip
pub(crate) struct TooltipCell {
    pub text: String,
}

impl HistoryCell for TooltipCell {
    fn cache_key(&self) -> u64 {
        let mut h = DefaultHasher::new();
        self.text.hash(&mut h);
        finish_hasher(h)
    }

    fn display_lines(&self, width: u16) -> Vec<Line<'static>> {
        let wrapped = wrap_text(&self.text, width.saturating_sub(2));
        let mut lines = Vec::new();
        for line in wrapped {
            lines.push(Line::from(Span::styled(
                format!("  {}", line),
                Style::default().fg(Color::DarkGray),
            )));
        }
        lines
    }
}

/// Completion timing marker
pub(crate) struct DoneCell {
    pub total_ms: u64,
    pub model: String,
    pub status: TaskStatus,
    pub plan_mode: bool,
}

impl HistoryCell for DoneCell {
    fn cache_key(&self) -> u64 {
        let mut h = DefaultHasher::new();
        self.total_ms.hash(&mut h);
        self.model.hash(&mut h);
        self.status.hash(&mut h);
        self.plan_mode.hash(&mut h);
        finish_hasher(h)
    }

    fn display_lines(&self, _width: u16) -> Vec<Line<'static>> {
        let (icon, label, icon_color, text_color) = match self.status {
            TaskStatus::Completed => (
                "◆",
                "Done",
                if self.plan_mode {
                    PLAN_BADGE
                } else {
                    Color::Cyan
                },
                Color::DarkGray,
            ),
            TaskStatus::Interrupted => ("◇", "Interrupted", Color::Yellow, Color::DarkGray),
            TaskStatus::Error => ("◆", "Error", Color::Red, Color::DarkGray),
        };
        let icon_style = Style::default().fg(icon_color);
        let text_style = Style::default().fg(text_color).add_modifier(Modifier::DIM);
        vec![Line::from(vec![
            Span::styled(format!("{icon} "), icon_style),
            Span::styled(
                format!(
                    "{} · {} · {:.1}s",
                    label,
                    self.model,
                    self.total_ms as f64 / 1000.0
                ),
                text_style,
            ),
        ])]
    }
}

/// Reasoning (chain-of-thought) message: dim + italic style
pub(crate) struct ReasoningCell {
    pub text: String,
    pub collapsed: bool,
    pub think_ms: Option<u64>,
    pub thinking_started_at: Option<std::time::Instant>,
}

const COLLAPSED_PREVIEW_LINES: usize = 6;

impl HistoryCell for ReasoningCell {
    fn cache_key(&self) -> u64 {
        let mut h = DefaultHasher::new();
        self.text.hash(&mut h);
        self.collapsed.hash(&mut h);
        self.think_ms.hash(&mut h);
        if let Some(t) = self.thinking_started_at {
            t.elapsed().as_secs().saturating_div(3).hash(&mut h);
        }
        finish_hasher(h)
    }

    fn display_lines(&self, width: u16) -> Vec<Line<'static>> {
        let content_w = width.saturating_sub(2);
        let style = Style::default().dim().italic();

        // Title line: ◈ Thinking (live timer) / ◈ Thought (final elapsed time)
        let title = if let Some(ms) = self.think_ms {
            format!("◈ Thought ({:.1}s)", ms as f64 / 1000.0)
        } else if let Some(t) = self.thinking_started_at {
            format!("◈ Thinking ({:.1}s)", t.elapsed().as_secs_f64())
        } else {
            "◈ Thinking".to_string()
        };
        let title_style = Style::default()
            .fg(Color::DarkGray)
            .add_modifier(Modifier::BOLD);
        let mut lines = vec![Line::from(Span::styled(title, title_style))];

        if self.collapsed {
            let total_text_lines = self.text.lines().count();

            if total_text_lines <= COLLAPSED_PREVIEW_LINES {
                // Show in full with no bullet prefix (◈ is already taken by the title)
                let md_lines = markdown::render_markdown(&self.text, content_w);
                for md_line in &md_lines {
                    let mut spans = vec![Span::styled("  ".to_string(), style)];
                    spans.extend(
                        md_line
                            .spans
                            .iter()
                            .map(|s| Span::styled(s.content.clone(), s.style.patch(style))),
                    );
                    lines.push(Line::from(spans));
                }
                return lines;
            }

            // Truncated preview
            let preview_text: String = self.text.chars().take(1200).collect();
            let md_lines = markdown::render_markdown(&preview_text, content_w);
            for md_line in md_lines.iter().take(COLLAPSED_PREVIEW_LINES) {
                let mut spans = vec![Span::styled("  ".to_string(), style)];
                spans.extend(
                    md_line
                        .spans
                        .iter()
                        .map(|s| Span::styled(s.content.clone(), s.style.patch(style))),
                );
                lines.push(Line::from(spans));
            }
            let remaining = total_text_lines.saturating_sub(COLLAPSED_PREVIEW_LINES);
            let hint = format!("  ... 剩余约 {} 行 (Ctrl+O 展开)", remaining);
            lines.push(Line::from(Span::styled(
                hint,
                Style::default().fg(Color::DarkGray),
            )));
        } else {
            let total_text_lines = self.text.lines().count();
            let md_lines = markdown::render_markdown(&self.text, content_w);
            for md_line in &md_lines {
                let mut spans = vec![Span::styled("  ".to_string(), style)];
                spans.extend(
                    md_line
                        .spans
                        .iter()
                        .map(|s| Span::styled(s.content.clone(), s.style.patch(style))),
                );
                lines.push(Line::from(spans));
            }
            if total_text_lines > COLLAPSED_PREVIEW_LINES {
                lines.push(Line::from(Span::styled(
                    "  ... Ctrl+O 收起",
                    Style::default().fg(Color::DarkGray),
                )));
            }
        }

        lines
    }
}

pub(super) struct DividerCell {
    pub(super) label: String,
    pub(super) hash_seed: u64,
}

impl HistoryCell for DividerCell {
    fn cache_key(&self) -> u64 {
        let mut h = DefaultHasher::new();
        self.label.hash(&mut h);
        self.hash_seed.hash(&mut h);
        finish_hasher(h)
    }

    fn display_lines(&self, width: u16) -> Vec<Line<'static>> {
        let dim = Style::default()
            .fg(Color::DarkGray)
            .add_modifier(Modifier::DIM);

        let label_w = UnicodeWidthStr::width(self.label.as_str());
        let total_w = width as usize;

        if label_w >= total_w {
            vec![Line::from(Span::styled(self.label.to_string(), dim))]
        } else {
            vec![Line::from(vec![
                Span::styled(self.label.to_string(), dim),
                Span::styled("─".repeat(total_w - label_w), dim),
            ])]
        }
    }
}
