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
const NOW: u64 = 1_800_000_000;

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

    fn apart(&self) -> Apart {
        Apart::of(&self.path("cache"), &self.key())
    }

    fn key(&self) -> String {
        compute_key("u", COMMIT, &rustc_fingerprint(Some(&self.path("repo"))))
    }

    /// The row's key of the checkout, as the registry has it.
    fn row(&self) -> Option<String> {
        key_of(&self.path("state"), &self.path("repo"))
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

// Fails if the build of a run is of another commit than the one handed over, writes the lock, leaves
// its log or mark, or is not the engine that stands in next.
#[test]
fn a_resolution_handed_over_is_built_and_stands_in_next_with_no_lock_written() {
    let f = Fixture::new();
    f.apart().failed(NOW - 7200);
    let text = lock_of("dev").render("widget");
    assert_eq!(f.with(|h| h.handed(&text, NOW, builds)), Ok(()));
    assert_eq!(f.row(), Some(f.key()));
    assert!(
        !f.at.lock.exists(),
        "the run that finds it kept writes the lock"
    );
    assert!(!f.apart().failed_lately(NOW - 7200));
}

// Fails if a refused build is not marked, so every run starts it again, or if its directory stays with
// no engine in it.
#[test]
fn a_refused_build_is_marked_and_its_directory_goes() {
    let f = Fixture::new();
    let text = lock_of("dev").render("widget");
    let refused = f.with(|h| h.handed(&text, NOW, refuses));
    assert_eq!(refused, Err("cargo said no".to_owned()));
    assert!(f.apart().failed_lately(NOW));
    assert!(!builds_dir(&f.path("cache")).join(f.key()).exists());
    assert_eq!(f.row(), None);
}

// Fails if a build that could not start takes away what a killed one compiled, or is not marked.
#[test]
fn a_build_that_did_not_start_is_marked_and_keeps_what_was_compiled() {
    let f = Fixture::new();
    let target = builds_dir(&f.path("cache")).join(f.key()).join("target");
    std::fs::create_dir_all(&target).unwrap();
    let text = lock_of("dev").render("widget");
    let refused = f.with(|h| {
        h.handed(&text, NOW, |_: &_, _: &_, _: &_, _: &_, _: &_| {
            Err(BuildError::NotStarted("no cargo".into()))
        })
    });
    assert_eq!(refused, Err("no cargo".to_owned()));
    assert!(target.is_dir());
    assert!(f.apart().failed_lately(NOW));
}

// Fails if a resolution of another pin, or text that is no lock, is built.
#[test]
fn a_resolution_of_another_pin_is_not_built() {
    let f = Fixture::new();
    let never = |_: &_, _: &_, _: &_, _: &_, _: &_| panic!("built");
    let text = lock_of("other").render("widget");
    assert_eq!(
        f.with(|h| h.handed(&text, NOW, never)),
        Err(
            "widget: the resolution handed over is of branch other, and the pin is branch dev now, \
             so nothing is built"
                .to_owned()
        )
    );
    let refused = f.with(|h| h.handed("no lock", NOW, never)).unwrap_err();
    assert!(
        refused.starts_with("the resolution handed over: "),
        "{refused}"
    );
}

// Fails if a build whose checkout moved on while it ran puts its engine over the one a run had since.
#[test]
fn a_build_does_not_take_the_row_a_run_moved_while_it_ran() {
    let f = Fixture::new();
    let text = lock_of("dev").render("widget");
    let other = "fedcba9876543210";
    let answer = f.with(|h| {
        h.handed(
            &text,
            NOW,
            |t: &Tool, cache: &Path, key: &str, r: &Resolved, root: &Path| {
                // A run of the checkout on another engine, while this one builds.
                let built = Built {
                    resolved:  r.clone(),
                    toolchain: String::new(),
                    key:       other.to_owned(),
                    bin:       PathBuf::new(),
                    from:      crate::start::EngineFrom::Source,
                };
                h.recorded(&built, None);
                builds(t, cache, key, r, root)
            },
        )
    });
    assert_eq!(answer, Ok(()));
    assert_eq!(f.row().as_deref(), Some(other));
}

// Fails if the verb that waits is answered by an engine standing in, leaves the lock unwritten where a
// run writes it, or says nothing of what it had.
#[test]
fn the_verb_has_the_pins_own_engine_and_says_so() {
    let f = Fixture::new();
    lock_of("dev").write(&f.at.lock, "widget").unwrap();
    let asking = Asking::new(&ThisProcess, ASK_DEADLINE);
    let line = f.with(|h| h.waited_for(&asking, builds));
    assert_eq!(
        line,
        Ok(format!(
            "widget: the pin branch dev has its engine, {COMMIT} at {COMMIT}"
        ))
    );
    assert_eq!(f.row(), Some(f.key()));
    let refused = Fixture::new();
    lock_of("dev").write(&refused.at.lock, "widget").unwrap();
    let answer = refused.with(|h| h.waited_for(&asking, refuses));
    assert!(answer.unwrap_err().starts_with("cargo said no"));
}
