//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! `pin update` against a local bare repository as the remote, the build handed in as a function
//! so no test runs `cargo`: the engine is had before the lock is written, a refused build leaves
//! the lock, and the engine is never run.

use std::cell::RefCell;
use std::path::PathBuf;

use super::*;
use crate::ask::{ASK_DEADLINE, ThisProcess};
use crate::manifest::{Pin, Reference};
use crate::resolution::PinAt;
use crate::retry::BuildError;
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

struct Fixture {
    remote: Remote,
    cache:  PathBuf,
    root:   PathBuf,
    lock:   PathBuf,
}

impl Fixture {
    fn new() -> Fixture {
        let remote = Remote::new();
        let cache = remote.scratch("cache");
        let root = remote.scratch("repo");
        let lock = crate::lock::lock_path(&root.join("widget.toml"));
        Fixture {
            remote,
            cache,
            root,
            lock,
        }
    }

    fn at(&self, reference: Reference) -> PinAt {
        PinAt {
            pin:       Pin {
                url: self.remote.url(),
                reference,
            },
            lock:      self.lock.clone(),
            untracked: None,
            built:     Default::default(),
        }
    }

    fn range(&self) -> PinAt {
        self.at(Reference::Range("^0.4".into()))
    }

    fn lock_at(&self, reference: Reference, commit: &str, tag: &str) {
        // A lock holds a version only for a version or a range.
        let version = matches!(reference, Reference::Version(_) | Reference::Range(_))
            .then(|| tag.to_string());
        crate::test_fixtures::locked_at(
            reference,
            &self.remote.url(),
            commit,
            Some(tag.to_string()),
            version,
        )
        .write(&self.lock, "widget")
        .unwrap();
    }

    /// A commit tagged `name` on the remote, answering the commit.
    fn release(&self, name: &str) -> String {
        let commit = self.remote.commit(name);
        self.remote.tag(name);
        commit
    }

    fn update(&self, at: &PinAt, build: impl Build) -> Result<String, String> {
        updated(
            &T,
            at,
            &self.cache,
            &self.root,
            &Asking::new(&ThisProcess, ASK_DEADLINE),
            &crate::say::stderr(),
            build,
        )
    }

    fn locked(&self) -> Option<Locked> {
        Locked::read(&self.lock).unwrap()
    }
}

/// What a build was asked, and what the lock held when it was asked.
struct Seen {
    builds: RefCell<Vec<(String, Option<String>)>>,
}

impl Seen {
    fn new() -> Seen {
        Seen {
            builds: RefCell::new(Vec::new()),
        }
    }

    /// A build answering `answer` that notes the label it was asked for and the lock then.
    fn build<'a>(
        &'a self,
        f: &'a Fixture,
        answer: Result<(), BuildError>,
    ) -> impl FnMut(&Tool, &Path, &str, &crate::pin::Resolved, &Path) -> Result<PathBuf, BuildError> + 'a
    {
        move |_, _, key, resolved, _| {
            let held = Locked::read(&f.lock)
                .ok()
                .flatten()
                .map(|l| l.commit().to_string());
            self.builds
                .borrow_mut()
                .push((resolved.label().to_string(), held));
            answer
                .clone()
                .map(|()| PathBuf::from(format!("built/{key}")))
        }
    }
}

// Fails if the lock is written before the engine for the new commit is had (the build reads the
// lock as it was), or the line is not the design's, or the lock does not hold the new commit.
#[test]
fn update_has_the_engine_first_then_moves_the_lock() {
    let f = Fixture::new();
    let first = f.release("0.4.1");
    f.lock_at(Reference::Range("^0.4".into()), &first, "0.4.1");
    let second = f.release("0.4.2");
    let seen = Seen::new();
    let said = f.update(&f.range(), seen.build(&f, Ok(()))).unwrap();
    assert_eq!(
        said,
        format!(
            "widget: {} moved from 0.4.1 at {first} to 0.4.2 at {second}",
            f.lock.display()
        )
    );
    assert_eq!(*seen.builds.borrow(), [("0.4.2".to_string(), Some(first))]);
    let held = f.locked().unwrap();
    assert_eq!(
        (held.commit().as_str(), held.tag(), held.version()),
        (second.as_str(), Some("0.4.2"), Some("0.4.2"))
    );
}

// Fails if a refused build moves the lock or goes unsaid, or if the lock named is not the one
// still held.
#[test]
fn a_refused_build_leaves_the_lock_and_says_so() {
    let f = Fixture::new();
    let first = f.release("0.4.1");
    f.lock_at(Reference::Range("^0.4".into()), &first, "0.4.1");
    let second = f.release("0.4.2");
    let before = std::fs::read(&f.lock).unwrap();
    let seen = Seen::new();
    let err = f
        .update(
            &f.range(),
            seen.build(&f, Err(BuildError::Refused("broke".into()))),
        )
        .unwrap_err();
    assert_eq!(
        err,
        format!(
            "broke\nwidget: 0.4.2 at {second} did not build, so {} still holds 0.4.1 at {first}",
            f.lock.display()
        )
    );
    assert_eq!(std::fs::read(&f.lock).unwrap(), before, "the lock moved");
}

// Fails if an update with nothing newer builds, writes, or says anything but the design's line.
#[test]
fn a_lock_already_at_the_newest_is_said_so_and_nothing_is_built_or_written() {
    let f = Fixture::new();
    let first = f.release("0.4.1");
    f.lock_at(Reference::Range("^0.4".into()), &first, "0.4.1");
    let before = std::fs::read(&f.lock).unwrap();
    let seen = Seen::new();
    let said = f.update(&f.range(), seen.build(&f, Ok(()))).unwrap();
    assert_eq!(
        said,
        format!(
            "widget: {} already holds the newest of range ^0.4, 0.4.1 at {first}",
            f.lock.display()
        )
    );
    assert!(
        seen.builds.borrow().is_empty(),
        "an engine was had for nothing"
    );
    assert_eq!(std::fs::read(&f.lock).unwrap(), before);
}

// Fails if an update with no lock writes none, or says the line of a moved lock, or does not
// have the engine first.
#[test]
fn with_no_lock_update_locks_the_pin_after_its_engine() {
    let f = Fixture::new();
    let first = f.release("0.4.1");
    let seen = Seen::new();
    let said = f.update(&f.range(), seen.build(&f, Ok(()))).unwrap();
    assert!(
        said.starts_with("widget: locked range ^0.4 to 0.4.1 at "),
        "{said}"
    );
    assert_eq!(*seen.builds.borrow(), [("0.4.1".to_string(), None)]);
    assert_eq!(f.locked().unwrap().commit().as_str(), first);
}

// Fails if a refused build with no lock writes one, or says it holds one.
#[test]
fn a_refused_build_with_no_lock_writes_none() {
    let f = Fixture::new();
    f.release("0.4.1");
    let seen = Seen::new();
    let err = f
        .update(
            &f.range(),
            seen.build(&f, Err(BuildError::Refused("broke".into()))),
        )
        .unwrap_err();
    assert!(
        err.ends_with("did not build, so no lock was written"),
        "{err}"
    );
    assert!(!f.lock.exists());
}

// Fails if a lock of another pin is not replaced with the line that says what it held.
#[test]
fn a_lock_of_another_pin_is_replaced_and_says_what_it_held() {
    let f = Fixture::new();
    let first = f.release("0.4.1");
    f.lock_at(Reference::Range("^0.3".into()), &"b".repeat(40), "0.3.0");
    let seen = Seen::new();
    let said = f.update(&f.range(), seen.build(&f, Ok(()))).unwrap();
    assert!(
        said.starts_with("widget: the pin is now range ^0.4, and ")
            && said.contains("held range ^0.3; locked to 0.4.1 at "),
        "{said}"
    );
    assert_eq!(f.locked().unwrap().commit().as_str(), first);
}

// Fails if a lock that does not read stops the update, which writes it again.
#[test]
fn a_lock_that_does_not_read_is_written_again() {
    let f = Fixture::new();
    let first = f.release("0.4.1");
    std::fs::write(&f.lock, "this is not a lock").unwrap();
    let seen = Seen::new();
    f.update(&f.range(), seen.build(&f, Ok(()))).unwrap();
    assert_eq!(f.locked().unwrap().commit().as_str(), first);
}

// Fails if a remote that cannot be asked moves or empties the lock, or the refusal does not say
// the lock is left.
#[test]
fn a_remote_that_cannot_be_asked_leaves_the_lock() {
    let f = Fixture::new();
    let gone = f
        .remote
        .scratch("gone")
        .join("remote.git")
        .display()
        .to_string();
    let reference = Reference::Range("^0.4".into());
    crate::test_fixtures::locked_at(reference.clone(), &gone, &"a".repeat(40), None, None)
        .write(&f.lock, "widget")
        .unwrap();
    let before = std::fs::read(&f.lock).unwrap();
    let at = PinAt {
        pin:       Pin {
            url: gone,
            reference,
        },
        lock:      f.lock.clone(),
        untracked: None,
        built:     Default::default(),
    };
    let seen = Seen::new();
    let err = f.update(&at, seen.build(&f, Ok(()))).unwrap_err();
    assert!(err.contains("could not be asked for range ^0.4"), "{err}");
    assert!(err.ends_with("is left as it is"), "{err}");
    assert_eq!(std::fs::read(&f.lock).unwrap(), before);
    assert!(seen.builds.borrow().is_empty());
}

// Fails if a pin from a layer git does not track is given a lock.
#[test]
fn a_pin_from_an_untracked_layer_has_no_lock_to_move() {
    let f = Fixture::new();
    f.release("0.4.1");
    let mut at = f.range();
    at.untracked = Some("widget.local.toml".into());
    let seen = Seen::new();
    let err = f.update(&at, seen.build(&f, Ok(()))).unwrap_err();
    assert!(
        err.contains("widget.local.toml, which git does not track"),
        "{err}"
    );
    assert!(!f.lock.exists());
    assert!(seen.builds.borrow().is_empty());
}

// Fails if a registry build is named by the tag the lock will hold and not by its version, as a run
// names it, or if what the lock held is named by anything but its tag.
#[test]
fn a_registry_build_is_named_by_its_version_and_what_a_lock_held_by_its_tag() {
    const V: Tool = Tool {
        version_source: crate::tool::VersionSource::RegistryThenGitTag,
        hooks: crate::tool::Hooks {
            version_tags: Some(|v| vec![format!("v{v}")]),
            ..crate::tool::Hooks::NONE
        },
        ..T
    };
    let f = Fixture::new();
    let first = f.release("v0.4.1");
    crate::test_fixtures::locked_at(
        Reference::Range("^0.4".into()),
        &f.remote.url(),
        &first,
        Some("v0.4.1".into()),
        Some("0.4.1".into()),
    )
    .write(&f.lock, "widget")
    .unwrap();
    let second = f.release("v0.4.2");
    let seen = Seen::new();
    let said = updated(
        &V,
        &f.range(),
        &f.cache,
        &f.root,
        &Asking::new(&ThisProcess, ASK_DEADLINE),
        &crate::say::stderr(),
        seen.build(&f, Ok(())),
    )
    .unwrap();
    assert_eq!(
        said,
        format!(
            "widget: {} moved from v0.4.1 at {first} to 0.4.2 at {second}",
            f.lock.display()
        )
    );
    assert_eq!(
        seen.builds.borrow()[0].0,
        "0.4.2",
        "the registry is built first"
    );
}

// Fails if what a lock held with no tag is named by anything but its commit.
#[test]
fn what_a_lock_held_with_no_tag_is_named_by_its_commit() {
    let f = Fixture::new();
    let first = f.remote.commit("one");
    let at = f.at(Reference::Branch("dev".into()));
    crate::test_fixtures::locked_at(at.pin.reference.clone(), &at.pin.url, &first, None, None)
        .write(&f.lock, "widget")
        .unwrap();
    let second = f.remote.commit("two");
    let seen = Seen::new();
    let err = f
        .update(
            &at,
            seen.build(&f, Err(BuildError::Refused("broke".into()))),
        )
        .unwrap_err();
    assert_eq!(
        err,
        format!(
            "broke\nwidget: {second} at {second} did not build, so {} still holds {first} at {first}",
            f.lock.display()
        )
    );
}

// Fails if a tag that moved is not moved to in the lock by update, which is the one act that
// moves a locked tag.
#[test]
fn a_tag_that_moved_is_moved_to_by_update_alone() {
    let f = Fixture::new();
    let first = f.release("v1");
    f.lock_at(Reference::Tag("v1".into()), &first, "v1");
    let second = f.release("v1");
    let seen = Seen::new();
    let said = f
        .update(&f.at(Reference::Tag("v1".into())), seen.build(&f, Ok(())))
        .unwrap();
    assert!(
        said.contains(&format!("moved from v1 at {first} to v1 at {second}")),
        "{said}"
    );
    assert_eq!(f.locked().unwrap().commit().as_str(), second);
}
