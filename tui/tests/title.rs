//! Converts `assets/title-source.txt` (TAAG's `echo -e` lines with ANSI colour codes) into
//! `assets/title.txt`, recoloured to the Tachos palette. UPDATE_SNAPSHOTS=1 cargo test rewrites it.

use tachos::core::title::Title;

/// Rust shades for the lettering (light to dark, as the font shades its blues), then warm greys
/// for the reflection: never near-black ink or paper white, so it reads on light and dark.
const PALETTE: &str = "ef7d55 b4441e 8a3216 a29d93 6b675f 878279";

/// The source's SGR colour codes and the palette entry each becomes.
fn entry(code: u8) -> u8 {
    match code {
        94 => 0, // bright blue lettering
        34 => 1, // blue lettering
        44 => 2, // blue background
        37 => 3, // white reflection
        90 => 4, // dark grey reflection
        47 => 5, // white background, between the two greys
        _ => panic!("unmapped colour code {code} in the source"),
    }
}

/// One cell of the source: glyph, foreground and background palette entries.
type Source = (char, Option<u8>, Option<u8>);

fn parse(source: &str) -> Vec<Vec<Source>> {
    source
        .lines()
        .filter_map(|l| l.strip_prefix("echo -e \"")?.strip_suffix('"'))
        .map(|line| {
            let (mut fg, mut bg, mut row) = (None, None, Vec::new());
            for (i, part) in line.split("\\033[").enumerate() {
                let text = if i == 0 {
                    part
                } else {
                    let (codes, text) = part.split_once('m').expect("SGR ends in m");
                    (fg, bg) = (None, None);
                    for code in codes.split(';').map(|c| c.parse::<u8>().unwrap()) {
                        match code {
                            0 => {}
                            40..=47 => bg = Some(entry(code)),
                            _ => fg = Some(entry(code)),
                        }
                    }
                    text
                };
                row.extend(text.chars().map(|ch| (ch, fg.filter(|_| ch != ' '), bg)));
            }
            row
        })
        .collect()
}

fn index_row(row: &[Source], pick: fn(&Source) -> Option<u8>) -> String {
    let digit = |c: &Source| pick(c).map_or('.', |i| char::from(b'0' + i));
    row.iter().map(digit).collect()
}

fn convert(source: &str) -> String {
    let rows = parse(source);
    let width = rows[0].len();
    assert!(rows.iter().all(|r| r.len() == width), "ragged source rows");
    let mut out = vec![format!("{width} {}", rows.len()), PALETTE.to_string()];
    out.extend(
        rows.iter()
            .map(|r| r.iter().map(|c| c.0).collect::<String>()),
    );
    out.extend(rows.iter().map(|r| index_row(r, |c| c.1)));
    out.extend(rows.iter().map(|r| index_row(r, |c| c.2)));
    out.join("\n") + "\n"
}

fn asset(name: &str) -> String {
    format!("{}/assets/{name}", env!("CARGO_MANIFEST_DIR"))
}

fn source() -> String {
    std::fs::read_to_string(asset("title-source.txt")).unwrap()
}

#[test]
fn bundled_data_matches_the_converted_source() {
    let got = convert(&source());
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(asset("title.txt"), &got).unwrap();
        return;
    }
    let want = std::fs::read_to_string(asset("title.txt")).unwrap();
    assert_eq!(
        got, want,
        "assets/title.txt is stale; run UPDATE_SNAPSHOTS=1 cargo test"
    );
}

#[test]
fn data_decodes_back_to_the_source_glyph_grid() {
    let source: Vec<String> = parse(&source())
        .iter()
        .map(|r| r.iter().map(|c| c.0).collect())
        .collect();
    assert_eq!((source.len(), source[0].chars().count()), (12, 68));
    let title = Title::decode(&convert(&self::source())).expect("decodes");
    let mut grid = vec![vec![' '; 68]; 12];
    for c in title.cells(1.0, Some(1.0)) {
        grid[usize::from(c.y)][usize::from(c.x)] = c.ch;
    }
    let decoded: Vec<String> = grid.into_iter().map(String::from_iter).collect();
    assert_eq!(decoded, source);
}
