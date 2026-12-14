//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A reader that takes its manifest into a type of its own takes the kinds and
//! a built file's row as they are, through the feature `serde`.
//!
//! The text comes from serde's own value deserializers, so no format crate is
//! a dependency.

mod common;
#[path = "common/doc.rs"]
mod doc;

use common::Toy;
use doc::doc;
use notko::{Maybe, Outcome};
use renki_config::{
    Address,
    Built,
    BuiltTable,
    Commit,
    Requirement,
    Sha256,
    Target,
    Version,
    Walk,
};
use serde::Deserialize;
use serde::de::IntoDeserializer;
use serde::de::value::{Error, MapDeserializer};

const REV: &str = "0123456789abcdef0123456789abcdef01234567";
const SHA: &str = "89abcdef0123456789abcdef0123456789abcdef0123456789abcdef01234567";

/// A deserializer of one borrowed string, which the kinds ask for.
struct Borrowed<'a>(&'a str);

impl<'de> serde::Deserializer<'de> for Borrowed<'de> {
    type Error = Error;

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf option unit
        unit_struct newtype_struct seq tuple tuple_struct map struct enum identifier ignored_any
    }

    fn deserialize_any<V: serde::de::Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_borrowed_str(self.0)
    }
}

impl<'de> IntoDeserializer<'de, Error> for Borrowed<'de> {
    type Deserializer = Borrowed<'de>;

    fn into_deserializer(self) -> Borrowed<'de> {
        self
    }
}

fn row<'a>(pairs: &[(&'a str, &'a str)]) -> Result<Built<'a>, Error> {
    Built::deserialize(MapDeserializer::new(
        pairs.iter().map(|(k, v)| (Borrowed(k), Borrowed(v))),
    ))
}

// Fails when a kind is deserialized without its own parse, or from text that
// is not borrowed.
#[test]
fn each_kind_is_read_through_serde_and_refused_by_its_own_parse() {
    assert_eq!(Commit::deserialize(Borrowed(REV)).unwrap().as_str(), REV);
    assert_eq!(
        Target::deserialize(Borrowed("wasm32-unknown-unknown"))
            .unwrap()
            .as_str(),
        "wasm32-unknown-unknown"
    );
    assert!(
        Address::deserialize(Borrowed("https://example.com/x"))
            .unwrap()
            .path()
            == "/x"
    );
    assert_eq!(Sha256::deserialize(Borrowed(SHA)).unwrap().to_string(), SHA);
    assert_eq!(Version::deserialize(Borrowed("1.2.3")).unwrap().minor(), 2);
    assert!(Requirement::deserialize(Borrowed("^1.2")).is_ok());
    assert!(Commit::deserialize(Borrowed("abc")).is_err());
    assert!(Target::deserialize(Borrowed("X")).is_err());
    assert!(Address::deserialize(Borrowed("http://example.com")).is_err());
    assert!(Sha256::deserialize(Borrowed("00")).is_err());
    assert!(Version::deserialize(Borrowed("1.2")).is_err());
    assert!(Requirement::deserialize(Borrowed("^")).is_err());
}

// Fails when a field is dropped, a field of none of the three is taken, or a
// row missing one is made up.
#[test]
fn a_built_row_is_read_through_serde_and_each_malformed_one_is_refused() {
    let built = row(&[("rev", REV), ("url", "file:///tmp/engine"), ("sha256", SHA)]).unwrap();
    assert_eq!(built.rev().as_str(), REV);
    assert!(built.url().is_local());
    assert_eq!(built.sha256().to_string(), SHA);
    // the fields in another order are the same row
    assert_eq!(
        row(&[("sha256", SHA), ("url", "file:///tmp/engine"), ("rev", REV)]).unwrap(),
        built
    );
    for missing in ["rev", "url", "sha256"] {
        let pairs: Vec<(&str, &str)> =
            [("rev", REV), ("url", "file:///tmp/engine"), ("sha256", SHA)]
                .into_iter()
                .filter(|(k, _)| *k != missing)
                .collect();
        assert!(row(&pairs).is_err(), "a row with no {missing} was taken");
    }
    assert!(
        row(&[("rev", REV), ("url", "file:///tmp/engine"), ("sha256", SHA), ("sig", "x")]).is_err()
    );
    assert!(row(&[("rev", "abc"), ("url", "file:///tmp/engine"), ("sha256", SHA)]).is_err());
}

/// The target of each row the walk of `tool_built` gives, or the line it
/// refuses with.
fn walked_targets(text: &str) -> Vec<String> {
    let mut table = BuiltTable::<Toy>::new(doc(text), "tool_built");
    let mut out = Vec::new();
    while let Maybe::Is(step) = table.step() {
        out.push(match step {
            Outcome::Ok((target, _)) => target.to_string(),
            Outcome::Err(bad) => bad.to_string(),
        });
    }
    out
}

// Fails when the walk and the `serde` reader take a target's name by different
// rules: a name with dots taken by one and not the other, or a key that is no
// target refused by one and taken by the other.
#[test]
fn the_walk_and_the_serde_reader_meet_one_target_name_and_refuse_alike() {
    let name = "thumbv8m.main-none-eabi";
    let text = format!(
        "tool_built.\"{name}\".rev = \"{REV}\"\ntool_built.\"{name}\".url = \"https://example.com/a\"\n\
         tool_built.\"{name}\".sha256 = \"{SHA}\"\n"
    );
    assert_eq!(walked_targets(&text), vec![name.to_owned()]);
    assert_eq!(Target::deserialize(Borrowed(name)).unwrap().as_str(), name);
    // a key that is no target is refused by both, by the walk with the line of
    // `Target`
    let bad = "X 86";
    let text = format!(
        "tool_built.\"{bad}\".rev = \"{REV}\"\ntool_built.\"{bad}\".url = \"https://example.com/a\"\n\
         tool_built.\"{bad}\".sha256 = \"{SHA}\"\n"
    );
    let line = format!("{bad}: \"{bad}\" is no target triple");
    assert!(
        walked_targets(&text)[0].starts_with(&line),
        "{:?}",
        walked_targets(&text)
    );
    assert!(Target::deserialize(Borrowed(bad)).is_err());
}
