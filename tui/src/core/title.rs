//! The `tachos` lettering and its mirrored reflection, wiping in left to right.
//!
//! `assets/title.txt` holds `width height`, the palette as hex, then the glyph rows, the foreground
//! rows and the background rows, each colour row a palette index per cell or `.` for none. The
//! first three palette entries colour the lettering, the rest its reflection. `tests/title.rs`
//! builds the file from `assets/title-source.txt`.

use std::sync::OnceLock;

const DATA: &str = include_str!("../../assets/title.txt");
/// Palette entries from here on belong to the reflection.
const REFLECTION: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cell {
    pub x: u16,
    pub y: u16,
    pub ch: char,
    /// Palette indexes; `None` keeps the terminal's own colour.
    pub fg: Option<u8>,
    pub bg: Option<u8>,
}

impl Cell {
    pub fn reflection(&self) -> bool {
        [self.fg, self.bg]
            .into_iter()
            .flatten()
            .any(|i| i >= REFLECTION)
    }
}

#[derive(Debug)]
pub struct Title {
    pub width: u16,
    pub height: u16,
    pub palette: Vec<[u8; 3]>,
    /// The non-blank cells, row by row.
    cells: Vec<Cell>,
}

fn hex(s: &str) -> Option<[u8; 3]> {
    let v = u32::from_str_radix(s, 16).ok().filter(|_| s.len() == 6)?;
    let [_, r, g, b] = v.to_be_bytes();
    Some([r, g, b])
}

/// One colour row's palette indexes; `None` where a cell has no colour.
fn colours(row: &str, palette: usize) -> Option<Vec<Option<u8>>> {
    row.chars()
        .map(|c| match c {
            '.' => Some(None),
            d => d
                .to_digit(10)
                .filter(|&i| (i as usize) < palette)
                .map(|i| Some(i as u8)),
        })
        .collect()
}

impl Title {
    /// Decodes `data`; `None` when it is malformed.
    pub fn decode(data: &str) -> Option<Self> {
        let mut lines = data.lines();
        let mut size = lines.next()?.split(' ').map(str::parse::<u16>);
        let (width, height) = (size.next()?.ok()?, size.next()?.ok()?);
        let palette = lines
            .next()?
            .split(' ')
            .map(hex)
            .collect::<Option<Vec<_>>>()?;
        let rows: Vec<&str> = lines.collect();
        let (w, h) = (usize::from(width), usize::from(height));
        if w == 0 || rows.len() != 3 * h {
            return None;
        }
        let mut cells = Vec::new();
        for y in 0..h {
            let glyphs: Vec<char> = rows[y].chars().collect();
            let fg = colours(rows[h + y], palette.len())?;
            let bg = colours(rows[2 * h + y], palette.len())?;
            if [glyphs.len(), fg.len(), bg.len()] != [w; 3] {
                return None;
            }
            for (x, ((&ch, fg), bg)) in glyphs.iter().zip(fg).zip(bg).enumerate() {
                if ch != ' ' || bg.is_some() {
                    let (x, y) = (x as u16, y as u16);
                    cells.push(Cell { x, y, ch, fg, bg });
                }
            }
        }
        Some(Self {
            width,
            height,
            palette,
            cells,
        })
    }

    /// The built-in lettering, decoded once; `None` only if the bundled file is broken.
    pub fn get() -> Option<&'static Self> {
        static TITLE: OnceLock<Option<Title>> = OnceLock::new();
        TITLE.get_or_init(|| Self::decode(DATA)).as_ref()
    }

    /// Rows the lettering takes without its reflection.
    pub fn lettering_rows(&self) -> u16 {
        let lettering = self.cells.iter().filter(|c| !c.reflection());
        lettering.map(|c| c.y + 1).max().unwrap_or(0)
    }

    /// The cells shown when `letters` of the lettering's columns are in, left to right (0..=1),
    /// and `reflection` of the reflection's; `None` leaves the reflection out.
    pub fn cells(&self, letters: f64, reflection: Option<f64>) -> impl Iterator<Item = &Cell> {
        let cols = |share: f64| (share.clamp(0.0, 1.0) * f64::from(self.width)).ceil() as u16;
        let (lit, mirrored) = (cols(letters), reflection.map_or(0, cols));
        self.cells.iter().filter(move |c| {
            let shown = if c.reflection() { mirrored } else { lit };
            c.x < shown
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn title() -> &'static Title {
        Title::get().expect("bundled lettering decodes")
    }

    #[test]
    fn bundled_lettering_is_twelve_rows_with_eight_of_lettering() {
        let t = title();
        assert_eq!((t.width, t.height, t.lettering_rows()), (68, 12, 8));
        assert_eq!(t.palette.len(), 6);
    }

    #[test]
    fn wipe_shows_nothing_then_columns_left_to_right_then_everything() {
        let t = title();
        assert_eq!(t.cells(0.0, Some(0.0)).count(), 0);
        let half: Vec<_> = t.cells(0.5, Some(0.0)).collect();
        assert!(!half.is_empty() && half.iter().all(|c| c.x < 34 && !c.reflection()));
        assert_eq!(t.cells(1.0, Some(1.0)).count(), t.cells.len());
        let counts: Vec<usize> = (0..=20)
            .map(|i| t.cells(f64::from(i) / 20.0, Some(0.0)).count())
            .collect();
        assert!(counts.windows(2).all(|w| w[1] >= w[0]));
    }

    #[test]
    fn leaving_out_the_reflection_keeps_only_the_lettering_rows() {
        let t = title();
        let top: Vec<_> = t.cells(1.0, None).collect();
        assert!(top.iter().all(|c| !c.reflection() && c.y < 8));
        assert!(t.cells(1.0, Some(1.0)).any(|c| c.reflection() && c.y == 11));
    }

    #[test]
    fn malformed_data_is_refused() {
        for bad in [
            "",
            "2 1\nffffff\nab\n00",
            "2 1\nffffff\nab\n09\n..",
            "2 1\nfffff\nab\n00\n..",
            "0 0\nffffff\n",
        ] {
            assert!(Title::decode(bad).is_none(), "{bad:?}");
        }
        assert!(Title::decode("2 1\nffffff\nab\n00\n..").is_some());
    }
}
