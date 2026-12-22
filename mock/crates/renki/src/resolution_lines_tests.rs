//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The lines a run says of its lock and of an engine kept from before it, read back from the
//! writer the run was handed, as they were written.

use std::cell::RefCell;

use super::*;
use crate::ask::{ASK_DEADLINE, ThisProcess};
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

/// A remote, a cache, a root, and the lock beside `widget.toml`.
struct Fixture {
    remote: Remote,
    cache:  PathBuf,
    root:   PathBuf,
    lock:   PathBuf,
}

impl Fixture {
    fn new() -> Fixture {
        let remote = Remote::new();
        let (cache, root) = (remote.scratch("cache"), remote.scratch("repo"));
        let lock = crate::lock::lock_path(&root.join("widget.toml"));
        Fixture {
            remote,
            cache,
            root,
            lock,
        }
    }

    fn at(&self, reference: Reference, url: &str) -> PinAt {
        PinAt {
            pin:       Pin {
                url: url.to_string(),
                reference,
            },
            lock:      self.lock.clone(),
            untracked: None,
            built:     Table::default(),
        }
    }

    /// The run of `at`, every build answering a path, and the lines it said.
    fn said(&self, at: &PinAt) -> String {
        let out = RefCell::new(Vec::new());
        resolved_and_built(
            &T,
            at,
            &self.cache,
            &self.root,
            &Asking::new(&ThisProcess, ASK_DEADLINE),
            &out,
            |_: &Tool, _: &Path, key: &str, _: &Resolved, _: &Path| {
                Ok::<PathBuf, BuildError>(PathBuf::from(format!("built/{key}")))
            },
        )
        .unwrap();
        String::from_utf8(out.into_inner()).unwrap()
    }

    fn lock(&self) -> String {
        self.lock.display().to_string()
    }

    /// The refusal of the run of `at`, every build answering a path.
    fn refused(&self, at: &PinAt) -> String {
        let out = RefCell::new(Vec::new());
        resolved_and_built(
            &T,
            at,
            &self.cache,
            &self.root,
            &Asking::new(&ThisProcess, ASK_DEADLINE),
            &out,
            |_: &Tool, _: &Path, key: &str, _: &Resolved, _: &Path| {
                Ok::<PathBuf, BuildError>(PathBuf::from(format!("built/{key}")))
            },
        )
        .expect_err("the run was not refused")
    }

    /// An address nothing answers at.
    fn gone(&self) -> String {
        self.remote
            .scratch("gone")
            .join("remote.git")
            .display()
            .to_string()
    }

    /// The reason the remote of `at` could not be asked, as the ask words it.
    fn why(&self, at: &PinAt) -> String {
        match asked(&T, &at.pin, &self.cache, &ThisProcess, ASK_DEADLINE) {
            Err(Unanswered::Unasked(why)) => why,
            _ => panic!("the remote of {} was asked", at.pin.url),
        }
    }
}

// Fails if a first lock says another line than the design's, or says it more than once.
#[test]
fn a_first_lock_says_it_locked_the_pin_and_to_commit_it() {
    let f = Fixture::new();
    let commit = f.remote.commit("one");
    f.remote.tag("v1");
    let at = f.at(Reference::Tag("v1".into()), &f.remote.url());
    assert_eq!(
        f.said(&at),
        format!(
            "widget: locked tag v1 to v1 at {commit} in {}; commit it, so every clone runs this \
             commit\n",
            f.lock()
        )
    );
}

// Fails if a pin changed since the lock was written says the line of a first lock, or leaves out
// what the lock held.
#[test]
fn a_changed_pin_says_what_the_lock_held() {
    let f = Fixture::new();
    f.remote.commit("one");
    f.remote.tag("v1");
    f.said(&f.at(Reference::Tag("v1".into()), &f.remote.url()));
    let second = f.remote.commit("two");
    f.remote.tag("v2");
    assert_eq!(
        f.said(&f.at(Reference::Tag("v2".into()), &f.remote.url())),
        format!(
            "widget: the pin is now tag v2, and {} held tag v1; locked to v2 at {second}; commit \
             it, so every clone runs this commit\n",
            f.lock()
        )
    );
}

// Fails if a lock that cannot be written stops the run, or says nothing of it, or words the line
// other than the design's, the reason of the write, which the same write gives, between.
#[test]
fn a_lock_that_cannot_be_written_says_so_and_the_run_goes_on() {
    let f = Fixture::new();
    let commit = f.remote.commit("one");
    f.remote.tag("v1");
    let mut at = f.at(Reference::Tag("v1".into()), &f.remote.url());
    at.lock = f
        .remote
        .scratch("no-such")
        .join("missing")
        .join("widget.lock");
    let why = crate::test_fixtures::locked_at(
        at.pin.reference.clone(),
        &at.pin.url,
        &commit,
        Some("v1".into()),
        None,
    )
    .write(&at.lock, "widget")
    .unwrap_err();
    assert_eq!(
        f.said(&at),
        format!(
            "widget: {} could not be written ({why}); running v1 at {commit} without it\n",
            at.lock.display()
        )
    );
}

// Fails if a pin from a layer git does not track says anything but the one line, or the line of a
// lock written.
#[test]
fn a_pin_from_an_untracked_layer_says_the_lock_is_left_as_it_is() {
    let f = Fixture::new();
    f.remote.commit("one");
    f.remote.tag("v1");
    let mut at = f.at(Reference::Tag("v1".into()), &f.remote.url());
    at.untracked = Some("widget.local.toml".into());
    assert_eq!(
        f.said(&at),
        format!(
            "widget: running the pin tag v1 from widget.local.toml, which git does not track; {} \
             is left as it is\n",
            f.lock()
        )
    );
}

/// `pin update` of `at`, the lines it said and the line it answered.
fn updated_of(f: &Fixture, at: &PinAt) -> (String, Result<String, String>) {
    let out = RefCell::new(Vec::new());
    let answer = crate::pin_update::updated(
        &T,
        at,
        &f.cache,
        &f.root,
        &Asking::new(&ThisProcess, ASK_DEADLINE),
        &out,
        |_: &Tool, _: &Path, key: &str, _: &Resolved, _: &Path| {
            Ok::<PathBuf, BuildError>(PathBuf::from(format!("built/{key}")))
        },
    );
    (String::from_utf8(out.into_inner()).unwrap(), answer)
}

// Fails if `pin update` of a pin from a layer git does not track moves anything or words its
// refusal other than the design's, and if the refusal is said where the answer is returned.
#[test]
fn a_pin_update_of_an_untracked_pin_refuses_by_the_designs_line() {
    let f = Fixture::new();
    let mut at = f.at(Reference::Tag("v1".into()), &f.remote.url());
    at.untracked = Some("widget.local.toml".into());
    let (said, answer) = updated_of(&f, &at);
    assert_eq!(said, "");
    assert_eq!(
        answer.unwrap_err(),
        "widget: the pin tag v1 is from widget.local.toml, which git does not track, so there is \
         no lock of it to move"
    );
}

// Fails if `pin update` with a remote that cannot be asked writes a lock or words its refusal
// other than the design's, the reason of the ask between.
#[test]
fn a_pin_update_that_cannot_ask_the_remote_leaves_the_lock_and_says_so() {
    let f = Fixture::new();
    let at = f.at(Reference::Tag("v1".into()), &f.gone());
    let (said, answer) = updated_of(&f, &at);
    assert_eq!(
        answer.unwrap_err(),
        format!(
            "widget: {} could not be asked for tag v1 ({}), so {} is left as it is",
            at.pin.url,
            f.why(&at),
            f.lock()
        )
    );
    assert_eq!(said, "");
    assert!(!f.lock.exists(), "a lock was written");
}

// Fails if a pin whose remote cannot be asked, with no lock to run from, is refused by another
// line than the design's, the reason of the ask between.
#[test]
fn a_run_that_cannot_ask_and_has_no_lock_says_there_is_none_to_run_from() {
    let f = Fixture::new();
    let at = f.at(Reference::Range("^1".into()), &f.gone());
    assert_eq!(
        f.refused(&at),
        format!(
            "widget: {} could not be asked for range ^1 ({}), and there is no lock to run from",
            at.pin.url,
            f.why(&at)
        )
    );
}

// Fails if a lock of another pin is run from or its pin is left out of the line, which names it
// as the pin before it was changed.
#[test]
fn a_run_that_cannot_ask_names_the_pin_a_lock_of_another_pin_holds() {
    let f = Fixture::new();
    let at = f.at(Reference::Range("^1".into()), &f.gone());
    crate::test_fixtures::locked_at(
        Reference::Range("^0".into()),
        &at.pin.url,
        &"a".repeat(40),
        Some("0.1.0".into()),
        Some("0.1.0".into()),
    )
    .write(&f.lock, "widget")
    .unwrap();
    assert_eq!(
        f.refused(&at),
        format!(
            "widget: {} could not be asked for range ^1 ({}), and {} holds range ^0, the pin \
             before it was changed",
            at.pin.url,
            f.why(&at),
            f.lock()
        )
    );
}

// Fails if a lock that does not read is run from or written over, or its line words the lock's
// refusal other than the design's.
#[test]
fn a_lock_that_does_not_read_is_refused_by_the_designs_line() {
    let f = Fixture::new();
    f.remote.commit("one");
    f.remote.tag("v1");
    std::fs::write(&f.lock, "form = \"head\"\n").unwrap();
    assert_eq!(
        f.refused(&f.at(Reference::Tag("v1".into()), &f.remote.url())),
        format!(
            "widget: {} does not read: the lock has no value; `widget pin update` writes it again",
            f.lock()
        )
    );
}

// Fails if an engine kept from before a lock is run in silence, or the line names the pin's form
// and value other than the design's.
#[test]
fn an_engine_kept_from_before_a_lock_says_it_runs_until_a_run_with_the_network_locks() {
    let f = Fixture::new();
    let gone = f.gone();
    let toolchain = crate::cache::rustc_fingerprint(Some(&f.root));
    let key = crate::cache::compute_key(&gone, "tag:v1", &toolchain);
    let bin = crate::cache::builds_dir(&f.cache).join(key).join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join(T.engine_bin_name()), "kept").unwrap();
    assert_eq!(
        f.said(&f.at(Reference::Tag("v1".into()), &gone)),
        format!(
            "widget: {gone} could not be asked, so tag v1 runs the engine kept from before it was \
             locked; a run with the network locks it\n"
        )
    );
}
