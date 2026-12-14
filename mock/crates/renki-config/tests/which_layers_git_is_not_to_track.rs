//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! Whether a layer is one git is not to track, answered once by
//! `Meta::names_untracked`, and the row of a built file asking it.
//!
//! Each test names, in a comment, the change of the source that fails it.

mod common;
#[path = "common/doc.rs"]
mod doc;
#[path = "common/part.rs"]
mod part;

use common::Toy;
use doc::doc;
use notko::Maybe;
use part::part;
use renki_config::{Address, Built, Commit, Literal, Meta, Sha256, Store};

const REV: &str = "0123456789abcdef0123456789abcdef01234567";
const SHA: &str = "89abcdef0123456789abcdef0123456789abcdef0123456789abcdef01234567";

// Fails when the base or `defaults` is named untracked, whether the list names
// the word `defaults` or not, or when a word the list does not name is.
#[test]
fn the_base_and_defaults_are_never_untracked_and_a_word_is_by_the_list() {
    let text = doc("x = [\"team\", \"defaults\"]");
    let named = <Toy as Store>::get(&text, "x");
    assert!(Meta::<Toy>::names_untracked(part("app.team.toy"), named));
    assert!(!Meta::<Toy>::names_untracked(part("app.ci.toy"), named));
    // the words the manifest names replace the three defaults
    assert!(!Meta::<Toy>::names_untracked(part("app.local.toy"), named));
    // a list that names `defaults` does not make that layer one
    assert!(!Meta::<Toy>::names_untracked(
        part("app.defaults.toy"),
        named
    ));
    // the base is no layer, whatever the list holds
    assert!(!Meta::<Toy>::names_untracked(part("app.toy"), named));
}

// Fails when the three defaults are not the words `local`, `secret` and
// `private`, or are taken for the base or `defaults`, or for any other word.
#[test]
fn where_the_base_names_no_list_the_three_defaults_stand() {
    let none = Maybe::<Literal<'_, Toy>>::Isnt;
    for tracked in ["app.toy", "app.defaults.toy", "app.team.toy", "app.ci.toy"] {
        assert!(
            !Meta::<Toy>::names_untracked(part(tracked), none),
            "{tracked}"
        );
    }
    for untracked in ["app.local.toy", "app.secret.toy", "app.private.toy"] {
        assert!(
            Meta::<Toy>::names_untracked(part(untracked), none),
            "{untracked}"
        );
    }
}

// Fails when a `untracked` that is no list is read as naming a word, or as
// naming none and so standing for the defaults.
#[test]
fn an_untracked_that_is_no_list_names_no_layer() {
    let text = doc("x = \"local\"");
    let named = <Toy as Store>::get(&text, "x");
    for layer in ["app.local.toy", "app.toy", "app.team.toy"] {
        assert!(!Meta::<Toy>::names_untracked(part(layer), named), "{layer}");
    }
}

// Fails when `Built::may_sit_in` answers by a test of its own that parts from
// `Meta::names_untracked`: a `file:` row sits exactly where the layer is
// untracked, and a row of any other address sits anywhere.
#[test]
fn a_file_row_sits_exactly_where_the_layer_is_named_untracked() {
    let local = Built::new(
        Commit::parse(REV).unwrap(),
        Address::parse("file:///tmp/engine").unwrap(),
        Sha256::parse(SHA).unwrap(),
    );
    let remote = Built::new(
        Commit::parse(REV).unwrap(),
        Address::parse("https://example.com/a").unwrap(),
        Sha256::parse(SHA).unwrap(),
    );
    let text = doc("x = [\"team\", \"defaults\"]");
    let lists = [Maybe::<Literal<'_, Toy>>::Isnt, <Toy as Store>::get(&text, "x")];
    for words in lists {
        for file in [
            "app.toy",
            "app.defaults.toy",
            "app.local.toy",
            "app.secret.toy",
            "app.private.toy",
            "app.team.toy",
            "app.ci.toy",
        ] {
            let layer = part(file);
            assert_eq!(
                local.may_sit_in::<Toy>(layer, words),
                Meta::<Toy>::names_untracked(layer, words),
                "{file}"
            );
            assert!(remote.may_sit_in::<Toy>(layer, words), "{file}");
        }
    }
}
