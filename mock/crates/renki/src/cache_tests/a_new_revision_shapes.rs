//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A moved pin over repositories of other shapes than one `[workspace]` of two path packages,
//! and over a clean that fails. The fixtures and the install are `a_new_revision`'s.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::a_new_revision::{
    ENGINE_MAIN,
    LOCK,
    Layout,
    StandIn,
    calls_log,
    commit_an_added_item,
    commit_word,
    fixture_repo,
    git,
    install,
    install_with,
    key,
    pinned_channel,
    unlocked_repo,
    write,
};
use crate::retry::BuildError;

/// A repository with no `[workspace]`: the root package `engine`, on a path `word` under it.
fn root_package_repo(at: &Path) -> PathBuf {
    let repo = at.join("origin");
    write(
        &repo.join("Cargo.toml"),
        "[package]\nname = \"engine\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n\
         [dependencies]\nword = { path = \"word\" }\n",
    );
    write(&repo.join("src/main.rs"), ENGINE_MAIN);
    write(
        &repo.join("word/Cargo.toml"),
        "[package]\nname = \"word\"\nversion = \"0.0.0\"\nedition = \"2021\"\n",
    );
    write(&repo.join("word/src/lib.rs"), "");
    write(&repo.join("Cargo.lock"), LOCK);
    git(&repo, &["init", "-q"]);
    repo
}

/// [`fixture_repo`] whose `engine` also depends on another package named `word`, from git, so two
/// packages of that name are in the resolve. Its lockfile is generated, the git source's path
/// being the test's own.
fn shared_name_repo(at: &Path) -> PathBuf {
    let dep = at.join("dep");
    write(
        &dep.join("Cargo.toml"),
        "[package]\nname = \"word\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    );
    write(
        &dep.join("src/lib.rs"),
        "pub const OTHER: &str = \"dep\";\n",
    );
    git(&dep, &["init", "-q"]);
    git(&dep, &["add", "-A", "."]);
    git(&dep, &["commit", "-q", "-m", "dep"]);
    let repo = unlocked_repo(at);
    write(
        &repo.join("engine/Cargo.toml"),
        &format!(
            "[package]\nname = \"engine\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n\
             [dependencies]\nword = {{ path = \"../word\" }}\n\
             other = {{ package = \"word\", git = \"file://{}\" }}\n",
            dep.display()
        ),
    );
    write(
        &repo.join("engine/src/main.rs"),
        &ENGINE_MAIN.replace("fn main() {\n", "fn main() {\n    let _ = other::OTHER;\n"),
    );
    let out = Command::new("cargo")
        .arg("generate-lockfile")
        .env("CARGO_HOME", at.join("home"))
        .env("RUSTUP_TOOLCHAIN", pinned_channel())
        .current_dir(&repo)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "generate-lockfile: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    repo
}

#[test]
fn a_moved_pin_of_a_root_package_with_a_path_dependency_runs_its_own_sources() {
    // Mutation: a clean against the first path unit's manifest, the leaf's, matches no `engine`
    // and the build is refused as stale.
    let tmp = tempfile::tempdir().unwrap();
    let repo = root_package_repo(tmp.path());
    let one = commit_word(&repo, "one");
    let two = commit_word(&repo, "two");
    let build = tmp.path().join("shared");

    assert_eq!(install(tmp.path(), &repo, &one, &build), "one");
    assert_eq!(
        install_with(
            tmp.path(),
            &repo,
            &two,
            &build,
            Layout::Older,
            StandIn::None
        ),
        Ok("two".to_owned())
    );
}

#[test]
fn a_moved_pin_whose_path_package_shares_a_name_runs_its_own_sources() {
    // Mutation: a spec cargo reads as ambiguous between the path `word` and the git one, or as
    // matching neither, refuses the build. Cargo 1.97 to 1.100 match a clean's spec by name, so
    // bare names and ids both pass here.
    let tmp = tempfile::tempdir().unwrap();
    let repo = shared_name_repo(tmp.path());
    let one = commit_word(&repo, "one");
    let two = commit_word(&repo, "two");
    let build = tmp.path().join("shared");

    assert_eq!(install(tmp.path(), &repo, &one, &build), "one");
    assert_eq!(
        install_with(
            tmp.path(),
            &repo,
            &two,
            &build,
            Layout::Older,
            StandIn::None
        ),
        Ok("two".to_owned())
    );
}

#[test]
fn a_clean_that_fails_is_the_error_and_no_second_install_runs() {
    // Mutation: discarding the clean's exit status runs the install again and refuses it as
    // stale units, with advice that does not mend it.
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
            Layout::Older,
            StandIn::CleanFails,
        )
    };

    assert_eq!(arm(&one).unwrap(), "one");
    let _ = std::fs::remove_file(calls_log(tmp.path()));
    let refused = arm(&two).expect_err("a build whose clean failed was reported built");
    let BuildError::NotStarted(message) = &refused else {
        panic!("the refusal blames the revision: {refused:?}");
    };
    assert!(
        message.contains("clean") && message.contains("clean refused on purpose"),
        "the refusal does not say the clean failed, with what it said: {message}"
    );
    let calls = std::fs::read_to_string(calls_log(tmp.path())).unwrap();
    let after_clean = calls
        .lines()
        .skip_while(|c| *c != "clean")
        .skip(1)
        .collect::<Vec<_>>();
    assert!(
        calls.lines().any(|c| c == "clean") && !after_clean.contains(&"install"),
        "the install ran again after the clean failed: {calls:?}"
    );
    let bin = key(tmp.path(), &two).join("bin/engine");
    assert!(
        !bin.exists(),
        "the binary of the install whose units were not forgotten stayed: {}",
        bin.display()
    );
}

#[test]
fn a_moved_pin_of_a_source_with_no_lockfile_leaves_none_in_its_checkout() {
    // Mutation: a clean under `--offline` alone writes `Cargo.lock` into the checkout, where a
    // later install of that revision reads it as the source's own.
    let tmp = tempfile::tempdir().unwrap();
    let repo = unlocked_repo(tmp.path());
    let one = commit_word(&repo, "one");
    let two = commit_word(&repo, "two");
    let build = tmp.path().join("shared");

    assert_eq!(install(tmp.path(), &repo, &one, &build), "one");
    assert_eq!(install(tmp.path(), &repo, &two, &build), "two");
    let checkouts = tmp.path().join("home/git/checkouts");
    let written: Vec<PathBuf> = std::fs::read_dir(&checkouts)
        .unwrap()
        .flatten()
        .flat_map(|repo| std::fs::read_dir(repo.path()).unwrap().flatten())
        .map(|rev| rev.path().join("Cargo.lock"))
        .filter(|lock| lock.exists())
        .collect();
    assert!(
        written.is_empty(),
        "a lockfile was written into the checkout: {written:?}"
    );
}

/// The lockfile of a root package `engine` at `version` on the path packages `more` and `word`.
fn two_leaves_lock(version: &str) -> String {
    format!(
        "version = 4\n\n[[package]]\nname = \"engine\"\nversion = \"{version}\"\ndependencies = \
         [\n \"more\",\n \"word\",\n]\n\n[[package]]\nname = \"more\"\nversion = \
         \"0.0.0\"\n\n[[package]]\nname = \"word\"\nversion = \"0.0.0\"\n"
    )
}

/// The manifest of a root package `engine` at `version` on `more` and `word` under it.
fn two_leaves_manifest(version: &str) -> String {
    format!(
        "[package]\nname = \"engine\"\nversion = \"{version}\"\nedition = \"2021\"\n\n\
         [dependencies]\nmore = {{ path = \"more\" }}\nword = {{ path = \"word\" }}\n"
    )
}

#[test]
fn a_moved_pin_of_a_root_package_that_fails_on_two_stale_leaves_runs_its_own_sources() {
    // Mutation: forgetting after a failure against the last reported unit's manifest, a leaf's,
    // matches no other leaf, and the clean refuses the build. Forgetting only after a success
    // leaves every attempt failing on the missing `ADDED`.
    let tmp = tempfile::tempdir().unwrap();
    let repo = root_package_repo(tmp.path());
    write(&repo.join("Cargo.toml"), &two_leaves_manifest("0.0.0"));
    write(
        &repo.join("more/Cargo.toml"),
        "[package]\nname = \"more\"\nversion = \"0.0.0\"\nedition = \"2021\"\n",
    );
    write(&repo.join("more/src/lib.rs"), "");
    write(&repo.join("Cargo.lock"), &two_leaves_lock("0.0.0"));
    let one = commit_word(&repo, "one");
    write(
        &repo.join("word/src/lib.rs"),
        "pub const WORD: &str = \"one\";\npub const ADDED: &str = \"added\";\n",
    );
    write(&repo.join("more/src/lib.rs"), "pub const MORE: u8 = 1;\n");
    write(
        &repo.join("src/main.rs"),
        &ENGINE_MAIN.replace("word::WORD", "word::ADDED"),
    );
    write(&repo.join("Cargo.toml"), &two_leaves_manifest("0.0.1"));
    write(&repo.join("Cargo.lock"), &two_leaves_lock("0.0.1"));
    git(&repo, &["add", "-A", "."]);
    git(&repo, &["commit", "-q", "-m", "added"]);
    let two = git(&repo, &["rev-parse", "HEAD"]);
    let build = tmp.path().join("shared");

    assert_eq!(install(tmp.path(), &repo, &one, &build), "one");
    assert_eq!(
        install_with(
            tmp.path(),
            &repo,
            &two,
            &build,
            Layout::Older,
            StandIn::None
        ),
        Ok("added".to_owned())
    );
}

/// Commit a revision whose `engine` reads `word::MISSING`, which no revision has, `word` left as
/// it was, so the install takes `word`'s unit fresh and fails on `engine` for the revision's own
/// reasons. Answer the revision.
fn commit_a_broken_engine(repo: &Path) -> String {
    write(
        &repo.join("engine/src/main.rs"),
        &ENGINE_MAIN.replace("word::WORD", "word::MISSING"),
    );
    git(repo, &["add", "-A", "."]);
    git(repo, &["commit", "-q", "-m", "broken"]);
    git(repo, &["rev-parse", "HEAD"])
}

/// How many times the stand-in was run with `subcommand`.
fn calls_of(tmp: &Path, subcommand: &str) -> usize {
    std::fs::read_to_string(calls_log(tmp))
        .unwrap()
        .lines()
        .filter(|c| *c == subcommand)
        .count()
}

#[test]
fn a_revision_that_fails_for_its_own_reasons_is_refused_after_one_forgetting() {
    // Mutation: forgetting on every run that takes a fresh unit installs four times and cleans
    // twice, the retry's clean undoing a compile of this revision's own; a clean failing there
    // would answer the revision as a build that never started.
    let tmp = tempfile::tempdir().unwrap();
    let repo = fixture_repo(tmp.path());
    let one = commit_word(&repo, "one");
    let two = commit_a_broken_engine(&repo);
    let build = tmp.path().join("shared");
    let arm = |rev: &str| {
        install_with(
            tmp.path(),
            &repo,
            rev,
            &build,
            Layout::Older,
            StandIn::Logged,
        )
    };

    assert_eq!(arm(&one).unwrap(), "one");
    let _ = std::fs::remove_file(calls_log(tmp.path()));
    let refused = arm(&two).expect_err("a revision that does not compile was reported built");
    let BuildError::Refused(message) = &refused else {
        panic!("a revision that does not compile was not blamed for it: {refused:?}");
    };
    assert!(
        !message.contains("kept another revision's compile"),
        "the revision's own failure was answered as stale units: {message}"
    );
    assert_eq!(
        (
            calls_of(tmp.path(), "install"),
            calls_of(tmp.path(), "clean")
        ),
        (3, 1),
        "the install, the install after the forgetting and the retry's, with one clean: {:?}",
        std::fs::read_to_string(calls_log(tmp.path())).unwrap()
    );
}

#[test]
fn a_forgetting_that_reaches_no_unit_is_refused_as_stale_after_a_failed_run_too() {
    // Mutation: checking for a unit fresh again only after a successful run answers the broken
    // revision as refused, blaming it for a build whose path units were another revision's.
    let tmp = tempfile::tempdir().unwrap();
    let repo = fixture_repo(tmp.path());
    let one = commit_word(&repo, "one");
    let two = commit_a_broken_engine(&repo);
    let build = tmp.path().join("shared");
    let arm = |rev: &str| {
        install_with(
            tmp.path(),
            &repo,
            rev,
            &build,
            Layout::Older,
            StandIn::CleanDoesNothing,
        )
    };

    assert_eq!(arm(&one).unwrap(), "one");
    let refused = arm(&two).expect_err("a revision that does not compile was reported built");
    let BuildError::NotStarted(message) = &refused else {
        panic!("a forgetting that reached no unit blamed the revision: {refused:?}");
    };
    assert!(
        message.contains("kept another revision's compile")
            && message.contains("word")
            && message.contains("shared"),
        "the refusal is not the stale units', naming the package and the build directory: \
         {message}"
    );
    let bin = key(tmp.path(), &two).join("bin/engine");
    assert!(
        !bin.exists(),
        "a binary stayed in the key: {}",
        bin.display()
    );
}

#[test]
fn a_moved_pin_that_fails_on_a_stale_unit_in_the_newer_layout_runs_its_own_sources() {
    // Mutation: forgetting only after a successful install leaves `engine` compiled against the
    // first revision's `word`, kept under `release/build/word/<hash>`, and every attempt fails on
    // the missing `ADDED`.
    let tmp = tempfile::tempdir().unwrap();
    let repo = fixture_repo(tmp.path());
    let one = commit_word(&repo, "one");
    let two = commit_an_added_item(&repo);
    let build = tmp.path().join("shared");
    let new =
        |rev: &str| install_with(tmp.path(), &repo, rev, &build, Layout::Newer, StandIn::None);

    assert_eq!(new(&one).unwrap(), "one");
    assert!(
        build.join("release/build/word").is_dir() && !build.join("release/.fingerprint").exists(),
        "the pinned cargo did not lay the build directory out the newer way under its switch, so \
         the test shows nothing about it: {}",
        build.display()
    );
    let second = new(&two);
    assert!(
        matches!(second.as_deref(), Ok("added")),
        "the second revision was compiled against the first one's `word`: {second:?}"
    );
}
