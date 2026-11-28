//! The lanes: each arm's p75 and 95% interval on one millisecond axis, with the guardrail.

use super::Theme;
use super::parts::rounded;
use crate::core::dashboard::{Dashboard, Lanes};
use crate::core::format::num;
use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Padding, Paragraph};

/// Rows the lanes need inside their border: guardrail line, two per arm, axis and its labels.
pub(super) fn lanes_height(d: &Dashboard) -> u16 {
    d.lanes.as_ref().map_or(1, |l| 3 + 2 * l.rows.len() as u16)
}

pub(super) fn lanes_block(f: &mut Frame, area: Rect, d: &Dashboard, gap: u16, t: &Theme) {
    let block = rounded(t)
        .title(Span::styled(" p75 page load by arm ", t.strong))
        .title(
            Line::from(Span::styled(
                " LCP · ● p75 · ━ 95% interval · ▶ guardrail ",
                t.dim,
            ))
            .right_aligned(),
        )
        .padding(Padding::horizontal(1));
    let inner = block.inner(area);
    f.render_widget(block, area);
    let Some(l) = &d.lanes else {
        f.render_widget(
            Paragraph::new(Span::styled("No arm has a p75 yet", t.dim)),
            inner,
        );
        return;
    };
    let rows = l.rows.len() as u16;
    let need = 3 + 2 * rows + gap * (rows + 1);
    let top = inner.y + inner.height.saturating_sub(need) / 2;
    let area = Rect::new(inner.x, top, inner.width, need.min(inner.height));
    draw_lanes(f.buffer_mut(), area, l, gap, t);
}

/// Sets `text` at (x, y) when the row is inside `area`; cells past the right edge are cut.
pub(super) fn put(buf: &mut Buffer, area: Rect, x: u16, y: u16, text: &str, style: Style) {
    if y < area.bottom() && x < area.right() {
        buf.set_stringn(x, y, text, usize::from(area.right() - x), style);
    }
}

/// `gap` blank rows go above each lane and above the axis.
pub(super) fn draw_lanes(buf: &mut Buffer, area: Rect, l: &Lanes, gap: u16, t: &Theme) {
    let label_w = l
        .rows
        .iter()
        .map(|r| r.arm.chars().count())
        .max()
        .unwrap_or(0)
        .min(14) as u16
        + 2;
    let x0 = area.x + label_w;
    let w = area.width.saturating_sub(label_w + 1);
    if w < 10 {
        return;
    }
    let col = |v: f64| x0 + l.axis.cell(v, w);
    let mut y = area.y;
    let guard_x = l.guard.as_ref().map(|(abs, _)| col(*abs));
    if let (Some((_, label)), Some(gx)) = (&l.guard, guard_x) {
        let text = format!("{label} ");
        let lx = gx.saturating_sub(text.chars().count() as u16).max(area.x);
        put(buf, area, lx, y, &text, t.rust);
        put(buf, area, gx, y, "┃", t.rust);
        put(buf, area, gx + 1, y, "▶", t.rust);
    }
    y += 1;
    for lane in &l.rows {
        if let Some(gx) = guard_x {
            for g in 0..gap {
                put(buf, area, gx, y + g, "┆", t.rust);
            }
        }
        y += gap;
        let style = if lane.control {
            t.strong
        } else {
            t.rust.patch(t.strong)
        };
        let p = col(lane.p75);
        let value = format!("{} ms", num(lane.p75));
        let vw = value.chars().count() as u16;
        let vx = p
            .saturating_sub(vw / 2)
            .clamp(x0, (x0 + w).saturating_sub(vw).max(x0));
        put(buf, area, vx, y, &value, style);
        if let Some(gx) = guard_x {
            put(buf, area, gx, y, "┆", t.rust);
        }
        y += 1;
        put(buf, area, area.x, y, &lane.arm, style);
        put(buf, area, x0, y, &"─".repeat(usize::from(w)), t.dim);
        if let Some(gx) = guard_x {
            put(buf, area, gx, y, "┆", t.rust);
        }
        let (lo, hi) = (
            l.axis.half_cell(lane.low, w),
            l.axis.half_cell(lane.high, w),
        );
        for c in lo / 2..=hi / 2 {
            let glyph = if c == lo / 2 && lo % 2 == 1 && c != hi / 2 {
                "╺"
            } else if c == hi / 2 && hi % 2 == 0 && c != lo / 2 {
                "╸"
            } else {
                "━"
            };
            put(buf, area, x0 + c, y, glyph, style);
        }
        put(buf, area, p, y, "●", style);
        y += 1;
    }
    if let Some(gx) = guard_x {
        for g in 0..gap {
            put(buf, area, gx, y + g, "┆", t.rust);
        }
    }
    y += gap;
    // axis: ticks on a rule, labels centred under them, a label dropped when it would touch the last
    put(buf, area, x0, y, &"─".repeat(usize::from(w)), t.dim);
    let mut free_from = x0;
    let ticks = l.axis.ticks(usize::from((w / 12).clamp(2, 8)));
    let last = ticks.len().saturating_sub(1);
    for (i, v) in ticks.iter().enumerate() {
        let x = col(*v);
        put(buf, area, x, y, "┬", t.dim);
        let label = if i == last {
            format!("{} ms", num(*v))
        } else {
            num(*v)
        };
        let lw = label.chars().count() as u16;
        let lx = x.saturating_sub(lw / 2).max(area.x);
        if lx >= free_from && lx + lw <= area.right() {
            put(buf, area, lx, y + 1, &label, t.dim);
            free_from = lx + lw + 1;
        }
    }
    if let Some(gx) = guard_x {
        put(buf, area, gx, y, "┴", t.rust);
    }
}
