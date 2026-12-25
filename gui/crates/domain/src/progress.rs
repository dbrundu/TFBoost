//! Reading the programs' output while they run.

use serde::{Deserialize, Serialize};

/// What the output says so far.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LogScan {
    /// Files started.
    pub started: u64,
    /// Events rejected because no signal crossed the threshold.
    pub skipped: u64,
    /// Warnings about results that are not numbers.
    pub nan_warnings: u64,
    /// The message of a fatal error (`SAFE_EXIT` in `tfboost/Utils.h`). The
    /// exit status says only that there was one.
    pub fatal: Option<String>,
}

impl LogScan {
    /// Takes one line, without colour codes.
    pub fn line(&mut self, line: &str) {
        let line = line.trim();
        if let Some((_, message)) = line.split_once("[EXIT:]") {
            self.fatal.get_or_insert_with(|| message.trim().to_owned());
        } else if line.starts_with("| INDEX") {
            self.started += 1;
        } else if line.contains("Skipping empty event") {
            self.skipped += 1;
        } else if line.contains("HYDRA WARNING: NAN") {
            self.nan_warnings += 1;
        } else if line.contains("Error: input dir does not exist") {
            self.fatal
                .get_or_insert_with(|| "The input folder doesn't exist.".to_owned());
        }
    }
}

/// Removes terminal colour codes (`ESC [ … letter`).
pub fn strip_ansi(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' && chars.peek() == Some(&'[') {
            chars.next();
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
        } else if !c.is_control() || c == '\t' {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_real_log() {
        let mut scan = LogScan::default();
        for line in [
            "    number of files in folder = 2719",
            "| \u{1b}[1;34mFILE\u{1b}[0m  : current_pos_10.000000_.txt ",
            "| \u{1b}[1;34mINDEX\u{1b}[0m : 0 ",
            "| \u{1b}[1;34mINDEX\u{1b}[0m : 1 ",
            " HYDRA WARNING: NAN found on",
            "\u{1b}[1;33mWarning: \u{1b}[0mSkipping empty event...",
        ] {
            scan.line(&strip_ansi(line));
        }
        assert_eq!(
            scan,
            LogScan {
                started: 2,
                skipped: 1,
                nan_warnings: 1,
                fatal: None
            }
        );
    }

    #[test]
    fn keeps_the_first_fatal_message() {
        let mut scan = LogScan::default();
        scan.line(&strip_ansi(
            "\u{1b}[1;33m[EXIT:] \u{1b}[0mIn ReadTF(): Input file cannot be open.",
        ));
        scan.line("[EXIT:] second");
        assert_eq!(
            scan.fatal.as_deref(),
            Some("In ReadTF(): Input file cannot be open.")
        );
    }
}
