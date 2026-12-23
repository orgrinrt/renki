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
//!
//! Every install runs under the toolchain this repository pins, named in a `rust-toolchain.toml`
//! written where the install runs, so the older layout is the one tested whatever the machine's
//! default is, and the newer one is asked of the same cargo through its unstable switch. A
//! machine without that toolchain fails each test naming it.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::extension::{Cargo, CargoPlan};
use crate::retry::BuildError;

/// The toolchain file this repository pins.
const PINNED: &str = include_str!("../../../../../rust-toolchain.toml");

/// The channel of [`PINNED`].
pub(super) fn pinned_channel() -> &'static str {
    PINNED
        .lines()
        .find_map(|l| l.trim().strip_prefix("channel = "))
        .map(|c| c.trim_matches('"'))
        .expect("the repository's rust-toolchain.toml names no channel")
}

/// Name the pinned toolchain in `dir`, so a cargo started there runs it, after checking it is
/// installed: a missing toolchain fails the test naming it rather than letting rustup fetch it
/// or another one answer.
pub(super) fn name_toolchain(dir: &Path) {
    let channel = pinned_channel();
    let list = Command::new("rustup")
        .args(["toolchain", "list"])
        .output()
        .expect("rustup is not on PATH, and these tests pick their toolchain through it");
    let list = String::from_utf8_lossy(&list.stdout);
    assert!(
        list.lines().any(|l| l.starts_with(channel)),
        "the toolchain {channel} this repository pins is not installed, and these tests run \
         under it: `rustup toolchain install {channel}`"
    );
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(
        dir.join("rust-toolchain.toml"),
        format!("[toolchain]\nchannel = \"{channel}\"\n"),
    )
    .unwrap();
}

pub(super) fn git(repo: &Path, args: &[&str]) -> String {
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
pub(super) fn commit_word(repo: &Path, word: &str) -> String {
    std::fs::write(
        repo.join("word/src/lib.rs"),
        format!("pub const WORD: &str = \"{word}\";\n"),
    )
    .unwrap();
    git(repo, &["add", "-A", "."]);
    git(repo, &["commit", "-q", "-m", word]);
    git(repo, &["rev-parse", "HEAD"])
}

/// What `engine` runs: the word, or with `--version` the revision it was built for.
pub(super) const ENGINE_MAIN: &str = "fn main() {\n    if std::env::args().nth(1).as_deref() == \
                                      Some(\"--version\") {\n        println!(\"{}\", \
                                      option_env!(\"RENKI_REVISION\").unwrap_or(\"none\"));\n    \
                                      } else {\n        println!(\"{}\", word::WORD);\n    }\n}\n";

/// The lockfile of `engine` on `word`.
pub(super) const LOCK: &str = "version = 4\n\n[[package]]\nname = \"engine\"\nversion = \
                               \"0.0.0\"\ndependencies = [\n \"word\",\n]\n\n[[package]]\nname = \
                               \"word\"\nversion = \"0.0.0\"\n";

pub(super) fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// A repository of the two packages in a `[workspace]`, its lockfile committed for `--locked`.
pub(super) fn fixture_repo(at: &Path) -> PathBuf {
    let repo = unlocked_repo(at);
    write(&repo.join("Cargo.lock"), LOCK);
    repo
}

/// [`fixture_repo`] with no `Cargo.lock`.
pub(super) fn unlocked_repo(at: &Path) -> PathBuf {
    let repo = at.join("origin");
    write(
        &repo.join("Cargo.toml"),
        "[workspace]\nmembers = [\"engine\", \"word\"]\nresolver = \"2\"\n",
    );
    write(
        &repo.join("engine/Cargo.toml"),
        "[package]\nname = \"engine\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n\
         [dependencies]\nword = { path = \"../word\" }\n",
    );
    write(&repo.join("engine/src/main.rs"), ENGINE_MAIN);
    write(
        &repo.join("word/Cargo.toml"),
        "[package]\nname = \"word\"\nversion = \"0.0.0\"\nedition = \"2021\"\n",
    );
    write(&repo.join("word/src/lib.rs"), "");
    git(&repo, &["init", "-q"]);
    repo
}

/// Install `rev` of `repo` into its own key over the shared `build`, with a cargo home of the
/// test's own, and answer what the installed engine prints.
pub(super) fn install(tmp: &Path, repo: &Path, rev: &str, build: &Path) -> String {
    install_with(tmp, repo, rev, build, Layout::Older, StandIn::None).unwrap()
}

/// Which build directory layout the install's cargo is asked for.
#[derive(Clone, Copy)]
pub(super) enum Layout {
    /// The pinned toolchain's own, `release/.fingerprint/<name>-<hash>`.
    Older,
    /// The layout cargo 1.100 uses by default, `release/build/<name>/<hash>/fingerprint`, asked
    /// of the pinned cargo through its unstable `build-dir-new-layout` switch.
    Newer,
}

/// What stands between the install and cargo.
#[derive(Clone, Copy)]
pub(super) enum StandIn {
    /// cargo itself.
    None,
    /// A `cargo` whose `clean` succeeds and does nothing, so the forgetting reaches no unit.
    CleanDoesNothing,
    /// A `cargo` whose `clean` fails with `clean refused on purpose`.
    CleanFails,
    /// A `cargo` that only logs, every subcommand run as cargo runs it.
    Logged,
    /// A `cargo` whose `clean` first writes every engine in place then to [`in_place_log`].
    CleanLooks,
}

/// The `cargo` a stand-in runs as, every call's subcommand logged to `<tmp>/cargo-calls`.
fn stand_in(tmp: &Path, which: StandIn) -> PathBuf {
    let looks = format!(
        "ls -d '{}'/*/bin/engine > '{}'",
        tmp.join("cache/builds").display(),
        in_place_log(tmp).display()
    );
    let clean = match which {
        StandIn::CleanLooks => looks.as_str(),
        StandIn::None => return PathBuf::from("cargo"),
        StandIn::CleanDoesNothing => "exit 0",
        StandIn::CleanFails => "echo 'clean refused on purpose' >&2; exit 1",
        StandIn::Logged => ":",
    };
    let script = tmp.join("cargo-stand-in");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\necho \"$1\" >> '{}'\nif [ \"$1\" = clean ]; then {clean}; fi\nexec cargo \
             \"$@\"\n",
            calls_log(tmp).display()
        ),
    )
    .unwrap();
    let mut perms = std::fs::metadata(&script).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
    std::fs::set_permissions(&script, perms).unwrap();
    script
}

/// Where a stand-in logs the subcommands it was run with, one a line.
pub(super) fn calls_log(tmp: &Path) -> PathBuf {
    tmp.join("cargo-calls")
}

/// Where [`StandIn::CleanLooks`] writes the engines in place, one path a line.
pub(super) fn in_place_log(tmp: &Path) -> PathBuf {
    tmp.join("in-place")
}

/// The key `rev` is installed into.
pub(super) fn key(tmp: &Path, rev: &str) -> PathBuf {
    tmp.join("cache/builds").join(&rev[.. 12])
}

/// [`install`] with the layout and stand-in asked for, answering the build's error rather than
/// panicking on it.
pub(super) fn install_with(
    tmp: &Path,
    repo: &Path,
    rev: &str,
    build: &Path,
    layout: Layout,
    which: StandIn,
) -> Result<String, BuildError> {
    let into = key(tmp, rev);
    name_toolchain(tmp);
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
    let program = stand_in(tmp, which);
    Cargo::build_with(
        &plan,
        &into,
        || {
            let mut cmd = Command::new(&program);
            cmd.env("CARGO_HOME", &home);
            if matches!(layout, Layout::Newer) {
                cmd.env("RUSTC_BOOTSTRAP", "1")
                    .env("CARGO_UNSTABLE_BUILD_DIR_NEW_LAYOUT", "true");
            }
            cmd
        },
        |_| None,
    )?;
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
    let new = |rev: &str| {
        install_with(tmp.path(), &repo, rev, &build, Layout::Newer, StandIn::None).unwrap()
    };

    assert_eq!(new(&one), "one");
    assert!(
        has_the_newer_layout(&build),
        "the pinned cargo did not lay the build directory out the newer way under its switch, so \
         the test shows nothing about it: {}",
        build.display()
    );
    assert_eq!(
        new(&two),
        "two",
        "the second revision ran the first one's units out of the newer layout"
    );
}

#[test]
fn a_forgetting_that_reaches_no_unit_refuses_the_build_and_leaves_no_binary() {
    // Mutation: without the check after the second run, the build succeeds and the second key
    // holds a binary printing "one"; answering it as `Refused` would blame the revision.
    let tmp = tempfile::tempdir().unwrap();
    let repo = fixture_repo(tmp.path());
    let one = commit_word(&repo, "one");
    let two = commit_word(&repo, "two");
    let build = tmp.path().join("shared");
    let arm = |rev: &str| {
        install_with(
            tmp.path(),
            &repo,
            rev,
            &build,
            Layout::Newer,
            StandIn::CleanDoesNothing,
        )
    };

    assert_eq!(arm(&one).unwrap(), "one");
    let refused = arm(&two)
        .expect_err("a build whose path units stayed another revision's was reported built");
    let BuildError::NotStarted(message) = &refused else {
        panic!("the refusal blames the revision: {refused:?}");
    };
    assert!(
        message.contains("engine") && message.contains("word") && message.contains("shared"),
        "the refusal names neither the packages nor the build directory: {message}"
    );
    let bin = key(tmp.path(), &two).join("bin/engine");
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
    assert!(
        build.join("release/.fingerprint").is_dir(),
        "the pinned cargo did not lay the build directory out the older way, so the test shows \
         nothing about it: {}",
        build.display()
    );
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
pub(super) fn version_of(into: &Path) -> String {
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

    assert_eq!(install(tmp.path(), &repo, &one, &build), "one");
    assert_eq!(version_of(&key(tmp.path(), &one)), one);
    assert_eq!(install(tmp.path(), &repo, &two, &build), "two");
    assert_eq!(version_of(&key(tmp.path(), &two)), two);
}

#[test]
fn a_path_build_is_not_labelled_by_an_inherited_revision() {
    // Mutation: an attempt naming no revision that leaves the variable alone prints "inherited".
    let tmp = tempfile::tempdir().unwrap();
    let repo = fixture_repo(tmp.path());
    commit_word(&repo, "one");
    name_toolchain(tmp.path());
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
fn the_path_units_of_an_install_are_read_by_id_name_directory_and_freshness() {
    // Mutation: reading the name or the directory from the wrong side of `#`, keeping anything
    // but the whole id, or taking a registry package as a path one, fails the comparison.
    use crate::extension::PathUnit;
    let word = "path+file:///h/git/checkouts/r-1/abc/word#0.0.0";
    let api = "path+file:///h/git/checkouts/r-1/abc/crates/x#widget-api@0.0.1";
    let messages = format!(
        "{{\"reason\":\"compiler-artifact\",\"package_id\":\"{word}\",\"fresh\":true}}\n\
         {{\"reason\":\"compiler-artifact\",\"package_id\":\"{api}\",\"fresh\":false}}\n\
         {}\n{}\n{}",
        r#"{"reason":"compiler-artifact","package_id":"registry+https://github.com/rust-lang/crates.io-index#serde@1.0.0","fresh":true}"#,
        r#"{"reason":"build-script-executed","package_id":"path+file:///h/git/checkouts/r-1/abc/y#y@0.0.1"}"#,
        r#"{"reason":"build-finished","success":true}"#,
    );
    assert_eq!(crate::extension::path_units(&messages), vec![
        PathUnit {
            id:    word.to_owned(),
            name:  "word".to_owned(),
            dir:   PathBuf::from("/h/git/checkouts/r-1/abc/word"),
            fresh: true,
        },
        PathUnit {
            id:    api.to_owned(),
            name:  "widget-api".to_owned(),
            dir:   PathBuf::from("/h/git/checkouts/r-1/abc/crates/x"),
            fresh: false,
        },
    ]);
}

/// Commit a revision whose `word` adds `ADDED` and whose `engine`, its version moved so its unit
/// changes where `word`'s does not, prints it, and answer the revision.
pub(super) fn commit_an_added_item(repo: &Path) -> String {
    let word = std::fs::read_to_string(repo.join("word/src/lib.rs")).unwrap();
    write(
        &repo.join("word/src/lib.rs"),
        &format!("{word}pub const ADDED: &str = \"added\";\n"),
    );
    let main = ENGINE_MAIN.replace("word::WORD", "word::ADDED");
    write(&repo.join("engine/src/main.rs"), &main);
    let moved = |text: &str| text.replacen("version = \"0.0.0\"", "version = \"0.0.1\"", 1);
    let manifest = std::fs::read_to_string(repo.join("engine/Cargo.toml")).unwrap();
    write(&repo.join("engine/Cargo.toml"), &moved(&manifest));
    write(&repo.join("Cargo.lock"), &moved(LOCK));
    git(repo, &["add", "-A", "."]);
    git(repo, &["commit", "-q", "-m", "added"]);
    git(repo, &["rev-parse", "HEAD"])
}

#[test]
fn a_moved_pin_that_fails_on_a_stale_unit_forgets_it_and_runs_its_own_sources() {
    // Mutation: forgetting only after a successful install leaves `engine` compiled against the
    // first revision's `word`, which has no `ADDED`, and every attempt fails the same way.
    let tmp = tempfile::tempdir().unwrap();
    let repo = fixture_repo(tmp.path());
    let one = commit_word(&repo, "one");
    let two = commit_an_added_item(&repo);
    let build = tmp.path().join("shared");

    assert_eq!(install(tmp.path(), &repo, &one, &build), "one");
    // `install` panics with the refusal where the second revision did not build.
    assert_eq!(install(tmp.path(), &repo, &two, &build), "added");
}

// Fails if the first install of a moved revision, which took units the one before it left, puts its
// binary where a run looks for a kept engine while it is still to be made again, or if what cargo
// installed into is left, or its record is not moved in with the engine.
#[test]
fn an_engine_is_in_place_only_once_its_units_are_its_own() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = fixture_repo(tmp.path());
    let (one, two) = (commit_word(&repo, "one"), commit_word(&repo, "two"));
    let shared = tmp.path().join("shared");
    let install = |rev: &str| {
        install_with(
            tmp.path(),
            &repo,
            rev,
            &shared,
            Layout::Older,
            StandIn::CleanLooks,
        )
        .unwrap()
    };
    assert_eq!(install(&one), "one");
    assert_eq!(install(&two), "two");
    let seen = std::fs::read_to_string(in_place_log(tmp.path())).expect("the units were forgotten");
    let first = key(tmp.path(), &one).join("bin/engine");
    assert_eq!(seen.trim(), first.display().to_string());
    let root = key(tmp.path(), &two);
    assert!(!root.join(crate::extension::INSTALLING).exists());
    assert!(root.join(".crates.toml").is_file());
}
