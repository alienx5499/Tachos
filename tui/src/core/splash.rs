//! The start mark: a stopwatch whose dial draws in, a red pennant rising on its crown,
//! the hand sweeping one lap, then the `tachos` lettering wiping in with its reflection a few
//! frames behind. Pure timing and glyphs.

pub const FRAME_MS: u64 = 33;
/// The drawing itself, then a short hold so the finished mark is seen: 1.5 s in all.
pub const INTRO_MS: u64 = 1150;
pub const HOLD_MS: u64 = 350;
/// The hand settles here; the lettering and its reflection finish wiping in after it.
const DIAL_MS: u64 = 1000;
/// The lettering wipes in over these milliseconds, the reflection over the same span `LAG` later.
const TITLE_FROM: u64 = 600;
const TITLE_TO: u64 = 1050;
const LAG: u64 = INTRO_MS - TITLE_TO;

/// What is on screen `ms` into the splash.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stopwatch {
    /// Share of the dial drawn, clockwise from 12 o'clock: 0..=1.
    pub ring: f64,
    /// Dial ticks lit (of 12); a tick lights as the ring passes it.
    pub ticks: usize,
    /// Crown and button on the top.
    pub crown: bool,
    /// How far the pennant has run up its pole: 0..=1, None before it starts.
    pub pennant: Option<f64>,
    /// The pennant's flutter: alternates once raised.
    pub wave: bool,
    /// Hand angle in turns, clockwise from 12 o'clock.
    pub hand: f64,
    /// Share of the lettering's columns shown, left to right: 0..=1.
    pub title: f64,
    /// Share of the reflection's columns shown, left to right: 0..=1.
    pub reflection: f64,
}

fn span(ms: u64, from: u64, to: u64) -> f64 {
    ((ms.saturating_sub(from)) as f64 / (to - from) as f64).min(1.0)
}

fn ease_out(t: f64) -> f64 {
    1.0 - (1.0 - t).powi(3)
}

pub fn at(ms: u64) -> Stopwatch {
    let ring = ease_out(span(ms, 0, 420));
    let rise = (ms >= 300).then(|| ease_out(span(ms, 300, 600)));
    Stopwatch {
        ring,
        ticks: ((ring * 12.0).floor() as usize).min(12),
        crown: ms >= 300,
        pennant: rise,
        wave: ms >= 600 && (ms / 132) % 2 == 1,
        // one full lap, settling at 2 o'clock
        hand: ease_out(span(ms, 350, DIAL_MS)) * (1.0 + 1.0 / 6.0),
        // column by column at a steady pace, like a wipe
        title: span(ms, TITLE_FROM, TITLE_TO),
        reflection: span(ms, TITLE_FROM + LAG, TITLE_TO + LAG),
    }
}

pub fn finished(ms: u64) -> bool {
    ms >= INTRO_MS + HOLD_MS
}

/// The small mark in the dashboard header: a dial quadrant stepping clockwise while a fetch is out.
pub fn header_dial(step: usize) -> char {
    ['◷', '◶', '◵', '◴'][step % 4]
}

/// 5 x 8 pixel glyphs for t a c h o s, top row blank, two pixel rows per text row.
const GLYPHS: [[&str; 8]; 6] = [
    [
        ".....", ".#...", ".#...", "####.", ".#...", ".#...", ".#..#", "..##.",
    ],
    [
        ".....", ".....", ".....", ".###.", "....#", ".####", "#...#", ".####",
    ],
    [
        ".....", ".....", ".....", ".####", "#....", "#....", "#....", ".####",
    ],
    [
        ".....", "#....", "#....", "#.##.", "##..#", "#...#", "#...#", "#...#",
    ],
    [
        ".....", ".....", ".....", ".###.", "#...#", "#...#", "#...#", ".###.",
    ],
    [
        ".....", ".....", ".....", ".####", "#....", ".###.", "....#", "####.",
    ],
];

/// `tachos` in half blocks: 4 rows of 35 cells.
pub fn lettering() -> Vec<String> {
    (0..4)
        .map(|row| {
            GLYPHS
                .iter()
                .map(|g| {
                    let (top, bottom) = (g[row * 2].as_bytes(), g[row * 2 + 1].as_bytes());
                    (0..5)
                        .map(|x| match (top[x] == b'#', bottom[x] == b'#') {
                            (true, true) => '█',
                            (true, false) => '▀',
                            (false, true) => '▄',
                            (false, false) => ' ',
                        })
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_empty_and_ends_complete() {
        let start = at(0);
        assert_eq!(
            (start.ring, start.ticks, start.title, start.reflection),
            (0.0, 0, 0.0, 0.0)
        );
        assert!(start.pennant.is_none() && !start.crown);
        let end = at(INTRO_MS);
        assert_eq!(
            (end.ring, end.ticks, end.title, end.reflection),
            (1.0, 12, 1.0, 1.0)
        );
        assert_eq!(end.pennant, Some(1.0));
        assert!((end.hand - 7.0 / 6.0).abs() < 1e-9);
        assert!(!finished(INTRO_MS) && finished(INTRO_MS + HOLD_MS));
        assert!((1400..=1600).contains(&(INTRO_MS + HOLD_MS)));
    }

    #[test]
    fn reflection_trails_the_lettering() {
        let mid = at(TITLE_FROM + LAG);
        assert!(mid.title > 0.0 && mid.reflection == 0.0);
        let steps: Vec<Stopwatch> = (0..=INTRO_MS).step_by(33).map(at).collect();
        assert!(steps.iter().all(|s| s.reflection <= s.title));
        assert!(steps.windows(2).all(|w| w[1].title >= w[0].title));
    }

    #[test]
    fn hand_only_moves_forward() {
        let hands: Vec<f64> = (0..=INTRO_MS).step_by(33).map(|ms| at(ms).hand).collect();
        assert!(hands.windows(2).all(|w| w[1] >= w[0]));
    }

    #[test]
    fn lettering_is_four_rows_of_equal_width() {
        let rows = lettering();
        assert_eq!(rows.len(), 4);
        assert!(rows.iter().all(|r| r.chars().count() == 35));
        assert_eq!(rows[0].chars().next(), Some(' '));
    }

    #[test]
    fn header_dial_cycles() {
        assert_eq!(header_dial(0), header_dial(4));
        assert_ne!(header_dial(0), header_dial(1));
    }
}
