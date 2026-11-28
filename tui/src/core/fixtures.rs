//! Guard reports the core tests read: the final production report, a live load test report,
//! and an older reading without the comparison fields.

pub const FINAL: &str = include_str!("../../tests/fixtures/final.json");
pub const LOADTEST: &str = include_str!("../../tests/fixtures/loadtest.json");
pub const READING: &str = include_str!("../../tests/fixtures/reading.json");
