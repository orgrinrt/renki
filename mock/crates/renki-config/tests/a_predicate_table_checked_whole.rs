//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The predicate table is checked whole when it is read: a malformed
//! definition, and one naming what the table does not define, are refused
//! whether anything uses them or not.

mod common;
#[path = "common/doc.rs"]
mod doc;
#[path = "common/one.rs"]
mod one;
#[path = "common/part.rs"]
mod part;

use common::Toy;
use doc::doc;
use notko::Maybe;
use one::one;
use renki_config::{BadPredicate, Predicates};

fn refused(base: &str, defaults: Option<&str>) -> Maybe<(&'static str, BadPredicate<'static>)> {
    let b = Box::leak(Box::new(doc(Box::leak(base.to_string().into_boxed_str()))));
    let base = Box::leak(Box::new(one("app.toy", b)));
    let defaults = defaults.map(|t| {
        let d = Box::leak(Box::new(doc(Box::leak(t.to_string().into_boxed_str()))));
        &*Box::leak(Box::new(one("app.defaults.toy", d)))
    });
    let defaults = match defaults {
        Some(d) => Maybe::Is(d),
        None => Maybe::Isnt,
    };
    Predicates::<Toy>::read(*base, defaults.map(|d| *d)).err()
}

fn refusal(base: &str, defaults: Option<&str>) -> Maybe<BadPredicate<'static>> {
    refused(base, defaults).map(|(_, e)| e)
}

#[test]
fn a_malformed_definition_nothing_uses_is_refused_when_read() {
    for (text, name) in [
        ("meta.predicates.x.env = 1\n", "x"),
        ("meta.predicates.x.wat = \"a\"\n", "x"),
        (
            "meta.predicates.x.env = \"A\"\nmeta.predicates.x.shell = \"true\"\n",
            "x",
        ),
        (
            "meta.predicates.x.all = [\"y\", 3]\nmeta.predicates.y.env = \"Y\"\n",
            "x",
        ),
    ] {
        assert_eq!(
            refusal(text, None),
            Maybe::Is(BadPredicate::Malformed(name)),
            "{text}"
        );
    }
    // and in defaults the same
    assert_eq!(
        refusal("port = 1\n", Some("meta.predicates.d.not = 1\n")),
        Maybe::Is(BadPredicate::Malformed("d"))
    );
}

#[test]
fn a_definition_naming_what_the_table_does_not_define_is_refused_when_read() {
    for text in [
        "meta.predicates.x.not = \"zed\"\n",
        "meta.predicates.x.all = [\"zed\"]\n",
        "meta.predicates.x.any = [\"y\", \"zed\"]\nmeta.predicates.y.env = \"Y\"\n",
    ] {
        assert_eq!(
            refusal(text, None),
            Maybe::Is(BadPredicate::Undefined("zed")),
            "{text}"
        );
    }
}

#[test]
fn the_control_a_sound_table_reads_and_a_name_from_defaults_counts() {
    assert_eq!(
        refusal(
            "meta.predicates.x.all = [\"y\", \"z\"]\nmeta.predicates.y.env = \"Y\"\n",
            Some("meta.predicates.z.not = \"y\"\n"),
        ),
        Maybe::Isnt
    );
    assert_eq!(refusal("port = 1\n", None), Maybe::Isnt);
}

#[test]
fn a_refusal_names_the_definition_it_stands_at() {
    // Must fail first: an undefined name was answered with the name missing and not the definition naming it, so
    // a reader could not write it at that definition's line. Mutation: the missing name, or the first definition.
    let t = "meta.predicates.a.env = \"A\"\nmeta.predicates.x.all = [\"a\", \"zed\"]\n";
    assert_eq!(
        refused(t, None),
        Maybe::Is(("x", BadPredicate::Undefined("zed")))
    );
    // a malformed one at its own, though another names it first
    let t = "meta.predicates.x.not = \"y\"\nmeta.predicates.y.env = 1\n";
    assert_eq!(
        refused(t, None),
        Maybe::Is(("y", BadPredicate::Malformed("y")))
    );
    // and a loop at the definition that reached back
    let t = "meta.predicates.p.not = \"q\"\nmeta.predicates.q.not = \"p\"\n";
    assert_eq!(
        refused(t, None),
        Maybe::Is(("q", BadPredicate::Loop("p", "q")))
    );
}

// Fails when a name whose segment holds an escape is taken as the text it
// decodes to, or is refused by another name than the segment as spelled, or
// is passed over when the table is read: `predicate_name` answering such a
// segment as a name fails it.
#[test]
fn a_name_that_spells_an_escape_is_refused_by_its_spelled_segment() {
    let spelled = "\"a\\\"b\"";
    let t = format!("meta.predicates.{spelled}.env = \"A\"\n");
    assert_eq!(
        refused(&t, None),
        Maybe::Is((spelled, BadPredicate::Malformed(spelled)))
    );
    // the control: a quoted name with no escape is a name, and defined
    assert_eq!(
        refused("meta.predicates.\"a b\".env = \"A\"\n", None),
        Maybe::Isnt
    );
}
