//! Where reports come from. The screens depend on this, not on HTTP.

use crate::core::report::Report;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum FetchError {
    /// No answer: refused, timed out, bad address.
    Unreachable(String),
    /// The guard is up but has not built its first report.
    WarmingUp,
    /// An answer that is not a report.
    Bad(String),
}

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreachable(why) => write!(f, "guard unreachable: {why}"),
            Self::WarmingUp => f.write_str("guard is warming up, no report yet"),
            Self::Bad(why) => write!(f, "unexpected answer: {why}"),
        }
    }
}

pub trait ReportSource: Send {
    fn fetch(&self) -> Result<Report, FetchError>;
    /// Where reports come from, for the screen.
    fn origin(&self) -> &str;
}
