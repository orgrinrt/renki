//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! `config set` where the text around the key is not one plain line: the
//! writer edits the key the file holds, where the file holds it, and leaves
//! the rest of the text as it was.

use super::*;

/// `text` as the person's file, then `key` set to `value`, as the file reads after.
fn set_in(text: &str, key: &str, value: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("t.toml");
    std::fs::write(&file, text).unwrap();
    query::set(&T, &file, key, value).unwrap()
}

#[test]
fn a_key_inside_an_inline_table_is_edited_inside_its_braces() {
    assert_eq!(
        set_in("server = { port = 1 }\n", "server.port", "9"),
        "server = { port = 9 }\n"
    );
}

#[test]
fn a_line_inside_a_multi_line_string_is_never_taken_for_the_key() {
    let text = "skip = [\"\"\"\ntheme = \"dark\"\n\"\"\"]\ntheme = \"dark\"\n";
    assert_eq!(
        set_in(text, "theme", "light"),
        "skip = [\"\"\"\ntheme = \"dark\"\n\"\"\"]\ntheme = \"light\"\n"
    );
}

#[test]
fn a_key_holding_a_multi_line_string_has_its_whole_value_replaced() {
    assert_eq!(
        set_in("theme = \"\"\"\ndark\"\"\"\n# after\n", "theme", "light"),
        "theme = \"light\"\n# after\n"
    );
}

// Fails when a refusal of the text `config set` is about to write names any
// file but the one it would write.
#[test]
fn a_set_over_a_file_with_an_unknown_key_names_that_file() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("t.toml");
    std::fs::write(&file, "nope = 1\n").unwrap();
    assert_eq!(
        query::set(&T, &file, "theme", "light"),
        Err(format!(
            "your file {} names \"nope\", which t has no setting called; `t config schema` lists \
             them",
            file.display()
        ))
    );
}
