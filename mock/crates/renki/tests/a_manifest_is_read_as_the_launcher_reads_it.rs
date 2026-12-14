//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A reader beside the launcher, an engine reading its own manifest among
//! them, reads it as the launcher does: `with_manifest` for the layers, the
//! header by key names alone, and every layer's rows of built files.
//!
//! Each test names, in a comment, the change of the source that fails it.

use std::path::{Path, PathBuf};

use notko::{Maybe, Outcome};
use renki::{Header, PinKeys, Reference, TARGET, pin_keys, with_manifest};
use renki_config::{Literal, Meta, Part, Stack, StackedBuilt, Store, Value, Walk, stacked};
use renki_manifest::Toml;

const KEYS: PinKeys = pin_keys!("eng");
const REV: &str = "0123456789abcdef0123456789abcdef01234567";
const OTHER_REV: &str = "fedcba9876543210fedcba9876543210fedcba98";
const SHA: &str = "89abcdef0123456789abcdef0123456789abcdef0123456789abcdef01234567";

/// A file in `dir`, and its path.
fn file(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).expect("fixture written");
    path
}

/// How many keys the layers of `stack` hold in all.
fn count_keys(stack: Stack<'_, Toml>) -> usize {
    let mut seen = 0;
    for slot in stack.layers() {
        if let Maybe::Is(layer) = slot {
            let mut keys = Toml::keys(layer.doc());
            while let Maybe::Is(_) = keys.step() {
                seen += 1;
            }
        }
    }
    seen
}

// Fails when a shelf that falls short is refused instead of allocated larger
// and read again: the file is far past the first room's text and spelling.
#[test]
fn a_manifest_past_the_first_room_is_read_in_a_larger_one() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let mut text = String::new();
    for n in 0 .. 4000 {
        text.push_str(&format!("key_{n:06} = \"{}\"\n", "x".repeat(40)));
    }
    let path = file(dir.path(), "big.toml", &text);
    assert_eq!(
        with_manifest(&path, |stack| Ok(count_keys(stack))),
        Ok(4000)
    );
}

// Fails when a base that is not there is an error, or a stack holding a layer,
// rather than the empty stack.
#[test]
fn a_base_that_is_not_there_is_the_empty_stack() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let answered = with_manifest(&dir.path().join("none.toml"), |stack| {
        Ok((count_keys(stack), stack.layers().len()))
    });
    assert_eq!(answered, Ok((0, 0)));
}

// Fails when a file that is no document is read as an empty one, so that a
// pin in it would be taken for no pin, or is refused without naming it.
#[test]
fn a_file_that_is_no_document_is_refused_naming_it() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let path = file(dir.path(), "bad.toml", "key = \n");
    let refused = with_manifest(&path, |stack| Ok(count_keys(stack))).expect_err("refused");
    assert!(refused.contains("bad.toml"), "{refused}");
}

// Fails when the stack handed on is not the merge of the layers, the highest
// holding a key answering it: the local layer's name over the base's, and the
// base's port where no layer above holds one.
#[test]
fn a_key_of_a_local_layer_is_answered_over_the_bases_through_stacked() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let path = file(dir.path(), "t.toml", "name = \"base\"\nport = \"80\"\n");
    file(dir.path(), "t.local.toml", "name = \"local\"\n");
    let answered = with_manifest(&path, |stack| {
        let mut held = Vec::new();
        for key in ["name", "port", "absent"] {
            match stacked(&stack, key) {
                Outcome::Ok(Maybe::Is((layer, Value::Stored(Literal::Str(text))))) => {
                    held.push(Some((layer.label().to_owned(), text.to_owned())));
                },
                Outcome::Ok(_) => held.push(None),
                Outcome::Err(refused) => return Err(refused.to_string()),
            }
        }
        Ok(held)
    })
    .expect("read");
    assert_eq!(answered, vec![
        Some(("t.local.toml".to_owned(), "local".to_owned())),
        Some(("t.toml".to_owned(), "80".to_owned())),
        None,
    ]);
}

// Fails when the header names a layer git is to track as holding the pin, or
// when `stacked` does not find the layer holding a pin key: the `team` layer
// above the base holds the rev, `Meta::names_untracked` with the stack's words
// does not name it, so the header says the pin is no untracked one, and the
// reader that wants the layer of any pin key finds it with `stacked` alone. The
// control is a `local` layer, which the three default words name, so both agree.
#[test]
fn a_pins_layer_read_with_stacked_finds_a_tracked_overlay_the_header_does_not_name() {
    let rev = format!("eng_rev = \"{REV}\"\n");
    let layer_of = |layer_file: &str| {
        let dir = tempfile::tempdir().expect("temporary directory");
        let path = file(dir.path(), "t.toml", "eng_tag = \"v1\"\n");
        file(dir.path(), layer_file, &rev);
        with_manifest(&path, |stack| {
            let header = Header::of_keys(&KEYS, &stack);
            let (label, part, named) = match stacked(&stack, KEYS.rev) {
                Outcome::Ok(Maybe::Is((layer, _))) => {
                    (
                        layer.label().to_owned(),
                        layer.part(),
                        Meta::<Toml>::names_untracked(layer.part(), stack.untracked()),
                    )
                },
                Outcome::Ok(Maybe::Isnt) => return Err("no layer holds the rev".to_owned()),
                Outcome::Err(refused) => return Err(refused.to_string()),
            };
            let above_the_base = !matches!(part, Part::Base);
            Ok((header.untracked, label, above_the_base, named))
        })
        .expect("read")
    };
    assert_eq!(
        layer_of("t.team.toml"),
        (false, "t.team.toml".to_owned(), true, false)
    );
    assert_eq!(
        layer_of("t.local.toml"),
        (true, "t.local.toml".to_owned(), true, true)
    );
}

/// A row of `target` in the table `eng_built`.
fn row(target: &str, rev: &str, url: &str) -> String {
    format!("[eng_built.{target}]\nrev = \"{rev}\"\nurl = \"{url}\"\nsha256 = \"{SHA}\"\n")
}

// Fails when a reader that takes the header by `Header::of_keys` and the rows by
// `StackedBuilt` over `with_manifest` does not answer as the launcher's reading
// does: the pin of the highest layer holding one, the url of the base, the
// untracked layer's `file:` row kept for this target over the base's own, and
// the base's row of another target kept.
#[test]
fn a_reader_beside_the_launcher_reads_the_pin_and_the_rows_as_it_does() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let base = format!(
        "eng_git = \"https://example.com/engine\"\neng_tag = \"v1\"\n{}{}",
        row(TARGET, REV, "https://example.com/built"),
        row("aarch64-nowhere-none", REV, "https://example.com/other"),
    );
    let path = file(dir.path(), "t.toml", &base);
    file(
        dir.path(),
        "t.local.toml",
        &format!(
            "eng_rev = \"{OTHER_REV}\"\n{}",
            row(TARGET, OTHER_REV, "file:///opt/engine")
        ),
    );
    let (header, rows) = with_manifest(&path, |stack| {
        let header = Header::of_keys(&KEYS, &stack);
        let mut walk = StackedBuilt::new(stack, KEYS.built);
        let mut kept: Vec<(String, String, String)> = Vec::new();
        while let Maybe::Is(step) = walk.step() {
            let (part, target, built) = match step {
                Outcome::Ok(found) => found,
                Outcome::Err(refused) => return Err(refused.to_string()),
            };
            let layer = match part {
                Part::Base => "base".to_owned(),
                Part::Layer(name) => name.word().to_owned(),
            };
            let (rev, url) = (
                built.rev().as_str().to_owned(),
                built.url().as_str().to_owned(),
            );
            // the highest layer holding a target gives its row, whole
            kept.retain(|(_, t, _)| t != target.as_str());
            kept.push((layer, target.as_str().to_owned(), format!("{rev} {url}")));
        }
        Ok((header, kept))
    })
    .expect("read");
    assert_eq!(header.pin, Some(Reference::Rev(OTHER_REV.to_owned())));
    assert_eq!(header.url.as_deref(), Some("https://example.com/engine"));
    assert!(
        header.untracked,
        "the pin came from a layer git is not to track"
    );
    assert_eq!(rows, vec![
        (
            "base".to_owned(),
            "aarch64-nowhere-none".to_owned(),
            format!("{REV} https://example.com/other")
        ),
        (
            "local".to_owned(),
            TARGET.to_owned(),
            format!("{OTHER_REV} file:///opt/engine")
        ),
    ]);
}
