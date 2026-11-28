//! Small pieces every part of the watch screen shares.

use super::Theme;
use crate::core::dashboard::{Mark, Status};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType};

pub(super) fn rounded(t: &Theme) -> Block<'static> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(t.border)
}

pub(super) fn mark(m: Mark, t: &Theme) -> Span<'static> {
    match m {
        Mark::Fine => Span::styled("✓", t.strong),
        Mark::Waiting => Span::styled("◷", t.dim),
        Mark::Problem => Span::styled("▶", t.rust.patch(t.strong)),
    }
}

/// `text` cut to `max` characters, ending in "…" when cut.
pub(super) fn clip_end(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// `text` cut to its last `max` characters, starting with "…" when cut.
pub(super) fn clip_start(text: &str, max: usize) -> String {
    let n = text.chars().count();
    if n <= max {
        return text.to_string();
    }
    let mut out = String::from("…");
    out.extend(text.chars().skip(n + 1 - max.max(1)));
    out
}

pub(super) fn status_line(s: &Status, t: &Theme) -> Line<'static> {
    Line::from(vec![
        mark(s.mark, t),
        Span::raw(" "),
        Span::styled(s.text.clone(), t.ink),
    ])
}
