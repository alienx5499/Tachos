//! Renders the screens into an in-memory terminal and compares the text with tests/snapshots/.
//! UPDATE_SNAPSHOTS=1 cargo test rewrites them.

use chrono::{DateTime, Utc};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::style::Color;
use tachos::core::dashboard::dashboard;
use tachos::core::report::Report;
use tachos::core::splash;
use tachos::ui::Theme;
use tachos::ui::splash as splash_ui;
use tachos::ui::watch::{Screen, draw};

const ORIGIN: &str = "http://localhost:18180";

fn text(buf: &Buffer) -> String {
    let area = buf.area;
    let mut out = String::new();
    for y in 0..area.height {
        let mut line = String::new();
        for x in 0..area.width {
            line.push_str(buf[(x, y)].symbol());
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}

fn check(name: &str, got: &str) {
    let path = format!("{}/tests/snapshots/{name}.txt", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        std::fs::write(&path, got).unwrap();
        return;
    }
    let want = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("missing {path}; run UPDATE_SNAPSHOTS=1 cargo test"));
    assert_eq!(got, want, "{name} changed; diff against {path}");
}

fn render(w: u16, h: u16, screen: &Screen) -> String {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    term.draw(|f| draw(f, screen, &Theme::new(false))).unwrap();
    text(term.backend().buffer())
}

fn report(name: &str) -> Report {
    let path = format!("{}/tests/fixtures/{name}.json", env!("CARGO_MANIFEST_DIR"));
    Report::from_json(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn screen_for(name: &str, w: u16, h: u16, help: bool) -> String {
    let r = report(name);
    let now: DateTime<Utc> = r.generated_at + chrono::Duration::seconds(12);
    let d = dashboard(&r, now);
    render(
        w,
        h,
        &Screen {
            dashboard: Some(&d),
            origin: ORIGIN,
            step: 0,
            problem: None,
            every_seconds: 2,
            help,
        },
    )
}

#[test]
fn final_report_80x24() {
    check("final-80x24", &screen_for("final", 80, 24, false));
}

#[test]
fn final_report_120x40() {
    check("final-120x40", &screen_for("final", 120, 40, false));
}

#[test]
fn load_test_80x24() {
    check("loadtest-80x24", &screen_for("loadtest", 80, 24, false));
}

#[test]
fn load_test_120x40() {
    check("loadtest-120x40", &screen_for("loadtest", 120, 40, false));
}

#[test]
fn older_report_without_a_difference_80x24() {
    check("reading-80x24", &screen_for("reading", 80, 24, false));
}

#[test]
fn help_overlay_80x24() {
    check("help-80x24", &screen_for("final", 80, 24, true));
}

#[test]
fn unreachable_guard_before_any_report() {
    let s = Screen {
        dashboard: None,
        origin: ORIGIN,
        step: 1,
        problem: Some((
            "guard unreachable: Connection refused (os error 61)".into(),
            8,
        )),
        every_seconds: 2,
        help: false,
    };
    check("unreachable-80x24", &render(80, 24, &s));
}

#[test]
fn too_small_terminal_says_so() {
    let got = screen_for("final", 50, 12, false);
    assert!(got.starts_with("Terminal too small"), "{got}");
}

#[test]
fn every_screen_fits_without_spilling_at_80x24() {
    for name in ["final", "loadtest", "reading"] {
        let got = screen_for(name, 80, 24, false);
        assert_eq!(got.lines().count(), 24);
        let last = got.lines().last().unwrap();
        assert!(last.contains("q quit"), "{name}: footer missing: {last}");
    }
}

/// The splash `ms` in at `w` x `h`: its text and whether any cell carries a colour.
fn splash_at(ms: u64, w: u16, h: u16, theme: &Theme) -> (String, bool) {
    let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
    let s = splash::at(ms);
    term.draw(|f| splash_ui::draw(f, &s, "page speed per arm of a Flagsmith experiment", theme))
        .unwrap();
    let buf = term.backend().buffer();
    let coloured = buf
        .content()
        .iter()
        .any(|c| c.fg != Color::Reset || c.bg != Color::Reset);
    (text(buf), coloured)
}

/// Lettering half in, its reflection a few frames behind.
const MID_WIPE_MS: u64 = 825;

#[test]
fn splash_frames() {
    for (w, h) in [(80, 24), (100, 30), (120, 40)] {
        for (ms, name) in [(splash::INTRO_MS, "end"), (MID_WIPE_MS, "wipe")] {
            let (got, coloured) = splash_at(ms, w, h, &Theme::new(true));
            assert!(coloured);
            check(&format!("splash-{name}-{w}x{h}"), &got);
        }
    }
}

#[test]
fn splash_without_colour_keeps_the_glyphs_and_drops_every_colour() {
    let (got, coloured) = splash_at(splash::INTRO_MS, 80, 24, &Theme::new(false));
    assert!(!coloured);
    check("splash-nocolor-80x24", &got);
}

#[test]
fn splash_lettering_steps_down_with_the_screen() {
    use splash_ui::Art;
    let art = |w, h| splash_ui::fits(w, h).map(|f| f.art);
    assert_eq!(art(80, 24), Some(Art::Full));
    assert_eq!(art(100, 22), Some(Art::Top));
    assert_eq!(art(71, 40), Some(Art::Plain));
    assert_eq!(art(30, 40), None);
    let (short, _) = splash_at(splash::INTRO_MS, 100, 22, &Theme::new(true));
    assert!(
        short.contains("▀▒▒▓▓▀") && !short.contains("▐░▒▌"),
        "{short}"
    );
}
