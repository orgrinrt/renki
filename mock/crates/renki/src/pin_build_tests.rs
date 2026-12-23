//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! `pin build` and the build of a resolution handed over, the build itself
//! handed in, so nothing is compiled.

use std::cell::RefCell;
use std::path::PathBuf;

use super::*;
use crate::ask::{ASK_DEADLINE, ThisProcess};
use crate::built_table::Table;
use crate::cache::{builds_dir, compute_key, rustc_fingerprint};
use crate::manifest::{Pin, Reference};
use crate::pin::Resolved;
use crate::registry::{Registry, registry_path};
use crate::retry::BuildError;
use crate::revision::Revision;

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

const COMMIT: &str = "2222222222222222222222222222222222222222";

struct Fixture {
    dir:  tempfile::TempDir,
    at:   PinAt,
    said: RefCell<Vec<u8>>,
}

impl Fixture {
    fn new() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("repo")).unwrap();
        let at = PinAt {
            pin:       Pin {
                url:       "u".into(),
                reference: Reference::Branch("dev".into()),
            },
            lock:      dir.path().join("repo/widget.lock"),
            untracked: None,
            built:     Table::default(),
        };
        Fixture {
            dir,
            at,
            said: RefCell::default(),
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn with<R>(&self, f: impl FnOnce(&Having<'_, RefCell<Vec<u8>>>) -> R) -> R {
        let (cache, state, root) = (self.path("cache"), self.path("state"), self.path("repo"));
        f(&Having {
            tool:       &T,
            at:         &self.at,
            source:     PinSource::Config,
            cache_root: &cache,
            state_root: &state,
            root:       &root,
            workdir:    &root,
            say:        &self.said,
        })
    }

    /// The want of `text` asked for at `at`.
    fn want(&self, text: String, at: u64) -> Want {
        Want {
            key: self.key(),
            text,
            at,
        }
    }

    /// The engine of `want` had by `build`.
    fn have(&self, want: &Want, build: impl Build) -> Result<(), String> {
        let asking = Asking::new(&ThisProcess, ASK_DEADLINE);
        let apart = Apart::of(&self.path("cache"), &self.path("repo"));
        self.with(|h| h.wanted(want, &apart, &asking, build))
    }

    fn said(&self) -> String {
        String::from_utf8(self.said.borrow().clone()).unwrap()
    }

    fn key(&self) -> String {
        compute_key("u", COMMIT, &rustc_fingerprint(Some(&self.path("repo"))))
    }

    /// When the engine of the checkout's row was wanted.
    fn wanted(&self) -> u64 {
        Registry::load(&registry_path(&self.path("state"))).consumers[0].wanted
    }

    /// The row's key of the checkout, as the registry has it.
    fn row(&self) -> Option<String> {
        let root = self.path("repo").display().to_string();
        Registry::load(&registry_path(&self.path("state")))
            .consumers
            .into_iter()
            .find(|c| c.root == root)
            .map(|c| c.key)
    }
}

fn lock_of(branch: &str) -> Locked {
    Locked::new(
        Reference::Branch(branch.into()),
        "u",
        Revision::as_written(COMMIT),
        None,
        None,
    )
}

/// A build that leaves an engine under its key.
fn builds(
    _: &Tool,
    cache: &Path,
    key: &str,
    _: &Resolved,
    _: &Path,
) -> Result<PathBuf, BuildError> {
    let bin = builds_dir(cache).join(key).join("bin/engine");
    std::fs::create_dir_all(bin.parent().unwrap()).unwrap();
    std::fs::write(&bin, "built").unwrap();
    Ok(bin)
}

/// A build cargo refuses, leaving the target it compiled in.
fn refuses(
    _: &Tool,
    cache: &Path,
    key: &str,
    _: &Resolved,
    _: &Path,
) -> Result<PathBuf, BuildError> {
    std::fs::create_dir_all(builds_dir(cache).join(key).join("target")).unwrap();
    Err(BuildError::Refused("cargo said no".into()))
}

// Fails if the build of a run is of another commit than the one asked for, writes the lock, or is not
// the engine that stands in next.
#[test]
fn a_want_is_built_and_stands_in_next_with_no_lock_written() {
    let f = Fixture::new();
    let want = f.want(lock_of("dev").render("widget"), crate::now_millis());
    assert_eq!(f.have(&want, builds), Ok(()));
    assert_eq!(f.row(), Some(f.key()));
    assert!(
        !f.at.lock.exists(),
        "the run that finds it kept writes the lock"
    );
}

// Fails if a refused build is no failure, or if its directory stays with no engine in it.
#[test]
fn a_refused_build_is_a_failure_and_its_directory_goes() {
    let f = Fixture::new();
    let want = f.want(lock_of("dev").render("widget"), 1);
    assert_eq!(f.have(&want, refuses), Err("cargo said no".to_owned()));
    assert!(!builds_dir(&f.path("cache")).join(f.key()).exists());
    assert_eq!(f.row(), None);
}

// Fails if a build that could not start takes away what a killed one compiled.
#[test]
fn a_build_that_did_not_start_keeps_what_was_compiled() {
    let f = Fixture::new();
    let target = builds_dir(&f.path("cache")).join(f.key()).join("target");
    std::fs::create_dir_all(&target).unwrap();
    let want = f.want(lock_of("dev").render("widget"), 1);
    let refused = f.have(&want, |_: &_, _: &_, _: &_, _: &_, _: &_| {
        Err(BuildError::NotStarted("no cargo".into()))
    });
    assert_eq!(refused, Err("no cargo".to_owned()));
    assert!(target.is_dir());
}

// Fails if a resolution of a pin the checkout moved on from is built or is a failure, or if text that
// is no lock is none.
#[test]
fn a_want_of_another_pin_is_not_built_and_is_no_failure() {
    let f = Fixture::new();
    let never = |_: &_, _: &_, _: &_, _: &_, _: &_| panic!("built");
    let want = f.want(lock_of("other").render("widget"), 1);
    assert_eq!(f.have(&want, never), Ok(()));
    assert_eq!(
        f.said(),
        "widget: the resolution asked for is of branch other, and the pin is branch dev now, so \
         nothing is built\n"
    );
    let refused = f.have(&f.want("no lock".into(), 1), never).unwrap_err();
    assert!(
        refused.starts_with("widget: the resolution asked for: "),
        "{refused}"
    );
}

/// An engine kept as `key`, as a run of the checkout on it records it, wanted at `wanted`.
fn ran_on(f: &Fixture, key: &str, wanted: u64) {
    let pin = f.at.pin.clone();
    f.with(|h| {
        h.recorded(
            &Built {
                resolved:  Resolved::had(pin, COMMIT, Revision::as_written(COMMIT), COMMIT),
                toolchain: String::new(),
                key:       key.to_owned(),
                bin:       PathBuf::new(),
                from:      crate::start::EngineFrom::Source,
            },
            wanted,
        );
    });
}

// Fails if a build puts its engine over the one a run had since it was asked for, or leaves its own to
// nobody where what the checkout had was wanted before, was only standing in, or was wanted at a time
// that has not come.
#[test]
fn a_build_takes_the_row_of_what_was_wanted_no_later() {
    let other = "fedcba9876543210";
    let now = crate::now_millis();
    let asked = now - 60_000;
    for (wanted, taken, why) in [
        (asked + 1, false, "a run had its own engine since"),
        (asked, true, "both in one moment"),
        (asked - 1, true, "the engine before"),
        (0, true, "one that only stood in"),
        (now + 3_600_000, true, "the clock was set back"),
    ] {
        let f = Fixture::new();
        let want = f.want(lock_of("dev").render("widget"), asked);
        let answer = f.have(
            &want,
            |t: &Tool, cache: &Path, key: &str, r: &Resolved, root: &Path| {
                // Recorded while this one builds, whatever the row said when it started.
                ran_on(&f, other, wanted);
                builds(t, cache, key, r, root)
            },
        );
        assert_eq!(answer, Ok(()));
        let named = if taken { f.key() } else { other.to_owned() };
        assert_eq!(f.row(), Some(named), "{why}");
    }
}

// Fails if the verb that waits is answered by an engine standing in, leaves the lock unwritten where a
// run writes it, or says nothing of what it had.
#[test]
fn the_verb_has_the_pins_own_engine_and_says_so() {
    let f = Fixture::new();
    lock_of("dev").write(&f.at.lock, "widget").unwrap();
    let asking = Asking::new(&ThisProcess, ASK_DEADLINE);
    let before = crate::now_millis();
    let line = f.with(|h| h.waited_for(&asking, builds));
    assert_eq!(
        line,
        Ok(format!(
            "widget: the pin branch dev has its engine, {COMMIT} at {COMMIT}"
        ))
    );
    assert_eq!(f.row(), Some(f.key()));
    assert!((before ..= crate::now_millis()).contains(&f.wanted()));
    let refused = Fixture::new();
    lock_of("dev").write(&refused.at.lock, "widget").unwrap();
    let answer = refused.with(|h| h.waited_for(&asking, refuses));
    assert!(answer.unwrap_err().starts_with("cargo said no"));
}

// Fails if the log of a build whose commit the remote no longer has leaves out how the lock is put
// right, or says it of a commit no lock holds.
#[test]
fn a_want_of_a_commit_the_remote_has_lost_says_how_the_lock_is_put_right() {
    let remote = crate::test_remote::Remote::new();
    remote.commit("one");
    let mut f = Fixture::new();
    f.at.pin.url = remote.url();
    let lock = Locked::new(
        Reference::Branch("dev".into()),
        &remote.url(),
        Revision::as_written(COMMIT),
        None,
        None,
    );
    let want = f.want(lock.render("widget"), 1);
    assert_eq!(f.have(&want, refuses), Err("cargo said no".to_owned()));
    lock.write(&f.at.lock, "widget").unwrap();
    assert_eq!(
        f.have(&want, refuses),
        Err(format!(
            "cargo said no\nwidget: {} holds {COMMIT}, which {} does not have, so it cannot be \
             built; `widget pin update` resolves branch dev again",
            f.at.lock.display(),
            remote.url()
        ))
    );
}

// Fails if an engine asked for before a run had another, and again after it while it was built, is
// left to nobody.
#[test]
fn a_build_asked_for_again_takes_the_row_of_a_run_in_between() {
    let f = Fixture::new();
    let text = lock_of("dev").render("widget");
    let apart = Apart::of(&f.path("cache"), &f.path("repo"));
    let want = f.want(text.clone(), 1);
    let answer = f.have(
        &want,
        |t: &Tool, cache: &Path, key: &str, r: &Resolved, root: &Path| {
            ran_on(&f, "fedcba9876543210", crate::now_millis());
            apart.want(&want.key, &text).unwrap();
            builds(t, cache, key, r, root)
        },
    );
    assert_eq!(answer, Ok(()));
    assert_eq!(f.row(), Some(f.key()));
}
