//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The answers a predicate is held against, from two fixed tables.

use notko::Maybe;
use renki_config::Answers;

/// A variable and a command's exit answered from two fixed tables; a
/// command the table does not hold did not start.
pub struct Said<'a> {
    pub vars:  &'a [(&'a str, &'a str)],
    pub exits: &'a [(&'a str, i32)],
}

impl<'a> Answers<'a> for Said<'a> {
    fn var(&self, name: &str) -> Maybe<&'a str> {
        match self.vars.iter().find(|(k, _)| *k == name) {
            Some((_, v)) => Maybe::Is(v),
            None => Maybe::Isnt,
        }
    }

    fn exit(&self, command: &str) -> Maybe<i32> {
        match self.exits.iter().find(|(c, _)| *c == command) {
            Some((_, e)) => Maybe::Is(*e),
            None => Maybe::Isnt,
        }
    }
}
