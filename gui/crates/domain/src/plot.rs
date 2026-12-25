//! Plot geometry: scales, ticks and paths. The components only draw it.

use crate::number::si_scale;

/// One axis: a data range mapped to pixels, with round ticks.
#[derive(Clone, Debug, PartialEq)]
pub struct Axis {
    pub min: f64,
    pub max: f64,
    from: f64,
    to: f64,
    /// Tick positions in data units, with their labels.
    pub ticks: Vec<(f64, String)>,
    /// The axis title with the prefixed unit: `Time (ns)`.
    pub title: String,
    /// From data units to the shown unit.
    pub scale: f64,
}

impl Axis {
    /// `from` and `to` are the pixels of the lowest and highest value.
    pub fn new(
        name: &str,
        unit: &str,
        range: (f64, f64),
        pixels: (f64, f64),
        ticks: usize,
    ) -> Self {
        let (mut min, mut max) = range;
        if !(min.is_finite() && max.is_finite()) || min > max {
            (min, max) = (0.0, 1.0);
        }
        if min == max {
            let pad = if min == 0.0 { 1.0 } else { min.abs() * 0.1 };
            (min, max) = (min - pad, max + pad);
        }
        let magnitude = min.abs().max(max.abs());
        let (scale, unit) = if unit.is_empty() {
            // Without a unit, very small or large values share a power of ten.
            let exponent = magnitude.log10().floor() as i32;
            if (-2..=4).contains(&exponent) {
                (1.0, String::new())
            } else {
                (
                    10f64.powi(-exponent),
                    format!("×10{}", superscript(exponent)),
                )
            }
        } else {
            let (scale, prefix) = si_scale(magnitude);
            (scale, format!("{prefix}{unit}"))
        };
        let step = nice_step((max - min) * scale / ticks.max(1) as f64);
        // Enough digits to tell neighbouring ticks apart.
        let decimals = (-step.log10().floor()).max(0.0) as usize;
        let first = (min * scale / step - 1e-9).ceil() as i64;
        let last = (max * scale / step + 1e-9).floor() as i64;
        let ticks = (first..=last)
            .map(|i| {
                let shown = i as f64 * step;
                (shown / scale, format!("{shown:.decimals$}"))
            })
            .collect();
        let title = if unit.is_empty() {
            name.to_owned()
        } else {
            format!("{name} ({unit})")
        };
        Self {
            min,
            max,
            from: pixels.0,
            to: pixels.1,
            ticks,
            title,
            scale,
        }
    }

    pub fn px(&self, value: f64) -> f64 {
        self.from + (value - self.min) / (self.max - self.min) * (self.to - self.from)
    }

    pub fn value(&self, px: f64) -> f64 {
        self.min + (px - self.from) / (self.to - self.from) * (self.max - self.min)
    }
}

fn superscript(n: i32) -> String {
    n.to_string()
        .chars()
        .map(|c| match c {
            '-' => '⁻',
            '1' => '¹',
            '2' => '²',
            '3' => '³',
            // The other superscript digits follow each other in Unicode.
            _ => c
                .to_digit(10)
                .and_then(|d| char::from_u32(0x2070 + d))
                .unwrap_or(c),
        })
        .collect()
}

/// The nearest of 1, 2 or 5 times a power of ten, at or above `raw`.
fn nice_step(raw: f64) -> f64 {
    let base = 10f64.powf(raw.log10().floor());
    let factor = match raw / base {
        r if r <= 1.0 + 1e-9 => 1.0,
        r if r <= 2.0 + 1e-9 => 2.0,
        r if r <= 5.0 + 1e-9 => 5.0,
        _ => 10.0,
    };
    base * factor
}

/// The lowest and highest x and y over several curves.
pub fn bounds<'a>(curves: impl Iterator<Item = &'a (f64, f64)>) -> ((f64, f64), (f64, f64)) {
    let start = (f64::INFINITY, f64::NEG_INFINITY);
    curves.fold((start, start), |(x, y), p| {
        ((x.0.min(p.0), x.1.max(p.0)), (y.0.min(p.1), y.1.max(p.1)))
    })
}

/// A little air above and below a curve.
pub fn padded((min, max): (f64, f64)) -> (f64, f64) {
    let pad = (max - min) * 0.05;
    (min - pad, max + pad)
}

/// An SVG path through the points.
pub fn line_path(points: &[(f64, f64)], x: &Axis, y: &Axis) -> String {
    let mut path = String::with_capacity(points.len() * 14);
    for (i, p) in points.iter().enumerate() {
        path.push(if i == 0 { 'M' } else { 'L' });
        path.push_str(&format!("{:.1} {:.1}", x.px(p.0), y.px(p.1)));
    }
    path
}

/// A column with a rounded top, standing on the baseline.
pub fn column_path(left: f64, right: f64, top: f64, base: f64) -> String {
    let r = 4f64.min((right - left) / 2.0).min(base - top).max(0.0);
    format!(
        "M{left:.1} {base:.1}V{:.1}Q{left:.1} {top:.1} {:.1} {top:.1}H{:.1}Q{right:.1} {top:.1} {right:.1} {:.1}V{base:.1}Z",
        top + r,
        left + r,
        right - r,
        top + r
    )
}

/// The index of the point nearest to `x`, in points sorted by x.
pub fn nearest(points: &[(f64, f64)], x: f64) -> Option<usize> {
    let after = points.partition_point(|p| p.0 < x);
    match (after.checked_sub(1), points.get(after)) {
        (None, None) => None,
        (None, Some(_)) => Some(0),
        (Some(before), None) => Some(before),
        (Some(before), Some(next)) => Some(if x - points[before].0 <= next.0 - x {
            before
        } else {
            after
        }),
    }
}

/// A measurement's name and unit from a ROOT axis title: `Time (s)`.
pub fn split_title(title: &str) -> (&str, &str) {
    title
        .trim()
        .strip_suffix([')', ']'])
        .and_then(|t| t.split_once(['(', '[']))
        .map_or((title.trim(), ""), |(name, unit)| {
            (name.trim(), unit.trim())
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axis_without_a_unit() {
        let a = Axis::new("Value", "", (0.0, 2.1e-6), (0.0, 400.0), 4);
        assert_eq!(a.title, "Value (×10⁻⁶)");
        let labels: Vec<_> = a.ticks.iter().map(|t| t.1.as_str()).collect();
        assert_eq!(labels, ["0", "1", "2"]);
        assert_eq!(
            Axis::new("Events", "", (0.0, 40.0), (0.0, 1.0), 4).title,
            "Events"
        );
    }

    #[test]
    fn axis_uses_a_readable_unit() {
        let a = Axis::new("Time", "s", (0.0, 4e-9), (0.0, 400.0), 5);
        assert_eq!(a.title, "Time (ns)");
        let labels: Vec<_> = a.ticks.iter().map(|t| t.1.as_str()).collect();
        assert_eq!(labels, ["0", "1", "2", "3", "4"]);
        assert!((a.px(2e-9) - 200.0).abs() < 1e-9);
        assert!((a.value(200.0) - 2e-9).abs() < 1e-18);
    }

    #[test]
    fn neighbouring_ticks_get_different_labels() {
        let a = Axis::new("Time", "s", (1.0455e-9, 1.141e-9), (0.0, 400.0), 5);
        let labels: Vec<_> = a.ticks.iter().map(|t| t.1.as_str()).collect();
        assert_eq!(labels, ["1.06", "1.08", "1.10", "1.12", "1.14"]);
    }

    #[test]
    fn odd_ranges_do_not_break_it() {
        for range in [
            (0.0, 0.0),
            (5.0, 5.0),
            (f64::INFINITY, f64::NEG_INFINITY),
            (-1e-30, 1e-30),
        ] {
            let a = Axis::new("x", "V", range, (0.0, 100.0), 5);
            assert!(!a.ticks.is_empty() && a.ticks.len() < 20, "{range:?}");
            assert!(a.px(a.min).is_finite());
        }
    }

    #[test]
    fn finds_the_nearest_point() {
        let p = [(0.0, 0.0), (1.0, 0.0), (2.0, 0.0)];
        assert_eq!(nearest(&p, -5.0), Some(0));
        assert_eq!(nearest(&p, 1.4), Some(1));
        assert_eq!(nearest(&p, 1.6), Some(2));
        assert_eq!(nearest(&p, 9.0), Some(2));
        assert_eq!(nearest(&[], 1.0), None);
    }

    #[test]
    fn splits_axis_titles() {
        assert_eq!(split_title("Time (s)"), ("Time", "s"));
        assert_eq!(split_title("RMS [V]"), ("RMS", "V"));
        assert_eq!(split_title("Time[s]"), ("Time", "s"));
        assert_eq!(split_title("Slope (uV/ps)"), ("Slope", "uV/ps"));
        assert_eq!(split_title("counts"), ("counts", ""));
    }
}
