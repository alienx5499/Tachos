//! Paints the lettering's cells in the colours the terminal can show.

use super::Depth;
use crate::core::title::{Cell, Title};
use ratatui::buffer::Buffer;
use ratatui::layout::Position;
use ratatui::style::Color;

/// The nearest of the 16 ANSI colours for each palette entry, in `assets/title.txt` order. Picked
/// by hand: plain RGB distance sends the light rust to grey and loses the hue.
const ANSI16: [Color; 6] = [
    Color::LightRed,
    Color::Red,
    Color::Red,
    Color::Gray,
    Color::DarkGray,
    Color::Gray,
];

/// The nearest xterm 256-colour index: the 6x6x6 cube or the 24-step grey ramp.
fn xterm256(rgb: [u8; 3]) -> u8 {
    const STEPS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    let near = |v: u8| {
        (0..6u8)
            .min_by_key(|&i| STEPS[usize::from(i)].abs_diff(v))
            .unwrap_or(0)
    };
    let [r, g, b] = rgb.map(near);
    let cube = [r, g, b].map(|i| STEPS[usize::from(i)]);
    let mean = rgb.iter().map(|&v| u16::from(v)).sum::<u16>() / 3;
    let step = (mean.saturating_sub(3) / 10).min(23) as u8;
    let dist = |c: [u8; 3]| -> u32 {
        c.iter()
            .zip(rgb)
            .map(|(&a, b)| u32::from(a.abs_diff(b)).pow(2))
            .sum()
    };
    if dist([8 + 10 * step; 3]) < dist(cube) {
        232 + step
    } else {
        16 + 36 * r + 6 * g + b
    }
}

fn colour(title: &Title, entry: u8, depth: Depth) -> Option<Color> {
    let rgb = *title.palette.get(usize::from(entry))?;
    match depth {
        Depth::None => None,
        Depth::Ansi16 => ANSI16.get(usize::from(entry)).copied(),
        Depth::Ansi256 => Some(Color::Indexed(xterm256(rgb))),
        Depth::Rgb => Some(Color::Rgb(rgb[0], rgb[1], rgb[2])),
    }
}

/// Writes `cells` with their top left at `at`, clipped to the buffer. Without colour a cell that
/// is only background stays blank, so the block glyphs alone carry the shading.
pub fn paint<'a>(
    buf: &mut Buffer,
    title: &Title,
    cells: impl Iterator<Item = &'a Cell>,
    at: (u16, u16),
    depth: Depth,
) {
    for c in cells {
        let pos = Position::new(at.0 + c.x, at.1 + c.y);
        let fg = c.fg.and_then(|i| colour(title, i, depth));
        let bg = c.bg.and_then(|i| colour(title, i, depth));
        if !buf.area.contains(pos) || (c.ch == ' ' && bg.is_none()) {
            continue;
        }
        let cell = &mut buf[pos];
        cell.set_char(c.ch);
        if let Some(fg) = fg {
            cell.set_fg(fg);
        }
        if let Some(bg) = bg {
            cell.set_bg(bg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xterm256_picks_cube_for_hues_and_ramp_for_greys() {
        assert_eq!(xterm256([0xef, 0x7d, 0x55]), 209);
        assert_eq!(xterm256([0x80, 0x80, 0x80]), 244);
        assert_eq!(xterm256([0xff, 0x00, 0x00]), 196);
    }

    #[test]
    fn every_palette_entry_has_a_colour_at_every_depth() {
        let title = Title::get().unwrap();
        for entry in 0..title.palette.len() as u8 {
            assert!(colour(title, entry, Depth::None).is_none());
            for depth in [Depth::Ansi16, Depth::Ansi256, Depth::Rgb] {
                assert!(colour(title, entry, depth).is_some(), "{entry} {depth:?}");
            }
        }
    }
}
