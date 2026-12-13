//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

use std::cell::RefCell;
use std::io::{self, Write};

use super::Say;

/// A writer whose every write is refused.
struct Refusing;

impl Write for Refusing {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::other("closed"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Fails if `say` leaves out the newline: the two lines would run together.
#[test]
fn each_line_is_written_with_its_newline() {
    let out = RefCell::new(Vec::new());
    out.say("one");
    out.say("two");
    assert_eq!(out.into_inner(), b"one\ntwo\n");
}

/// Fails if a refused write panics or is carried out of the call.
#[test]
fn a_writer_that_refuses_does_not_stop_the_run() {
    let out = RefCell::new(Refusing);
    out.say("lost");
}
