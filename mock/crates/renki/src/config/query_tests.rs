//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! What `config get` and `config path` print of a file with layers, over files
//! written for the test.

use std::path::PathBuf;

use renki_config::{Bool, Declared, Either, Setting};

use super::*;

const SETTINGS: &[Declared<'static, Toml>] =
    &[Setting::<Bool, Either>::new("loud", "false", "Whether it talks.").row()];

const T: Tool = Tool {
    short: "t",
    config_file: "t.toml",
    pin_keys: crate::pin_keys!("t"),
    engine_crate: "engine",
    cache_namespace: "tns",
    default_url: "u",
    launcher_crate: "t-launcher",
    settings: SETTINGS,
    ..Tool::CONVENTIONS
};

/// A person's directory and a repository, with a file of the tool in neither.
struct Fixture {
    dir: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Fixture {
        let dir = tempfile::tempdir().expect("temporary directory");
        for part in ["home", "repo/more"] {
            std::fs::create_dir_all(dir.path().join(part)).expect("fixture made");
        }
        Fixture {
            dir,
        }
    }

    fn at(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn file(&self, name: &str, text: &str) -> &Self {
        std::fs::write(self.at(name), text).expect("fixture written");
        self
    }

    /// What `config <args>` prints, and what it answers.
    fn asked(&self, args: &[&str]) -> (String, Result<(), String>) {
        let args: Vec<OsString> = ["config"]
            .iter()
            .chain(args)
            .map(|a| OsString::from(*a))
            .collect();
        let (cli, _) = Cli::take_with(Vec::new(), Vec::new()).expect("no arguments");
        let mut out = Vec::new();
        let (user, repo) = (self.at("home/t.toml"), self.at("repo/t.toml"));
        let answer = answer_into(&mut out, &T, &user, Some(&repo), &cli, &args);
        (String::from_utf8(out).expect("lines of text"), answer)
    }

    /// The lines `<source>=<path>` of `config path`, each path under the fixture.
    fn lines(&self, of: &[(&str, &str)]) -> String {
        of.iter()
            .map(|(source, file)| format!("{source}={}\n", self.at(file).display()))
            .collect()
    }
}

// Fails if the source of a value a layer holds is printed without the layer's word, or that of a
// value the base holds with one.
#[test]
fn get_names_the_layer_a_value_came_from_beside_the_source() {
    let f = Fixture::new();
    f.file("repo/t.toml", "loud = true\n");
    assert_eq!(f.asked(&["get", "loud"]).0, "loud=true\nsource=repo\n");
    f.file("repo/t.local.toml", "loud = false\n");
    assert_eq!(
        f.asked(&["get", "loud"]).0,
        "loud=false\nsource=repo:local\n"
    );
    // the person's file the same, once no file of the repository holds the key
    let f = Fixture::new();
    f.file("home/t.toml", "")
        .file("home/t.work.toml", "loud = true\n");
    assert_eq!(f.asked(&["get", "loud"]).0, "loud=true\nsource=user:work\n");
    // and a value no file holds has no layer
    assert_eq!(
        Fixture::new().asked(&["get", "loud"]).0,
        "loud=false\nsource=default\n"
    );
}

// Fails if a layer that is read is left out, stands out of the stack's order or before the
// person's, is named by another word or path than its own, or if one that is not read is listed.
#[test]
fn path_lists_every_layer_read_the_persons_first_and_each_file_lowest_first() {
    let f = Fixture::new();
    f.file("home/t.toml", "")
        .file("home/t.work.toml", "")
        .file(
            "repo/t.toml",
            "[meta.overlays]\ninclude = [\"more/t.team.toml\"]\norder = [\"*\", \"local\"]\n\
             [meta.predicates.never]\nenv = \"RENKI_TEST_NO_VARIABLE_IS_CALLED_THIS\"\n",
        )
        .file("repo/t.defaults.toml", "")
        .file("repo/t.local.toml", "")
        .file("repo/t.off.toml", "meta.when = \"never\"\n")
        .file("repo/more/t.team.toml", "");
    let (said, answer) = f.asked(&["path"]);
    assert_eq!(answer, Ok(()));
    assert_eq!(
        said,
        f.lines(&[
            ("user", "home/t.toml"),
            ("user:work", "home/t.work.toml"),
            ("repo:defaults", "repo/t.defaults.toml"),
            ("repo", "repo/t.toml"),
            ("repo:team", "repo/more/t.team.toml"),
            ("repo:local", "repo/t.local.toml"),
        ])
    );
}

// Fails if a file that is not there loses its line, or the person's its path.
#[test]
fn path_with_no_file_names_where_the_persons_would_be_and_no_repositorys() {
    let f = Fixture::new();
    let user = f.lines(&[("user", "home/t.toml")]);
    assert_eq!(f.asked(&["path"]), (format!("{user}repo=\n"), Ok(())));
}

// Fails if a file that does not read keeps its own path or the other file's lines from the person,
// or if the query answers as though it had listed every layer.
#[test]
fn path_over_a_file_that_does_not_read_prints_what_it_knows_and_refuses() {
    let broken = "loud = \n";
    let f = Fixture::new();
    f.file("home/t.toml", broken)
        .file("home/t.work.toml", "")
        .file("repo/t.toml", "")
        .file("repo/t.local.toml", "");
    let (said, answer) = f.asked(&["path"]);
    assert_eq!(
        said,
        f.lines(&[
            ("user", "home/t.toml"),
            ("repo", "repo/t.toml"),
            ("repo:local", "repo/t.local.toml"),
        ])
    );
    let of_the_persons = |layer: &str| {
        format!(
            "your file {} does not read: {layer}:1: ",
            f.at("home/t.toml").display()
        )
    };
    let refused = answer.expect_err("a file that does not read");
    assert!(refused.starts_with(&of_the_persons("t.toml")), "{refused}");
    assert_eq!(refused.lines().count(), 1, "{refused}");
    // a layer both files have, broken in the person's alone: the sound one's path is printed, and
    // the refusal is of the other
    f.file("home/t.toml", "").file("home/t.local.toml", broken);
    let (said, answer) = f.asked(&["path"]);
    assert_eq!(
        said,
        f.lines(&[
            ("user", "home/t.toml"),
            ("repo", "repo/t.toml"),
            ("repo:local", "repo/t.local.toml"),
        ])
    );
    let refused = answer.expect_err("a layer that does not read");
    assert!(
        refused.starts_with(&of_the_persons("t.local.toml")),
        "{refused}"
    );
    // and broken in both, a line of each
    f.file("repo/t.local.toml", broken);
    let (said, answer) = f.asked(&["path"]);
    assert_eq!(
        said,
        f.lines(&[("user", "home/t.toml"), ("repo", "repo/t.toml")])
    );
    let refused = answer.expect_err("two layers that do not read");
    let lines: Vec<&str> = refused.lines().collect();
    assert_eq!(lines.len(), 2, "{refused}");
    assert!(
        lines[0].starts_with(&of_the_persons("t.local.toml")),
        "{refused}"
    );
    let of_the_repositorys = format!(
        "t: the repository's {} does not read: t.local.toml:1: ",
        f.at("repo/t.toml").display()
    );
    assert!(lines[1].starts_with(&of_the_repositorys), "{refused}");
}

// Fails if a refused `config set` writes the file it was to write.
#[test]
fn a_refused_set_leaves_the_file_as_it_was() {
    let f = Fixture::new();
    let broken = "loud = \n";
    f.file("home/t.toml", broken);
    f.asked(&["set", "loud", "true"])
        .1
        .expect_err("a file that does not read");
    let kept = std::fs::read_to_string(f.at("home/t.toml")).expect("still there");
    assert_eq!(kept, broken);
    // the control: a sound one is written
    f.file("home/t.toml", "");
    assert_eq!(f.asked(&["set", "loud", "true"]).1, Ok(()));
    let written = std::fs::read_to_string(f.at("home/t.toml")).expect("written");
    assert_eq!(written, "loud = true\n");
}
