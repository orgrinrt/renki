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

/// An array of nodes whose length is the answer for 64 bytes, in a constant.
const ROOM_64: [Node; FOR_64] = [Node::EMPTY; FOR_64];

/// What a key of a text answers.
#[derive(Clone, Copy)]
enum Want {
    Int(i64),
    Str(&'static str),
}

/// A text, and a key it holds with what that key answers.
type Probe = (String, &'static str, Want);

/// Whether `key` of `doc` answers `want`.
fn answers(doc: &<Toml as Store>::Document<'_>, key: &str, want: Want) -> bool {
    match (Toml::get(doc, key), want) {
        (Maybe::Is(Literal::Int(got)), Want::Int(want)) => got == want,
        (Maybe::Is(Literal::Str(got)), Want::Str(want)) => got == want,
        _ => false,
    }
}

/// Texts of every kind that makes a read take many nodes for few bytes.
fn dense() -> Vec<(&'static str, Probe)> {
    let range = |n: usize, each: &dyn Fn(usize) -> String| (0 .. n).map(each).collect::<String>();
    let ints = (0 .. 1000)
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    vec![
        (
            "a long array",
            (format!("a = [{ints}]\n"), "a.999", Want::Int(999)),
        ),
        (
            "a long array of single bytes",
            (
                format!("a=[{}1]\n", "1,".repeat(999)),
                "a.999",
                Want::Int(1),
            ),
        ),
        (
            "a long array of empty arrays",
            (
                format!("a=[{}[]]\nb = 5\n", "[],".repeat(600)),
                "b",
                Want::Int(5),
            ),
        ),
        (
            "many table headers",
            (
                range(500, &|i| format!("[t{i}]\n")) + "[u]\nv = 7\n",
                "u.v",
                Want::Int(7),
            ),
        ),
        (
            "many array of tables headers",
            (
                range(500, &|i| format!("[[a]]\nk = {i}\n")),
                "a.499.k",
                Want::Int(499),
            ),
        ),
        (
            "many bare array of tables headers",
            (
                range(500, &|_| "[[a]]\n".to_string()) + "[[b]]\nk = 1\n",
                "b.0.k",
                Want::Int(1),
            ),
        ),
        (
            "many dotted keys",
            (
                range(400, &|i| format!("a.k{i}.v = {i}\n")),
                "a.k399.v",
                Want::Int(399),
            ),
        ),
        (
            "many deep dotted keys",
            (
                range(100, &|i| format!("a.b.c.d.e.f.g.h.i.j{i} = {i}\n")),
                "a.b.c.d.e.f.g.h.i.j99",
                Want::Int(99),
            ),
        ),
        (
            "many empty inline tables",
            (
                range(500, &|i| format!("t{i} = {{}}\n")) + "v = 1\n",
                "v",
                Want::Int(1),
            ),
        ),
        (
            "long keys with escapes",
            (
                range(300, &|i| {
                    format!("\"key\\tname\\u00e9_{i:04}\" = \"v\\n{i}\"\n")
                }),
                "key\tnameé_0299",
                Want::Str("v\n299"),
            ),
        ),
    ]
}

#[test]
fn what_a_caller_relies_on_in_the_nodes_a_text_can_need() {
    // usable where a concrete constant is: as the length of an array
    assert_eq!(ROOM_64.len(), FOR_64);
    // a longer text never gets fewer nodes
    for len in 0 .. 600 {
        assert!(Toml::nodes_for(len + 1) >= Toml::nodes_for(len), "{len}");
    }
    // the control: a text that is much longer can need more
    assert!(Toml::nodes_for(4096) > Toml::nodes_for(64));
    // and what a read of a text uses is covered, for the rich text and the dense ones
    let mut texts = vec![("the rich text", RICH.to_string())];
    texts.extend(dense().into_iter().map(|(name, (text, ..))| (name, text)));
    for (name, text) in texts {
        let mut nodes = vec![Node::EMPTY; Toml::nodes_for(text.len())];
        let mut spelling = vec![0u8; Toml::spelling_for(&text, &mut nodes).unwrap()];
        let mut shelves = (&mut nodes[..], &mut spelling[..]);
        let doc = Toml::read(&text, &mut shelves).unwrap();
        let used = Toml::document(&doc).used();
        assert!(used <= Toml::nodes_for(text.len()), "{name}: {used}");
        assert!(used > 0, "{name} read nothing");
    }
}

#[test]
fn the_empty_text_is_read_with_the_nodes_for_it_and_spells_nothing() {
    let mut nodes = vec![Node::EMPTY; Toml::nodes_for(0)];
    assert_eq!(Toml::spelling_for("", &mut nodes).unwrap(), 0);
    let mut none: [u8; 0] = [];
    let mut shelves = (&mut nodes[..], &mut none[..]);
    let doc = Toml::read("", &mut shelves).unwrap();
    assert_eq!(Toml::get(&doc, "a"), Maybe::Isnt);
    // the control: a text with a key in it spells it, from the bound for its length
    let mut nodes = vec![Node::EMPTY; Toml::nodes_for("a = 1\n".len())];
    assert_eq!(Toml::spelling_for("a = 1\n", &mut nodes).unwrap(), 2);
}

#[test]
fn a_dense_text_is_read_with_the_nodes_for_it_and_the_spelling_answered() {
    for (name, (text, key, want)) in dense() {
        let mut nodes = vec![Node::EMPTY; Toml::nodes_for(text.len())];
        let need = match Toml::spelling_for(&text, &mut nodes) {
            Outcome::Ok(n) => n,
            other => panic!("{name}: the sizing was answered {other:?}"),
        };
        let mut spelling = vec![0u8; need];
        let mut shelves = (&mut nodes[..], &mut spelling[..]);
        let doc = match Toml::read(&text, &mut shelves) {
            Outcome::Ok(doc) => doc,
            other => panic!("{name}: a read with exactly the answer was {other:?}"),
        };
        assert!(answers(&doc, key, want), "{name}: {key}");

        // the control: one node is too few for it, refused on the index
        let mut one = [Node::EMPTY];
        match Toml::spelling_for(&text, &mut one) {
            Outcome::Err(Unread::Short(s)) => assert_eq!(s.shelf(), StoreShelf::Index, "{name}"),
            other => panic!("{name}: one node was answered {other:?}"),
        }
        // and one byte of spelling fewer is refused with the number the answer gave
        let mut nodes = vec![Node::EMPTY; Toml::nodes_for(text.len())];
        let mut short = vec![0u8; need - 1];
        match Toml::read(&text, &mut (&mut nodes[..], &mut short[..])) {
            Outcome::Err(Unread::Short(s)) => {
                assert_eq!(s.shelf(), StoreShelf::Spelling, "{name}");
                assert_eq!(s.exhausted().wanted, need, "{name}");
            },
            other => panic!("{name}: one byte short was {other:?}"),
        }
    }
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
