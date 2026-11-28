//! Number and time formatting, matching the results page.

/// Rounded, with thousands separators: 2577.4 -> "2,577".
pub fn num(v: f64) -> String {
    let n = v.round() as i64;
    let digits = n.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if n < 0 {
        out.push('-');
    }
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn count(v: u64) -> String {
    num(v as f64)
}

/// Explicit sign: "+396", "-12", "0".
pub fn signed(v: f64) -> String {
    let r = v.round();
    if r > 0.0 {
        format!("+{}", num(r))
    } else {
        num(r)
    }
}

/// Two significant digits, like JavaScript's toPrecision(2): 0.0563 -> "0.056", 1 -> "1.0".
pub fn p_value(v: f64) -> String {
    if v == 0.0 || !v.is_finite() {
        return "0.0".into();
    }
    let decimals = (1 - v.abs().log10().floor() as i32).max(0) as usize;
    format!("{v:.decimals$}")
}

/// "12 s ago", "3 min ago", "2 h ago"; never negative.
pub fn ago(seconds: i64) -> String {
    let s = seconds.max(0);
    match s {
        0..60 => format!("{s} s ago"),
        60..3600 => format!("{} min ago", s / 60),
        _ => format!("{} h ago", s / 3600),
    }
}

/// A meter `width` cells wide filled to `fraction` (clamped to 0..=1), in eighths of a cell.
pub fn bar(fraction: f64, width: usize) -> String {
    const PARTS: [char; 8] = [' ', '▏', '▎', '▍', '▌', '▋', '▊', '▉'];
    let eighths = (fraction.clamp(0.0, 1.0) * (width * 8) as f64).round() as usize;
    let mut out: String = "█".repeat(eighths / 8);
    if !eighths.is_multiple_of(8) {
        out.push(PARTS[eighths % 8]);
    }
    let used = out.chars().count();
    out.extend(std::iter::repeat_n(' ', width - used));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_thousands() {
        assert_eq!(num(2577.4), "2,577");
        assert_eq!(num(1_234_567.0), "1,234,567");
        assert_eq!(num(999.5), "1,000");
        assert_eq!(num(-1200.0), "-1,200");
        assert_eq!(num(0.0), "0");
    }

    #[test]
    fn signs_differences() {
        assert_eq!(signed(396.0), "+396");
        assert_eq!(signed(-12.4), "-12");
        assert_eq!(signed(0.2), "0");
    }

    #[test]
    fn p_values_keep_two_significant_digits() {
        assert_eq!(p_value(0.05635), "0.056");
        assert_eq!(p_value(0.4953), "0.50");
        assert_eq!(p_value(1.0), "1.0");
        assert_eq!(p_value(0.00001234), "0.000012");
    }

    #[test]
    fn bars_fill_in_eighths_and_keep_their_width() {
        assert_eq!(bar(0.0, 4), "    ");
        assert_eq!(bar(1.0, 4), "████");
        assert_eq!(bar(2.0, 4), "████");
        assert_eq!(bar(0.5, 3), "█▌ ");
        assert_eq!(bar(1.0 / 32.0, 4), "▏   ");
    }

    #[test]
    fn ages_read_in_plain_units() {
        assert_eq!(ago(-3), "0 s ago");
        assert_eq!(ago(59), "59 s ago");
        assert_eq!(ago(61), "1 min ago");
        assert_eq!(ago(7300), "2 h ago");
    }
}
