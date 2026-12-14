//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The map of a table is handed each name as `renki_config::dotted::name` gives
//! it: a quoted name without its quotes, borrowed from the room where it holds
//! no escape, decoded and passing where it holds one, and refused at its key
//! where that is longer than the bytes a walk keeps.

mod common;
#[path = "common/whole.rs"]
mod whole;

use std::fmt;

use common::{manifest, room};
use renki_manifest_serde::{BadManifest, read};
use serde::Deserialize;
use serde::de::{self, IgnoredAny, MapAccess, Visitor};
use whole::whole;

/// A name a map was handed, and whether it was lent from the room.
#[derive(Debug, PartialEq)]
struct Key {
    text:     String,
    borrowed: bool,
}

impl<'de> Deserialize<'de> for Key {
    fn deserialize<D: de::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Key;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a name")
            }

            fn visit_borrowed_str<E: de::Error>(self, v: &'de str) -> Result<Key, E> {
                Ok(Key {
                    text:     v.to_owned(),
                    borrowed: true,
                })
            }

            fn visit_str<E: de::Error>(self, v: &str) -> Result<Key, E> {
                Ok(Key {
                    text:     v.to_owned(),
                    borrowed: false,
                })
            }
        }
        d.deserialize_str(V)
    }
}

/// The names of a map, in the order it was handed them, the values ignored.
#[derive(Debug, PartialEq)]
struct Names(Vec<Key>);

impl<'de> Deserialize<'de> for Names {
    fn deserialize<D: de::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = Names;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a table")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Names, A::Error> {
                let mut keys = Vec::new();
                while let Some(key) = map.next_key::<Key>()? {
                    map.next_value::<IgnoredAny>()?;
                    keys.push(key);
                }
                Ok(Names(keys))
            }
        }
        d.deserialize_map(V)
    }
}

#[derive(Debug, Deserialize)]
struct Doc {
    t: Names,
}

fn key(text: &str, borrowed: bool) -> Key {
    Key {
        text: text.to_owned(),
        borrowed,
    }
}

#[test]
fn a_name_with_a_dot_or_a_space_is_handed_without_its_quotes_and_borrowed() {
    // Mutation: handing the segment as the store spells it, quotes on.
    let base = manifest("quoted-names", &[(
        "app.toml",
        "[t]\n\"thumbv8m.main-none-eabi\" = 1\n\"a b\" = 2\nplain = 3\n",
    )]);
    let got = whole::<Doc>(&base);
    // in the byte order of the segments as the store spells them, quotes first
    assert_eq!(
        got.t,
        Names(vec![
            key("a b", true),
            key("thumbv8m.main-none-eabi", true),
            key("plain", true),
        ])
    );
}

#[test]
fn a_name_with_an_escape_is_handed_decoded_as_a_passing_string() {
    // Mutation: handing the escaped spelling, or lending it as a borrowed string.
    let base = manifest("escaped-name", &[(
        "app.toml",
        "[t]\n\"a\\tb\" = 1\n\"q\\\"r\" = 2\n",
    )]);
    let got = whole::<Doc>(&base);
    assert_eq!(got.t, Names(vec![key("a\tb", false), key("q\"r", false)]));
}

#[test]
fn a_name_with_an_escape_over_two_hundred_and_fifty_six_bytes_is_refused_at_its_key() {
    // Mutation: decoding into more than the walk keeps, or handing the name
    // cut short.
    let long = format!("\"\\t{}\"", "x".repeat(300));
    let base = manifest("long-name", &[("app.toml", &format!("[t]\n{long} = 1\n"))]);
    let Err(BadManifest::Schema(refused)) = read::<Doc>(&base, room()) else {
        panic!("a name over the bytes kept was not refused");
    };
    assert!(refused.file().ends_with("app.toml"), "{}", refused.file());
    assert_eq!(refused.key(), Some(format!("t.{long}").as_str()));
    assert!(
        refused
            .said()
            .contains("the name holds an escape and is longer than 256 bytes"),
        "{}",
        refused.said()
    );
}

#[test]
fn a_name_without_an_escape_over_two_hundred_and_fifty_six_bytes_is_handed_whole() {
    // Mutation: counting a name with no escape against the bytes kept.
    let long = "x".repeat(300);
    let base = manifest("long-plain-name", &[(
        "app.toml",
        &format!("[t]\n\"{long}.y\" = 1\n"),
    )]);
    let got = whole::<Doc>(&base);
    assert_eq!(got.t, Names(vec![key(&format!("{long}.y"), true)]));
}
