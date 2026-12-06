//! CSV export helpers with spreadsheet formula-injection protection.
//!
//! Every exported cell goes through [`csv_safe`]: a cell whose first
//! non-blank character could start a formula (`=`, `+`, `-`, `@`, or a tab
//! or carriage return, including their full-width forms) gets a leading
//! `'` so spreadsheets show it as text.

use crate::utils::errors::{AppError, AppResult};

fn is_formula_trigger(c: char) -> bool {
    matches!(
        c,
        '=' | '+' | '-' | '@' | '\t' | '\r' | '\u{FF1D}' | '\u{FF0B}' | '\u{FF0D}' | '\u{FF20}'
    )
}

/// Neutralize a cell that a spreadsheet could evaluate as a formula.
pub fn csv_safe(v: &str) -> String {
    let first = v
        .chars()
        .find(|c| !(c.is_whitespace() && *c != '\t' && *c != '\r'));
    if first.is_some_and(is_formula_trigger) {
        format!("'{v}")
    } else {
        v.to_string()
    }
}

/// A CSV writer whose records are always escaped with [`csv_safe`].
pub struct SafeWriter {
    inner: csv::Writer<Vec<u8>>,
}

impl Default for SafeWriter {
    fn default() -> Self {
        Self::new()
    }
}

impl SafeWriter {
    pub fn new() -> Self {
        Self {
            inner: csv::Writer::from_writer(Vec::new()),
        }
    }

    pub fn record<I, S>(&mut self, cells: I) -> AppResult<()>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.inner
            .write_record(cells.into_iter().map(|c| csv_safe(c.as_ref())))
            .map_err(|e| AppError::Internal(e.to_string()))
    }

    pub fn finish(self) -> AppResult<Vec<u8>> {
        self.inner
            .into_inner()
            .map_err(|e| AppError::Internal(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formula_prefixes_are_neutralized() {
        for bad in [
            "=1+1",
            "+cmd",
            "-2+3",
            "@SUM(A1)",
            "\t=x",
            "\r=x",
            "  =HYPERLINK(\"x\")",
            " \n+1",
            "\u{a0}@x",
            "\u{FF1D}1+1",
        ] {
            assert_eq!(csv_safe(bad), format!("'{bad}"), "{bad:?}");
        }
        for ok in [
            "",
            "   ",
            "hello",
            "a=b",
            "jane@example.com",
            "2026-01-01",
            "12",
        ] {
            assert_eq!(csv_safe(ok), ok);
        }
    }

    #[test]
    fn writer_escapes_every_cell() {
        let mut w = SafeWriter::new();
        w.record(["=title", "ok", " @x"]).unwrap();
        let out = String::from_utf8(w.finish().unwrap()).unwrap();
        assert_eq!(out, "'=title,ok,' @x\n");
    }
}
