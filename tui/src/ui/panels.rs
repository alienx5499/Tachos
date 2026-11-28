//! Facts, checks and the timing sheet.

use super::Theme;
use super::parts::{clip_end, mark, rounded};
use crate::core::dashboard::{Dashboard, Mark, SHEET_HEADER};
use crate::core::format::{bar, count};
use ratatui::Frame;
use ratatui::layout::{Constraint, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Cell, Padding, Paragraph, Row, Table, Wrap};

pub(super) fn facts_height(d: &Dashboard) -> u16 {
    d.meters.len() as u16 + 1
}

/// Check lines plus the health reasons wrapped to `width`.
pub(super) fn checks_height(d: &Dashboard, width: u16) -> u16 {
    let w = usize::from(width.max(1));
    let reasons: usize = d
        .health_reasons
        .iter()
        .map(|r| (r.chars().count() + 2).div_ceil(w))
        .sum();
    (d.checks.len() + reasons) as u16
}

pub(super) fn sheet_block(f: &mut Frame, area: Rect, d: &Dashboard, t: &Theme) {
    let widths: Vec<Constraint> = (0..SHEET_HEADER.len())
        .map(|c| {
            let widest = d
                .sheet
                .iter()
                .map(|r| r[c].chars().count())
                .max()
                .unwrap_or(0);
            Constraint::Length(widest.max(SHEET_HEADER[c].len()) as u16)
        })
        .collect();
    let rows = d.sheet.iter().map(|r| {
        Row::new(
            r.iter()
                .enumerate()
                .map(|(i, c)| Cell::from(c.clone()).style(if i == 0 { t.strong } else { t.ink })),
        )
    });
    let table = Table::new(rows, widths)
        .header(Row::new(SHEET_HEADER).style(t.dim))
        .column_spacing(2)
        .block(
            rounded(t)
                .title(Span::styled(" Timing sheet ", t.strong))
                .padding(Padding::horizontal(1)),
        );
    f.render_widget(table, area);
}

pub(super) fn facts_block(f: &mut Frame, area: Rect, d: &Dashboard, t: &Theme) {
    let block = rounded(t)
        .title(Span::styled(" Facts ", t.strong))
        .title(
            Line::from(Span::styled(format!(" {} enrolled ", d.enrolled), t.dim)).right_aligned(),
        )
        .padding(Padding::horizontal(1));
    let inner = block.inner(area);
    f.render_widget(block, area);
    let name_w = d
        .meters
        .iter()
        .map(|m| m.arm.chars().count())
        .max()
        .unwrap_or(3)
        .clamp(3, 12);
    let note_w = d
        .meters
        .iter()
        .map(|m| m.note.chars().count())
        .max()
        .unwrap_or(0);
    let num_w = d
        .meters
        .iter()
        .map(|m| count(m.measured).len())
        .max()
        .unwrap_or(1)
        .max(8);
    let used = name_w + 1 + num_w + 2 + 1 + note_w + 1;
    let bar_w = usize::from(inner.width).saturating_sub(used).min(24);
    let mut lines = vec![Line::styled(
        format!("{:<name_w$} {:>num_w$}", "arm", "measured"),
        t.dim,
    )];
    for m in &d.meters {
        let mut spans = vec![
            Span::styled(format!("{:<name_w$} ", m.arm), t.ink),
            Span::styled(format!("{:>num_w$} ", count(m.measured)), t.strong),
        ];
        if let (Some(fill), true) = (m.fill, bar_w >= 4) {
            spans.push(Span::styled("▕", t.dim));
            spans.push(Span::styled(bar(fill, bar_w), t.ink));
            spans.push(Span::styled("▏", t.dim));
        }
        spans.push(Span::styled(format!(" {}", m.note), t.dim));
        lines.push(Line::from(spans));
    }
    if inner.height as usize > lines.len() {
        lines.push(Line::styled(d.enrolled_by_arm.clone(), t.dim));
    }
    f.render_widget(Paragraph::new(lines), inner);
}

pub(super) fn checks_block(f: &mut Frame, area: Rect, d: &Dashboard, t: &Theme) {
    let block = rounded(t)
        .title(Span::styled(" Checks ", t.strong))
        .padding(Padding::horizontal(1));
    let inner = block.inner(area);
    f.render_widget(block, area);
    let name_w = d.checks.iter().map(|(n, _)| n.len()).max().unwrap_or(0);
    let mut lines: Vec<Line> = d
        .checks
        .iter()
        .map(|(name, s)| {
            let style = if s.mark == Mark::Problem {
                t.rust
            } else {
                t.ink
            };
            Line::from(vec![
                mark(s.mark, t),
                Span::styled(format!(" {name:<name_w$}  "), t.ink),
                Span::styled(s.text.clone(), style),
            ])
        })
        .collect();
    // reasons wrap when the box has the rows, else each keeps one line ending in "…"
    let wrap = checks_height(d, inner.width) <= inner.height;
    for reason in &d.health_reasons {
        let text = if wrap {
            reason.clone()
        } else {
            clip_end(reason, usize::from(inner.width.saturating_sub(2)))
        };
        lines.push(Line::from(vec![
            mark(Mark::Problem, t),
            Span::styled(format!(" {text}"), t.rust),
        ]));
    }
    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
}
