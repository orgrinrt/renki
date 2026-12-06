//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

use serde::Deserialize;

use super::*;

#[derive(Debug, Deserialize, PartialEq)]
struct Table {
    x: i64,
}

#[derive(Debug, Deserialize, PartialEq)]
struct Cfg {
    s: String,
    n: i64,
    t: Table,
}

const TEXT: &str = "s = \"tab\\there\"\nn = 3\n[t]\nx = 2\n";

#[test]
fn a_text_with_escapes_and_a_table_is_read_as_a_type_through_the_stores_sizing() {
    let cfg = read_as::<Cfg>("app.toml", TEXT).unwrap();
    assert_eq!(cfg, Cfg {
        s: "tab\there".into(),
        n: 3,
        t: Table {
            x: 2,
        },
    });
}

#[test]
fn the_shelves_are_the_stores_answer_and_a_refused_text_gets_no_spelling() {
    let shelves = Shelved::for_text(TEXT);
    assert_eq!(shelves.nodes.len(), Toml::nodes_for(TEXT.len()));
    assert!(!shelves.spelling.is_empty());
    // the control: a text the parser refuses is given no spelling shelf
    let bad = "s = \n";
    let shelves = Shelved::for_text(bad);
    assert_eq!(shelves.nodes.len(), Toml::nodes_for(bad.len()));
    assert!(shelves.spelling.is_empty());
}

#[test]
fn a_refused_text_is_answered_with_its_file_named() {
    let refused = read_as::<Cfg>("app.toml", "s = \n").unwrap_err();
    assert!(refused.starts_with("app.toml is "), "{refused}");
}
