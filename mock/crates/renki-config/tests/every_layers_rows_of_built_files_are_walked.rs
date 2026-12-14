//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The rows of built files of every layer of a stack, walked lowest layer
//! first by `StackedBuilt`, each asked of its layer whether it may sit there.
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
use layer::layer;
use notko::{Maybe, Outcome};
use part::part;
use renki_config::{BadBuilt, Built, Part, Stack, StackedBuilt, Walk};

const SHA: &str = "89abcdef0123456789abcdef0123456789abcdef0123456789abcdef01234567";
const X86: &str = "x86_64-unknown-linux-gnu";
const ARM: &str = "aarch64-apple-darwin";
const HTTPS: &str = "https://example.com/engine";
const FILE: &str = "file:///tmp/engine";

/// A document of the toy store over a text made here, kept for the whole run.
fn doc(text: &str) -> ToyDoc<'static> {
    doc::doc(Box::leak(text.to_owned().into_boxed_str()))
}

/// The rows of `target`, a full commit of `digit` repeated, at `url`.
fn row(target: &str, digit: char, url: &str) -> String {
    let rev = digit.to_string().repeat(40);
    format!(
        "tool_built.{target}.rev = \"{rev}\"\ntool_built.{target}.url = \"{url}\"\n\
         tool_built.{target}.sha256 = \"{SHA}\"\n"
    )
}

/// One step of the walk, as a test compares it: the layer, the target and the
/// row's commit, or the refusal.
type Step<'a> = Result<(Part<'a>, &'a str, &'a str), BadBuilt<'a>>;

fn walked<'a>(stack: Stack<'a, Toy>) -> Vec<Step<'a>> {
    let mut walk = StackedBuilt::new(stack, "tool_built");
    let mut steps = Vec::new();
    while let Maybe::Is(step) = walk.step() {
        steps.push(match step {
            Outcome::Ok((part, target, row)) => Ok((part, target.as_str(), row.rev().as_str())),
            Outcome::Err(bad) => Err(bad),
        });
    }
    // an ended walk stays ended
    assert!(walk.step().isnt());
    steps
}

fn zeros() -> &'static str {
    "0000000000000000000000000000000000000000"
}

fn ones() -> &'static str {
    "1111111111111111111111111111111111111111"
}

// Fails when the walk takes the layers in any order but the stack's, lowest
// first, skips a layer, answers a row without the part of the layer that holds
// it, or gives a step to a layer holding no table.
#[test]
fn every_layer_is_walked_lowest_first_and_each_row_names_its_layer() {
    let d = doc(&row(X86, '0', HTTPS));
    let b = doc(&format!("name = \"b\"\n{}", row(ARM, '1', HTTPS)));
    let none = doc("name = \"s\"\n");
    let l = doc(&format!(
        "{}{}",
        row(X86, '2', FILE),
        row("riscv64gc-unknown-linux-gnu", '3', FILE)
    ));
    let slots = [
        layer("app.defaults.toy", &d),
        layer("app.toy", &b),
        Maybe::Isnt,
        layer("app.secret.toy", &none),
        layer("app.local.toy", &l),
    ];
    let steps = walked(Stack::new(&slots).unwrap());
    assert_eq!(steps, vec![
        Ok((part("app.defaults.toy"), X86, zeros())),
        Ok((part("app.toy"), ARM, ones())),
        Ok((
            part("app.local.toy"),
            X86,
            "2222222222222222222222222222222222222222"
        )),
        Ok((
            part("app.local.toy"),
            "riscv64gc-unknown-linux-gnu",
            "3333333333333333333333333333333333333333"
        )),
    ]);
}

// Fails when a `file:` row of the base, of `defaults` or of a layer the words
// do not name is walked, or is refused naming another layer, or when the walk
// goes on past the refusal.
#[test]
fn a_file_row_in_a_layer_git_is_to_track_is_refused_naming_it() {
    let (held, plain, after) = (
        doc(&row(X86, '0', FILE)),
        doc("name = \"b\"\n"),
        doc(&row(ARM, '1', HTTPS)),
    );
    let refused = vec![Err(BadBuilt::Tracked(X86, "base"))];
    let slots = [layer("app.toy", &held), layer("app.local.toy", &after)];
    assert_eq!(walked(Stack::new(&slots).unwrap()), refused);
    let slots = [layer("app.defaults.toy", &held), layer("app.toy", &plain)];
    assert_eq!(walked(Stack::new(&slots).unwrap()), vec![Err(
        BadBuilt::Tracked(X86, "defaults")
    )]);
    let slots = [
        layer("app.toy", &plain),
        layer("app.team.toy", &held),
        layer("app.local.toy", &after),
    ];
    assert_eq!(walked(Stack::new(&slots).unwrap()), vec![Err(
        BadBuilt::Tracked(X86, "team")
    )]);
}

// Fails when the words are not asked of the stack: a layer the base's list
// names walks a `file:` row, one it does not name refuses it though the three
// defaults would have walked it, and a list in `defaults` holds where the base
// sets none.
#[test]
fn a_file_row_in_a_layer_the_list_names_is_walked() {
    let b = doc("meta.overlays.untracked = [\"team\"]\n");
    let team = doc(&row(X86, '0', FILE));
    let local = doc(&row(ARM, '1', FILE));
    let slots = [layer("app.toy", &b), layer("app.team.toy", &team)];
    assert_eq!(walked(Stack::new(&slots).unwrap()), vec![Ok((
        part("app.team.toy"),
        X86,
        zeros()
    ))]);
    // the list replaces the three defaults: `local` is tracked now
    let slots = [
        layer("app.toy", &b),
        layer("app.team.toy", &team),
        layer("app.local.toy", &local),
    ];
    assert_eq!(walked(Stack::new(&slots).unwrap()), vec![
        Ok((part("app.team.toy"), X86, zeros())),
        Err(BadBuilt::Tracked(ARM, "local")),
    ]);
    // the list of `defaults`, where the base sets none
    let d = doc("meta.overlays.untracked = [\"team\"]\n");
    let plain = doc("name = \"b\"\n");
    let slots = [
        layer("app.defaults.toy", &d),
        layer("app.toy", &plain),
        layer("app.team.toy", &team),
    ];
    assert_eq!(walked(Stack::new(&slots).unwrap()), vec![Ok((
        part("app.team.toy"),
        X86,
        zeros()
    ))]);
    // and none anywhere: the three defaults
    let slots = [layer("app.toy", &plain), layer("app.local.toy", &local)];
    assert_eq!(walked(Stack::new(&slots).unwrap()), vec![Ok((
        part("app.local.toy"),
        ARM,
        ones()
    ))]);
}

// Fails when a malformed key or row of a lower layer is passed over, or met
// after a row of a higher layer, or when the walk goes on past it.
#[test]
fn a_malformed_row_of_a_lower_layer_ends_the_walk_before_any_row_of_a_higher_one() {
    let torn = format!(
        "{}tool_built.{ARM}.rev = \"{}\"\n",
        row(X86, '0', HTTPS),
        ones()
    );
    let b = doc(&torn);
    let l = doc(&row(X86, '2', FILE));
    let slots = [layer("app.toy", &b), layer("app.local.toy", &l)];
    assert_eq!(walked(Stack::new(&slots).unwrap()), vec![
        Ok((part("app.toy"), X86, zeros())),
        Err(BadBuilt::Missing(ARM, "url")),
    ]);
    // a `<prefix>_built` that is no table is the walk's first step
    let b = doc("tool_built = \"x\"\n");
    let slots = [layer("app.toy", &b)];
    let steps = walked(Stack::new(&slots).unwrap());
    assert_eq!(steps.len(), 1);
    assert!(matches!(steps[0], Err(BadBuilt::Table(_))));
}

// Fails when the walk keeps a row of its own choosing: a consumer keeps the
// row of one target from the highest layer that holds it, whole, and the row of
// a target only a lower layer holds from that layer.
#[test]
fn a_reader_keeps_the_highest_layers_row_of_one_target() {
    let b = doc(&format!("{}{}", row(X86, '0', HTTPS), row(ARM, '1', HTTPS)));
    let l = doc(&row(X86, '2', FILE));
    let slots = [layer("app.toy", &b), layer("app.local.toy", &l)];
    let mut walk = StackedBuilt::new(Stack::new(&slots).unwrap(), "tool_built");
    let (mut x86, mut arm): (Maybe<Built<'_>>, Maybe<Built<'_>>) = (Maybe::Isnt, Maybe::Isnt);
    while let Maybe::Is(step) = walk.step() {
        let (_, target, row) = step.unwrap();
        match target.as_str() {
            X86 => x86 = Maybe::Is(row),
            ARM => arm = Maybe::Is(row),
            _ => unreachable!(),
        }
    }
    let Maybe::Is(x86) = x86 else { panic!("no row") };
    let Maybe::Is(arm) = arm else { panic!("no row") };
    // the local layer's row whole, its address and all
    assert_eq!(
        x86.rev().as_str(),
        "2222222222222222222222222222222222222222"
    );
    assert_eq!(x86.url().as_str(), FILE);
    assert_eq!(arm.rev().as_str(), ones());
    assert_eq!(arm.url().as_str(), HTTPS);
}
