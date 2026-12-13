//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A name that holds anything but a bare key's characters is spelled quoted by
//! the store, and a key spelled so is reached by `get`, `shape` and `set`, is
//! written back as one name, and is the line the dump writes for it.

use std::fs;
use std::path::PathBuf;

use notko::{Maybe, Outcome};
use renki_config::{Literal, Rendered, Shape, Store, Walk};
use renki_manifest::{Manifest, Room, Toml, TomlDocument};
use tomlfuse_parse::Node;

/// Shelves the store says the text takes, leaked for the test's length.
fn read(text: &'static str) -> TomlDocument<'static> {
    let nodes: &mut [Node] =
        Box::leak(vec![Node::EMPTY; Toml::nodes_for(text.len())].into_boxed_slice());
    let spelling: &mut [u8] =
        Box::leak(vec![0u8; Toml::spelling_for(text, nodes).unwrap_or(0)].into_boxed_slice());
    let shelves = Box::leak(Box::new((nodes, spelling)));
    Toml::parse(text, shelves).unwrap().unwrap()
}

fn keys(doc: &TomlDocument<'_>) -> Vec<String> {
    let mut walk = Toml::keys(doc);
    let mut out = Vec::new();
    while let Maybe::Is(k) = walk.step() {
        out.push(k.to_owned());
    }
    out
}

fn set(doc: &TomlDocument<'_>, key: &str, value: &str) -> String {
    let mut out = String::new();
    Toml::set(doc, key, Rendered::Text(value), &mut out).unwrap();
    out
}

const TARGETS: &str = "x.\"thumbv8m.main-none-eabi\".rev = \"abc\"\nx.\"a b\" = 2\ny.z = 1\n";

#[test]
fn a_name_that_is_no_bare_key_is_spelled_quoted_and_a_bare_one_as_before() {
    // mutation: spelling every name as it was decoded, quotes off
    let doc = read(TARGETS);
    assert_eq!(keys(&doc), [
        "x.\"thumbv8m.main-none-eabi\".rev",
        "x.\"a b\"",
        "y.z"
    ]);
}

#[test]
fn an_escape_in_a_name_is_spelled_as_the_writer_escapes_it() {
    // mutation: spelling a name with its escape decoded and nothing else
    let doc = read("x.\"a\\\"b\\tc\".k = 1\n");
    assert_eq!(keys(&doc), ["x.\"a\\\"b\\tc\".k"]);
    assert!(Toml::get(&doc, "x.\"a\\\"b\\tc\".k").is());
}

#[test]
fn get_and_shape_reach_the_entry_the_walk_named() {
    // mutation: splitting the key at every dot, which names `thumbv8m` and finds none
    let doc = read(TARGETS);
    assert_eq!(
        Toml::get(&doc, "x.\"thumbv8m.main-none-eabi\".rev"),
        Maybe::Is(Literal::Str("abc"))
    );
    assert!(matches!(
        Toml::get(&doc, "x.\"a b\""),
        Maybe::Is(Literal::Int(2))
    ));
    assert_eq!(
        Toml::shape(&doc, "x.\"thumbv8m.main-none-eabi\""),
        Maybe::Is(Shape::Table)
    );
    assert_eq!(Toml::shape(&doc, "x.\"a b\""), Maybe::Is(Shape::Scalar));
    assert!(Toml::get(&doc, "x.\"thumbv8m\".main-none-eabi").isnt());
    assert!(Toml::get(&doc, "x.\"no such\"").isnt());
    assert!(Toml::get(&doc, "x.\"thumbv8m.main-none-eabi").isnt());
}

#[test]
fn a_name_with_an_escape_longer_than_the_walk_keeps_is_reached_by_its_spelling() {
    // mutation: reaching a long escaped name by its decoded bytes alone, which
    // finds no entry once they outgrow the bytes the walk keeps
    let long = format!("\"\\t{}\"", "x".repeat(300));
    let text: &'static str = Box::leak(format!("t.{long} = 7\n").into_boxed_str());
    let doc = read(text);
    assert_eq!(keys(&doc), [format!("t.{long}")]);
    assert!(matches!(
        Toml::get(&doc, &format!("t.{long}")),
        Maybe::Is(Literal::Int(7))
    ));
    assert!(Toml::get(&doc, &format!("t.\"\\t{}\"", "y".repeat(300))).isnt());
}

#[test]
fn a_key_with_a_bare_name_is_reached_as_before() {
    let doc = read(TARGETS);
    assert!(matches!(Toml::get(&doc, "y.z"), Maybe::Is(Literal::Int(1))));
    assert_eq!(Toml::shape(&doc, "y"), Maybe::Is(Shape::Table));
}

#[test]
fn set_replaces_the_value_of_a_key_spelled_with_a_quoted_name() {
    // mutation: reading the key by its dots, which finds no entry and adds a second key
    let doc = read(TARGETS);
    assert_eq!(
        set(&doc, "x.\"thumbv8m.main-none-eabi\".rev", "new"),
        "x.\"thumbv8m.main-none-eabi\".rev = \"new\"\nx.\"a b\" = 2\ny.z = 1\n"
    );
}

#[test]
fn set_of_a_new_key_under_a_quoted_table_writes_its_header_with_the_name_quoted() {
    // mutation: finding the key's table by the last dot, which cuts a quoted name in two
    let doc = read("a = 1\n");
    assert_eq!(
        set(&doc, "x.\"thumbv8m.main-none-eabi\".url", "u"),
        "a = 1\n\n[x.\"thumbv8m.main-none-eabi\"]\nurl = \"u\"\n"
    );
    // and a last segment that holds a dot is no table of its own
    let doc = read("a = 1\n");
    assert_eq!(
        set(&doc, "x.\"t.u\"", "v"),
        "a = 1\n\n[x]\n\"t.u\" = \"v\"\n"
    );
    let doc = read("[x.\"a.b\"]\nrev = \"1\"\n");
    assert_eq!(
        set(&doc, "x.\"a.b\".url", "u"),
        "[x.\"a.b\"]\nrev = \"1\"\nurl = \"u\"\n"
    );
}

#[test]
fn set_of_a_new_key_with_a_name_to_quote_writes_the_pair_quoted() {
    // mutation: writing the last segment of a key as it was handed
    let doc = read("[x]\nk = 1\n");
    assert_eq!(set(&doc, "x.a b", "v"), "[x]\nk = 1\n\"a b\" = \"v\"\n");
    // the dot inside quotes is no table above the key
    let doc = read("[x]\nk = 1\n");
    assert_eq!(set(&doc, "x.\"a.b\"", "v"), "[x]\nk = 1\n\"a.b\" = \"v\"\n");
}

#[test]
fn a_bare_key_is_set_as_before() {
    let doc = read("[x]\nk = 1\n");
    assert_eq!(set(&doc, "x.new", "v"), "[x]\nk = 1\nnew = \"v\"\n");
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("renki-quoted-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_dump_writes_the_path_spelled_as_the_store_spells_a_key() {
    // mutation: walking the dump's path by every dot, which finds no entry for
    // a quoted name and drops its line
    let dir = scratch("dump");
    fs::write(dir.join("app.toml"), TARGETS).unwrap();
    let base = dir.join("app.toml");
    let (mut text, mut spelling, mut nodes, mut path) = (
        vec![0u8; 1 << 16],
        vec![0u8; 1 << 16],
        vec![Node::EMPTY; 1 << 12],
        vec![0u8; 1 << 12],
    );
    let mut layers = vec![Maybe::Isnt; 8];
    let mut room = Room::new(
        &mut text[..],
        &mut spelling[..],
        &mut nodes[..],
        &mut path[..],
        &mut layers[..],
    );
    let Outcome::Ok(manifest) = Manifest::find(base.to_str().unwrap(), &mut room) else {
        panic!("the manifest was not read");
    };
    let mut dump = String::new();
    manifest.dump(&mut dump).unwrap();
    let lines: Vec<&str> = dump.lines().filter(|l| !l.starts_with('#')).collect();
    assert_eq!(lines, [
        "x.\"a b\" = 2",
        "x.\"thumbv8m.main-none-eabi\".rev = \"abc\"",
        "y.z = 1"
    ]);
    let _ = fs::remove_dir_all(&dir);
}
