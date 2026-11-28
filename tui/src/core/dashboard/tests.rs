use super::*;

use crate::core::fixtures::{FINAL, LOADTEST, READING};

fn text(h: &Headline) -> String {
    h.runs.iter().map(|r| r.text.as_str()).collect()
}

fn at(s: &str) -> DateTime<Utc> {
    s.parse().unwrap()
}

#[test]
fn clear_slowdown_reads_as_slower_with_its_interval() {
    let r = Report::from_json(FINAL).unwrap();
    let h = headline(&r);
    assert!(h.clear);
    assert_eq!(text(&h), "eager loads slower than lazy by 396 ms at p75");
    assert_eq!(
        h.readout.as_deref(),
        Some("+396 ms · 95% interval +332 to +448 ms · resampled by visitor")
    );
    assert!(h.runs[0].arm && h.runs[2].arm);
}

#[test]
fn interval_touching_zero_is_no_clear_difference() {
    let mut r = Report::from_json(FINAL).unwrap();
    let d = r.arms[0].p75_diff_vs_control.as_mut().unwrap();
    (d.low, d.mid, d.high) = (-20.0, 40.0, 0.0);
    let h = headline(&r);
    assert!(!h.clear);
    assert_eq!(text(&h), "No clear difference between eager and lazy yet");
}

#[test]
fn faster_when_the_whole_interval_is_below_zero() {
    let mut r = Report::from_json(FINAL).unwrap();
    let d = r.arms[0].p75_diff_vs_control.as_mut().unwrap();
    (d.low, d.mid, d.high) = (-300.0, -200.0, -100.0);
    assert_eq!(
        text(&headline(&r)),
        "eager loads faster than lazy by 200 ms at p75"
    );
}

#[test]
fn no_difference_yet_without_a_diff() {
    let r = Report::from_json(READING).unwrap();
    let h = headline(&r);
    assert_eq!(h.readout, None);
    assert!(text(&h).starts_with("Not enough"));
}

#[test]
fn lanes_put_control_first_and_include_the_guardrail_on_the_axis() {
    let r = Report::from_json(FINAL).unwrap();
    let l = lanes(&r).unwrap();
    assert_eq!(l.rows[0].arm, "lazy");
    assert!(l.rows[0].control && !l.rows[1].control);
    let (abs, label) = l.guard.unwrap();
    assert_eq!(abs, 2532.0);
    assert_eq!(label, "guardrail +500 ms");
    assert!(l.axis.max > 2532.0 && l.axis.min < 2004.0);
}

#[test]
fn load_test_report_is_flagged_and_unhealthy() {
    let d = dashboard(
        &Report::from_json(LOADTEST).unwrap(),
        at("2026-11-27T17:00:00Z"),
    );
    assert!(d.load_test);
    assert_eq!(d.health.unwrap().mark, Mark::Problem);
    assert_eq!(d.health_reasons.len(), 1);
}

#[test]
fn facts_meters_and_checks() {
    let d = dashboard(
        &Report::from_json(FINAL).unwrap(),
        at("2026-11-27T14:43:00Z"),
    );
    assert_eq!(d.enrolled, "3,759");
    assert_eq!(d.enrolled_by_arm, "eager 1,821 · lazy 1,938");
    assert_eq!(d.meters[0].note, "plan met");
    assert_eq!(d.meters[0].fill, Some(1.0));
    assert_eq!(d.checks[0].1.text, "fine (p = 0.056)");
    assert_eq!(d.checks[1].1.text, "fine (p = 0.50)");
    assert_eq!(d.updated, "14:42:38 UTC, 21 s ago");
    assert_eq!(
        d.sheet[0],
        [
            "eager",
            "1,821",
            "2,577 / 3,759",
            "31.4%",
            "2,428 ms (2,376 to 2,476)",
            "2,253 ms",
            "+396 ms (+332 to +448)"
        ]
    );
    assert_eq!(d.sheet[1][6], "-");
    assert!(!d.load_test);
}

#[test]
fn early_plan_meters_count_toward_the_planned_sample() {
    let mut r = Report::from_json(FINAL).unwrap();
    r.plan = Plan::TooEarly {
        have_per_arm: 2577,
        need_per_arm: 5000,
        stop_at: at("2026-12-01T00:00:00Z"),
    };
    let d = dashboard(&r, at("2026-11-27T14:43:00Z"));
    assert_eq!(d.meters[0].note, "of 5,000 planned");
    assert!((d.meters[0].fill.unwrap() - 0.5154).abs() < 1e-3);
    assert_eq!(d.sample.mark, Mark::Waiting);
    assert_eq!(
        d.sample.text,
        "Collecting, 2,577 of 5,000 measured views per arm"
    );
}
