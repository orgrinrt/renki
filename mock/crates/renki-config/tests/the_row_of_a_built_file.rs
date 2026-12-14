//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The row of a built file, the table of rows a pin carries, and where a row
//! may sit.
//!
//! Each test names, in a comment, the change of the source that fails it.

mod common;
#[path = "common/doc.rs"]
mod doc;
#[path = "common/part.rs"]
mod part;

use common::Toy;
use doc::doc;
use notko::{Maybe, Outcome};
use part::part;
use renki_config::{BadBuilt, Built, BuiltTable, Literal, Target, Walk};

const REV: &str = "0123456789abcdef0123456789abcdef01234567";
const SHA: &str = "89abcdef0123456789abcdef0123456789abcdef0123456789abcdef01234567";
const LINUX: &str = "x86_64-unknown-linux-gnu";
const ARM: &str = "aarch64-apple-darwin";

fn row_lines(target: &str, rev: &str, url: &str, sha: &str) -> String {
    format!(
        "tool_built.{target}.rev = \"{rev}\"\ntool_built.{target}.url = \"{url}\"\ntool_built.{target}.sha256 = \
         \"{sha}\"\n"
    )
}

/// What each step of the table says, one line a step.
fn walked(text: &str) -> Vec<String> {
    let mut table = BuiltTable::<Toy>::new(doc(text), "tool_built");
    let mut out = Vec::new();
    while let Maybe::Is(step) = table.step() {
        out.push(match step {
            Outcome::Ok((target, built)) => {
                format!(
                    "{target} {} {} {}",
                    built.rev(),
                    built.url(),
                    built.sha256()
                )
            },
            Outcome::Err(bad) => bad.to_string(),
        });
    }
    out
}

fn refused(text: &str) -> String {
    walked(text).last().expect("no step").clone()
}

// Fails when a row is read in any order but the document's, when a row is
// dropped, or when a field is taken from another row.
#[test]
fn a_table_gives_each_target_and_its_row_in_the_documents_order() {
    let text = format!(
        "{}other = 1\n{}",
        row_lines(LINUX, REV, "https://example.com/a", SHA),
        row_lines(ARM, SHA.get(.. 40).unwrap(), "file:///tmp/engine", SHA)
    );
    assert_eq!(walked(&text), vec![
        format!("{LINUX} {REV} https://example.com/a {SHA}"),
        format!("{ARM} {} file:///tmp/engine {SHA}", &SHA[.. 40]),
    ]);
    // the control: no table is no step
    assert!(walked("other = 1\n").is_empty());
}

// Fails when a field of two rows interleaved in the document is read into the
// row that is not its own.
#[test]
fn rows_interleaved_in_the_document_are_still_one_row_each() {
    let text = format!(
        "tool_built.{LINUX}.rev = \"{REV}\"\ntool_built.{ARM}.rev = \"{REV}\"\ntool_built.{LINUX}.url = \
         \"https://example.com/a\"\ntool_built.{ARM}.url = \"https://example.com/b\"\ntool_built.{LINUX}.sha256 = \
         \"{SHA}\"\ntool_built.{ARM}.sha256 = \"{SHA}\"\n"
    );
    assert_eq!(walked(&text), vec![
        format!("{LINUX} {REV} https://example.com/a {SHA}"),
        format!("{ARM} {REV} https://example.com/b {SHA}"),
    ]);
}

// Fails when a line of `BadBuilt` is reworded or given to another refusal.
#[test]
fn each_malformed_row_is_refused_by_its_line() {
    let ok = |f: &str| format!("tool_built.{LINUX}.{f}");
    let url = "https://example.com/a";
    // not a table
    assert_eq!(
        refused(&format!("tool_built.{LINUX} = \"x\"\n")),
        format!("{LINUX} holds \"x\", where a row of a built file is a table")
    );
    assert_eq!(
        refused(&format!("tool_built.{LINUX} = 3\n")),
        format!("{LINUX} holds an integer, where a row of a built file is a table")
    );
    // each field missing
    assert_eq!(
        refused(&format!(
            "{} = \"{url}\"\n{} = \"{SHA}\"\n",
            ok("url"),
            ok("sha256")
        )),
        format!("{LINUX} has no rev")
    );
    assert_eq!(
        refused(&format!(
            "{} = \"{REV}\"\n{} = \"{SHA}\"\n",
            ok("rev"),
            ok("sha256")
        )),
        format!("{LINUX} has no url")
    );
    assert_eq!(
        refused(&format!(
            "{} = \"{REV}\"\n{} = \"{url}\"\n",
            ok("rev"),
            ok("url")
        )),
        format!("{LINUX} has no sha256")
    );
    // a field of none of the three
    let full = row_lines(LINUX, REV, url, SHA);
    assert_eq!(
        refused(&format!("{full}{} = \"x\"\n", ok("sig"))),
        format!("{LINUX} has sig, which is none of rev, url and sha256")
    );
    // each field the wrong kind, with the kind's own line
    assert_eq!(
        refused(&row_lines(LINUX, "abc", url, SHA)),
        format!("{LINUX}.rev: \"abc\" is no full commit: 40 or 64 lowercase hex digits")
    );
    assert_eq!(
        refused(&row_lines(LINUX, REV, "http://example.com/a", SHA)),
        format!(
            "{LINUX}.url: \"http://example.com/a\" is neither an https address nor a file:/// one: its scheme is \
             not https or file"
        )
    );
    assert_eq!(
        refused(&row_lines(LINUX, REV, url, "00")),
        format!("{LINUX}.sha256: \"00\" is no sha256: 64 lowercase hex digits")
    );
    // a field that is no text, and one that is a table
    assert_eq!(
        refused(&format!(
            "{} = 3\n{} = \"{url}\"\n{} = \"{SHA}\"\n",
            ok("rev"),
            ok("url"),
            ok("sha256")
        )),
        format!("{LINUX}.rev: \"an integer\" is no full commit: 40 or 64 lowercase hex digits")
    );
    assert_eq!(
        refused(&format!("{full}{}.x = \"y\"\n", ok("rev"))),
        format!("{LINUX}.rev: \"a table\" is no full commit: 40 or 64 lowercase hex digits")
    );
    // a key that is no target
    assert_eq!(
        refused(&row_lines("X86", REV, url, SHA)),
        "X86: \"X86\" is no target triple: two to four segments of a-z, 0-9, _ and . joined by -"
            .to_owned()
    );
}

// Fails when the walk goes on past a refusal, or refuses a row after the one
// the document holds first.
#[test]
fn the_first_malformed_row_is_refused_and_ends_the_walk() {
    let url = "https://example.com/a";
    let text = format!(
        "{}{}{}",
        row_lines(LINUX, REV, url, SHA),
        row_lines("bad-one", "abc", url, SHA),
        row_lines("worse-one", "abc", url, "00")
    );
    let lines = walked(&text);
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(lines[0].starts_with(LINUX));
    assert!(lines[1].starts_with("bad-one.rev:"), "{}", lines[1]);
}

// Fails when a `file:` row is let into the base, `defaults` or a layer the
// words do not name, or when a row of another address is held back.
#[test]
fn a_file_row_sits_only_in_a_layer_git_is_not_to_track() {
    let words = "x = [\"team\"]";
    let local = Built::new(
        renki_config::Commit::parse(REV).unwrap(),
        renki_config::Address::parse("file:///tmp/engine").unwrap(),
        renki_config::Sha256::parse(SHA).unwrap(),
    );
    let remote = Built::new(
        renki_config::Commit::parse(REV).unwrap(),
        renki_config::Address::parse("https://example.com/a").unwrap(),
        renki_config::Sha256::parse(SHA).unwrap(),
    );
    let named_doc = doc(words);
    let named = <Toy as renki_config::Store>::get(&named_doc, "x");
    let none = Maybe::<Literal<'_, Toy>>::Isnt;
    // the default words: local, secret and private
    for tracked in ["app.toy", "app.defaults.toy", "app.team.toy", "app.ci.toy"] {
        assert!(!local.may_sit_in::<Toy>(part(tracked), none), "{tracked}");
    }
    for untracked in ["app.local.toy", "app.secret.toy", "app.private.toy"] {
        assert!(
            local.may_sit_in::<Toy>(part(untracked), none),
            "{untracked}"
        );
    }
    // the words the manifest names replace the default
    assert!(local.may_sit_in::<Toy>(part("app.team.toy"), named));
    assert!(!local.may_sit_in::<Toy>(part("app.local.toy"), named));
    // any other address sits anywhere
    for any in ["app.toy", "app.defaults.toy", "app.local.toy", "app.ci.toy"] {
        assert!(remote.may_sit_in::<Toy>(part(any), none), "{any}");
    }
    // the refusal names the layer's word, or the base
    let target = Target::parse(LINUX).unwrap();
    assert_eq!(
        BadBuilt::tracked(target, part("app.ci.toy")).to_string(),
        format!("{LINUX} names a file: address in ci, which meta.overlays.untracked does not name")
    );
    assert_eq!(
        BadBuilt::tracked(target, part("app.toy")).to_string(),
        format!(
            "{LINUX} names a file: address in base, which meta.overlays.untracked does not name"
        )
    );
}
