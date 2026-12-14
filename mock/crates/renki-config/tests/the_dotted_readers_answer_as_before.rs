//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! Each reader of a dotted key in this crate answers what it answered when it
//! spelled the reading by hand: a key sharing a name's bytes without its dot
//! is no key under it, and a key under it is.

mod common;
#[path = "common/doc.rs"]
mod doc;
#[path = "common/layer.rs"]
mod layer;
#[path = "common/one.rs"]
mod one;
#[path = "common/part.rs"]
mod part;

use doc::doc;
use layer::layer;
use notko::{Maybe, Outcome};
use one::one;
use part::part;
use renki_config::{
    BadLayer,
    BadMerge,
    BadPredicate,
    Literal,
    Meta,
    Predicate,
    Predicates,
    Shape,
    Stack,
    Value,
    Walk,
    stacked,
    unknown_keys,
};

#[test]
fn a_key_sharing_meta_s_bytes_is_no_meta_key() {
    let d = doc("metax = 1\nmeta.replace = [\"metax\"]\n");
    let slots = [layer("app.toy", &d)];
    let mut unknown = unknown_keys::<common::Toy>(&[], &slots);
    let mut seen = Vec::new();
    while let Maybe::Is((key, _)) = unknown.step() {
        seen.push(key);
    }
    assert_eq!(seen, ["metax"]);
}

#[test]
fn a_meta_key_sharing_a_leaf_s_bytes_is_unknown_and_one_under_it_the_wrong_shape() {
    let d = doc("meta.whenx = \"ci\"\n");
    assert_eq!(
        Meta::<common::Toy>::read(&d).defect(part("app.local.toy")),
        Maybe::Is(BadLayer::UnknownMeta("meta.whenx"))
    );
    let d = doc("meta.when.x = \"ci\"\n");
    assert_eq!(
        Meta::<common::Toy>::read(&d).defect(part("app.local.toy")),
        Maybe::Is(BadLayer::MetaShape("meta.when"))
    );
}

#[test]
fn a_meta_key_sharing_the_predicates_bytes_is_no_definition() {
    let d = doc("meta.predicatesx.ci.env = \"CI\"\n");
    assert_eq!(
        Meta::<common::Toy>::read(&d).defect(part("app.toy")),
        Maybe::Is(BadLayer::UnknownMeta("meta.predicatesx.ci.env"))
    );
    let base = one("app.toy", &d);
    let table = Predicates::read(base, Maybe::Isnt).unwrap();
    assert_eq!(table.get("ci"), Outcome::Ok(Maybe::Isnt));
}

#[test]
fn a_definition_is_read_by_its_name_and_its_kind_and_one_held_as_a_value_is_refused() {
    let d = doc("meta.predicates.ci.env = \"CI\"\nmeta.predicates.cix.env = \"X\"\n");
    let table = Predicates::read(one("app.toy", &d), Maybe::Isnt).unwrap();
    assert_eq!(
        table.get("ci"),
        Outcome::Ok(Maybe::Is(Predicate::Env("CI")))
    );
    assert_eq!(
        table.get("cix"),
        Outcome::Ok(Maybe::Is(Predicate::Env("X")))
    );
    let d = doc("meta.predicates.ci = \"CI\"\n");
    assert_eq!(
        Predicates::read(one("app.toy", &d), Maybe::Isnt).err(),
        Maybe::Is(("ci", BadPredicate::Malformed("ci")))
    );
}

fn held<'a>(stack: &Stack<'a, common::Toy>, key: &'a str) -> Maybe<&'a str> {
    match stacked(stack, key) {
        Outcome::Ok(Maybe::Is((layer, Value::Stored(Literal::Int(_))))) => Maybe::Is(layer.label()),
        Outcome::Ok(_) => Maybe::Isnt,
        Outcome::Err(e) => panic!("{key}: {e}"),
    }
}

#[test]
fn an_unset_takes_out_the_table_it_names_and_not_a_sibling_sharing_its_bytes() {
    let (b, l) = (doc("a.d = 1\nab.c = 1\n"), doc("meta.unset = [\"a\"]\n"));
    let slots = [layer("app.toy", &b), layer("app.local.toy", &l)];
    let stack = Stack::new(&slots).ok().expect("the stack checks");
    assert_eq!(held(&stack, "a.d"), Maybe::Isnt);
    assert_eq!(held(&stack, "ab.c"), Maybe::Is("app.toy"));
}

#[test]
fn a_replace_takes_over_the_table_it_names_and_not_a_sibling_sharing_its_bytes() {
    let (b, l) = (
        doc("a.d = 1\nab.c = 1\n"),
        doc("meta.replace = [\"a\"]\na.e = 2\n"),
    );
    let slots = [layer("app.toy", &b), layer("app.local.toy", &l)];
    let stack = Stack::new(&slots).ok().expect("the stack checks");
    assert_eq!(held(&stack, "a.d"), Maybe::Isnt);
    assert_eq!(held(&stack, "a.e"), Maybe::Is("app.local.toy"));
    assert_eq!(held(&stack, "ab.c"), Maybe::Is("app.toy"));
}

#[test]
fn every_table_above_a_key_is_checked_and_none_sharing_its_bytes() {
    let (b, l) = (doc("a = 1\n"), doc("a.b.c = 2\n"));
    let slots = [layer("app.toy", &b), layer("app.local.toy", &l)];
    assert_eq!(
        Stack::new(&slots).err().map(|e| (e.key(), e.merge())),
        Maybe::Is(("a", BadMerge::Shapes(Shape::Scalar, Shape::Table)))
    );
    let (b, l) = (doc("ab = 1\n"), doc("a.b.c = 2\n"));
    let slots = [layer("app.toy", &b), layer("app.local.toy", &l)];
    assert!(Stack::new(&slots).is_ok());
}
