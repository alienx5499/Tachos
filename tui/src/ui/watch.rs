//! Lays out the watch screen: header, load test banner, verdict, lanes, facts and checks, key hints.

use super::Theme;
use super::parts::{clip_end, clip_start, mark, rounded, status_line};
use super::{help, lanes, panels};
use crate::core::dashboard::{Dashboard, Mark};
use crate::core::splash::header_dial;
use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Flex, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Padding, Paragraph, Wrap};

pub const MIN_WIDTH: u16 = 64;
pub const MIN_HEIGHT: u16 = 22;

/// Everything the watch screen shows, already worked out.
pub struct Screen<'a> {
    pub dashboard: Option<&'a Dashboard>,
    pub origin: &'a str,
    /// Dial step for the header mark; it advances while polling.
    pub step: usize,
    /// The last fetch failed: what went wrong and the seconds to the next try.
    pub problem: Option<(String, u64)>,
    pub every_seconds: u64,
    pub help: bool,
}

pub fn draw(f: &mut Frame, s: &Screen, t: &Theme) {
    let area = f.area();
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        let msg = format!("Terminal too small: tachos needs {MIN_WIDTH}x{MIN_HEIGHT}");
        f.render_widget(Paragraph::new(msg).wrap(Wrap { trim: true }), area);
        return;
    }
    let [head, body, foot] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(0),
        Constraint::Length(1),
    ])
    .areas(area);
    header(f, head, s, t);
    match s.dashboard {
        Some(d) => report(f, body, d, t),
        None => waiting(f, body, s, t),
    }
    footer(f, foot, s, t);
    if s.help {
        help::help(f, body, t);
    }
}

fn header(f: &mut Frame, area: Rect, s: &Screen, t: &Theme) {
    let dial = if s.problem.is_some() {
        '◌'
    } else {
        header_dial(s.step)
    };
    let title = Line::from(vec![
        Span::raw(" "),
        Span::styled(dial.to_string(), t.strong),
        Span::styled("▸", t.rust),
        Span::styled(" tachos ", t.strong),
    ]);
    let block = rounded(t).title(title).padding(Padding::horizontal(1));
    let block = match s.dashboard {
        Some(d) => block.title(
            Line::from(Span::styled(format!(" updated {} ", d.updated), t.dim)).right_aligned(),
        ),
        None => block,
    };
    let inner = block.inner(area);
    f.render_widget(block, area);
    let Some(d) = s.dashboard else {
        f.render_widget(
            Paragraph::new(Span::styled(
                "page speed per arm of a Flagsmith experiment",
                t.dim,
            )),
            inner,
        );
        return;
    };
    let left = Line::from(vec![
        Span::styled("flag ", t.dim),
        Span::styled(d.flag.clone(), t.strong),
        Span::styled("  environment ", t.dim),
        Span::styled(
            d.environment.clone(),
            if d.load_test { t.rust } else { t.ink },
        ),
    ]);
    let mut left_area = inner;
    if let Some(h) = &d.health {
        let style = if h.mark == Mark::Problem {
            t.rust.patch(t.strong)
        } else {
            t.ink
        };
        let right = Line::from(vec![
            mark(h.mark, t),
            Span::raw(" "),
            Span::styled(h.text.clone(), style),
        ]);
        // the health badge wins; the flag line gives way
        left_area.width = inner.width.saturating_sub(right.width() as u16 + 2);
        f.render_widget(Paragraph::new(right).alignment(Alignment::Right), inner);
    }
    f.render_widget(Paragraph::new(left), left_area);
}

fn footer(f: &mut Frame, area: Rect, s: &Screen, t: &Theme) {
    let mut hints = vec![Span::raw(" ")];
    for (key, what) in [("q", "quit"), ("r", "refresh"), ("?", "help")] {
        hints.push(Span::styled(key, t.key));
        hints.push(Span::styled(format!(" {what}   "), t.dim));
    }
    f.render_widget(Paragraph::new(Line::from(hints)), area);
    let status = match &s.problem {
        Some((why, secs)) => Span::styled(format!("{why} · retry in {secs} s "), t.rust),
        None => Span::styled(
            format!("every {} s · {} ", s.every_seconds, s.origin),
            t.dim,
        ),
    };
    // the hints keep their columns and a gap; a long status loses its start
    let room = usize::from(area.width.saturating_sub(31));
    let text = clip_start(&status.content, room);
    let width = text.chars().count() as u16;
    f.render_widget(
        Paragraph::new(Span::styled(text, status.style)),
        Rect::new(area.right().saturating_sub(width), area.y, width, 1),
    );
}

fn waiting(f: &mut Frame, area: Rect, s: &Screen, t: &Theme) {
    let mut lines = vec![Line::from(vec![
        Span::styled(header_dial(s.step).to_string(), t.strong),
        Span::styled("▸", t.rust),
        Span::styled(format!(" reading {}/results", s.origin), t.ink),
    ])];
    if let Some((why, secs)) = &s.problem {
        lines.push(Line::raw(""));
        lines.push(Line::styled(why.clone(), t.rust));
        lines.push(Line::styled(
            format!("next try in {secs} s, r tries now"),
            t.dim,
        ));
    }
    let h = lines.len() as u16;
    let [mid] = Layout::vertical([Constraint::Length(h)])
        .flex(Flex::Center)
        .areas(area);
    f.render_widget(
        Paragraph::new(lines)
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
        mid,
    );
}

fn report(f: &mut Frame, area: Rect, d: &Dashboard, t: &Theme) {
    let checks_w = area.width * 55 / 100;
    let want_bottom =
        panels::facts_height(d).max(panels::checks_height(d, checks_w.saturating_sub(4))) + 2;
    let lanes_h = lanes::lanes_height(d) + 2;
    let sheet_h = d.sheet.len() as u16 + 3;
    // the floor: verdict, lanes, and facts and checks at their smallest
    let mut spare = area.height.saturating_sub(3 + lanes_h + 5);
    // room to spare buys, in order: the big banner, every check line, the hypothesis,
    // the timing sheet, air in the lanes
    let banner_h = match (d.load_test, spare) {
        (false, _) => 0,
        (true, 3..) => 3,
        (true, _) => 1,
    };
    spare = spare.saturating_sub(banner_h);
    let bottom_h = 5 + want_bottom.saturating_sub(5).min(spare);
    spare -= bottom_h - 5;
    let verdict_h = if spare >= 2 { 5 } else { 3 };
    spare = spare.saturating_sub(verdict_h - 3);
    let sheet_h = if spare >= sheet_h { sheet_h } else { 0 };
    spare -= sheet_h;
    let lane_gap = (spare / (d.lanes.as_ref().map_or(1, |l| l.rows.len() as u16) + 1)).min(2);
    let [banner, verdict, lanes, sheet, bottom] = Layout::vertical([
        Constraint::Length(banner_h),
        Constraint::Length(verdict_h),
        Constraint::Fill(1),
        Constraint::Length(sheet_h),
        Constraint::Length(bottom_h),
    ])
    .areas(area);
    if banner_h > 0 {
        load_test_banner(f, banner, d, t);
    }
    verdict_block(f, verdict, d, t);
    lanes::lanes_block(f, lanes, d, lane_gap, t);
    if sheet_h > 0 {
        panels::sheet_block(f, sheet, d, t);
    }
    let [facts, checks] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(checks_w)]).areas(bottom);
    panels::facts_block(f, facts, d, t);
    panels::checks_block(f, checks, d, t);
}

fn load_test_banner(f: &mut Frame, area: Rect, d: &Dashboard, t: &Theme) {
    let text = Line::from(vec![
        Span::styled(" LOAD TEST ", t.rust.patch(t.strong).reversed()),
        Span::styled(
            format!(
                "  environment \"{}\": generated traffic, not real visitors",
                d.environment
            ),
            t.rust,
        ),
    ]);
    if area.height >= 3 {
        let block = Block::bordered()
            .border_type(BorderType::Thick)
            .border_style(t.rust)
            .padding(Padding::horizontal(1));
        f.render_widget(Paragraph::new(text).block(block), area);
    } else {
        f.render_widget(Paragraph::new(text), area);
    }
}

fn verdict_block(f: &mut Frame, area: Rect, d: &Dashboard, t: &Theme) {
    let h = &d.headline;
    let headline: Vec<Span> = h
        .runs
        .iter()
        .map(|r| {
            let style = if r.arm {
                t.strong.underlined()
            } else {
                t.strong
            };
            Span::styled(r.text.clone(), style)
        })
        .collect();
    let mut lines = vec![Line::from(headline)];
    lines.push(match &h.readout {
        Some(r) => Line::styled(r.clone(), t.ink),
        None => Line::raw(""),
    });
    lines.push(status_line(&d.sample, t));
    if area.height >= 5 {
        lines.push(Line::raw(""));
        let room = usize::from(area.width.saturating_sub(4));
        lines.push(Line::styled(
            clip_end(&format!("Hypothesis: {}", d.hypothesis), room),
            t.dim,
        ));
    }
    f.render_widget(
        Paragraph::new(lines).block(Block::new().padding(Padding::horizontal(2))),
        area,
    );
}
