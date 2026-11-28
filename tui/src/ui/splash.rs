//! Draws one splash frame: the stopwatch on a braille canvas, the lettering under it, a caption.

use super::{Theme, art};
use crate::core::splash::{Stopwatch, lettering};
use crate::core::title::Title;
use ratatui::Frame;
use ratatui::layout::{Alignment, Rect};
use ratatui::style::Color;
use ratatui::symbols::Marker;
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::widgets::canvas::{Canvas, Context, Line as Stroke};
use std::f64::consts::TAU;

/// Dial sizes in cells, largest first.
const DIALS: [(u16, u16); 3] = [(32, 16), (24, 12), (16, 8)];
/// Width of the plain half-block lettering, the fallback on narrow screens.
const PLAIN_W: u16 = 35;
/// Narrowest screen the designed lettering shows on.
const ART_MIN_W: u16 = 72;

/// Which lettering goes under the dial.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Art {
    /// The designed lettering with its reflection.
    Full,
    /// The designed lettering alone, for short screens.
    Top,
    /// The plain half-block name, for narrow screens.
    Plain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fit {
    pub dial: (u16, u16),
    pub art: Art,
}

/// Width and rows the lettering takes; `None` when the designed one is unavailable.
fn art_size(art: Art) -> Option<(u16, u16)> {
    match art {
        Art::Full => Title::get().map(|t| (t.width, t.height)),
        Art::Top => Title::get().map(|t| (t.width, t.lettering_rows())),
        Art::Plain => Some((PLAIN_W, 4)),
    }
}

/// The fullest lettering a screen has room for, under the largest dial that still fits; None
/// when nothing fits (the splash is skipped). Rows: dial, gap, lettering, gap, caption, spare.
pub fn fits(width: u16, height: u16) -> Option<Fit> {
    [Art::Full, Art::Top, Art::Plain]
        .into_iter()
        .find_map(|art| {
            let (aw, ah) = art_size(art)?;
            let min_w = if art == Art::Plain {
                aw + 4
            } else {
                ART_MIN_W.max(aw + 4)
            };
            let dial = DIALS
                .into_iter()
                .find(|&(w, h)| width >= min_w.max(w + 4) && height >= h + ah + 4)?;
            Some(Fit { dial, art })
        })
}

pub fn draw(f: &mut Frame, s: &Stopwatch, caption: &str, t: &Theme) {
    let area = f.area();
    let Some(Fit {
        dial: (dw, dh),
        art,
    }) = fits(area.width, area.height)
    else {
        return;
    };
    let Some((aw, ah)) = art_size(art) else {
        return;
    };
    let total = dh + 1 + ah + 1 + 1;
    let top = area.y + area.height.saturating_sub(total) / 2;
    let centre = |w: u16| area.x + area.width.saturating_sub(w) / 2;
    let ink = t.ink.fg.unwrap_or(Color::Reset);
    let rust = t.rust.fg.unwrap_or(Color::Reset);
    let canvas = Canvas::default()
        .marker(Marker::Braille)
        .x_bounds([-1.3, 1.3])
        .y_bounds([-1.3, 1.3])
        .paint(|ctx| stopwatch(ctx, s, ink, rust));
    f.render_widget(canvas, Rect::new(centre(dw), top, dw, dh));

    let title_y = top + dh + 1;
    match (art, Title::get()) {
        (Art::Full | Art::Top, Some(title)) => {
            let reflection = (art == Art::Full).then_some(s.reflection);
            let cells = title.cells(s.title, reflection);
            art::paint(f.buffer_mut(), title, cells, (centre(aw), title_y), t.depth);
        }
        _ => plain(
            f,
            s.title,
            Rect::new(centre(aw), title_y, aw.min(area.width), ah),
            t,
        ),
    }
    if s.reflection >= 1.0 {
        f.render_widget(
            Paragraph::new(Span::styled(caption.to_string(), t.dim)).alignment(Alignment::Center),
            Rect::new(area.x, title_y + ah + 1, area.width, 1),
        );
    }
}

/// The plain name wiping in, its newest column glowing rust until the wipe is done.
fn plain(f: &mut Frame, share: f64, area: Rect, t: &Theme) {
    let shown = (share * f64::from(PLAIN_W)).ceil() as usize;
    let rows: Vec<Line> = lettering()
        .into_iter()
        .map(|row| {
            let mut spans: Vec<Span> = vec![Span::styled(
                row.chars()
                    .take(shown.saturating_sub(1))
                    .collect::<String>(),
                t.strong,
            )];
            if shown > 0 {
                let edge: String = row.chars().skip(shown - 1).take(1).collect();
                let style = if shown < usize::from(PLAIN_W) {
                    t.rust
                } else {
                    t.strong
                };
                spans.push(Span::styled(edge, style));
            }
            Line::from(spans)
        })
        .collect();
    f.render_widget(Paragraph::new(rows), area);
}

/// A point at `turns` clockwise from 12 o'clock, `r` from the dial centre.
fn polar(turns: f64, r: f64) -> (f64, f64) {
    let a = turns * TAU;
    (r * a.sin(), CY + r * a.cos())
}

const CY: f64 = -0.22;
const R: f64 = 0.85;

fn stroke(ctx: &mut Context, (x1, y1): (f64, f64), (x2, y2): (f64, f64), color: Color) {
    ctx.draw(&Stroke {
        x1,
        y1,
        x2,
        y2,
        color,
    });
}

fn stopwatch(ctx: &mut Context, s: &Stopwatch, ink: Color, rust: Color) {
    let steps = (s.ring * 96.0).round() as usize;
    for i in 0..steps {
        let (a, b) = (i as f64 / 96.0, (i + 1) as f64 / 96.0);
        // two strokes a hair apart give the rim some weight
        stroke(ctx, polar(a, R), polar(b, R), ink);
        stroke(ctx, polar(a, R - 0.035), polar(b, R - 0.035), ink);
    }
    for i in 0..s.ticks {
        let at = i as f64 / 12.0;
        let inner = if i % 3 == 0 { 0.68 } else { 0.76 };
        stroke(ctx, polar(at, R * inner), polar(at, R * 0.86), ink);
    }
    if s.crown {
        // stem, cap and the side button at one o'clock
        stroke(ctx, (0.0, CY + R), (0.0, CY + R + 0.12), ink);
        stroke(ctx, (-0.16, CY + R + 0.14), (0.16, CY + R + 0.14), ink);
        stroke(ctx, polar(0.125, R + 0.04), polar(0.125, R + 0.16), ink);
    }
    if let Some(rise) = s.pennant {
        let foot = CY + R + 0.14;
        let peak = foot + 0.1 + 0.32 * rise;
        stroke(ctx, (0.0, foot), (0.0, peak), ink);
        // a swallow-tailed pennant flying right of the pole, its tail lifting on the flutter
        let len = if s.wave { 0.56 } else { 0.62 };
        let lift = if s.wave { 0.04 } else { 0.0 };
        for k in 0..=12 {
            let y = peak - 0.02 * k as f64;
            let notch = 0.16 * (1.0 - (k as f64 - 6.0).abs() / 6.0);
            stroke(
                ctx,
                (0.05, y),
                (len - notch, y + lift * k as f64 / 12.0),
                rust,
            );
        }
    }
    // hand and hub
    stroke(ctx, polar(s.hand, 0.0), polar(s.hand, R * 0.72), ink);
    stroke(
        ctx,
        polar(s.hand + 0.5, 0.0),
        polar(s.hand + 0.5, R * 0.14),
        ink,
    );
    for i in 0..8 {
        let (a, b) = (i as f64 / 8.0, (i + 1) as f64 / 8.0);
        stroke(ctx, polar(a, 0.06), polar(b, 0.06), ink);
    }
}
