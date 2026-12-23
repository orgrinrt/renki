//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The `pin` query, `pin check` and the arguments the query takes, against a local bare
//! repository as the remote. The query writes no lock, and `check` writes only its record.

use std::path::PathBuf;

use super::*;
use crate::manifest::Pin;
use crate::test_remote::Remote;

const T: Tool = Tool {
    short: "widget",
    config_file: "widget.toml",
    pin_keys: crate::pin_keys!("widget"),
    engine_crate: "engine",
    cache_namespace: "widget",
    default_url: "u",
    launcher_crate: "widget",
    ..Tool::CONVENTIONS
};

const NOW: u64 = 1_800_000_000;

struct Fixture {
    remote: Remote,
    cache:  PathBuf,
    state:  PathBuf,
    root:   PathBuf,
    lock:   PathBuf,
}

impl Fixture {
    fn new() -> Fixture {
        let remote = Remote::new();
        let (cache, state) = (remote.scratch("cache"), remote.scratch("state"));
        let root = remote.scratch("repo");
        let lock = crate::lock::lock_path(&root.join("widget.toml"));
        Fixture {
            remote,
            cache,
            state,
            root,
            lock,
        }
    }

    fn at_url(&self, reference: Reference, url: &str) -> PinAt {
        PinAt {
            pin:       Pin {
                url: url.to_string(),
                reference,
            },
            lock:      self.lock.clone(),
            untracked: None,
            built:     Default::default(),
        }
    }

    fn at(&self, reference: Reference) -> PinAt {
        self.at_url(reference, &self.remote.url())
    }

    /// An address nothing answers at.
    fn gone(&self) -> String {
        self.remote
            .scratch("gone")
            .join("remote.git")
            .display()
            .to_string()
    }

    fn lock(&self, reference: Reference, url: &str, commit: &str, tag: Option<&str>) {
        // A lock holds a version only for a version or a range, and a tag for those and a tag.
        let version = matches!(reference, Reference::Version(_) | Reference::Range(_))
            .then(|| tag.map(str::to_string))
            .flatten();
        crate::test_fixtures::locked_at(reference, url, commit, tag.map(str::to_string), version)
            .write(&self.lock, "widget")
            .unwrap();
    }

    fn places(&self) -> Places<'_> {
        Places {
            cache_root: &self.cache,
            state_root: &self.state,
            root:       &self.root,
        }
    }

    fn show(&self, at: &PinAt) -> Result<String, String> {
        let say = crate::say::stderr();
        shown(&T, at, &self.places(), ASK_DEADLINE, &say)
    }

    fn check(&self, at: &PinAt, now: u64) -> Result<String, String> {
        checked(
            &T,
            at,
            &self.places(),
            now,
            ASK_DEADLINE,
            &crate::say::stderr(),
        )
    }

    /// An engine kept under `key_rev` for `url`, answering its path.
    fn kept(&self, url: &str, key_rev: &str) -> String {
        let toolchain = cache::rustc_fingerprint(Some(&self.root));
        let key = cache::compute_key(url, key_rev, &toolchain);
        let bin = cache::builds_dir(&self.cache)
            .join(&key)
            .join("bin")
            .join(T.engine_bin_name());
        std::fs::create_dir_all(bin.parent().unwrap()).unwrap();
        std::fs::write(&bin, "kept").unwrap();
        bin.display().to_string()
    }

    /// Whether anything was written under the state root.
    fn state_is_empty(&self) -> bool {
        std::fs::read_dir(&self.state).unwrap().next().is_none()
    }
}

/// The value of `key` among the `key=value` lines of `text`, which holds each key once.
fn field<'a>(text: &'a str, key: &str) -> &'a str {
    let found: Vec<&str> = text
        .lines()
        .filter_map(|l| l.strip_prefix(key)?.strip_prefix('='))
        .collect();
    assert_eq!(found.len(), 1, "`{key}` in\n{text}");
    found[0]
}

// Fails if the query asks the remote where the lock holds the pin (the remote here is gone), or
// answers anything but the lock's commit, tag and version, or writes anything.
#[test]
fn where_the_lock_holds_the_pin_the_query_prints_the_lock_and_writes_nothing() {
    let f = Fixture::new();
    let gone = f.gone();
    let commit = "c".repeat(40);
    f.lock(Reference::Tag("v1".into()), &gone, &commit, Some("v1"));
    let before = std::fs::read(&f.lock).unwrap();
    let said = f
        .show(&f.at_url(Reference::Tag("v1".into()), &gone))
        .unwrap();
    assert_eq!(field(&said, "from"), "lock");
    assert_eq!(field(&said, "commit"), commit);
    assert_eq!(
        (
            field(&said, "form"),
            field(&said, "value"),
            field(&said, "url")
        ),
        ("tag", "v1", gone.as_str())
    );
    assert_eq!(field(&said, "tag"), "v1");
    assert_eq!(std::fs::read(&f.lock).unwrap(), before);
    assert!(f.state_is_empty());
}

// Fails if the query writes the lock it resolved, or does not say the answer is the remote's.
#[test]
fn with_no_lock_the_query_resolves_as_a_run_does_and_writes_no_lock() {
    let f = Fixture::new();
    let commit = f.remote.commit("one");
    f.remote.tag("v1");
    let said = f.show(&f.at(Reference::Tag("v1".into()))).unwrap();
    assert_eq!(
        (field(&said, "from"), field(&said, "commit")),
        ("remote", commit.as_str())
    );
    assert!(!f.lock.exists(), "the query wrote the lock");
    assert!(f.state_is_empty());
}

// Fails if a lock of another pin is taken for the pin's, or a pin from an untracked layer is
// not said to be an override.
#[test]
fn a_lock_of_another_pin_is_not_the_answer_and_an_untracked_pin_is_an_override() {
    let f = Fixture::new();
    let commit = f.remote.commit("one");
    f.remote.tag("v1");
    f.lock(
        Reference::Tag("v0".into()),
        &f.remote.url(),
        &"d".repeat(40),
        Some("v0"),
    );
    let said = f.show(&f.at(Reference::Tag("v1".into()))).unwrap();
    assert_eq!(
        (field(&said, "from"), field(&said, "commit")),
        ("remote", commit.as_str())
    );
    let mut untracked = f.at(Reference::Tag("v1".into()));
    untracked.untracked = Some("widget.local.toml".into());
    let said = f.show(&untracked).unwrap();
    assert_eq!(field(&said, "from"), "override");
}

// Fails if an engine an earlier launcher kept is not named where the remote cannot be asked and
// there is no lock, or if it is not marked as from before the lock.
#[test]
fn the_engine_kept_from_before_the_lock_is_answered_where_the_remote_is_gone() {
    let f = Fixture::new();
    let gone = f.gone();
    let bin = f.kept(&gone, "tag:v1");
    let said = f
        .show(&f.at_url(Reference::Tag("v1".into()), &gone))
        .unwrap();
    assert_eq!(field(&said, "from"), "before-lock");
    assert_eq!(field(&said, "engine"), bin);
    assert_eq!(field(&said, "commit"), "");
}

// Fails if a pin with nothing to run from, whose remote is gone, is answered at all.
#[test]
fn with_no_remote_no_lock_and_nothing_kept_the_query_refuses() {
    let f = Fixture::new();
    let gone = f.gone();
    let err = f
        .show(&f.at_url(Reference::Tag("v1".into()), &gone))
        .unwrap_err();
    assert!(err.contains("could not be asked"), "{err}");
    assert!(err.contains("there is no lock to run from"), "{err}");
}

// Fails if a branch with no lock and no remote ignores the head last resolved, or says the
// answer came from the remote.
#[test]
fn a_branch_with_no_remote_answers_its_last_resolution() {
    let f = Fixture::new();
    let gone = f.gone();
    let sha = "e".repeat(40);
    pin::record_resolution(&f.cache, &gone, "dev", &crate::test_fixtures::full(&sha));
    let said = f
        .show(&f.at_url(Reference::Branch("dev".into()), &gone))
        .unwrap();
    assert_eq!(
        (field(&said, "commit"), field(&said, "from")),
        (sha.as_str(), "before-lock")
    );
}

// Fails if the engine kept for the resolved commit is not named, or one is named where none is
// kept.
#[test]
fn the_engine_path_is_the_one_kept_for_the_resolution_and_empty_before() {
    let f = Fixture::new();
    let commit = f.remote.commit("one");
    f.remote.tag("v1");
    let at = f.at(Reference::Tag("v1".into()));
    assert_eq!(field(&f.show(&at).unwrap(), "engine"), "");
    let bin = f.kept(&f.remote.url(), &format!("tag:v1@{commit}"));
    assert_eq!(field(&f.show(&at).unwrap(), "engine"), bin);
}

// Fails if follows is yes for a tag or a rev, or no for a version, a range or a branch; and if a
// pin that follows nothing prints anything but `never` for the ask.
#[test]
fn follows_is_yes_for_a_version_a_range_and_a_branch_only() {
    let f = Fixture::new();
    let commit = f.remote.commit("one");
    let url = f.remote.url();
    for (reference, tag, follows) in [
        (Reference::Version("0.4.1".into()), Some("0.4.1"), "yes"),
        (Reference::Range("^0.4".into()), Some("0.4.1"), "yes"),
        (Reference::Branch("dev".into()), None, "yes"),
        (Reference::Tag("v1".into()), Some("v1"), "no"),
        (Reference::Rev(commit.clone()), None, "no"),
    ] {
        f.lock(reference.clone(), &url, &commit, tag);
        let said = f.show(&f.at(reference)).unwrap();
        assert_eq!(field(&said, "follows"), follows);
        assert_eq!(field(&said, "asked"), "never");
        assert_eq!(field(&said, "answered"), "");
    }
}

// Fails if the query leaves out the target the launcher was built for, or prints another.
#[test]
fn the_query_prints_the_target_the_launcher_was_built_for() {
    let f = Fixture::new();
    f.remote.commit("one");
    f.remote.tag("v1");
    let said = f.show(&f.at(Reference::Tag("v1".into()))).unwrap();
    assert_eq!(field(&said, "target"), crate::target::TARGET);
}

// Fails if the query leaves out `built`, prints it anywhere but between `target` and `engine`,
// or says anything but the four words for what a pin stands at: taken, none, no-table and off.
#[test]
fn the_query_prints_whether_a_built_file_is_taken() {
    use crate::built_table::{Row, Table};
    let f = Fixture::new();
    let commit = "0123456789abcdef0123456789abcdef01234567";
    let sha = renki_config::Sha256::from_bytes([7; 32]);
    let row = |rev: &str| {
        Some(Row {
            rev:    crate::test_fixtures::full(rev),
            url:    "https://e.example/x".into(),
            sha256: sha,
        })
    };
    let said = |built: Table| {
        let at = PinAt {
            built,
            ..f.at(Reference::Rev(commit.into()))
        };
        f.show(&at).unwrap()
    };
    let table = |row| {
        Table {
            present: true,
            row,
            off: false,
            file: "widget.toml".into(),
        }
    };
    let none = said(Table::default());
    let names: Vec<&str> = none.lines().filter_map(|l| l.split('=').next()).collect();
    let at = |key| names.iter().position(|n| *n == key).unwrap();
    assert_eq!(at("built"), at("target") + 1, "{none}");
    assert_eq!(at("engine"), at("built") + 1, "{none}");
    assert_eq!(field(&none, "built"), "no-table");
    assert_eq!(field(&said(table(row(commit))), "built"), "taken");
    assert_eq!(field(&said(table(row(&"a".repeat(40)))), "built"), "none");
    assert_eq!(field(&said(table(None)), "built"), "none");
    let off = Table {
        off: true,
        ..table(row(commit))
    };
    assert_eq!(field(&said(off), "built"), "off");
}

// Fails if `check` does not ask, record and print what it found, or moves the lock, or if the
// query afterwards does not print the record it left.
#[test]
fn check_asks_now_records_the_answer_and_moves_nothing() {
    let f = Fixture::new();
    let commit = f.remote.commit("one");
    f.remote.tag("0.4.1");
    f.lock(
        Reference::Range("^0.4".into()),
        &f.remote.url(),
        &commit,
        Some("0.4.1"),
    );
    f.remote.commit("two");
    f.remote.tag("0.4.2");
    f.remote.commit("three");
    f.remote.tag("0.5.0");
    let at = f.at(Reference::Range("^0.4".into()));
    let lock_before = std::fs::read(&f.lock).unwrap();
    let said = f.check(&at, NOW).unwrap();
    assert_eq!(field(&said, "asked"), NOW.to_string());
    assert_eq!(field(&said, "answered"), "yes");
    assert_eq!(field(&said, "newer_inside"), "0.4.2");
    assert_eq!(field(&said, "newer_outside"), "0.5.0");
    assert_eq!(field(&said, "newer_head"), "");
    assert_eq!(
        std::fs::read(&f.lock).unwrap(),
        lock_before,
        "check moved the lock"
    );
    // The query prints what the check left, and asks nothing: it is the same text.
    assert_eq!(f.show(&at).unwrap(), said);
}

// Fails if `check` on a tag pin asks, or records, which it must not: the remote here is gone, so
// an ask would be recorded as unanswered.
#[test]
fn check_on_a_tag_pin_asks_nothing() {
    let f = Fixture::new();
    let gone = f.gone();
    f.lock(
        Reference::Tag("v1".into()),
        &gone,
        &"c".repeat(40),
        Some("v1"),
    );
    let said = f
        .check(&f.at_url(Reference::Tag("v1".into()), &gone), NOW)
        .unwrap();
    assert_eq!(
        (field(&said, "asked"), field(&said, "answered")),
        ("never", "")
    );
    assert!(
        f.state_is_empty(),
        "a record was written for a pin that follows nothing"
    );
}

// Fails if an ask that failed is not told as `asked` with `answered=no`, or if it tells none
// newer, which a script could not tell from an answer that found nothing.
#[test]
fn a_failed_check_says_asked_and_not_answered() {
    let f = Fixture::new();
    let gone = f.gone();
    f.lock(
        Reference::Range("^0.4".into()),
        &gone,
        &"c".repeat(40),
        Some("0.4.1"),
    );
    let said = f
        .check(&f.at_url(Reference::Range("^0.4".into()), &gone), NOW)
        .unwrap();
    assert_eq!(field(&said, "asked"), NOW.to_string());
    assert_eq!(field(&said, "answered"), "no");
    assert_eq!(field(&said, "newer_inside"), "");
}

// Fails if a branch past its lock is not printed as newer_head by `check`.
#[test]
fn check_on_a_branch_prints_the_head_past_the_lock() {
    let f = Fixture::new();
    let first = f.remote.commit("one");
    f.lock(
        Reference::Branch("dev".into()),
        &f.remote.url(),
        &first,
        None,
    );
    let second = f.remote.commit("two");
    let said = f
        .check(&f.at(Reference::Branch("dev".into())), NOW)
        .unwrap();
    assert_eq!(field(&said, "newer_head"), second);
    assert_eq!(field(&said, "commit"), first);
}

// Fails if the query is taken for `pin` where the tool named none or another word, or `pin
// check`, `pin update` and `pin build` are not taken, or a word that is none of theirs is let through.
#[test]
fn the_query_is_the_name_the_tool_gives_and_takes_its_own_words_only() {
    let args = |v: &[&str]| -> Vec<OsString> { v.iter().map(OsString::from).collect() };
    assert!(is_the_pin_query(&T, &args(&["pin"])));
    assert!(is_the_pin_query(&T, &args(&["pin", "check"])));
    assert!(!is_the_pin_query(&T, &args(&["pins"])));
    assert!(!is_the_pin_query(&T, &args(&["check", "pin"])));
    assert!(!is_the_pin_query(&T, &[]));
    let elsewhere = Tool {
        pin_query: Some("which"),
        ..T
    };
    assert!(!is_the_pin_query(&elsewhere, &args(&["pin"])));
    assert!(is_the_pin_query(&elsewhere, &args(&["which"])));
    let none = Tool {
        pin_query: None,
        ..T
    };
    assert!(!is_the_pin_query(&none, &args(&["pin"])));
    for bad in [&["pin", "bogus"][..], &["pin", "check", "x"], &["pin", "update", "x"], &[
        "pin", "build", "x", "y",
    ]] {
        let err = answer(&T, &args(bad)).unwrap_err();
        assert!(
            err.contains("takes no argument, `check`, `update` or `build`"),
            "{err}"
        );
    }
}

// Fails if the query reads past a lock that does not read, or words its refusal other than the
// design's line for it.
#[test]
fn a_lock_that_does_not_read_is_refused_by_the_designs_line() {
    let f = Fixture::new();
    std::fs::write(&f.lock, "form = \"head\"\n").unwrap();
    assert_eq!(
        f.show(&f.at(Reference::Tag("v1".into()))).unwrap_err(),
        format!(
            "widget: {} does not read: the lock has no value; `widget pin update` writes it again",
            f.lock.display()
        )
    );
}

// What the query prints of the ask, per lock, and the newer versions it names.
#[path = "pin_query_tests/per_lock.rs"]
mod per_lock;

// How often a query asks for the toolchain.
#[path = "pin_query_tests/toolchain.rs"]
mod toolchain;
