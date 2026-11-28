//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A refusal of the type names the file as the reader names it, the line,
//! the key and, inside a list, the element that wrote what it refused, in
//! one line.

mod common;
#[path = "common/refusal.rs"]
mod refusal;

use common::manifest;
use refusal::{Read, read};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Plain<'a> {
    name: &'a str,
    port: u16,
}

/// The parts of a refusal: file, line, key, element and the line it writes.
fn refused<T: std::fmt::Debug>(
    got: Read<T>,
) -> (
    String,
    Option<usize>,
    Option<String>,
    Option<usize>,
    String,
    String,
) {
    match got {
        Read::Schema {
            file,
            line,
            key,
            element,
            said,
            text,
        } => (file, line, key, element, said, text),
        other => panic!("a refusal of the type, not {other:?}"),
    }
}

#[test]
fn a_value_of_the_wrong_kind_is_at_the_layer_that_answered() {
    // Mutation: the base is named, or the line of another key.
    let base = manifest("kind", &[
        ("app.toml", "name = \"a\"\nport = 1\n"),
        ("app.local.toml", "# a comment\nport = \"x\"\n"),
    ]);
    let (file, line, key, element, said, text) = refused(read::<Plain<'_>>(&base));
    let layer = "app.local.toml";
    assert_eq!(file, layer);
    assert_eq!(line, Some(2));
    assert_eq!(key.as_deref(), Some("port"));
    assert_eq!(element, None);
    assert!(said.contains("invalid type"), "{said}");
    assert_eq!(text, format!("{layer}:2: port: {said}"));
}

#[test]
fn a_value_out_of_its_range_is_at_its_key() {
    // Mutation: a range refusal is said of the root.
    let base = manifest("range", &[("app.toml", "name = \"a\"\nport = 70000\n")]);
    let (file, line, key, _, said, _) = refused(read::<Plain<'_>>(&base));
    assert_eq!(file, "app.toml");
    assert_eq!(line, Some(2));
    assert_eq!(key.as_deref(), Some("port"));
    assert!(said.contains("70000"), "{said}");
}

#[test]
fn an_unknown_key_is_at_the_layer_that_wrote_it() {
    // Mutation: an unknown key is said of the base whichever layer wrote it.
    let base = manifest("unknown-base", &[(
        "app.toml",
        "name = \"a\"\nport = 1\ncolour = 2\n",
    )]);
    let (file, line, key, _, said, _) = refused(read::<Plain<'_>>(&base));
    assert_eq!((file.as_str(), line), ("app.toml", Some(3)));
    assert_eq!(key.as_deref(), Some("colour"));
    assert!(said.contains("colour"), "{said}");
    let base = manifest("unknown-layer", &[
        ("app.toml", "name = \"a\"\nport = 1\n"),
        ("app.local.toml", "colour = 2\n"),
    ]);
    let (file, line, key, ..) = refused(read::<Plain<'_>>(&base));
    assert_eq!(file, "app.local.toml");
    assert_eq!(line, Some(1));
    assert_eq!(key.as_deref(), Some("colour"));
}

#[test]
fn an_unknown_table_is_at_the_highest_layer_holding_it() {
    // Mutation: the lowest layer holding the table is named.
    let base = manifest("unknown-table", &[
        ("app.toml", "name = \"a\"\nport = 1\n\n[extra]\nx = 1\n"),
        ("app.local.toml", "\n[extra]\ny = 1\n"),
    ]);
    let (file, line, key, ..) = refused(read::<Plain<'_>>(&base));
    assert_eq!(file, "app.local.toml");
    assert_eq!(line, Some(2));
    assert_eq!(key.as_deref(), Some("extra"));
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Hooked<'a> {
    #[serde(borrow)]
    hooks: Hooks<'a>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Hooks<'a> {
    pre:  &'a str,
    post: &'a str,
}

#[test]
fn a_missing_name_is_at_the_highest_layer_holding_its_table() {
    // Mutation: a missing field is said of the root, or of the lowest table.
    let base = manifest("missing", &[
        ("app.toml", "[hooks]\npre = \"x\"\n"),
        ("app.local.toml", "x = 0\n\n[hooks]\npre = \"y\"\n"),
    ]);
    let got = read::<Hooked<'_>>(&base);
    let (file, line, key, _, said, text) = refused(got);
    let layer = "app.local.toml";
    assert_eq!(file, layer);
    assert_eq!(line, Some(3));
    assert_eq!(key.as_deref(), Some("hooks"));
    assert!(said.contains("post"), "{said}");
    assert_eq!(text, format!("{layer}:3: hooks: {said}"));
}

#[test]
fn a_missing_name_at_the_root_is_about_the_base() {
    // Mutation: a root refusal names a line, or a layer.
    let base = manifest("missing-root", &[
        ("app.toml", "name = \"a\"\n"),
        ("app.local.toml", "name = \"b\"\n"),
    ]);
    let (file, line, key, element, said, text) = refused(read::<Plain<'_>>(&base));
    assert_eq!(file, "app.toml");
    assert_eq!((line, key, element), (None, None, None));
    assert!(said.contains("port"), "{said}");
    assert_eq!(text, format!("app.toml: {said}"));
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Jobs<'a> {
    #[serde(borrow)]
    job: Vec<Job<'a>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Job<'a> {
    name: &'a str,
}

#[test]
fn a_refusal_inside_an_element_is_at_its_layer_and_its_place() {
    // Mutation: the element's place in its own layer, not in the appended list.
    let base = manifest("element", &[
        (
            "app.toml",
            "[[job]]\nname = \"a\"\n\n[[job]]\nname = \"b\"\n",
        ),
        ("app.local.toml", "[[job]]\nname = \"c\"\nnice = 1\n"),
    ]);
    let (file, line, key, element, said, text) = refused(read::<Jobs<'_>>(&base));
    let layer = "app.local.toml";
    assert_eq!(file, layer);
    assert_eq!(line, Some(3));
    assert_eq!(key.as_deref(), Some("job"));
    assert_eq!(element, Some(2));
    assert!(said.contains("nice"), "{said}");
    assert_eq!(text, format!("{layer}:3: job[2]: {said}"));
}

#[test]
fn a_long_said_is_cut_at_a_character_boundary() {
    // Mutation: the buffer overruns, or cuts inside a character.
    /// A type no manifest is ever read into: it refuses whatever it is
    /// given, at length.
    #[derive(Debug)]
    enum Long {}
    impl<'de> Deserialize<'de> for Long {
        fn deserialize<D: serde::Deserializer<'de>>(_: D) -> Result<Self, D::Error> {
            Err(serde::de::Error::custom("ä".repeat(200)))
        }
    }
    let base = manifest("long", &[("app.toml", "long = 1\n")]);
    let (_, _, _, _, said, _) = refused(read::<Long>(&base));
    assert!(said.ends_with("..."), "{said}");
    assert!(said.len() <= renki_manifest_serde::SAID, "{}", said.len());
    let kept = said.trim_end_matches("...");
    assert!(kept.chars().all(|c| c == 'ä'), "{kept}");
    assert_eq!(kept.chars().count(), (renki_manifest_serde::SAID - 3) / 2);
}

#[test]
fn every_type_the_refusals_read_takes_a_sound_manifest_whole() {
    // The control: each type refuses above for what its manifest wrote, not
    // for what it is. Mutation: a field the reader drops, or a layer's list
    // not appended.
    let base = manifest("sound-plain", &[
        ("app.toml", "name = \"a\"\nport = 1\n"),
        ("app.local.toml", "port = 2\n"),
    ]);
    let Read::Ok(plain) = read::<Plain<'_>>(&base) else {
        panic!("a sound manifest reads");
    };
    assert_eq!((plain.name, plain.port), ("a", 2));
    let base = manifest("sound-hooks", &[
        ("app.toml", "[hooks]\npre = \"x\"\npost = \"y\"\n"),
        ("app.local.toml", "[hooks]\npre = \"z\"\n"),
    ]);
    let Read::Ok(hooked) = read::<Hooked<'_>>(&base) else {
        panic!("a sound manifest reads");
    };
    assert_eq!((hooked.hooks.pre, hooked.hooks.post), ("z", "y"));
    let base = manifest("sound-jobs", &[
        ("app.toml", "[[job]]\nname = \"a\"\n"),
        ("app.local.toml", "[[job]]\nname = \"b\"\n"),
    ]);
    let Read::Ok(jobs) = read::<Jobs<'_>>(&base) else {
        panic!("a sound manifest reads");
    };
    let names: Vec<&str> = jobs.job.iter().map(|j| j.name).collect();
    assert_eq!(names, ["a", "b"]);
}

#[test]
fn a_refusal_of_the_reader_comes_back_unchanged() {
    // Mutation: the reader's refusal is re-worded, or taken for the type's.
    let base = manifest("reader", &[("app.toml", "name = \n")]);
    let Read::Reader(line) = read::<Plain<'_>>(&base) else {
        panic!("the reader refuses");
    };
    assert!(line.starts_with(&"app.toml:1: "), "{line}");
}
