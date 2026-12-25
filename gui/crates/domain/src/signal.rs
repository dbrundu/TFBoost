//! Signals in text files: columns of numbers, one sample per line.

use serde::{Deserialize, Serialize};

use crate::analysis::Separator;

/// Points of a curve, x then y.
pub type Points = Vec<(f64, f64)>;

/// What the first look at a signal file tells.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SignalInfo {
    pub samples: usize,
    /// The time between the first two samples.
    pub step: Option<f64>,
    /// Whether that step holds for the whole file, within 1 %.
    pub uniform: bool,
    /// Lines at the top that hold no numbers.
    pub header_lines: usize,
    /// Columns in the first line of numbers.
    pub columns: usize,
}

fn fields(line: &str, separator: Separator) -> impl Iterator<Item = &str> {
    line.split(move |c| separator.chars().contains(c))
        .map(str::trim)
        .filter(|f| !f.is_empty())
}

fn number(text: &str) -> Option<f64> {
    text.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Reads the time (column 0) and one value column, after `skip` lines. Lines
/// that aren't numbers are left out.
pub fn read(text: &str, separator: Separator, skip: usize, column: usize) -> (SignalInfo, Points) {
    let mut info = SignalInfo::default();
    let mut points = Points::new();
    for line in text.lines().skip(skip) {
        let mut time = None;
        let mut value = None;
        let mut columns = 0;
        for (i, field) in fields(line, separator).enumerate() {
            if i == 0 {
                time = number(field);
            }
            if i == column {
                value = number(field);
            }
            columns = i + 1;
        }
        match (time, value) {
            (Some(t), Some(v)) => {
                if points.is_empty() {
                    info.columns = columns;
                }
                points.push((t, v));
            }
            _ if points.is_empty() => info.header_lines += 1,
            _ => {}
        }
    }
    if points.is_empty() {
        info.header_lines = 0;
    }
    info.samples = points.len();
    info.step = match points.as_slice() {
        [a, b, ..] => Some(b.0 - a.0),
        _ => None,
    };
    info.uniform = info.step.is_some_and(|step| {
        // Times are often rounded to six digits: allow for that too.
        points.windows(2).all(|w| {
            let rounding = 1e-5 * w[1].0.abs();
            (w[1].0 - w[0].0 - step).abs() <= 0.01 * step.abs() + rounding
        })
    });
    (info, points)
}

/// The first line (counted from 1) with too few columns to hold `column`.
/// The C++ programs crash on such a line. Blank lines are skipped, as there.
pub fn short_line(text: &str, separator: Separator, skip: usize, column: usize) -> Option<usize> {
    text.lines()
        .enumerate()
        .skip(skip)
        .find(|(_, line)| !line.trim().is_empty() && fields(line, separator).count() <= column)
        .map(|(i, _)| i + 1)
}

/// Thins a curve for drawing. Each group of points gives its lowest and
/// highest, so narrow peaks stay visible.
pub fn thin(points: &[(f64, f64)], max: usize) -> Points {
    let groups = (max / 2).max(1);
    if points.len() <= max {
        return points.to_vec();
    }
    let size = points.len().div_ceil(groups);
    let mut out = Points::with_capacity(max);
    for group in points.chunks(size) {
        let by_y = |a: &&(f64, f64), b: &&(f64, f64)| a.1.total_cmp(&b.1);
        if let (Some(low), Some(high)) = (group.iter().min_by(by_y), group.iter().max_by(by_y)) {
            let (first, second) = if low.0 <= high.0 {
                (low, high)
            } else {
                (high, low)
            };
            out.push(*first);
            if first != second {
                out.push(*second);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_columns_and_step() {
        let (info, points) = read("0 1 9\n1e-12 2 9\n2e-12 3 9\n", Separator::Whitespace, 0, 1);
        assert_eq!(points, [(0.0, 1.0), (1e-12, 2.0), (2e-12, 3.0)]);
        assert_eq!(info.step, Some(1e-12));
        assert!(info.uniform);
        assert_eq!((info.samples, info.columns, info.header_lines), (3, 3, 0));
    }

    #[test]
    fn finds_headers_as_ltspice_writes_them() {
        let (info, points) = read(
            "time\tV(out)\n0\t1\n5e-13\t2\n9e-12\t2\n",
            Separator::Whitespace,
            0,
            1,
        );
        assert_eq!(info.header_lines, 1);
        assert_eq!(points.len(), 3);
        assert!(!info.uniform);
        let (info, _) = read("time\tV(out)\n0\t1\n", Separator::Whitespace, 1, 1);
        assert_eq!(info.header_lines, 0);
    }

    #[test]
    fn a_missing_column_reads_nothing() {
        let (info, points) = read("0 1\n1 2\n", Separator::Whitespace, 0, 5);
        assert!(points.is_empty());
        assert_eq!(info.header_lines, 0);
        assert!(read("0,1\n1,2\n", Separator::Comma, 0, 1).1.len() == 2);
    }

    #[test]
    fn finds_lines_that_would_crash_the_program() {
        let text = "title\n0 1\n\n1 2\n3\n";
        assert_eq!(short_line(text, Separator::Whitespace, 0, 1), Some(1));
        assert_eq!(short_line(text, Separator::Whitespace, 1, 1), Some(5));
        assert_eq!(short_line(text, Separator::Whitespace, 1, 0), None);
    }

    #[test]
    fn thinning_keeps_peaks_and_order() {
        let mut points: Points = (0..10_000).map(|i| (f64::from(i), 0.0)).collect();
        points[4321].1 = 5.0;
        let thinned = thin(&points, 500);
        assert!(thinned.len() <= 500);
        assert!(thinned.contains(&(4321.0, 5.0)));
        assert!(thinned.windows(2).all(|w| w[0].0 < w[1].0));
        assert_eq!(thin(&points[..10], 500).len(), 10);
    }
}
