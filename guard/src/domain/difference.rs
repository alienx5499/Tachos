//! Interval on the p75 difference between two arms, resampling visitors rather than page views:
//! one visitor's page loads move together, so treating them as independent makes intervals too narrow.

use super::quantile::rank_index;
use super::random::SplitMix64;
use serde::Serialize;
use std::collections::BTreeMap;

pub const RESAMPLES: usize = 2000;
pub const MIN_VISITORS_PER_ARM: usize = 20;
pub const METHOD: &str = "visitor bootstrap, 2000 resamples";
const SEED: u64 = 0x7AC0_5EED;

/// One measured page view, as the store returns it.
#[derive(Debug, Clone, PartialEq)]
pub struct PageView {
    pub variant: String,
    pub visitor: String,
    pub ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct P75Diff {
    pub low: f64,
    pub mid: f64,
    pub high: f64,
    pub method: &'static str,
}

/// Each visitor's page-view times for one arm, in a stable order so results repeat.
pub fn visitors_of(views: &[PageView], variant: &str) -> Vec<Vec<f64>> {
    let mut by_visitor: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    for v in views.iter().filter(|v| v.variant == variant) {
        by_visitor.entry(&v.visitor).or_default().push(v.ms);
    }
    by_visitor.into_values().collect()
}

/// p75(variant) - p75(control) with a 95% interval; None while either arm has under 20 visitors.
pub fn p75_diff(views: &[PageView], control: &str, variant: &str) -> Option<P75Diff> {
    let (low, mid, high) =
        bootstrap_diff(&visitors_of(views, control), &visitors_of(views, variant))?;
    Some(P75Diff {
        low,
        mid,
        high,
        method: METHOD,
    })
}

/// Resamples whole groups (visitors) within each arm. Returns (low, observed, high).
pub fn bootstrap_diff(control: &[Vec<f64>], variant: &[Vec<f64>]) -> Option<(f64, f64, f64)> {
    if control.len() < MIN_VISITORS_PER_ARM || variant.len() < MIN_VISITORS_PER_ARM {
        return None;
    }
    let mut pool = Vec::new();
    let observed_control = pooled_p75(control.iter(), &mut pool);
    let observed = pooled_p75(variant.iter(), &mut pool) - observed_control;
    let mut rng = SplitMix64(SEED);
    let mut diffs: Vec<f64> = (0..RESAMPLES)
        .map(|_| {
            let c = pooled_p75(
                (0..control.len()).map(|_| &control[rng.below(control.len())]),
                &mut pool,
            );
            let t = pooled_p75(
                (0..variant.len()).map(|_| &variant[rng.below(variant.len())]),
                &mut pool,
            );
            t - c
        })
        .collect();
    diffs.sort_unstable_by(f64::total_cmp);
    Some((at_rank(&diffs, 0.025), observed, at_rank(&diffs, 0.975)))
}

/// p75 at rank ceil(0.75 n), the rule Postgres percentile_disc uses, so it matches the displayed p75.
pub fn p75(values: &mut [f64]) -> f64 {
    let k = rank_index(values.len(), 0.75);
    *values.select_nth_unstable_by(k, f64::total_cmp).1
}

fn pooled_p75<'a>(groups: impl Iterator<Item = &'a Vec<f64>>, pool: &mut Vec<f64>) -> f64 {
    pool.clear();
    groups.for_each(|g| pool.extend_from_slice(g));
    p75(pool)
}

fn at_rank(sorted: &[f64], q: f64) -> f64 {
    sorted[rank_index(sorted.len(), q)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn pv(variant: &str, visitor: usize, ms: f64) -> PageView {
        PageView {
            variant: variant.into(),
            visitor: format!("{variant}-{visitor}"),
            ms,
        }
    }

    /// `visitors` visitors per arm, three views each, spread around `base`.
    fn arms(visitors: usize, control_base: f64, variant_base: f64) -> Vec<PageView> {
        let mut out = Vec::new();
        for i in 0..visitors {
            for j in 0..3 {
                let spread = ((i * 7 + j * 13) % 50) as f64 * 10.0;
                out.push(pv("control", i, control_base + spread));
                out.push(pv("ssr", i, variant_base + spread));
            }
        }
        out
    }

    #[test]
    fn p75_matches_percentile_disc_rank() {
        // 4 values: rank ceil(3) = 3rd smallest. 5 values: rank ceil(3.75) = 4th.
        assert_eq!(p75(&mut [4.0, 1.0, 3.0, 2.0]), 3.0);
        assert_eq!(p75(&mut [5.0, 1.0, 4.0, 2.0, 3.0]), 4.0);
        assert_eq!(p75(&mut [7.0]), 7.0);
    }

    #[test]
    fn groups_views_by_visitor() {
        let views = [
            pv("control", 1, 10.0),
            pv("ssr", 1, 99.0),
            pv("control", 2, 20.0),
            pv("control", 1, 11.0),
        ];
        assert_eq!(
            visitors_of(&views, "control"),
            vec![vec![10.0, 11.0], vec![20.0]]
        );
    }

    #[test]
    fn none_below_twenty_visitors_per_arm() {
        assert_eq!(p75_diff(&arms(19, 2000.0, 2000.0), "control", "ssr"), None);
        assert!(p75_diff(&arms(20, 2000.0, 2000.0), "control", "ssr").is_some());
    }

    #[test]
    fn interval_brackets_a_known_shift() {
        let d = p75_diff(&arms(200, 2000.0, 2600.0), "control", "ssr").unwrap();
        assert_eq!(d.mid, 600.0);
        assert!(d.low <= 600.0 && 600.0 <= d.high, "{d:?}");
        assert!(
            d.low > 0.0,
            "a 600 ms shift on 200 visitors is clearly non-zero: {d:?}"
        );
        assert_eq!(d.method, METHOD);
    }

    #[test]
    fn same_input_same_output() {
        let views = arms(50, 2000.0, 2100.0);
        assert_eq!(
            p75_diff(&views, "control", "ssr"),
            p75_diff(&views, "control", "ssr")
        );
    }

    #[test]
    fn five_thousand_page_views_run_quickly() {
        let views: Vec<PageView> = (0..2500)
            .flat_map(|i| {
                [
                    pv("control", i / 5, 1500.0 + (i % 97) as f64 * 20.0),
                    pv("ssr", i / 5, 1600.0 + (i % 89) as f64 * 20.0),
                ]
            })
            .collect();
        let started = Instant::now();
        assert!(p75_diff(&views, "control", "ssr").is_some());
        let took = started.elapsed();
        println!("visitor bootstrap on {} page views: {took:?}", views.len());
        // Generous: unoptimised test builds are several times slower than the shipped release build.
        assert!(took.as_secs_f64() < 5.0, "{took:?}");
    }
}
