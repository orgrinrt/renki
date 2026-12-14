//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A segment that holds anything but a bare key's characters is spelled
//! quoted, and every reader of a dotted key meets it as one name: `under`,
//! `below`, `split` and `first` step over it whole, `dotted::name` answers the
//! name it spells, and a predicate is named by a quoted key.

mod common;
#[path = "common/doc.rs"]
mod doc;
#[path = "common/one.rs"]
mod one;
#[path = "common/part.rs"]
mod part;

use doc::doc;
use notko::{Maybe, Outcome};
use one::one;
use renki_config::dotted::{BadName, Name, below, first, name, split, under};
use renki_config::{Predicate, Predicates};

#[test]
fn a_dot_inside_a_quoted_segment_is_no_separator() {
    // mutation: stepping over the quoted segment as plain bytes splits it at its dot
    assert_eq!(split("a.\"b.c\".d"), ("a", "\"b.c\".d"));
    assert_eq!(split("\"b.c\".d"), ("\"b.c\"", "d"));
    assert_eq!(split("\"b.c\""), ("\"b.c\"", ""));
    assert_eq!(first("a.\"b.c\".d", 1), "a");
    assert_eq!(first("a.\"b.c\".d", 2), "a.\"b.c\"");
    assert_eq!(first("a.\"b.c\".d", 3), "a.\"b.c\".d");
    assert_eq!(first("a.\"b.c\".d", 9), "a.\"b.c\".d");
    assert_eq!(first("a.\"b.c\".d", 0), "");
    assert_eq!(under("a.\"b.c\".d", "a"), Maybe::Is("\"b.c\".d"));
    assert_eq!(under("a.\"b.c\".d", "a.\"b.c\""), Maybe::Is("d"));
    assert_eq!(under("a.\"b.c\"", "a.\"b.c\""), Maybe::Is(""));
    assert_eq!(below("a.\"b.c\".d", "a.\"b.c\""), Maybe::Is("d"));
    assert_eq!(below("a.\"b.c\"", "a.\"b.c\""), Maybe::Isnt);
}

#[test]
fn a_head_that_stops_inside_a_quoted_segment_is_no_prefix() {
    // mutation: matching the head by bytes and a following dot alone takes
    // `a."b` for a prefix of `a."b.c".d`
    assert_eq!(under("a.\"b.c\".d", "a.\"b"), Maybe::Isnt);
    assert_eq!(below("a.\"b.c\".d", "a.\"b"), Maybe::Isnt);
    assert_eq!(under("a.\"b.c\".d", "a.\"b.c"), Maybe::Isnt);
}

#[test]
fn an_escaped_quote_does_not_close_the_segment() {
    // mutation: closing a segment at the first quote after its opening one
    let key = "x.\"a\\\".b\".y";
    assert_eq!(split(key), ("x", "\"a\\\".b\".y"));
    assert_eq!(split("\"a\\\".b\".y"), ("\"a\\\".b\"", "y"));
    assert_eq!(first(key, 2), "x.\"a\\\".b\"");
    assert_eq!(under(key, "x.\"a\\\".b\""), Maybe::Is("y"));
    // a backslash before the closing quote of its own is escaped itself
    assert_eq!(split("\"a\\\\\".b"), ("\"a\\\\\"", "b"));
}

#[test]
fn a_quote_that_never_closes_runs_to_the_end_of_the_key() {
    assert_eq!(split("\"a.b"), ("\"a.b", ""));
    assert_eq!(first("\"a.b", 1), "\"a.b");
}

#[test]
fn a_key_with_no_quote_is_split_as_it_was() {
    assert_eq!(split("a.b.c"), ("a", "b.c"));
    assert_eq!(split("abc"), ("abc", ""));
    assert_eq!(first("a.b.c", 2), "a.b");
    assert_eq!(under("a.b.c", "a.b"), Maybe::Is("c"));
}

fn named<'s>(segment: &'s str, room: &'s mut [u8]) -> Outcome<Name<'s, 's>, BadName> {
    name(segment, room)
}

#[test]
fn a_bare_segment_is_its_own_name() {
    // mutation: stripping the first and last byte of every segment
    let mut room = [0u8; 16];
    assert_eq!(
        named("thumbv8m-none", &mut room),
        Outcome::Ok(Name::Borrowed("thumbv8m-none"))
    );
    assert_eq!(named("", &mut room), Outcome::Ok(Name::Borrowed("")));
}

#[test]
fn a_quoted_segment_with_no_escape_is_the_text_between_its_quotes() {
    // mutation: answering the segment with its quotes on
    let mut room = [0u8; 0];
    assert_eq!(
        named("\"thumbv8m.main-none-eabi\"", &mut room),
        Outcome::Ok(Name::Borrowed("thumbv8m.main-none-eabi"))
    );
    assert_eq!(
        named("\"a b\"", &mut room),
        Outcome::Ok(Name::Borrowed("a b"))
    );
    assert_eq!(named("\"\"", &mut room), Outcome::Ok(Name::Borrowed("")));
}

#[test]
fn an_escaped_segment_is_decoded_into_the_bytes_lent() {
    // mutation: answering the text with its backslashes left in
    let mut room = [0u8; 32];
    assert_eq!(
        named("\"a\\\"b\\\\c\"", &mut room),
        Outcome::Ok(Name::Decoded("a\"b\\c"))
    );
    let mut room = [0u8; 32];
    assert_eq!(
        named("\"t\\tn\\nr\\rb\\bf\\f\\e\"", &mut room),
        Outcome::Ok(Name::Decoded("t\tn\nr\rb\u{8}f\u{c}\u{1b}"))
    );
    let mut room = [0u8; 32];
    assert_eq!(
        named("\"\\x41\\u00e4\\U0001F600\"", &mut room),
        Outcome::Ok(Name::Decoded("A\u{e4}\u{1F600}"))
    );
}

#[test]
fn a_room_as_long_as_the_segment_always_holds_the_name() {
    // mutation: counting a decoded name's bytes against less than the segment's
    let segment = "\"\\U0001F600\\U0001F600\"";
    let mut room = [0u8; 22];
    let Outcome::Ok(Name::Decoded(text)) = name(segment, &mut room) else {
        panic!("a room as long as the segment held no name");
    };
    assert_eq!(text, "\u{1F600}\u{1F600}");
}

#[test]
fn a_decoded_name_that_does_not_fit_the_room_is_refused() {
    // mutation: writing past what was lent instead of refusing
    let mut room = [0u8; 2];
    assert_eq!(named("\"a\\tbc\"", &mut room), Outcome::Err(BadName::Short));
    let mut room = [0u8; 3];
    assert_eq!(named("\"a\\tbc\"", &mut room), Outcome::Err(BadName::Short));
    let mut room = [0u8; 4];
    assert_eq!(
        named("\"a\\tbc\"", &mut room),
        Outcome::Ok(Name::Decoded("a\tbc"))
    );
    // a decoded character that does not fit, after bytes that did
    let mut room = [0u8; 1];
    assert_eq!(named("\"a\\t\"", &mut room), Outcome::Err(BadName::Short));
    let mut room = [0u8; 3];
    assert_eq!(
        named("\"\\U0001F600\"", &mut room),
        Outcome::Err(BadName::Short)
    );
}

#[test]
fn a_segment_whose_quotes_or_escapes_are_wrong_is_refused() {
    // mutation: reading an unclosed quote or an unknown escape as text
    let mut room = [0u8; 16];
    for segment in ["\"a", "\"", "\"a\"b", "\"a\".b", "\"a\"\"b\""] {
        assert_eq!(
            named(segment, &mut room),
            Outcome::Err(BadName::Quote),
            "{segment}"
        );
    }
    for segment in
        ["\"\\q\"", "\"\\u12\"", "\"\\uD800\"", "\"\\U00110000\"", "\"\\xZZ\"", "\"a\\\""]
    {
        let got = named(segment, &mut room);
        assert!(
            matches!(got, Outcome::Err(BadName::Escape | BadName::Quote)),
            "{segment}: {got:?}"
        );
    }
    assert_eq!(
        named("\"\\q\"", &mut room),
        Outcome::Err(BadName::Escape),
        "an unknown escape"
    );
}

#[test]
fn a_predicate_is_named_by_a_quoted_key() {
    // mutation: reading the definition's name by the segment's bytes, quotes on,
    // or splitting it at the dot inside the quotes
    let b = doc("meta.predicates.\"ci.cloud\".env = \"CLOUD\"\n\
         meta.predicates.\"a b\".not = \"ci.cloud\"\n\
         meta.predicates.plain.shell = \"true\"\n");
    let base = one("app.toy", &b);
    let table = Predicates::read(base, Maybe::Isnt).unwrap();
    assert_eq!(
        table.get("ci.cloud"),
        Outcome::Ok(Maybe::Is(Predicate::Env("CLOUD")))
    );
    assert_eq!(
        table.get("a b"),
        Outcome::Ok(Maybe::Is(Predicate::Not("ci.cloud")))
    );
    assert_eq!(
        table.get("plain"),
        Outcome::Ok(Maybe::Is(Predicate::Shell("true")))
    );
    assert_eq!(table.get("ci"), Outcome::Ok(Maybe::Isnt));
    assert_eq!(table.get("\"ci.cloud\""), Outcome::Ok(Maybe::Isnt));
}

#[test]
fn a_predicate_named_by_a_name_with_an_escape_is_refused_as_spelled() {
    // mutation: skipping the definition whose name holds an escape
    let b = doc("meta.predicates.\"a\\tb\".env = \"X\"\n");
    let base = one("app.toy", &b);
    let refused = Predicates::read(base, Maybe::Isnt);
    assert!(
        matches!(
            refused,
            Outcome::Err((
                "\"a\\tb\"",
                renki_config::BadPredicate::Malformed("\"a\\tb\"")
            ))
        ),
        "{refused:?}"
    );
}
