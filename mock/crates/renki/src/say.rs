//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! Where the lines of a run go: a writer handed in, standard error in a run,
//! so a test reads each line back as it was printed.

use std::cell::RefCell;
use std::io::Write;

/// The writer a run says its lines to, one line to a call.
pub(crate) trait Say {
    /// Write `line` and a newline in one write. A writer
    /// that fails is not a reason to fail the run, so its error is dropped.
    fn say(&self, line: &str);
}

impl<W: Write> Say for RefCell<W> {
    fn say(&self, line: &str) {
        let mut text = String::with_capacity(line.len() + 1);
        text.push_str(line);
        text.push('\n');
        let _ = self.borrow_mut().write_all(text.as_bytes());
    }
}

/// The standard error a run says its lines to.
pub(crate) fn stderr() -> RefCell<std::io::Stderr> {
    RefCell::new(std::io::stderr())
}

/// Say `line` on standard error, for what is handed no writer to say it to. Never
/// `eprintln!`, which ends the process where the line cannot be written, as it
/// cannot be to a log on a full disk.
pub(crate) fn to_stderr(line: &str) {
    stderr().say(line);
}

#[cfg(test)]
#[path = "say_tests.rs"]
mod tests;
