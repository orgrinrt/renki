//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! Which file a refusal names, over a person's file and a repository's of one
//! name in two directories.

use std::path::{Path, PathBuf};

use renki_config::{Bool, Declared, Either, Setting};

use super::*;
use crate::run_files::{PinFiles, RunFiles};
use crate::tool::Tool;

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

/// A text no reader takes.
const BROKEN: &str = "loud = \n";

/// The person's `t.toml` and the repository's, both sound, in two directories.
struct Two {
    dir: tempfile::TempDir,
}

impl Two {
    fn new() -> Two {
        let dir = tempfile::tempdir().expect("temporary directory");
        let two = Two {
            dir,
        };
        for side in ["home", "repo"] {
            std::fs::create_dir(two.dir.path().join(side)).expect("fixture made");
            two.file(side, "t.toml", "");
        }
        two
    }

    fn at(&self, side: &str, name: &str) -> PathBuf {
        self.dir.path().join(side).join(name)
    }

    fn file(&self, side: &str, name: &str, text: &str) {
        std::fs::write(self.at(side, name), text).expect("fixture written");
    }

    /// What a run reading both files says, the flags `flags` given.
    fn run(&self, flags: &[&str]) -> Result<(), String> {
        let (cli, user, repo) = self.asked(flags);
        RunFiles::read(&T, &cli, &user, Some(&repo)).map(|_| ())
    }

    /// What the settings alone say, as a tool's own command and `config get` ask them.
    fn settings(&self, flags: &[&str]) -> Result<(), String> {
        let (cli, user, repo) = self.asked(flags);
        resolve_files(&T, &cli, &user, Some(&repo)).map(|_| ())
    }

    fn asked(&self, flags: &[&str]) -> (Cli, PathBuf, PathBuf) {
        let flags = flags.iter().map(OsString::from).collect();
        let (cli, _) = Cli::take_with(Vec::new(), flags).expect("flags that read");
        (cli, self.at("home", "t.toml"), self.at("repo", "t.toml"))
    }
}

/// Whose file a side's is, as a refusal says it.
fn whose(side: &str) -> &'static str {
    if side == "home" { "your file" } else { "the repository's" }
}

fn starts(refused: Result<(), String>, with: &str) {
    let refused = refused.expect_err(with);
    assert!(
        refused.starts_with(with),
        "{refused:?} is not said as {with:?}"
    );
}

// Fails if a run or the settings alone refuse a file that does not read with the read's line and no
// path, with the other file's path, or without the name of the layer that is broken.
#[test]
fn a_file_that_does_not_read_is_said_with_whose_it_is_and_its_whole_path() {
    for side in ["home", "repo"] {
        for broken in ["t.toml", "t.work.toml"] {
            let two = Two::new();
            two.file(side, broken, BROKEN);
            let line = format!(
                "{} {} does not read: {broken}:1: ",
                whose(side),
                two.at(side, "t.toml").display()
            );
            starts(two.run(&[]), &line);
            starts(two.settings(&[]), &line);
        }
    }
    // the control: both sound
    assert_eq!(Two::new().run(&[]), Ok(()));
}

// Fails if a `pin` query says a file that does not read another way than a run, whether the base is
// broken or a layer of it.
#[test]
fn the_pin_queries_say_a_file_that_does_not_read_as_a_run_does() {
    for broken in ["t.toml", "t.work.toml"] {
        let two = Two::new();
        two.file("repo", broken, BROKEN);
        let run = two.run(&[]).expect_err("a file that does not read");
        let (root, config) = (two.dir.path().join("repo"), two.at("repo", "t.toml"));
        let files = PinFiles::read(&T, &config);
        let (located, workdir) = files.located(&T, &root, Some((config, root.clone())));
        let asked = crate::pin_source::resolve_pin(&T, located.as_ref(), &root, &workdir, &files);
        assert_eq!(asked.expect_err("the same file"), run, "{broken}");
        assert_eq!(files.built.expect_err("the same file"), run, "{broken}");
    }
}

// Fails if a layer reached through an include is said by its name alone, beside the base, for a key
// or a value it holds.
#[test]
fn a_layer_in_another_directory_is_said_by_its_own_path() {
    for (text, said) in [
        ("nope = 1\n", " names \"nope\""),
        ("loud = \"very\"\n", ": setting loud from repo:team: "),
    ] {
        let two = Two::new();
        two.file(
            "repo",
            "t.toml",
            "[meta.overlays]\ninclude = [\"more/t.team.toml\"]\n",
        );
        std::fs::create_dir(two.at("repo", "more")).expect("fixture made");
        two.file("repo", "more/t.team.toml", text);
        let line = format!(
            "the repository's {}{said}",
            two.at("repo", "more/t.team.toml").display()
        );
        starts(two.run(&[]), &line);
    }
}

// Fails if a value its kind refuses is said without the path of the layer holding it, by the base's
// path where a layer holds it, or with a file where a flag gave it.
#[test]
fn a_refused_value_is_said_with_the_whole_path_of_the_layer_holding_it() {
    for (side, source) in [("home", "user"), ("repo", "repo")] {
        for (layer, of) in [("t.toml", ""), ("t.work.toml", ":work")] {
            let two = Two::new();
            two.file(side, layer, "loud = \"very\"\n");
            let line = format!(
                "{} {}: setting loud from {source}{of}: ",
                whose(side),
                two.at(side, layer).display()
            );
            starts(two.run(&[]), &line);
            starts(two.settings(&[]), &line);
        }
    }
    starts(
        Two::new().run(&["--cfg", "loud=very"]),
        "setting loud from flag: ",
    );
}

// Fails if `config set` over a file that is not text, does not parse, or does not merge says it
// without that file's path.
#[test]
fn set_over_a_file_that_does_not_read_says_that_files_path() {
    for text in [BROKEN.as_bytes(), b"meta.unset = [\"loud\"]\n", b"loud = \"\xff\"\n"] {
        let two = Two::new();
        let user = two.at("home", "t.toml");
        std::fs::write(&user, text).expect("fixture written");
        starts(
            query::set(&T, &user, "loud", "true").map(|_| ()),
            &format!("your file {} does not read: ", user.display()),
        );
    }
}

// Fails if a path a caller of `with_manifest` gave is said to be the person's or the repository's.
#[test]
fn a_callers_own_file_is_refused_with_the_reads_line_alone() {
    let two = Two::new();
    two.file("repo", "t.toml", BROKEN);
    let path: &Path = &two.at("repo", "t.toml");
    starts(crate::with_manifest(path, |_| Ok(())), "t.toml:1: ");
}
