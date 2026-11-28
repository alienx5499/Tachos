//! Colours that read on light and dark terminals: text keeps the terminal's own ink, one mid grey
//! for secondary text, and one rust accent for the variant, the guardrail and alerts (as on the
//! results page). NO_COLOR keeps only bold and dim. The splash lettering has its own palette,
//! shown in as many colours as the terminal has.

use ratatui::style::{Color, Modifier, Style};

#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub ink: Style,
    pub strong: Style,
    pub dim: Style,
    pub rust: Style,
    pub border: Style,
    pub key: Style,
    pub depth: Depth,
}

/// Colours the terminal can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Depth {
    None,
    Ansi16,
    Ansi256,
    Rgb,
}

impl Depth {
    /// From NO_COLOR, COLORTERM and TERM as the terminal sets them.
    pub fn detect(no_color: bool, colorterm: &str, term: &str) -> Self {
        if no_color {
            Self::None
        } else if matches!(colorterm, "truecolor" | "24bit") {
            Self::Rgb
        } else if term.contains("256") {
            Self::Ansi256
        } else {
            Self::Ansi16
        }
    }
}

/// xterm 166 (#d75f00) sits between the page's light and dark rust; xterm 244 is a mid grey.
const RUST: Color = Color::Indexed(166);
const GREY: Color = Color::Indexed(244);

impl Theme {
    /// Full colour, or none at all.
    pub fn new(color: bool) -> Self {
        Self::with_depth(if color { Depth::Rgb } else { Depth::None })
    }

    pub fn with_depth(depth: Depth) -> Self {
        let bold = Style::new().add_modifier(Modifier::BOLD);
        if depth == Depth::None {
            let dim = Style::new().add_modifier(Modifier::DIM);
            return Self {
                ink: Style::new(),
                strong: bold,
                dim,
                rust: bold,
                border: dim,
                key: bold,
                depth,
            };
        }
        Self {
            ink: Style::new(),
            strong: bold,
            dim: Style::new().fg(GREY),
            rust: Style::new().fg(RUST),
            border: Style::new().fg(GREY),
            key: bold,
            depth,
        }
    }

    /// NO_COLOR set to anything non-empty turns colour off (no-color.org).
    pub fn from_env() -> Self {
        let var = |k| std::env::var(k).unwrap_or_default();
        let no_color = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
        Self::with_depth(Depth::detect(no_color, &var("COLORTERM"), &var("TERM")))
    }
}

#[cfg(test)]
mod tests {
    use super::Depth;

    #[test]
    fn depth_follows_the_terminal() {
        assert_eq!(
            Depth::detect(true, "truecolor", "xterm-256color"),
            Depth::None
        );
        assert_eq!(Depth::detect(false, "24bit", "xterm"), Depth::Rgb);
        assert_eq!(Depth::detect(false, "", "xterm-256color"), Depth::Ansi256);
        assert_eq!(Depth::detect(false, "", "xterm"), Depth::Ansi16);
    }
}
