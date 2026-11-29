//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The flags and the environment a resolution looks up, from two fixed tables.

use notko::Maybe;
use renki_config::{EnvKey, Lookup};

/// A flag and a variable answered from two fixed tables.
pub struct Cli<'a> {
    pub flags: &'a [(&'a str, &'a str)],
    pub env:   &'a [(&'a str, &'a str)],
}

impl Lookup for Cli<'_> {
    fn flag<'s>(&'s self, key: &str) -> Maybe<&'s str> {
        match self.flags.iter().find(|(k, _)| *k == key) {
            Some((_, v)) => Maybe::Is(v),
            None => Maybe::Isnt,
        }
    }

    fn env<'s>(&'s self, name: EnvKey<'_>) -> Maybe<&'s str> {
        let name = name.to_string();
        match self.env.iter().find(|(k, _)| *k == name) {
            Some((_, v)) => Maybe::Is(v),
            None => Maybe::Isnt,
        }
    }
}
