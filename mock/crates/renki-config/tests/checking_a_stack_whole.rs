//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A stack holding an `unset` of a key no lower layer holds, or one shape
//! over another, is refused when it is checked, before any reader asks a key,
//! so a reader that walks a schema's leaves meets the same refusal as one
//! that asks the key.

mod common;
#[path = "common/doc.rs"]
mod doc;
#[path = "common/layer.rs"]
mod layer;
#[path = "common/part.rs"]
mod part;

use doc::doc;
use layer::layer;
use notko::Maybe;
use renki_config::{BadMerge, Shape, Stack, stacked};

#[test]
fn an_unset_of_a_key_no_layer_holds_is_refused_for_a_reader_that_never_asks_it() {
    let (b, l) = (doc("port = 1\n"), doc("meta.unset = [\"skip\"]\n"));
    let stack = [layer("app.toy", &b), layer("app.local.toy", &l)];
    assert_eq!(
        Stack::new(&stack).err().map(|e| e.merge()),
        Maybe::Is(BadMerge::Unset("skip"))
    );
}

#[test]
fn a_shape_over_another_above_the_leaves_is_refused_for_a_reader_asking_only_leaves() {
    let (b, l) = (doc("server = 1\n"), doc("server.port = 2\n"));
    let stack = [layer("app.toy", &b), layer("app.local.toy", &l)];
    assert_eq!(
        Stack::new(&stack).err().map(|e| e.merge()),
        Maybe::Is(BadMerge::Shapes(Shape::Scalar, Shape::Table))
    );
    // and a deeper one, the higher layer's leaf two tables below the clash
    let (b, l) = (doc("a.b = 1\n"), doc("a.b.c.d = 2\n"));
    let stack = [layer("app.toy", &b), layer("app.local.toy", &l)];
    assert_eq!(
        Stack::new(&stack).err().map(|e| e.merge()),
        Maybe::Is(BadMerge::Shapes(Shape::Scalar, Shape::Table))
    );
    // and one where no layer holds the key the shapes meet at, only keys
    // under it: a table under an array of tables
    let (b, l) = (doc("hooks.x = 1\n"), doc("hooks.0.run = \"b\"\n"));
    let stack = [layer("app.toy", &b), layer("app.local.toy", &l)];
    assert_eq!(
        Stack::new(&stack).err().map(|e| e.merge()),
        Maybe::Is(BadMerge::Shapes(Shape::Table, Shape::Tables))
    );
}

#[test]
fn the_controls_a_sound_stack_is_checked_and_handed_back_whole() {
    let (b, l) = (
        doc("port = 1\nskip = [\"a\"]\nserver.port = 1\n"),
        doc("meta.unset = [\"skip\"]\nserver.port = 2\n"),
    );
    let stack = [layer("app.toy", &b), layer("app.local.toy", &l)];
    let checked = Stack::new(&stack).unwrap();
    assert!(core::ptr::eq(checked.layers(), &stack[..]));
    // a stack of none is sound
    assert!(Stack::<common::Toy>::new(&[]).is_ok());
}

#[test]
fn a_slot_holding_no_layer_is_passed_over_as_if_it_were_not_there() {
    // Must fail first: the stack read a slice of layers, and a caller with no allocator lends it slots it
    // fills as it finds them. Mutation: an empty slot ends the stack, or stands as a layer holding nothing.
    let (b, l) = (
        doc("port = 1\nskip = [\"a\"]\n"),
        doc("meta.unset = [\"skip\"]\nport = 2\n"),
    );
    let slots = [
        Maybe::Isnt,
        layer("app.toy", &b),
        Maybe::Isnt,
        layer("app.local.toy", &l),
        Maybe::Isnt,
    ];
    let checked = Stack::new(&slots).unwrap();
    assert!(core::ptr::eq(checked.layers(), &slots[..]));
    let Maybe::Is((by, _)) = stacked(&checked, "port").unwrap() else {
        panic!("port is held");
    };
    assert_eq!(by.label(), "app.local.toy");
    assert!(!stacked(&checked, "skip").unwrap().is());
    // and an unset whose only lower holder sits past an empty slot still finds it, where none holds it is refused
    let slots = [layer("app.toy", &b), Maybe::Isnt, layer("app.local.toy", &l)];
    assert!(Stack::new(&slots).is_ok());
    let none = doc("port = 1\n");
    let slots = [layer("app.toy", &none), Maybe::Isnt, layer("app.local.toy", &l)];
    assert_eq!(
        Stack::new(&slots).err().map(|e| e.merge()),
        Maybe::Is(BadMerge::Unset("skip"))
    );
    // every slot empty is a stack of none
    let empty: [Maybe<renki_config::Layer<'_, common::Toy>>; 3] = [Maybe::Isnt; 3];
    assert!(Stack::new(&empty).is_ok());
}

#[test]
fn a_refusal_names_the_layer_and_the_key_it_stands_at() {
    // Must fail first: the stack answered a `BadMerge` alone, so a reader could not write it at its line.
    // Mutation: the lower layer named, or the key of the lower layer's shape.
    let (d, b, l) = (
        doc("name = \"d\"\n"),
        doc("server = 1\n"),
        doc("x = 1\nserver.port = 2\n"),
    );
    let stack = [layer("app.defaults.toy", &d), layer("app.toy", &b), layer("app.local.toy", &l)];
    let e = Stack::new(&stack).unwrap_err();
    assert_eq!((e.layer().label(), e.key()), ("app.local.toy", "server"));
    assert_eq!(e.merge(), BadMerge::Shapes(Shape::Scalar, Shape::Table));
    assert_eq!(e.to_string(), e.merge().to_string());
    // an unset stands at the layer holding it, at `meta.unset`
    let u = doc("x = 1\nmeta.unset = [\"skip\"]\n");
    let stack = [layer("app.toy", &b), layer("app.local.toy", &u)];
    let e = Stack::new(&stack).unwrap_err();
    assert_eq!(
        (e.layer().label(), e.key()),
        ("app.local.toy", "meta.unset")
    );
    assert_eq!(e.merge(), BadMerge::Unset("skip"));
}
