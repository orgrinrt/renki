//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The words of `meta.overlays.untracked` that hold for a manifest: the base's
//! list, else that of `defaults`, else none, decided once by
//! `Meta::untracked_of` and asked of a stack by `Stack::untracked`.
//!
//! Each test names, in a comment, the change of the source that fails it.

mod common;
#[path = "common/doc.rs"]
mod doc;
#[path = "common/layer.rs"]
mod layer;
#[path = "common/part.rs"]
mod part;

use common::{Toy, ToyDoc};
use doc::doc;
use layer::layer;
use notko::Maybe;
use part::part;
use renki_config::{Literal, Meta, Stack};

const FILES: [&str; 7] = [
    "app.toy",
    "app.defaults.toy",
    "app.local.toy",
    "app.secret.toy",
    "app.private.toy",
    "app.team.toy",
    "app.ci.toy",
];

const TEAM: &str = "meta.overlays.untracked = [\"team\"]\nname = \"x\"\n";
const CI: &str = "meta.overlays.untracked = [\"ci\"]\nname = \"x\"\n";
const NONE: &str = "name = \"x\"\n";

/// The files of `FILES` the words name as untracked.
fn named_by(words: Maybe<Literal<'_, Toy>>) -> Vec<&'static str> {
    FILES
        .into_iter()
        .filter(|file| Meta::<Toy>::names_untracked(part(file), words))
        .collect()
}

const THE_THREE: [&str; 3] = ["app.local.toy", "app.secret.toy", "app.private.toy"];

// Fails when `untracked_of` passes over the list of `defaults` where the base
// sets none, which reads the three words in its place.
#[test]
fn a_list_in_defaults_holds_where_the_base_sets_none() {
    let (d, b) = (doc(TEAM), doc(NONE));
    let (below, base) = (Meta::<Toy>::read(&d), Meta::<Toy>::read(&b));
    assert_eq!(named_by(Meta::untracked_of(&base, Maybe::Is(&below))), [
        "app.team.toy"
    ]);
    // and it is the list, not the three defaults
    assert_eq!(
        Meta::untracked_of(&base, Maybe::Is(&below)),
        below.untracked()
    );
}

// Fails when `untracked_of` takes the list of `defaults` over the base's own,
// or reads the two together.
#[test]
fn the_base_s_own_list_is_taken_over_that_of_defaults() {
    let (d, b) = (doc(TEAM), doc(CI));
    let (below, base) = (Meta::<Toy>::read(&d), Meta::<Toy>::read(&b));
    assert_eq!(named_by(Meta::untracked_of(&base, Maybe::Is(&below))), [
        "app.ci.toy"
    ]);
    assert_eq!(
        Meta::untracked_of(&base, Maybe::Is(&below)),
        base.untracked()
    );
}

// Fails when `untracked_of` or `Stack::untracked` answers a list where
// neither the base nor `defaults` sets one, here by reading a key that is not
// `meta.overlays.untracked` of a base that sets an order.
#[test]
fn a_stack_with_neither_list_answers_none_and_the_three_defaults_stand() {
    let base_text = "meta.overlays.order = [\"*\"]\nname = \"b\"\n";
    let (d, b, l) = (doc(NONE), doc(base_text), doc(NONE));
    let (below, base) = (Meta::<Toy>::read(&d), Meta::<Toy>::read(&b));
    assert_eq!(Meta::untracked_of(&base, Maybe::Is(&below)), Maybe::Isnt);
    assert_eq!(Meta::untracked_of(&base, Maybe::Isnt), Maybe::Isnt);
    let slots = [layer("app.defaults.toy", &d), layer("app.toy", &b), layer("app.local.toy", &l)];
    let stack = Stack::new(&slots).unwrap();
    assert_eq!(stack.untracked(), Maybe::Isnt);
    assert_eq!(named_by(stack.untracked()), THE_THREE);
    // a stack of no slot held answers none as well
    let empty: [Maybe<renki_config::Layer<'_, Toy>>; 2] = [Maybe::Isnt; 2];
    assert_eq!(Stack::new(&empty).unwrap().untracked(), Maybe::Isnt);
}

// Fails when `Stack::untracked` finds the base or `defaults` by anything but
// their part, or reads the list of an overlay, which no layer above the base
// may set.
#[test]
fn an_overlay_s_list_is_read_by_nothing() {
    let (b, l) = (doc(NONE), doc(CI));
    let slots = [layer("app.toy", &b), layer("app.local.toy", &l)];
    let stack = Stack::new(&slots).unwrap();
    assert_eq!(stack.untracked(), Maybe::Isnt);
    assert_eq!(named_by(stack.untracked()), THE_THREE);
}

// Fails when `Stack::untracked` and `Meta::untracked_of` part over one stack:
// a slot with no layer in it, the order of the slots, a base alone and a
// stack with `defaults` and no base, which answers the list of `defaults`.
#[test]
fn the_stack_and_untracked_of_answer_alike_over_one_stack() {
    let texts: [(&str, &str); 4] = [(TEAM, NONE), (TEAM, CI), (NONE, CI), (NONE, NONE)];
    for (below_text, base_text) in texts {
        let (d, b, l) = (doc(below_text), doc(base_text), doc(NONE));
        let by_slots: [Vec<Maybe<renki_config::Layer<'_, Toy>>>; 2] = [
            vec![layer("app.defaults.toy", &d), layer("app.toy", &b), layer("app.local.toy", &l)],
            vec![
                Maybe::Isnt,
                layer("app.defaults.toy", &d),
                Maybe::Isnt,
                layer("app.toy", &b),
                layer("app.team.toy", &l),
            ],
        ];
        for slots in &by_slots {
            let stack = Stack::new(slots).unwrap();
            let by_meta =
                Meta::untracked_of(&Meta::<Toy>::read(&b), Maybe::Is(&Meta::<Toy>::read(&d)));
            assert_eq!(
                stack.untracked(),
                by_meta,
                "{below_text:?} under {base_text:?}"
            );
            assert_eq!(named_by(stack.untracked()), named_by(by_meta));
        }
    }
    // `defaults` held and no base: the list of `defaults`, as the base sets none, and
    // nothing where `defaults` sets none either
    let d: ToyDoc<'_> = doc(TEAM);
    let slots = [layer("app.defaults.toy", &d)];
    let stack = Stack::new(&slots).unwrap();
    assert_eq!(stack.untracked(), Meta::<Toy>::read(&d).untracked());
    assert_eq!(named_by(stack.untracked()), ["app.team.toy"]);
    let plain: ToyDoc<'_> = doc(NONE);
    let slots = [layer("app.defaults.toy", &plain)];
    assert_eq!(Stack::new(&slots).unwrap().untracked(), Maybe::Isnt);
    // a base alone: its own list
    let b = doc(CI);
    let slots = [layer("app.toy", &b)];
    assert_eq!(named_by(Stack::new(&slots).unwrap().untracked()), [
        "app.ci.toy"
    ]);
}
