//! Reading form text into typed values, collecting every problem at once.

use serde::{Deserialize, Serialize};

use crate::number::{parse_float, parse_int};

/// One problem, tied to the form field that causes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldError {
    pub field: String,
    pub message: String,
}

/// Collects the errors while a form is read. The readers return a harmless
/// value on error, so one pass reports every problem.
#[derive(Debug, Default)]
pub struct Checker {
    errors: Vec<FieldError>,
}

impl Checker {
    pub fn fail(&mut self, field: &str, message: impl Into<String>) {
        self.errors.push(FieldError {
            field: field.to_owned(),
            message: message.into(),
        });
    }

    pub fn require(&mut self, ok: bool, field: &str, message: &str) {
        if !ok {
            self.fail(field, message);
        }
    }

    /// A number for which `ok` holds; `rule` completes "Must be …".
    pub fn float(&mut self, field: &str, text: &str, ok: impl Fn(f64) -> bool, rule: &str) -> f64 {
        match parse_float(text) {
            Some(value) if ok(value) => value,
            Some(_) => {
                self.fail(field, format!("Must be {rule}"));
                1.0
            }
            None => {
                self.fail(field, "Enter a number, such as 20e-12 or 20p");
                1.0
            }
        }
    }

    pub fn positive(&mut self, field: &str, text: &str) -> f64 {
        self.float(field, text, |v| v > 0.0, "greater than 0")
    }

    pub fn not_negative(&mut self, field: &str, text: &str) -> f64 {
        self.float(field, text, |v| v >= 0.0, "0 or more")
    }

    pub fn int(&mut self, field: &str, text: &str, min: i64, max: i64) -> i64 {
        match parse_int(text) {
            Some(value) if (min..=max).contains(&value) => value,
            Some(value) if value < min => {
                self.fail(field, format!("Must be {min} or more"));
                min
            }
            _ if text.trim().is_empty() || parse_int(text).is_none() => {
                self.fail(field, "Enter a whole number");
                min
            }
            _ => {
                self.fail(field, format!("Must be {max} or less"));
                max
            }
        }
    }

    pub fn path(&mut self, field: &str, text: &str, what: &str) -> String {
        let text = text.trim();
        if text.is_empty() {
            self.fail(field, format!("Choose {what}"));
        } else if text.contains(['\n', '\r', '\0']) {
            self.fail(field, "The path has characters that can't be used");
        }
        text.to_owned()
    }

    pub fn finish<T>(self, value: T) -> Result<T, Vec<FieldError>> {
        if self.errors.is_empty() {
            Ok(value)
        } else {
            Err(self.errors)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collects_every_error() {
        let mut c = Checker::default();
        c.positive("a", "0");
        c.positive("b", "x");
        c.int("c", "5", 1, 4);
        c.int("d", "0", 1, 4);
        c.int("e", "1.5", 1, 4);
        c.path("f", " ", "a folder");
        assert_eq!(c.int("g", "3", 1, 4), 3);
        let errors = c.finish(()).unwrap_err();
        let fields: Vec<_> = errors.iter().map(|e| e.field.as_str()).collect();
        assert_eq!(fields, ["a", "b", "c", "d", "e", "f"]);
        assert_eq!(errors[2].message, "Must be 4 or less");
        assert_eq!(errors[4].message, "Enter a whole number");
    }
}
