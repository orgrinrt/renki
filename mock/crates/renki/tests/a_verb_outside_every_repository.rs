//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A real launcher that declares a root to fall back on, the crate's example,
//! started where there is no repository: which engine runs, where, and what it
//! is told.

mod common;

use std::path::PathBuf;
use std::process::{Output, Stdio};

/// A repository `repo` pinning an engine that prints where it is run, with what and whether the root
/// variable is set, and a directory `out` in no repository.
struct World {
    dir:      tempfile::TempDir,
    launcher: PathBuf,
}

impl World {
    fn new() -> World {
        let world = World {
            dir:      tempfile::tempdir().unwrap(),
            launcher: common::example("widget_outside"),
        };
        for made in ["repo", "remote/src", "home", "out", "config"] {
            std::fs::create_dir_all(world.path(made)).unwrap();
        }
        world.write(
            "remote/Cargo.toml",
            "[package]\nname = \"widget-engine\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n[workspace]\n",
        );
        world.write(
            "remote/Cargo.lock",
            "version = 4\n\n[[package]]\nname = \"widget-engine\"\nversion = \"0.0.0\"\n",
        );
        world.write(
            "remote/src/main.rs",
            "fn main() {\n    println!(\"{}\", std::env::current_dir().unwrap().display());\n    \
             println!(\"{}\", std::env::args().skip(1).collect::<Vec<_>>().join(\" \"));\n    \
             println!(\"{:?}\", std::env::var_os(\"WIDGET_ROOT\"));\n}\n",
        );
        world.git("remote", &["init", "-q", "-b", "dev"]);
        world.git("remote", &[
            "add",
            "Cargo.toml",
            "Cargo.lock",
            "src/main.rs",
        ]);
        world.git("remote", &["commit", "-qm", "one"]);
        world.git("repo", &["init", "-q"]);
        let remote = world.path("remote");
        world.write(
            "repo/widget.toml",
            &format!(
                "widget_branch = \"dev\"\nwidget_git = \"file://{}\"\n",
                remote.display()
            ),
        );
        world
    }

    /// The directory's own path, as a process started in it reads it.
    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().canonicalize().unwrap().join(name)
    }

    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.path(name), text).unwrap();
    }

    fn git(&self, at: &str, args: &[&str]) {
        common::git(self.dir.path(), at, args);
    }

    /// Say in the person's file that `repo` is the one outside every repository.
    fn named(&self) {
        let repo = self.path("repo");
        self.write(
            "config/widget.toml",
            &format!("[outside]\nrepo = {:?}\n", repo.to_str().unwrap()),
        );
    }

    fn run(&self, at: &str, args: &[&str], vars: &[(&str, &str)]) -> Output {
        common::clean(self.dir.path(), &self.launcher)
            .args(args)
            .envs(vars.iter().copied())
            .current_dir(self.path(at))
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }

    /// What the engine printed, which has to have run.
    fn ran(&self, at: &str, args: &[&str], vars: &[(&str, &str)]) -> String {
        let out = self.run(at, args, vars);
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    }

    /// Why no engine ran.
    fn refused(&self, at: &str, args: &[&str], vars: &[(&str, &str)]) -> String {
        let out = self.run(at, args, vars);
        assert_eq!(
            (out.status.code(), out.stdout.len()),
            (Some(1), 0),
            "{out:?}"
        );
        String::from_utf8(out.stderr).unwrap()
    }
}

// Fails if a verb of the declaration is refused outside every repository, runs with another engine's
// directory or in another place than the person is in, or finds the root variable set.
#[test]
fn a_verb_of_the_declaration_runs_where_the_person_is_with_the_engine_they_named() {
    let w = World::new();
    w.named();
    let said = |verb: &str| {
        format!(
            "{}\n--dir {} {verb} a b\nNone\n",
            w.path("out").display(),
            w.path("repo").display()
        )
    };
    assert_eq!(w.ran("out", &["search", "a", "b"], &[]), said("search"));
    assert_eq!(w.ran("out", &["read", "a", "b"], &[]), said("read"));
    assert!(
        w.path("repo/widget.lock").is_file(),
        "its lock is the repository's"
    );
}

// Fails if anything else falls back: another verb, a question about this place, a run whose variable
// names another root, or a verb the person has named no repository for.
#[test]
fn everything_else_is_refused_outside_as_it_was() {
    let w = World::new();
    let said = w.refused("out", &["search"], &[]);
    assert!(
        said.contains("outside.repo names no repository to run `search` with"),
        "{said}"
    );
    w.named();
    for args in [&["build"][..], &[], &["--loud", "search"], &["locate"], &["pin"]] {
        let said = w.refused("out", args, &[]);
        assert!(
            said.contains("and WIDGET_ROOT is unset"),
            "{args:?}: {said}"
        );
    }
    let said = w.refused("out", &["search"], &[("WIDGET_ROOT", "/nope/xyzzy")]);
    assert!(said.contains("WIDGET_ROOT is set to /nope/xyzzy"), "{said}");
}

// Fails if the flag or the variable of the setting does not go before the person's file, or an empty
// root variable keeps the verb from falling back.
#[test]
fn the_setting_is_resolved_as_every_setting_is() {
    let w = World::new();
    w.write("config/widget.toml", "[outside]\nrepo = \"/nope\"\n");
    let repo = w.path("repo");
    let repo = repo.to_str().unwrap();
    let from_the_flag = format!("outside.repo={repo}");
    let ran = w.ran("out", &["--cfg", &from_the_flag, "search"], &[]);
    assert!(ran.contains(repo), "{ran}");
    let vars = [("WIDGET_CFG_OUTSIDE_REPO", repo), ("WIDGET_ROOT", "")];
    let ran = w.ran("out", &["search"], &vars);
    assert!(ran.contains(repo), "{ran}");
    let said = w.refused("out", &["search"], &[]);
    assert!(
        said.contains("outside.repo is \"/nope\" from user, and there is no widget.toml in it"),
        "{said}"
    );
}

// Fails if a run that finds a root of its own is taken to the one the person named.
#[test]
fn a_run_inside_a_repository_is_that_repositorys() {
    let w = World::new();
    w.named();
    std::fs::create_dir_all(w.path("other/below")).unwrap();
    w.git("other", &["init", "-q"]);
    std::fs::copy(w.path("repo/widget.toml"), w.path("other/widget.toml")).unwrap();
    let ran = w.ran("other/below", &["search"], &[]);
    let dir = format!("--dir {} search", w.path("other").display());
    assert!(ran.contains(&dir), "{ran}");
}
