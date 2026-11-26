# A/A check (simulated data)

Simulated, not real traffic. 300 A/A experiments, seed 20261127, 100 visitors per arm, 1 to 8 page views each (269330 page views in all), LCP log-normal around 2,000 ms with a per-visitor speed factor. Both arms come from the same distribution, so every 95% interval on the p75 difference that excludes 0 is a false alarm (target 5%).

| Method | False alarms | Rate |
|---|---|---|
| Resample visitors (what the guard uses) | 16 / 300 | 5.3% |
| Resample page views independently | 88 / 300 | 29.3% |

One visitor's page loads move together, so treating them as independent makes the interval too narrow and raises false alarms.

Reproduce: `cargo test --test aa_simulation -- --nocapture`
