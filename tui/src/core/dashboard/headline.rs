use super::{Headline, Mark, Run, Status};
use crate::core::format::{count, num, p_value, signed};
use crate::core::report::{Check, Plan, Report};

/// Same rule as the results page: a clear difference only when the 95% interval excludes 0.
pub fn headline(report: &Report) -> Headline {
    let found = report
        .control_and_variants()
        .and_then(|(control, variants)| {
            variants
                .into_iter()
                .find_map(|v| v.p75_diff_vs_control.map(|d| (control, v, d)))
        });
    let Some((control, v, d)) = found else {
        return Headline {
            runs: vec![plain(
                "Not enough measured page loads to compare the arms yet",
            )],
            readout: None,
            clear: false,
        };
    };
    let clear = d.low > 0.0 || d.high < 0.0;
    let runs = if clear {
        let way = if d.mid > 0.0 { "slower" } else { "faster" };
        vec![
            arm(&v.variant),
            plain(&format!(" loads {way} than ")),
            arm(&control.variant),
            plain(&format!(" by {} ms at p75", num(d.mid.abs()))),
        ]
    } else {
        vec![
            plain("No clear difference between "),
            arm(&v.variant),
            plain(" and "),
            arm(&control.variant),
            plain(" yet"),
        ]
    };
    Headline {
        runs,
        readout: Some(format!(
            "{} ms · 95% interval {} to {} ms · resampled by visitor",
            signed(d.mid),
            signed(d.low),
            signed(d.high)
        )),
        clear,
    }
}

fn plain(text: &str) -> Run {
    Run {
        text: text.into(),
        arm: false,
    }
}

fn arm(text: &str) -> Run {
    Run {
        text: text.into(),
        arm: true,
    }
}

pub fn sample(plan: &Plan) -> Status {
    match plan {
        Plan::Ready => Status {
            mark: Mark::Fine,
            text: "Planned sample reached: the result may be read".into(),
        },
        Plan::TooEarly {
            have_per_arm,
            need_per_arm,
            ..
        } => Status {
            mark: Mark::Waiting,
            text: format!(
                "Collecting, {} of {} measured views per arm",
                count(*have_per_arm),
                count(*need_per_arm)
            ),
        },
        Plan::StoppedShort {
            have_per_arm,
            need_per_arm,
        } => Status {
            mark: Mark::Waiting,
            text: format!(
                "Stopped short at {} of {} per arm: an interval, not a winner",
                count(*have_per_arm),
                count(*need_per_arm)
            ),
        },
    }
}

pub fn check(c: Check) -> Status {
    match c {
        Check::NotEnoughData => Status {
            mark: Mark::Waiting,
            text: "waiting for more data".into(),
        },
        Check::Checked { p_value: p, bad } => Status {
            mark: if bad { Mark::Problem } else { Mark::Fine },
            text: format!(
                "{} (p = {})",
                if bad { "problem" } else { "fine" },
                p_value(p)
            ),
        },
    }
}
