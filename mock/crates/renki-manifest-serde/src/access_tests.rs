//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The words a key's name is refused with, one kind of refusal at a time. The TOML store spells
//! no key the first two kinds refuse, so each is made from a segment as another store could
//! spell it.

use super::*;

/// The refusal of the segment `segment` with `lent` bytes to decode into.
fn refusal_of(segment: &str, lent: &mut [u8]) -> dotted::BadName {
    match Result::from(dotted::name(segment, lent)) {
        Ok(name) => panic!("{segment} was taken as {name:?}"),
        Err(bad) => bad,
    }
}

// Fails when `refused_name` answers a kind with the words for a name too long, or with the words
// of another kind: `Quote` answered `LONG_NAME` fails the first assertion of its words.
#[test]
fn each_kind_of_refused_name_has_words_true_of_it() {
    let mut room = [0u8; 16];
    let quote = refusal_of("\"ab", &mut room);
    assert_eq!(quote, dotted::BadName::Quote);
    assert_eq!(
        refused_name(quote),
        "the name's quotes do not close where its segment ends"
    );
    let escape = refusal_of("\"a\\qb\"", &mut room);
    assert_eq!(escape, dotted::BadName::Escape);
    assert_eq!(
        refused_name(escape),
        "the name holds an escape that is no escape of a basic string"
    );
    let short = refusal_of("\"a\\tb\"", &mut []);
    assert_eq!(short, dotted::BadName::Short);
    assert_eq!(
        refused_name(short),
        "the name holds an escape and is longer than 256 bytes"
    );
}
