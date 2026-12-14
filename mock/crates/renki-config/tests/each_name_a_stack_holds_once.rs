//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! `FirstHeld` answers each name a `Naming` gives the keys of a stack once,
//! where the layers first hold it, lowest layer first, passing over `meta`.

mod common;
#[path = "common/doc.rs"]
mod doc;
#[path = "common/layer.rs"]
mod layer;
#[path = "common/part.rs"]
mod part;

use common::Toy;
use doc::doc;
use layer::layer;
use notko::Maybe;
use renki_config::{FirstHeld, Layer, Naming, Walk, dotted};

fn top(key: &str) -> Maybe<&str> {
    Maybe::Is(dotted::split(key).0)
}

fn walk<'a, N: Naming<'a>>(
    slots: &'a [Maybe<Layer<'a, Toy>>],
    naming: N,
) -> Vec<(String, String, String)> {
    let mut held = FirstHeld::new(slots, naming);
    let mut seen = Vec::new();
    while let Maybe::Is((name, key, layer)) = held.step() {
        seen.push((name.to_owned(), key.to_owned(), layer.label().to_owned()));
    }
    seen
}

fn owned(rows: &[(&str, &str, &str)]) -> Vec<(String, String, String)> {
    rows.iter()
        .map(|(n, k, l)| ((*n).to_owned(), (*k).to_owned(), (*l).to_owned()))
        .collect()
}

#[test]
fn each_name_is_answered_once_where_it_is_first_held() {
    let b = doc("git.a = 1\nclaude.b = 1\ngit.c = 1\n");
    let l = doc("claude.d = 1\nnut.e = 1\ngit.f = 1\n");
    let slots = [layer("app.toy", &b), layer("app.local.toy", &l)];
    assert_eq!(
        walk(&slots, top),
        owned(&[
            ("git", "git.a", "app.toy"),
            ("claude", "claude.b", "app.toy"),
            ("nut", "nut.e", "app.local.toy"),
        ])
    );
}

#[test]
fn a_key_the_naming_passes_over_is_never_answered_nor_met() {
    let b = doc("git.a = 1\nclaude.b = 1\n");
    let l = doc("git.c = 1\n");
    let slots = [layer("app.toy", &b), layer("app.local.toy", &l)];
    let under_git = |key| dotted::below(key, "git");
    assert_eq!(
        walk(&slots, under_git),
        owned(&[("a", "git.a", "app.toy"), ("c", "git.c", "app.local.toy")])
    );
}

#[test]
fn the_keys_under_meta_are_passed_over() {
    let b = doc("meta.replace = [\"git\"]\ngit.a = 1\n");
    let slots = [layer("app.toy", &b)];
    assert_eq!(walk(&slots, top), owned(&[("git", "git.a", "app.toy")]));
}

#[test]
fn a_slot_holding_no_layer_is_passed_over() {
    let l = doc("git.a = 1\n");
    let slots = [Maybe::Isnt, layer("app.local.toy", &l), Maybe::Isnt];
    assert_eq!(
        walk(&slots, top),
        owned(&[("git", "git.a", "app.local.toy")])
    );
}

#[test]
fn a_stack_of_no_layer_answers_nothing() {
    let slots: [Maybe<Layer<'_, Toy>>; 0] = [];
    assert!(walk(&slots, top).is_empty());
}

/// A naming a reader keeps in a field of its own type.
struct Events<'s> {
    front: &'s str,
}

impl<'a> Naming<'a> for Events<'_> {
    fn name(&self, key: &'a str) -> Maybe<&'a str> {
        dotted::below(key, self.front).map(|rest| dotted::split(rest).0)
    }
}

#[test]
fn a_naming_of_the_reader_s_own_type_walks_the_same() {
    let b = doc("git.pre-commit.0.run = 1\ngit.pre-commit.1.run = 1\ngit.pre-push.0.run = 1\n");
    let l = doc("git.pre-commit.0.run = 2\ngit.post-commit.0.run = 1\n");
    let slots = [layer("app.toy", &b), layer("app.local.toy", &l)];
    let events: Vec<String> = walk(&slots, Events {
        front: "git",
    })
    .into_iter()
    .map(|(n, ..)| n)
    .collect();
    assert_eq!(events, ["pre-commit", "pre-push", "post-commit"]);
}
