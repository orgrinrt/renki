//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A manifest read into a type of the test's own: what the merge leaves is
//! what the type is handed, and nothing else.

mod common;

use common::{Read, manifest, read};
use serde::Deserialize;

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Plain<'a> {
    name: &'a str,
    port: i64,
}

#[test]
fn a_value_a_layer_sets_overrides_the_base() {
    // Mutation: the base answers, or the layer's whole table stands in.
    let base = manifest("override", &[
        ("app.toml", "name = \"a\"\nport = 1\n"),
        ("app.local.toml", "port = 2\n"),
    ]);
    let Read::Ok(got) = read::<Plain<'_>>(&base) else {
        panic!("the manifest reads");
    };
    assert_eq!(got, Plain {
        name: "a",
        port: 2,
    });
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Hooked<'a> {
    #[serde(borrow)]
    hooks: Hooks<'a>,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Hooks<'a> {
    pre:  &'a str,
    post: &'a str,
}

#[test]
fn a_table_holds_what_every_layer_holding_it_holds() {
    // Mutation: the highest layer's table stands for the whole.
    let base = manifest("table", &[
        ("app.toml", "[hooks]\npre = \"x\"\n"),
        ("app.local.toml", "[hooks]\npost = \"y\"\n"),
    ]);
    let Read::Ok(got) = read::<Hooked<'_>>(&base) else {
        panic!("the manifest reads");
    };
    assert_eq!(got.hooks, Hooks {
        pre:  "x",
        post: "y",
    });
}

#[test]
fn an_inline_table_is_a_table() {
    // Mutation: an inline table is handed as a value no map reads.
    let base = manifest("inline", &[
        ("app.toml", "hooks = { pre = \"x\" }\n"),
        ("app.local.toml", "hooks = { post = \"y\" }\n"),
    ]);
    let Read::Ok(got) = read::<Hooked<'_>>(&base) else {
        panic!("the manifest reads");
    };
    assert_eq!(got.hooks, Hooks {
        pre:  "x",
        post: "y",
    });
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Tagged<'a> {
    #[serde(borrow)]
    tags: Vec<&'a str>,
}

#[test]
fn a_list_appends_lowest_layer_first() {
    // Mutation: the higher layer's list replaces the lower's, or the order turns.
    let base = manifest("append", &[
        ("app.toml", "tags = [\"a\", \"b\"]\n"),
        ("app.local.toml", "tags = [\"c\"]\n"),
    ]);
    let Read::Ok(got) = read::<Tagged<'_>>(&base) else {
        panic!("the manifest reads");
    };
    assert_eq!(got.tags, ["a", "b", "c"]);
}

#[test]
fn a_replace_and_an_unset_are_followed() {
    // Mutation: the deserializer reads the layers past the merge.
    let base = manifest("replace", &[
        ("app.toml", "tags = [\"a\"]\nname = \"n\"\nport = 1\n"),
        (
            "app.local.toml",
            "meta.replace = [\"tags\"]\ntags = [\"b\"]\n",
        ),
        ("app.zz.toml", "meta.unset = [\"name\"]\n"),
    ]);
    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Both<'a> {
        #[serde(borrow)]
        tags: Vec<&'a str>,
        name: Option<&'a str>,
        port: i64,
    }
    let Read::Ok(got) = read::<Both<'_>>(&base) else {
        panic!("the manifest reads");
    };
    assert_eq!(got.tags, ["b"]);
    assert_eq!(got.name, None);
    assert_eq!(got.port, 1);
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Jobs<'a> {
    #[serde(borrow)]
    job: Vec<Job<'a>>,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Job<'a> {
    name: &'a str,
}

#[test]
fn an_array_of_tables_is_indexed_across_the_layers() {
    // Mutation: the elements of one layer only, or merged into one table.
    let base = manifest("tables", &[
        (
            "app.toml",
            "[[job]]\nname = \"a\"\n\n[[job]]\nname = \"b\"\n",
        ),
        ("app.local.toml", "[[job]]\nname = \"c\"\n"),
    ]);
    let Read::Ok(got) = read::<Jobs<'_>>(&base) else {
        panic!("the manifest reads");
    };
    let names: Vec<&str> = got.job.iter().map(|j| j.name).collect();
    assert_eq!(names, ["a", "b", "c"]);
}

#[test]
fn a_string_borrows_the_room_with_an_escape_and_without() {
    // Mutation: an escaped string is handed as its source, or copied.
    let base = manifest("strings", &[("app.toml", "name = \"plain\"\nport = 1\n")]);
    let Read::Ok(got) = read::<Plain<'_>>(&base) else {
        panic!("the manifest reads");
    };
    assert_eq!(got.name, "plain");
    let base = manifest("escaped", &[(
        "app.toml",
        "name = \"a\\tb\\u00e9\"\nport = 1\n",
    )]);
    let Read::Ok(got) = read::<Plain<'_>>(&base) else {
        panic!("the manifest reads");
    };
    assert_eq!(got.name, "a\tb\u{e9}");
}

#[test]
fn a_float_and_a_date_time_are_handed_as_serde_has_them() {
    // Mutation: a float is its text, or a date-time is refused.
    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Timed<'a> {
        ratio: f64,
        at:    &'a str,
    }
    let base = manifest("timed", &[(
        "app.toml",
        "ratio = 0.5\nat = 1979-05-27T07:32:00.25Z\n",
    )]);
    let Read::Ok(got) = read::<Timed<'_>>(&base) else {
        panic!("the manifest reads");
    };
    assert_eq!(got.ratio, 0.5);
    assert_eq!(got.at, "1979-05-27T07:32:00.25Z");
}

#[test]
fn an_option_left_absent_is_none_and_one_present_is_some() {
    // Mutation: a present key is handed as None, or an absent one refused.
    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Maybe<'a> {
        name: Option<&'a str>,
        port: Option<i64>,
    }
    let base = manifest("option", &[("app.toml", "port = 3\n")]);
    let Read::Ok(got) = read::<Maybe<'_>>(&base) else {
        panic!("the manifest reads");
    };
    assert_eq!(got.name, None);
    assert_eq!(got.port, Some(3));
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Shell<'a> {
    Sh,
    Run(&'a str),
    Env {
        name: &'a str,
    },
}

#[test]
fn an_enum_is_a_string_or_a_table_of_one_name() {
    // Mutation: a unit variant wants a table, or a table variant a string.
    #[derive(Debug, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Shells<'a> {
        #[serde(borrow)]
        a: Shell<'a>,
        #[serde(borrow)]
        b: Shell<'a>,
        #[serde(borrow)]
        c: Shell<'a>,
    }
    let base = manifest("enum", &[(
        "app.toml",
        "a = \"sh\"\nb = { run = \"make\" }\n\n[c.env]\nname = \"HOME\"\n",
    )]);
    let Read::Ok(got) = read::<Shells<'_>>(&base) else {
        panic!("the manifest reads");
    };
    assert_eq!(got.a, Shell::Sh);
    assert_eq!(got.b, Shell::Run("make"));
    assert_eq!(got.c, Shell::Env {
        name: "HOME",
    });
}

#[test]
fn meta_is_never_handed_to_the_type() {
    // Mutation: the root's map holds `meta`, which the type does not know.
    let base = manifest("meta", &[
        (
            "app.toml",
            "name = \"a\"\nport = 1\n\n[meta]\nreplace = []\n",
        ),
        ("app.local.toml", "meta.replace = [\"port\"]\nport = 2\n"),
    ]);
    let got = read::<Plain<'_>>(&base);
    assert!(
        matches!(
            got,
            Read::Ok(Plain {
                port: 2,
                ..
            })
        ),
        "{got:?}"
    );
}
