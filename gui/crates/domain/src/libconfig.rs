//! A small writer for libconfig files.

use crate::number::cfg_float;

/// Builds the text of a `.cfg` file, one setting per line.
#[derive(Debug, Default)]
pub struct Cfg {
    text: String,
    indent: usize,
}

impl Cfg {
    pub fn new(title: &str) -> Self {
        let mut cfg = Self::default();
        cfg.comment(title);
        cfg
    }

    fn line(&mut self, line: &str) {
        for _ in 0..self.indent {
            self.text.push_str("    ");
        }
        self.text.push_str(line);
        self.text.push('\n');
    }

    fn setting(&mut self, key: &str, value: &str) -> &mut Self {
        self.line(&format!("{key} = {value};"));
        self
    }

    pub fn comment(&mut self, text: &str) -> &mut Self {
        self.line(&format!("# {}", text.replace(['\n', '\r'], " ")));
        self
    }

    /// A blank line and a comment before a group of settings.
    pub fn section(&mut self, title: &str) -> &mut Self {
        self.text.push('\n');
        self.comment(title)
    }

    pub fn string(&mut self, key: &str, value: &str) -> &mut Self {
        let value = quote(value);
        self.setting(key, &value)
    }

    pub fn float(&mut self, key: &str, value: f64) -> &mut Self {
        self.setting(key, &cfg_float(value))
    }

    pub fn int(&mut self, key: &str, value: i64) -> &mut Self {
        self.setting(key, &value.to_string())
    }

    pub fn bool(&mut self, key: &str, value: bool) -> &mut Self {
        self.setting(key, if value { "true" } else { "false" })
    }

    pub fn group(&mut self, key: &str, fill: impl FnOnce(&mut Self)) -> &mut Self {
        self.line(&format!("{key} : {{"));
        self.indent += 1;
        fill(self);
        self.indent -= 1;
        self.line("};");
        self
    }

    pub fn finish(self) -> String {
        self.text
    }
}

/// A libconfig string literal. A path must not be able to end the string and
/// add settings of its own.
fn quote(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c if c.is_ascii_control() => out.push_str(&format!("\\x{:02x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_typed_settings() {
        let mut cfg = Cfg::new("title");
        cfg.string("Path", "/data/a")
            .float("dT", 1.0)
            .int("N", 5)
            .bool("On", true);
        cfg.group("TF", |g| {
            g.float("Rf", 4300.0);
        });
        assert_eq!(
            cfg.finish(),
            "# title\nPath = \"/data/a\";\ndT = 1.0;\nN = 5;\nOn = true;\nTF : {\n    Rf = 4300.0;\n};\n"
        );
    }

    #[test]
    fn strings_cannot_escape_their_quotes() {
        assert_eq!(quote("a\"; x = \"b"), r#""a\"; x = \"b""#);
        assert_eq!(quote(" \t"), r#"" \t""#);
        assert_eq!(quote("a\\b\nc"), r#""a\\b\nc""#);
    }
}
