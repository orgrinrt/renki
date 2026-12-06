//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! What a read of one text takes, as the store says it: the nodes a text can
//! need at most, and the spelling shelf its read takes, found by reading.

use notko::lend::Exhausted;
use notko::{Maybe, Outcome};
use renki_config::{Literal, ShortShelf, Store, StoreShelf};
use renki_manifest::{Toml, Unread};
use tomlfuse_parse::Node;

/// Escapes, a dotted table and an array of tables: every kind of text the
/// spelling shelf holds.
const RICH: &str =
    "a.b = 1\ns = \"tab\\there\"\n[t]\n\"x y\" = 2\n[[arr]]\nk = \"q\\n\"\n[[arr]]\nk = 2\n";

const FOR_64: usize = Toml::nodes_for(64);

/// The spelling shelf `text` takes, as asked with the nodes it can need.
fn need(text: &str) -> usize {
    let mut nodes = vec![Node::EMPTY; Toml::nodes_for(text.len())];
    Toml::spelling_for(text, &mut nodes).unwrap()
}

#[test]
fn the_nodes_a_text_can_need_are_the_parsers_bound_and_a_constant() {
    for len in [0, 1, 2, 10, 64, 100, 4096, 1 << 20] {
        assert_eq!(
            Toml::nodes_for(len),
            tomlfuse_parse::nodes_for(len),
            "{len}"
        );
    }
    // the constant is the same number, evaluated before the program runs
    assert_eq!(FOR_64, tomlfuse_parse::nodes_for(64));
    // the control: a text that is longer can need more
    assert!(Toml::nodes_for(4096) > Toml::nodes_for(64));
}

#[test]
fn the_spelling_answered_is_exactly_enough() {
    let want = need(RICH);
    let mut nodes = vec![Node::EMPTY; Toml::nodes_for(RICH.len())];
    let mut spelling = vec![0u8; want];
    let mut shelves = (&mut nodes[..], &mut spelling[..]);
    let doc = Toml::read(RICH, &mut shelves).unwrap();
    assert_eq!(Toml::get(&doc, "s"), Maybe::Is(Literal::Str("tab\there")));
    assert_eq!(Toml::get(&doc, "arr.0.k"), Maybe::Is(Literal::Str("q\n")));
    assert_eq!(Toml::get(&doc, "t.x y"), Maybe::Is(Literal::Int(2)));

    // one byte fewer is refused with the number the answer gave
    let mut nodes = vec![Node::EMPTY; Toml::nodes_for(RICH.len())];
    let mut short = vec![0u8; want - 1];
    match Toml::read(RICH, &mut (&mut nodes[..], &mut short[..])) {
        Outcome::Err(Unread::Short(s)) => {
            assert_eq!(
                s,
                ShortShelf::new(StoreShelf::Spelling, Exhausted {
                    wanted: want,
                    had:    want - 1,
                })
            );
        },
        other => panic!("one byte short was not refused as short: {other:?}"),
    }
}

#[test]
fn a_text_that_spells_nothing_needs_nothing_and_a_key_is_spelled() {
    assert_eq!(need("# nothing\n"), 0);
    let mut nodes = vec![Node::EMPTY; Toml::nodes_for(10)];
    let mut none: [u8; 0] = [];
    let mut shelves = (&mut nodes[..], &mut none[..]);
    let doc = Toml::read("# nothing\n", &mut shelves);
    assert!(doc.is_ok());
    // the control: a key is spelled whole, with the line that ends it
    assert_eq!(need("x = 1\n"), "x\n".len());
}

#[test]
fn a_text_the_parser_refuses_is_answered_with_its_refusal_and_line() {
    let bad = "ok = 1\nbad = \n";
    let mut nodes = vec![Node::EMPTY; Toml::nodes_for(bad.len())];
    match Toml::spelling_for(bad, &mut nodes) {
        Outcome::Err(Unread::Refused(_, line)) => assert_eq!(line, 2),
        other => panic!("a refused text was answered {other:?}"),
    }
    // a caller that reads next takes 0, and that read says the same
    let mut spelling = vec![0u8; Toml::spelling_for(bad, &mut nodes).unwrap_or(0)];
    match Toml::read(bad, &mut (&mut nodes[..], &mut spelling[..])) {
        Outcome::Err(Unread::Refused(_, line)) => assert_eq!(line, 2),
        other => panic!("the read of a refused text was {other:?}"),
    }
    // the control: a text the parser reads is answered
    assert!(need("ok = 1\n") > 0);
}

#[test]
fn a_node_shelf_shorter_than_the_text_needs_is_refused_on_the_index() {
    let mut nodes = vec![Node::EMPTY; 1];
    match Toml::spelling_for(RICH, &mut nodes) {
        Outcome::Err(Unread::Short(s)) => {
            assert_eq!(s.shelf(), StoreShelf::Index);
            assert!(s.exhausted().wanted > s.exhausted().had);
        },
        other => panic!("a short node shelf was answered {other:?}"),
    }
}

#[test]
fn a_consumer_with_an_allocator_reads_a_text_in_four_lines() {
    let text = RICH;
    let mut nodes = vec![Node::EMPTY; Toml::nodes_for(text.len())];
    let mut spelling = vec![0u8; Toml::spelling_for(text, &mut nodes).unwrap_or(0)];
    let mut shelves = (&mut nodes[..], &mut spelling[..]);
    let doc = Toml::read(text, &mut shelves).unwrap();

    assert_eq!(Toml::get(&doc, "a.b"), Maybe::Is(Literal::Int(1)));
    assert_eq!(Toml::get(&doc, "arr.1.k"), Maybe::Is(Literal::Int(2)));
}
