//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! `from_view` over one layer a caller parsed from a text, with no manifest to
//! find: what the layer holds is read into the type, and a refusal names the
//! layer's label as its file.

use notko::{Maybe, Outcome};
use renki_config::{Layer, Part, Stack, Store};
use renki_manifest::Toml;
use renki_manifest_serde::from_view;
use serde::Deserialize;
use tomlfuse_parse::Node;

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Tool<'a> {
    name: &'a str,
    #[serde(default)]
    tags: Vec<String>,
}

/// `text` parsed into leaked shelves, as the one base layer labelled `label`.
fn one_layer(label: &'static str, text: &'static str) -> Stack<'static, Toml> {
    let nodes: &'static mut [Node] = Box::leak(vec![Node::EMPTY; 256].into_boxed_slice());
    let spelling: &'static mut [u8] = Box::leak(vec![0u8; 1024].into_boxed_slice());
    let shelves = Box::leak(Box::new((nodes, spelling)));
    let Outcome::Ok(Outcome::Ok(doc)) = Toml::parse(text, shelves) else {
        panic!("the text does not parse")
    };
    let slots: &'static [Maybe<Layer<'static, Toml>>] =
        Box::leak(vec![Maybe::Is(Layer::new(Part::Base, label, doc))].into_boxed_slice());
    let Outcome::Ok(stack) = Stack::new(slots) else {
        panic!("one base layer is a stack")
    };
    stack
}

#[test]
fn one_layer_built_by_hand_reads_into_the_type() {
    let view = one_layer("tool.toml", "name = \"widget\"\ntags = [\"a\", \"b\"]\n");
    assert_eq!(
        from_view::<Tool<'_>>(view).map_err(|e| e.to_string()),
        Ok(Tool {
            name: "widget",
            tags: vec!["a".into(), "b".into()],
        })
    );
}

#[test]
fn a_refusal_of_one_layer_names_its_label_and_line() {
    let view = one_layer("tool.toml", "name = \"widget\"\nsummary = \"x\"\n");
    let refused = from_view::<Tool<'_>>(view).expect_err("an unknown field");
    assert_eq!(refused.file(), "tool.toml");
    assert_eq!(refused.line(), Some(2));
    assert_eq!(refused.key(), Some("summary"));
    assert!(
        refused.to_string().starts_with("tool.toml:2: summary: "),
        "{refused}"
    );
}

#[test]
fn a_table_of_quoted_names_reads_as_a_map_of_its_keys() {
    // the control for the case below: quoted names with no dot in them
    let view = one_layer("record.toml", "[v1]\n\"a b\" = [\"a\"]\n\"c-d\" = []\n");
    let got = from_view::<
        std::collections::BTreeMap<String, std::collections::BTreeMap<String, Vec<String>>>,
    >(view)
    .map_err(|e| e.to_string())
    .expect("the record reads");
    let v1 = got.get("v1").unwrap_or_else(|| panic!("{got:?}"));
    assert_eq!(v1["a b"], ["a"]);
    assert!(v1["c-d"].is_empty());
}

#[test]
#[ignore = "catalogue: a dotted key splits a name at its dot; tracked #a_toml_name_holding_a_dot_is_unreachable_through_the_store_s"]
fn a_table_whose_names_hold_dots_reads_as_a_map_of_its_keys() {
    // cargo's record of what it installed: a table whose quoted names hold
    // dots, and whose values are lists
    let view = one_layer(
        ".crates.toml",
        "[v1]\n\"b 0.1.0 (git+https://x?branch=dev#abc)\" = [\"b\"]\n\"a 1.0.0\" = [\"a\", \"a2\"]\n",
    );
    let got = from_view::<
        std::collections::BTreeMap<String, std::collections::BTreeMap<String, Vec<String>>>,
    >(view)
    .map_err(|e| e.to_string())
    .expect("the record reads");
    let v1 = got.get("v1").unwrap_or_else(|| panic!("{got:?}"));
    assert_eq!(v1["a 1.0.0"], ["a", "a2"]);
    assert_eq!(v1["b 0.1.0 (git+https://x?branch=dev#abc)"], ["b"]);
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Siblings {
    a:  Inner,
    ab: Inner,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Inner {
    x: i64,
}

#[test]
fn a_table_s_names_leave_out_a_sibling_sharing_its_bytes() {
    // `Names` reads the names under `a` through `dotted::below`, so `ab.x`
    // is no name of `a`, and `table_holds` finds `a` and `ab` each held.
    let view = one_layer("tool.toml", "a.x = 1\nab.x = 2\n");
    assert_eq!(
        from_view::<Siblings>(view).map_err(|e| e.to_string()),
        Ok(Siblings {
            a:  Inner {
                x: 1,
            },
            ab: Inner {
                x: 2,
            },
        })
    );
}
