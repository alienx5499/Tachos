//! What the watch screen says, worked out from a report and the clock. The screen only lays this out.

mod headline;
#[cfg(test)]
mod tests;

pub use headline::{check, headline, sample};

use super::axis::Axis;
use super::format::{ago, count, num, signed};
use super::report::{Arm, HealthStatus, Plan, Report};
use chrono::{DateTime, Utc};

/// A run of headline text; `arm` runs name an arm and are emphasised.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub text: String,
    pub arm: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Headline {
    pub runs: Vec<Run>,
    /// "+396 ms · 95% interval +332 to +448 ms · resampled by visitor"; None until there is a difference.
    pub readout: Option<String>,
    /// True only when the interval excludes 0.
    pub clear: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Fine,
    Waiting,
    Problem,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Status {
    pub mark: Mark,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lane {
    pub arm: String,
    pub control: bool,
    pub low: f64,
    pub p75: f64,
    pub high: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lanes {
    pub rows: Vec<Lane>,
    pub axis: Axis,
    /// Absolute guardrail in ms and its label, "guardrail +500 ms".
    pub guard: Option<(f64, String)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Meter {
    pub arm: String,
    pub measured: u64,
    /// "of 400 planned", "plan met" or "".
    pub note: String,
    /// Share of the planned sample; 1 once the plan is met, None without a plan size.
    pub fill: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Dashboard {
    pub flag: String,
    pub environment: String,
    pub load_test: bool,
    pub hypothesis: String,
    pub headline: Headline,
    pub sample: Status,
    pub health: Option<Status>,
    pub health_reasons: Vec<String>,
    pub lanes: Option<Lanes>,
    pub enrolled: String,
    pub enrolled_by_arm: String,
    pub meters: Vec<Meter>,
    pub checks: Vec<(String, Status)>,
    /// The timing sheet: one row of cells per arm, under `SHEET_HEADER`.
    pub sheet: Vec<[String; 7]>,
    pub updated: String,
}

pub const SHEET_HEADER: [&str; 7] = [
    "Arm",
    "Exposed",
    "Measured / views",
    "Lost",
    "p75 LCP (95%)",
    "Mean LCP",
    "p75 vs control (95%)",
];

pub fn dashboard(report: &Report, now: DateTime<Utc>) -> Dashboard {
    let total: u64 = report.arms.iter().map(|a| a.exposed).sum();
    let by_arm = report
        .arms
        .iter()
        .map(|a| format!("{} {}", a.variant, count(a.exposed)))
        .collect::<Vec<_>>()
        .join(" · ");
    Dashboard {
        flag: report.flag.clone(),
        environment: report.environment_label.clone(),
        load_test: !report.is_production(),
        hypothesis: report.hypothesis.clone(),
        headline: headline(report),
        sample: sample(&report.plan),
        health: report.health.as_ref().map(|h| match h.status {
            HealthStatus::Healthy => Status {
                mark: Mark::Fine,
                text: "Healthy in Flagsmith".into(),
            },
            HealthStatus::Unhealthy => Status {
                mark: Mark::Problem,
                text: "Unhealthy in Flagsmith".into(),
            },
        }),
        health_reasons: report
            .health
            .as_ref()
            .map_or_else(Vec::new, |h| h.reasons.clone()),
        lanes: lanes(report),
        enrolled: count(total),
        enrolled_by_arm: by_arm,
        meters: meters(report),
        checks: vec![
            ("Split across arms".into(), check(report.split)),
            ("Measurement loss".into(), check(report.loss)),
        ],
        sheet: report.arms.iter().map(sheet_row).collect(),
        updated: format!(
            "{}, {}",
            report.generated_at.format("%H:%M:%S UTC"),
            ago((now - report.generated_at).num_seconds())
        ),
    }
}

fn lanes(report: &Report) -> Option<Lanes> {
    let (control, variants) = report.control_and_variants()?;
    let rows: Vec<Lane> = std::iter::once(control)
        .chain(variants)
        .filter_map(|a| {
            let p = a.lcp_p75?;
            Some(Lane {
                arm: a.variant.clone(),
                control: std::ptr::eq(a, control),
                low: p.low,
                p75: p.p75,
                high: p.high,
            })
        })
        .collect();
    let guard = report
        .guardrail_ms()
        .zip(report.guardrail_p75_regression_ms);
    let mut values: Vec<f64> = rows.iter().flat_map(|r| [r.low, r.high]).collect();
    values.extend(guard.map(|(abs, _)| abs));
    Some(Lanes {
        axis: Axis::fit(&values)?,
        guard: guard.map(|(abs, delta)| (abs, format!("guardrail {} ms", signed(delta)))),
        rows,
    })
}

fn sheet_row(a: &Arm) -> [String; 7] {
    let ms = |v: Option<f64>| v.map_or("-".into(), |v| format!("{} ms", num(v)));
    [
        a.variant.clone(),
        count(a.exposed),
        format!("{} / {}", count(a.measured_views), count(a.page_views)),
        a.loss_rate
            .map_or("-".into(), |l| format!("{:.1}%", l * 100.0)),
        a.lcp_p75.map_or("-".into(), |p| {
            format!("{} ms ({} to {})", num(p.p75), num(p.low), num(p.high))
        }),
        ms(a.lcp_mean),
        a.p75_diff_vs_control.map_or("-".into(), |d| {
            format!(
                "{} ms ({} to {})",
                signed(d.mid),
                signed(d.low),
                signed(d.high)
            )
        }),
    ]
}

fn meters(report: &Report) -> Vec<Meter> {
    let need = match report.plan {
        Plan::TooEarly { need_per_arm, .. } | Plan::StoppedShort { need_per_arm, .. } => {
            Some(need_per_arm)
        }
        Plan::Ready => None,
    };
    let ready = report.plan == Plan::Ready;
    report
        .arms
        .iter()
        .map(|a| Meter {
            arm: a.variant.clone(),
            measured: a.measured_views,
            note: match need {
                Some(n) => format!("of {} planned", count(n)),
                None if ready => "plan met".into(),
                None => String::new(),
            },
            fill: match need {
                Some(n) if n > 0 => Some(a.measured_views as f64 / n as f64),
                _ if ready => Some(1.0),
                _ => None,
            },
        })
        .collect()
}
