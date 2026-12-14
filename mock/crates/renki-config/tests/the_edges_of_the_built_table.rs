//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The table of built files at its edges: a key that is a target's name whole,
//! a key that is no target, a field that is no text, and a table that is no
//! table.
//!
//! Each test names, in a comment, the change of the source that fails it.

mod common;
#[path = "common/doc.rs"]
mod doc;

use common::Toy;
use doc::doc;
use notko::{Maybe, Outcome};
use renki_config::{BadBuilt, BuiltTable, Got, Walk};

const REV: &str = "0123456789abcdef0123456789abcdef01234567";
const SHA: &str = "89abcdef0123456789abcdef0123456789abcdef0123456789abcdef01234567";
const URL: &str = "https://example.com/a";
const DOTTED: &str = "thumbv8m.main-none-eabi";

/// What each step of the table says, one line a step.
fn walked(text: &str) -> Vec<String> {
    let mut table = BuiltTable::<Toy>::new(doc(text), "tool_built");
    let mut out = Vec::new();
    while let Maybe::Is(step) = table.step() {
        out.push(match step {
            Outcome::Ok((target, built)) => format!("{target} {}", built.rev()),
            Outcome::Err(bad) => bad.to_string(),
        });
    }
    out
}

/// The three fields of a row under the key `key`, spelled as given.
fn row_under(key: &str) -> String {
    format!(
        "tool_built.{key}.rev = \"{REV}\"\ntool_built.{key}.url = \"{URL}\"\ntool_built.{key}.sha256 = \"{SHA}\"\n"
    )
}

// Fails when the walk counts the dots of a key to find the segment after the
// table's, so a target with dots in its name is cut at its first dot, and when
// the name is handed on with its quotes.
#[test]
fn a_target_with_dots_is_one_key_read_whole_without_its_quotes() {
    let quoted = format!("\"{DOTTED}\"");
    assert_eq!(walked(&row_under(&quoted)), vec![format!("{DOTTED} {REV}")]);
    // a name that needed no quotes, quoted all the same, is the same name
    assert_eq!(walked(&row_under("\"x86_64-unknown-linux-gnu\"")), vec![
        format!("x86_64-unknown-linux-gnu {REV}")
    ]);
    // the control: a bare name is read as before, and rows of both kinds of key
    // come each in the document's order
    let both = format!(
        "{}{}",
        row_under("x86_64-unknown-linux-gnu"),
        row_under(&quoted)
    );
    assert_eq!(walked(&both), vec![
        format!("x86_64-unknown-linux-gnu {REV}"),
        format!("{DOTTED} {REV}"),
    ]);
}

// Fails when the fields of a target with dots are read in with the fields of
// another, or the second field of the same quoted target starts a row of its
// own.
#[test]
fn the_fields_of_a_quoted_target_interleaved_with_another_are_one_row_each() {
    let quoted = format!("\"{DOTTED}\"");
    let text = format!(
        "tool_built.{quoted}.rev = \"{REV}\"\ntool_built.x86_64-unknown-linux-gnu.rev = \"{REV}\"\n\
         tool_built.{quoted}.url = \"{URL}\"\ntool_built.x86_64-unknown-linux-gnu.url = \"{URL}\"\n\
         tool_built.{quoted}.sha256 = \"{SHA}\"\ntool_built.x86_64-unknown-linux-gnu.sha256 = \"{SHA}\"\n"
    );
    assert_eq!(walked(&text), vec![
        format!("{DOTTED} {REV}"),
        format!("x86_64-unknown-linux-gnu {REV}"),
    ]);
}

// Fails when a key that is no target is named by its spelling in the file, with
// its quotes, or is not refused by the line of `Target`, or when a name with an
// escape, which no borrowed target can hold, is taken.
#[test]
fn a_key_that_is_no_target_is_refused_by_the_name_it_spells() {
    let no_target = "is no target triple: two to four segments of a-z, 0-9, _ and . joined by -";
    assert_eq!(walked(&row_under("\"X 86\"")), vec![format!(
        "X 86: \"X 86\" {no_target}"
    )]);
    assert_eq!(walked(&row_under("\"a.b\"")), vec![format!(
        "a.b: \"a.b\" {no_target}"
    )]);
    // the control: a bare key that is no target is refused by its own name
    assert_eq!(walked(&row_under("X86")), vec![format!(
        "X86: \"X86\" {no_target}"
    )]);
    // a segment that holds an escape is refused as spelled: a target is borrowed
    // from the document, and the text the escape decodes to is not the
    // document's. Through the TOML store a quoted target is decoded and spelled
    // bare, so it is taken; this toy store keeps the spelling, so the refusal
    // of a segment holding an escape is met here
    let escaped = "\"x86_64\\u002dunknown-linux-gnu\"";
    let lines = walked(&row_under(escaped));
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0], format!("{escaped}: {escaped:?} {no_target}"));
}

// Fails when a row's field is taken out of its key by a split alone and not
// named by `dotted::name`, so a quoted field is named with its quotes.
#[test]
fn a_quoted_field_of_no_kind_is_named_without_its_quotes() {
    let target = "x86_64-unknown-linux-gnu";
    let text = format!("{}tool_built.{target}.\"a b\" = \"x\"\n", row_under(target));
    assert_eq!(walked(&text), vec![format!(
        "{target} has a b, which is none of rev, url and sha256"
    )]);
    // a quoted field that names a kind is that kind
    let quoted = format!(
        "tool_built.{target}.\"rev\" = \"{REV}\"\ntool_built.{target}.url = \"{URL}\"\n\
         tool_built.{target}.sha256 = \"{SHA}\"\n"
    );
    assert_eq!(walked(&quoted), vec![format!("{target} {REV}")]);
}

// Fails when a field holding a boolean, an integer, a list or a table is taken
// as text, is named by another word than its own, or is refused by another
// kind's line than its field's.
#[test]
fn a_field_that_is_no_text_is_refused_by_its_kinds_line_over_what_it_holds() {
    let target = "x86_64-unknown-linux-gnu";
    let rest = |field: &str, value: &str| {
        let ok = [("rev", REV), ("url", URL), ("sha256", SHA)];
        let mut text = String::new();
        for (name, good) in ok {
            if name == field {
                text.push_str(&format!("tool_built.{target}.{name} = {value}\n"));
            } else {
                text.push_str(&format!("tool_built.{target}.{name} = \"{good}\"\n"));
            }
        }
        text
    };
    let wrong = |field: &str, held: &str| {
        match field {
            "rev" => {
                format!("{target}.rev: \"{held}\" is no full commit: 40 or 64 lowercase hex digits")
            },
            "url" => {
                format!(
                    "{target}.url: \"{held}\" is neither an https address nor a file:/// one: it holds a space or a \
                 control character"
                )
            },
            _ => format!("{target}.sha256: \"{held}\" is no sha256: 64 lowercase hex digits"),
        }
    };
    for field in ["rev", "url", "sha256"] {
        for (value, held) in [("true", "a boolean"), ("3", "an integer"), ("[\"a\"]", "a list")] {
            assert_eq!(
                walked(&rest(field, value)),
                vec![wrong(field, held)],
                "{field} = {value}"
            );
        }
        // a table under the field
        let mut text = rest(field, "\"x\"");
        text = text.replace(
            &format!("tool_built.{target}.{field} = \"x\"\n"),
            &format!("tool_built.{target}.{field}.x = \"y\"\n"),
        );
        assert_eq!(
            walked(&text),
            vec![wrong(field, "a table")],
            "{field} table"
        );
    }
}

// Fails when a `<prefix>_built` holding text, an integer, a boolean or a list
// is passed over as no table, is refused after the first step, or is refused
// by another line than the table's.
#[test]
fn a_built_key_that_holds_no_table_is_refused_at_the_first_step() {
    for (text, held) in [
        ("tool_built = \"x\"\n", "\"x\""),
        ("tool_built = 3\n", "an integer"),
        ("tool_built = true\n", "a boolean"),
        ("tool_built = [\"a\"]\n", "a list"),
    ] {
        assert_eq!(
            walked(text),
            vec![format!("holds {held}, where the built files are a table keyed by target")],
            "{text}"
        );
    }
    // the refusal is the table's, carrying what the key holds
    let mut table = BuiltTable::<Toy>::new(doc("tool_built = 3\n"), "tool_built");
    let Maybe::Is(Outcome::Err(bad)) = table.step() else {
        panic!("a built key holding an integer was not refused at the first step");
    };
    assert!(matches!(bad, BadBuilt::Table(Got::Int)), "{bad:?}");
    // and it ends the walk
    assert!(matches!(table.step(), Maybe::Isnt));
    // the controls: a key that holds a table of rows, and no key at all, are not
    // refused
    assert_eq!(walked(&row_under("x86_64-unknown-linux-gnu")).len(), 1);
    assert!(walked("other = 1\n").is_empty());
    assert!(walked("tool_built_other = 3\n").is_empty());
}
