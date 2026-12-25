//! Numbers as typed (`20e-12`, `20p`, `4.3k`) and as libconfig needs them.

/// SI prefixes accepted after a number, with their power of ten.
const PREFIXES: [(char, i32); 11] = [
    ('f', -15),
    ('p', -12),
    ('n', -9),
    ('u', -6),
    ('µ', -6), // micro sign
    ('μ', -6), // Greek mu
    ('m', -3),
    ('k', 3),
    ('M', 6),
    ('G', 9),
    ('T', 12),
];

/// Reads a finite number: plain, with an exponent, or with one SI prefix.
pub fn parse_float(text: &str) -> Option<f64> {
    let text = text.trim();
    let plain = |t: &str| {
        // `f64::from_str` also takes "inf" and "nan"; a digit rules them out.
        t.contains(|c: char| c.is_ascii_digit())
            .then(|| t.parse::<f64>().ok().filter(|v| v.is_finite()))
            .flatten()
    };
    if let Some(value) = plain(text) {
        return Some(value);
    }
    let (prefix, exponent) = text
        .chars()
        .last()
        .and_then(|last| PREFIXES.iter().find(|(p, _)| *p == last))?;
    let number = text.strip_suffix(*prefix)?.trim_end();
    if number.contains(['e', 'E']) {
        return None;
    }
    // Through the decimal text, so `20p` is exactly the same as `20e-12`.
    plain(&format!("{number}e{exponent}"))
}

/// Reads a whole number that fits the programs' C++ `int`.
pub fn parse_int(text: &str) -> Option<i64> {
    let value = text.trim().parse::<i64>().ok()?;
    i32::try_from(value).ok().map(i64::from)
}

/// A float for a `.cfg` file. libconfig is strict about types: `0` is an
/// integer, and reading it as a double aborts the program, so a float always
/// has a decimal point or an exponent.
pub fn cfg_float(value: f64) -> String {
    format!("{value:?}")
}

/// A value with an SI prefix and three significant digits: `4.05e-10`, "s" →
/// `405 ps`.
pub fn si(value: f64, unit: &str) -> String {
    if value == 0.0 || !value.is_finite() {
        return format!("{value} {unit}").trim_end().to_owned();
    }
    let (scale, prefix) = si_scale(value.abs());
    let scaled = value * scale;
    let decimals = match scaled.abs() {
        v if v >= 99.95 => 0,
        v if v >= 9.995 => 1,
        _ => 2,
    };
    let text = format!("{scaled:.decimals$}");
    let text = if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    };
    format!("{text} {prefix}{unit}").trim_end().to_owned()
}

/// The factor and prefix that bring a magnitude into 1..1000.
pub fn si_scale(magnitude: f64) -> (f64, &'static str) {
    const STEPS: [(i32, &str); 9] = [
        (12, "T"),
        (9, "G"),
        (6, "M"),
        (3, "k"),
        (0, ""),
        (-3, "m"),
        (-6, "µ"),
        (-9, "n"),
        (-12, "p"),
    ];
    if magnitude <= 0.0 || !magnitude.is_finite() {
        return (1.0, "");
    }
    STEPS
        .iter()
        // 0.9995 so that a value that would print as 1000 takes the next prefix.
        .find(|(e, _)| magnitude >= 0.9995 * 10f64.powi(*e))
        .map_or((1e15, "f"), |(e, p)| (10f64.powi(-e), p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_exponents_and_prefixes() {
        assert_eq!(parse_float("20e-12"), Some(20e-12));
        assert_eq!(parse_float(" 20p "), Some(20e-12));
        assert_eq!(parse_float("4.3k"), Some(4300.0));
        assert_eq!(parse_float("-0.5"), Some(-0.5));
        assert_eq!(parse_float("50 f"), Some(50e-15));
        assert_eq!(parse_float("3e6"), Some(3e6));
        for bad in ["", "p", "abc", "inf", "nan", "1e999", "1e3k", "1,5", "20ps"] {
            assert_eq!(parse_float(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn ints_fit_a_c_int() {
        assert_eq!(parse_int("16384"), Some(16384));
        assert_eq!(parse_int("3000000000"), None);
        assert_eq!(parse_int("1.5"), None);
    }

    #[test]
    fn cfg_floats_are_never_ints() {
        for v in [0.0, 1.0, 220.0, 1e-12, 2e-15, 1e9, 1e16, 0.985, -3.0, 1e300] {
            let text = cfg_float(v);
            assert!(text.contains(['.', 'e']), "{text}");
            assert_eq!(text.parse::<f64>().unwrap(), v);
        }
    }

    #[test]
    fn si_output() {
        assert_eq!(si(4.05e-10, "s"), "405 ps");
        assert_eq!(si(1e-9, "s"), "1 ns");
        assert_eq!(si(4300.0, "Ω"), "4.3 kΩ");
        assert_eq!(si(0.0, "V"), "0 V");
        assert_eq!(si(999.96, "V"), "1 kV");
        assert_eq!(si(5e-15, "F"), "5 fF");
        assert_eq!(si(1.05, ""), "1.05");
        assert_eq!(si(-0.0023, "V"), "-2.3 mV");
    }
}
