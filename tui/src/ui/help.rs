//! The ? overlay: keys and what the marks mean.

use super::Theme;
use super::parts::rounded;
use ratatui::Frame;
use ratatui::layout::{Constraint, Flex, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Padding, Paragraph};

pub(super) const KEYS: [(&str, &str); 5] = [
    ("r", "ask the guard now"),
    ("?", "open or close this help"),
    ("Esc", "close help, or quit"),
    ("q, Ctrl-C", "quit"),
    ("", ""),
];

pub(super) const LEGEND: [(&str, &str); 3] = [
    ("●", "p75 Largest Contentful Paint of the arm"),
    ("━", "its 95% interval"),
    ("┆▶", "guardrail: control p75 plus the allowed slowdown"),
];

pub(super) fn help(f: &mut Frame, area: Rect, t: &Theme) {
    let mut lines: Vec<Line> = KEYS
        .iter()
        .map(|(k, what)| {
            Line::from(vec![
                Span::styled(format!("{k:<10}"), t.key),
                Span::styled(*what, t.ink),
            ])
        })
        .collect();
    lines.extend(LEGEND.iter().map(|(k, what)| {
        Line::from(vec![
            Span::styled(format!("{k:<10}"), t.rust),
            Span::styled(*what, t.ink),
        ])
    }));
    let width = 64.min(area.width);
    let height = (lines.len() as u16 + 2).min(area.height);
    let [popup] = Layout::horizontal([Constraint::Length(width)])
        .flex(Flex::Center)
        .areas(area);
    let [popup] = Layout::vertical([Constraint::Length(height)])
        .flex(Flex::Center)
        .areas(popup);
    let block = rounded(t)
        .title(Span::styled(" Keys ", t.strong))
        .title(Line::from(Span::styled(" ? or Esc closes ", t.dim)).right_aligned())
        .padding(Padding::horizontal(1));
    f.render_widget(Clear, popup);
    f.render_widget(Paragraph::new(lines).block(block), popup);
}
