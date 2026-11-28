//! One millisecond axis shared by every lane, scaled the way the results page scales it.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Axis {
    pub min: f64,
    pub max: f64,
}

impl Axis {
    /// Spans `values` with 15% padding each side (100 ms when they are all equal); None when empty.
    pub fn fit(values: &[f64]) -> Option<Self> {
        let lo = values.iter().copied().reduce(f64::min)?;
        let hi = values.iter().copied().reduce(f64::max)?;
        let pad = if hi > lo { (hi - lo) * 0.15 } else { 100.0 };
        Some(Self {
            min: lo - pad,
            max: hi + pad,
        })
    }

    /// Position of `v` in half cells across `cells` columns: 0 ..= 2 * cells - 1.
    /// Half cells let an interval end mid-cell, which doubles the drawn precision.
    pub fn half_cell(&self, v: f64, cells: u16) -> u16 {
        let slots = f64::from(cells.max(1)) * 2.0 - 1.0;
        let t = ((v - self.min) / (self.max - self.min)).clamp(0.0, 1.0);
        (t * slots).round() as u16
    }

    pub fn cell(&self, v: f64, cells: u16) -> u16 {
        self.half_cell(v, cells) / 2
    }

    /// Round tick values about `count` apart (steps of 1, 2, 2.5 or 5 times a power of ten).
    pub fn ticks(&self, count: usize) -> Vec<f64> {
        let step0 = (self.max - self.min) / count.max(1) as f64;
        if step0 <= 0.0 || !step0.is_finite() {
            return vec![];
        }
        let mag = 10f64.powf(step0.log10().floor());
        let step = [1.0, 2.0, 2.5, 5.0, 10.0]
            .iter()
            .map(|m| m * mag)
            .find(|s| *s >= step0)
            .unwrap_or(10.0 * mag);
        let first = (self.min / step).ceil() as i64;
        let last = (self.max / step).floor() as i64;
        (first..=last).map(|i| (i as f64 * step).round()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pads_fifteen_percent_each_side() {
        let a = Axis::fit(&[2000.0, 3000.0]).unwrap();
        assert_eq!((a.min, a.max), (1850.0, 3150.0));
        assert_eq!(Axis::fit(&[]), None);
        let flat = Axis::fit(&[500.0, 500.0]).unwrap();
        assert_eq!((flat.min, flat.max), (400.0, 600.0));
    }

    #[test]
    fn maps_the_ends_to_the_first_and_last_half_cell() {
        let a = Axis {
            min: 0.0,
            max: 100.0,
        };
        assert_eq!(a.half_cell(0.0, 10), 0);
        assert_eq!(a.half_cell(100.0, 10), 19);
        assert_eq!(a.half_cell(-50.0, 10), 0);
        assert_eq!(a.half_cell(500.0, 10), 19);
        assert_eq!(a.cell(50.0, 10), 5);
    }

    #[test]
    fn ticks_land_on_round_values_inside_the_axis() {
        let a = Axis {
            min: 1850.0,
            max: 3150.0,
        };
        assert_eq!(a.ticks(6), vec![2000.0, 2250.0, 2500.0, 2750.0, 3000.0]);
        let t = Axis::fit(&[2004.0, 2068.0, 2376.0, 2476.0, 2532.0])
            .unwrap()
            .ticks(4);
        assert!(t.iter().all(|v| v % 100.0 == 0.0), "{t:?}");
    }
}
