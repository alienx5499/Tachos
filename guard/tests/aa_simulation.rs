//! Simulated A/A experiments: both arms come from the same distribution, so an interval that excludes 0
//! is a false alarm. Each visitor has their own speed, so their page views are correlated.

use tachos_guard::domain::difference::bootstrap_diff;
use tachos_guard::domain::random::SplitMix64;

const SEED: u64 = 20_261_127;
const EXPERIMENTS: usize = 300;
const VISITORS_PER_ARM: usize = 100;

struct Rng(SplitMix64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0.next_u64()
    }
    fn unit(&mut self) -> f64 {
        ((self.next() >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }
    fn normal(&mut self) -> f64 {
        (-2.0 * self.unit().ln()).sqrt() * (std::f64::consts::TAU * self.unit()).cos()
    }
}

/// One arm: each visitor gets a speed factor and 1 to 8 page views, LCP log-normal around 2,000 ms.
fn arm(rng: &mut Rng) -> Vec<Vec<f64>> {
    (0..VISITORS_PER_ARM)
        .map(|_| {
            let visitor = 0.5 * rng.normal();
            let views = 1 + (rng.next() % 8) as usize;
            (0..views)
                .map(|_| (2000.0 * (visitor + 0.2 * rng.normal()).exp()).round())
                .collect()
        })
        .collect()
}

fn excludes_zero((low, _, high): (f64, f64, f64)) -> bool {
    low > 0.0 || high < 0.0
}

/// (visitor resampling alarmed, page-view resampling alarmed) for one experiment, as 0 or 1.
fn alarms_of((a, b): &(Vec<Vec<f64>>, Vec<Vec<f64>>)) -> (usize, usize) {
    let as_pages = |arm: &[Vec<f64>]| arm.iter().flatten().map(|&ms| vec![ms]).collect::<Vec<_>>();
    (
        excludes_zero(bootstrap_diff(a, b).unwrap()) as usize,
        excludes_zero(bootstrap_diff(&as_pages(a), &as_pages(b)).unwrap()) as usize,
    )
}

#[test]
fn visitor_resampling_holds_its_false_alarm_rate_and_page_resampling_does_not() {
    let mut rng = Rng(SplitMix64(SEED));
    // Data is drawn in one fixed order, so splitting the work across threads cannot change the result.
    let experiments: Vec<_> = (0..EXPERIMENTS)
        .map(|_| (arm(&mut rng), arm(&mut rng)))
        .collect();
    let views_total: usize = experiments
        .iter()
        .flat_map(|(a, b)| a.iter().chain(b))
        .map(Vec::len)
        .sum();
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let alarms: Vec<(usize, usize)> = std::thread::scope(|s| {
        let workers: Vec<_> = experiments
            .chunks(EXPERIMENTS.div_ceil(threads))
            .map(|chunk| s.spawn(move || chunk.iter().map(alarms_of).collect::<Vec<_>>()))
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().unwrap())
            .collect()
    });
    let visitor_alarms: usize = alarms.iter().map(|a| a.0).sum();
    let page_alarms: usize = alarms.iter().map(|a| a.1).sum();
    let rate = |n: usize| n as f64 / EXPERIMENTS as f64;
    let (visitor_rate, page_rate) = (rate(visitor_alarms), rate(page_alarms));
    println!(
        "A/A, simulated: resampling visitors {visitor_alarms}/{EXPERIMENTS} = {:.1}%, resampling page views {page_alarms}/{EXPERIMENTS} = {:.1}%",
        visitor_rate * 100.0,
        page_rate * 100.0
    );

    let note = format!(
        "# A/A check (simulated data)\n\n\
         Simulated, not real traffic. {EXPERIMENTS} A/A experiments, seed {SEED}, {VISITORS_PER_ARM} visitors per arm, \
         1 to 8 page views each ({views_total} page views in all), LCP log-normal around 2,000 ms with a per-visitor speed factor. \
         Both arms come from the same distribution, so every 95% interval on the p75 difference that excludes 0 is a false alarm (target 5%).\n\n\
         | Method | False alarms | Rate |\n|---|---|---|\n\
         | Resample visitors (what the guard uses) | {visitor_alarms} / {EXPERIMENTS} | {:.1}% |\n\
         | Resample page views independently | {page_alarms} / {EXPERIMENTS} | {:.1}% |\n\n\
         One visitor's page loads move together, so treating them as independent makes the interval too narrow and raises false alarms.\n\n\
         Reproduce: `cargo test --test aa_simulation -- --nocapture`\n",
        visitor_rate * 100.0,
        page_rate * 100.0
    );
    std::fs::write(
        concat!(env!("CARGO_MANIFEST_DIR"), "/bench/aa_result.md"),
        note,
    )
    .unwrap();

    assert!(
        visitor_rate <= 0.08,
        "visitor resampling false alarms {visitor_rate}"
    );
    assert!(
        page_rate >= visitor_rate * 2.0 && page_rate >= 0.10,
        "page resampling should alarm clearly more: {page_rate} vs {visitor_rate}"
    );
}
