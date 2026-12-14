//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! An empty name in `meta.replace` or `meta.unset` names no key: a stack
//! holding one in `meta.replace` is refused when it is checked, so no reader
//! takes it for the root every key sits under, and one in `meta.unset` is
//! refused as an unset of what no lower layer holds.

mod common;
#[path = "common/doc.rs"]
mod doc;
#[path = "common/layer.rs"]
mod layer;
#[path = "common/part.rs"]
mod part;

use doc::doc;
use layer::layer;
use notko::{Maybe, Outcome};
use renki_config::{BadMerge, Literal, MetaList, Stack, Value, stacked};

#[test]
fn an_empty_name_in_a_replace_is_refused_when_the_stack_is_checked() {
    let (b, l) = (doc("x = 1\n"), doc("meta.replace = [\"\"]\ny = 2\n"));
    let stack = [layer("app.toy", &b), layer("app.local.toy", &l)];
    assert_eq!(
        Stack::new(&stack).err().map(|e| (e.key(), e.merge())),
        Maybe::Is(("meta.replace", BadMerge::Empty(MetaList::Replace)))
    );
}

#[test]
fn an_empty_name_in_an_unset_is_refused_as_an_unset_of_what_no_lower_layer_holds() {
    let (b, l) = (doc("x = 1\n"), doc("meta.unset = [\"\"]\n"));
    let stack = [layer("app.toy", &b), layer("app.local.toy", &l)];
    assert_eq!(
        Stack::new(&stack).err().map(|e| e.merge()),
        Maybe::Is(BadMerge::Unset(""))
    );
}

#[test]
fn the_control_a_replace_naming_a_key_checks_and_leaves_the_rest_held() {
    let (b, l) = (
        doc("x = 1\ny = 1\n"),
        doc("meta.replace = [\"y\"]\ny = 2\n"),
    );
    let slots = [layer("app.toy", &b), layer("app.local.toy", &l)];
    let stack = match Stack::new(&slots) {
        Outcome::Ok(stack) => stack,
        Outcome::Err(e) => panic!("the stack checks: {e}"),
    };
    match stacked(&stack, "x") {
        Outcome::Ok(Maybe::Is((layer, Value::Stored(Literal::Int(1))))) => {
            assert_eq!(layer.label(), "app.toy");
        },
        other => panic!("x is held by the base: {other:?}"),
    }
}
