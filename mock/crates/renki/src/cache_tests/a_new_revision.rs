//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A revision installed from git over a build directory an earlier revision compiled in runs
//! its own sources, not the earlier one's units.
//!
//! These run real `cargo install --git` of a fixture repository on the local disk: two path
//! packages, `engine` printing `word::WORD`, and only `word` changing between revisions, so a
//! stale unit of either package shows in what the binary prints. `engine --version` prints the
//! `RENKI_REVISION` it was compiled with, or `none`.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::extension::{Cargo, CargoPlan};

fn git(repo: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.email=t@t", "-c", "user.name=t", "-c", "core.hooksPath=/dev/null"])
        .args(args)
        .current_dir(repo)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// Commit `word` as the word of the fixture repository and answer the revision.
fn commit_word(repo: &Path, word: &str) -> String {
    std::fs::write(
        repo.join("word/src/lib.rs"),
        format!("pub const WORD: &str = \"{word}\";\n"),
    )
    .unwrap();
    git(repo, &["add", "Cargo.toml", "Cargo.lock", "engine", "word"]);
    git(repo, &["commit", "-q", "-m", word]);
    git(repo, &["rev-parse", "HEAD"])
}

/// A repository of the two packages, its lockfile committed for `--locked`.
fn fixture_repo(at: &Path) -> PathBuf {
    let repo = at.join("origin");
    std::fs::create_dir_all(repo.join("engine/src")).unwrap();
    std::fs::create_dir_all(repo.join("word/src")).unwrap();
    std::fs::write(
        repo.join("Cargo.toml"),
        "[workspace]\nmembers = [\"engine\", \"word\"]\nresolver = \"2\"\n",
    )
    .unwrap();
    std::fs::write(
        repo.join("engine/Cargo.toml"),
        "[package]\nname = \"engine\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n\
         [dependencies]\nword = { path = \"../word\" }\n",
    )
    .unwrap();
    std::fs::write(
        repo.join("engine/src/main.rs"),
        "fn main() {\n    if std::env::args().nth(1).as_deref() == Some(\"--version\") {\n        \
         println!(\"{}\", option_env!(\"RENKI_REVISION\").unwrap_or(\"none\"));\n    } else {\n        \
         println!(\"{}\", word::WORD);\n    }\n}\n",
    )
    .unwrap();
    std::fs::write(
        repo.join("word/Cargo.toml"),
        "[package]\nname = \"word\"\nversion = \"0.0.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    std::fs::write(
        repo.join("Cargo.lock"),
        "version = 4\n\n[[package]]\nname = \"engine\"\nversion = \"0.0.0\"\n\
         dependencies = [\n \"word\",\n]\n\n[[package]]\nname = \"word\"\nversion = \"0.0.0\"\n",
    )
    .unwrap();
    git(&repo, &["init", "-q"]);
    repo
}

/// Install `rev` of `repo` into its own key over the shared `build`, with a cargo home of the
/// test's own, and answer what the installed engine prints.
fn install(tmp: &Path, repo: &Path, rev: &str, build: &Path) -> String {
    install_with(tmp, repo, rev, build, Layout::Default).unwrap()
}

/// Which build directory layout the install's cargo is asked for.
#[derive(Clone, Copy)]
enum Layout {
    /// Whatever the default toolchain's cargo uses.
    Default,
    /// The layout cargo 1.100 uses by default, `release/build/<name>/<hash>/fingerprint`, asked
    /// of an older cargo through its unstable `build-dir-new-layout` switch. A cargo that has the
    /// layout by default leaves it as it is.
    New,
    /// The newer layout, and a `cargo` whose `clean` does nothing, so the forgetting reaches no
    /// unit.
    NewWithoutClean,
}

/// A `cargo` that runs every subcommand but `clean`, which it answers with success and nothing
/// done: a cargo whose units the forgetting does not reach.
fn cargo_without_clean(tmp: &Path) -> PathBuf {
    let script = tmp.join("cargo-without-clean");
    std::fs::write(
        &script,
        "#!/bin/sh\nif [ \"$1\" = clean ]; then exit 0; fi\nexec cargo \"$@\"\n",
    )
    .unwrap();
    let mut perms = std::fs::metadata(&script).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
    std::fs::set_permissions(&script, perms).unwrap();
    script
}

/// [`install`] with the layout asked for, answering the build's error rather than panicking on it.
fn install_with(
    tmp: &Path,
    repo: &Path,
    rev: &str,
    build: &Path,
    layout: Layout,
) -> Result<String, String> {
    let into = tmp.join("cache/builds").join(&rev[.. 12]);
    let plan = CargoPlan {
        attempts:   vec![vec![
            "--git".into(),
            format!("file://{}", repo.display()),
            "--rev".into(),
            rev.into(),
            "engine".into(),
        ]],
        bin:        "engine".into(),
        crate_name: "engine".into(),
        target_dir: into.join("target"),
        build_dir:  Some(build.to_path_buf()),
        dir:        Some(tmp.to_path_buf()),
    };
    let home = tmp.join("home");
    let program = match layout {
        Layout::NewWithoutClean => cargo_without_clean(tmp),
        Layout::Default | Layout::New => PathBuf::from("cargo"),
    };
    Cargo::build_with(
        &plan,
        &into,
        || {
            let mut cmd = Command::new(&program);
            cmd.env("CARGO_HOME", &home);
            if !matches!(layout, Layout::Default) {
                cmd.env("RUSTC_BOOTSTRAP", "1")
                    .env("CARGO_UNSTABLE_BUILD_DIR_NEW_LAYOUT", "true");
            }
            cmd
        },
        |_| None,
    )
    .map_err(crate::retry::BuildError::into_message)?;
    let out = Command::new(into.join("bin/engine")).output().unwrap();
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// Whether `build` is laid out the way cargo 1.100 lays it out: the engine's unit under
/// `release/build/engine/<hash>/fingerprint` and no `release/.fingerprint` anywhere.
fn has_the_newer_layout(build: &Path) -> bool {
    let units = build.join("release/build/engine");
    let fingerprinted = std::fs::read_dir(&units)
        .into_iter()
        .flatten()
        .flatten()
        .any(|unit| unit.path().join("fingerprint").is_dir());
    fingerprinted && !build.join("release/.fingerprint").exists()
}

#[test]
fn a_moved_pin_over_the_newer_cargo_layout_runs_its_own_sources() {
    // Mutation: a forgetting that removes `release/.fingerprint/<name>-<hash>` only, as 15b1dd2
    // did, prints "one" for the second revision.
    let tmp = tempfile::tempdir().unwrap();
    let repo = fixture_repo(tmp.path());
    let one = commit_word(&repo, "one");
    let two = commit_word(&repo, "two");
    let build = tmp.path().join("shared");

    assert_eq!(
        install_with(tmp.path(), &repo, &one, &build, Layout::New).unwrap(),
        "one"
    );
    assert!(
        has_the_newer_layout(&build),
        "this cargo did not lay the build directory out the newer way, so the test shows nothing \
         about it: {}",
        build.display()
    );
    assert_eq!(
        install_with(tmp.path(), &repo, &two, &build, Layout::New).unwrap(),
        "two",
        "the second revision ran the first one's units out of the newer layout"
    );
}

#[test]
fn a_forgetting_that_reaches_no_unit_refuses_the_build_and_leaves_no_binary() {
    // Mutation: without the check after the second run, the build succeeds and the second key
    // holds a binary printing "one".
    let tmp = tempfile::tempdir().unwrap();
    let repo = fixture_repo(tmp.path());
    let one = commit_word(&repo, "one");
    let two = commit_word(&repo, "two");
    let build = tmp.path().join("shared");

    assert_eq!(
        install_with(tmp.path(), &repo, &one, &build, Layout::NewWithoutClean).unwrap(),
        "one"
    );
    let refused = install_with(tmp.path(), &repo, &two, &build, Layout::NewWithoutClean)
        .expect_err("a build whose path units stayed another revision's was reported built");
    assert!(
        refused.contains("engine") && refused.contains("word") && refused.contains("shared"),
        "the refusal names neither the packages nor the build directory: {refused}"
    );
    let bin = tmp
        .path()
        .join("cache/builds")
        .join(&two[.. 12])
        .join("bin/engine");
    assert!(
        !bin.exists(),
        "the stale binary stayed in the key: {}",
        bin.display()
    );
}

#[test]
fn a_new_revision_over_a_shared_build_dir_runs_its_own_sources() {
    // Mutation: an install that takes the fresh path units as they come prints "one" twice.
    let tmp = tempfile::tempdir().unwrap();
    let repo = fixture_repo(tmp.path());
    let one = commit_word(&repo, "one");
    let two = commit_word(&repo, "two");
    let build = tmp.path().join("shared");

    assert_eq!(install(tmp.path(), &repo, &one, &build), "one");
    assert_eq!(
        install(tmp.path(), &repo, &two, &build),
        "two",
        "the second revision ran the first one's units out of the shared build directory"
    );
}

#[test]
fn going_back_to_an_earlier_revision_runs_that_revisions_sources() {
    // Mutation: an install that takes the fresh path units as they come prints "two" twice.
    let tmp = tempfile::tempdir().unwrap();
    let repo = fixture_repo(tmp.path());
    let one = commit_word(&repo, "one");
    let two = commit_word(&repo, "two");
    let build = tmp.path().join("shared");

    assert_eq!(install(tmp.path(), &repo, &two, &build), "two");
    assert_eq!(install(tmp.path(), &repo, &one, &build), "one");
}

/// What `engine --version` of the install at `into` prints.
fn version_of(into: &Path) -> String {
    let out = Command::new(into.join("bin/engine"))
        .arg("--version")
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

#[test]
fn each_install_hands_its_backend_the_revision_its_attempt_names() {
    // Mutation: without `RENKI_REVISION` set from the attempt, both print "none".
    let tmp = tempfile::tempdir().unwrap();
    let repo = fixture_repo(tmp.path());
    let one = commit_word(&repo, "one");
    let two = commit_word(&repo, "two");
    let build = tmp.path().join("shared");
    let key = |rev: &str| tmp.path().join("cache/builds").join(&rev[.. 12]);

    assert_eq!(install(tmp.path(), &repo, &one, &build), "one");
    assert_eq!(version_of(&key(&one)), one);
    assert_eq!(install(tmp.path(), &repo, &two, &build), "two");
    assert_eq!(version_of(&key(&two)), two);
}

#[test]
fn a_path_build_is_not_labelled_by_an_inherited_revision() {
    // Mutation: an attempt naming no revision that leaves the variable alone prints "inherited".
    let tmp = tempfile::tempdir().unwrap();
    let repo = fixture_repo(tmp.path());
    commit_word(&repo, "one");
    let into = tmp.path().join("cache/builds/local");
    let plan = CargoPlan {
        attempts:   vec![vec!["--path".into(), repo.join("engine").display().to_string()]],
        bin:        "engine".into(),
        crate_name: "engine".into(),
        target_dir: into.join("target"),
        build_dir:  Some(tmp.path().join("shared")),
        dir:        Some(tmp.path().to_path_buf()),
    };
    let home = tmp.path().join("home");
    Cargo::build_with(
        &plan,
        &into,
        || {
            let mut cmd = Command::new("cargo");
            cmd.env("CARGO_HOME", &home)
                .env("RENKI_REVISION", "inherited");
            cmd
        },
        |_| None,
    )
    .unwrap();
    assert_eq!(version_of(&into), "none");
}

#[test]
fn the_revision_an_attempt_names_is_read_from_each_selector() {
    // Mutation: dropping any one selector from `named_revision` fails its row.
    let attempt = |a: &[&str]| a.iter().map(|s| (*s).to_owned()).collect::<Vec<String>>();
    let rows: [(&[&str], Option<&str>); 6] = [
        (&["--git", "u", "--rev", "abc123", "engine"], Some("abc123")),
        (&["--git", "u", "--tag", "v0.1.0", "engine"], Some("v0.1.0")),
        (&["--git", "u", "--branch", "dev", "engine"], Some("dev")),
        (&["engine", "--version", "0.2.0"], Some("0.2.0")),
        (&["--path", "/src/engine"], None),
        (&["--git", "u", "--rev"], None),
    ];
    for (args, want) in rows {
        assert_eq!(
            crate::extension::named_revision(&attempt(args)),
            want,
            "{args:?}"
        );
    }
}

#[test]
fn the_path_units_of_an_install_are_read_by_name_directory_and_freshness() {
    // Mutation: reading the name or the directory from the wrong side of `#`, or taking a
    // registry package as a path one, fails the comparison.
    use crate::extension::PathUnit;
    let messages = concat!(
        r#"{"reason":"compiler-artifact","package_id":"path+file:///h/git/checkouts/r-1/abc/word#0.0.0","fresh":true}"#,
        "\n",
        r#"{"reason":"compiler-artifact","package_id":"path+file:///h/git/checkouts/r-1/abc/crates/x#homma-api@0.0.1","fresh":false}"#,
        "\n",
        r#"{"reason":"compiler-artifact","package_id":"registry+https://github.com/rust-lang/crates.io-index#serde@1.0.0","fresh":true}"#,
        "\n",
        r#"{"reason":"build-script-executed","package_id":"path+file:///h/git/checkouts/r-1/abc/y#y@0.0.1"}"#,
        "\n",
        r#"{"reason":"build-finished","success":true}"#,
    );
    assert_eq!(crate::extension::path_units(messages), vec![
        PathUnit {
            name:  "word".to_owned(),
            dir:   PathBuf::from("/h/git/checkouts/r-1/abc/word"),
            fresh: true,
        },
        PathUnit {
            name:  "homma-api".to_owned(),
            dir:   PathBuf::from("/h/git/checkouts/r-1/abc/crates/x"),
            fresh: false,
        },
    ]);
}
