//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! What only the host can answer a predicate: a variable's value and a shell
//! command's exit.

#[cfg(feature = "processes")]
use core::cell::Cell;
#[cfg(feature = "processes")]
use core::ffi::CStr;
use core::marker::PhantomData;

use notko::Maybe;
use renki_config::Answers;

use crate::{BadRead, Host};

/// `renki_config::Answers` over the host `H`: the variable for an `Env`
/// predicate, and for a `Shell` one the exit of `sh -c` in the manifest's
/// directory.
///
/// The values of the variables the manifest's predicates name are copied out
/// of the process when it is made, into memory of the room, so a value it
/// answers borrows the room and nothing of the process; a shell runs each
/// time it is asked, and nothing it answers is kept.
pub struct Ambient<'r, H: Host> {
    /// One record a variable: its name, a NUL, `1` and its value where it is
    /// set or `0` where it is not, and a NUL.
    vars:   &'r [u8],
    /// The directory a shell runs in.
    #[cfg(feature = "processes")]
    dir:    &'r CStr,
    /// The first shell that could not be run, kept for the reader to refuse.
    #[cfg(feature = "processes")]
    failed: Cell<Maybe<BadRead<'r>>>,
    host:   PhantomData<H>,
}

impl<'r, H: Host> Ambient<'r, H> {
    /// The answers over the records `vars`, a shell running in the directory
    /// `dir`.
    #[cfg(feature = "processes")]
    pub(crate) fn new(vars: &'r [u8], dir: &'r CStr) -> Self {
        Ambient {
            vars,
            dir,
            failed: Cell::new(Maybe::Isnt),
            host: PhantomData,
        }
    }

    /// The answers over the records `vars`; with no feature `processes` no
    /// shell runs, so there is no directory to keep.
    #[cfg(not(feature = "processes"))]
    pub(crate) fn new(vars: &'r [u8]) -> Self {
        Ambient {
            vars,
            host: PhantomData,
        }
    }

    /// The first shell that could not be run since it was made, where one
    /// could not.
    pub(crate) fn failed(&self) -> Maybe<BadRead<'r>> {
        #[cfg(feature = "processes")]
        return self.failed.get();
        #[cfg(not(feature = "processes"))]
        Maybe::Isnt
    }
}

impl<'r, H: Host> Answers<'r> for Ambient<'r, H> {
    fn var(&self, name: &str) -> Maybe<&'r str> {
        let mut rest = self.vars;
        while let Some(end) = rest.iter().position(|b| *b == 0) {
            let (named, after) = (&rest[.. end], &rest[end + 1 ..]);
            let Some(stop) = after.iter().position(|b| *b == 0) else {
                break;
            };
            let (record, next) = (&after[.. stop], &after[stop + 1 ..]);
            if named == name.as_bytes() {
                return match record.split_first() {
                    Some((b'1', value)) => {
                        match core::str::from_utf8(value) {
                            Ok(v) => Maybe::Is(v),
                            Err(_) => Maybe::Isnt,
                        }
                    },
                    _ => Maybe::Isnt,
                };
            }
            rest = next;
        }
        Maybe::Isnt
    }

    fn exit(&self, command: &str) -> Maybe<i32> {
        #[cfg(feature = "processes")]
        {
            let mut spare = [0u8; crate::reader::PATH];
            let bytes = command.as_bytes();
            let Some(at) = spare.get_mut(..= bytes.len()) else {
                return Maybe::Isnt;
            };
            at[.. bytes.len()].copy_from_slice(bytes);
            at[bytes.len()] = 0;
            let Ok(command) = CStr::from_bytes_with_nul(at) else {
                return Maybe::Isnt;
            };
            match H::shell(self.dir, command) {
                notko::Outcome::Ok(code) => code,
                notko::Outcome::Err(e) => {
                    if self.failed.get().isnt() {
                        self.failed.set(Maybe::Is(e));
                    }
                    Maybe::Isnt
                },
            }
        }
        #[cfg(not(feature = "processes"))]
        {
            let _ = command;
            Maybe::Isnt
        }
    }
}
