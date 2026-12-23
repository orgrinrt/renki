//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! Which engine stands in for the pin's, over rows and engines written for the
//! test, the start of the build handed in, so nothing is built or started.

use std::cell::RefCell;

use super::*;
use crate::built_table::Table;
use crate::cache::{builds_dir, compute_key, rustc_fingerprint};
use crate::pin_source::PinSource;
use crate::registry::{Ran, had_apart};
use crate::resolution::{Asking, Had, Means, PinAt, had};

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

/// The commit of the engine had before, and the one the lock names now.
const BEFORE: &str = "1111111111111111111111111111111111111111";
const NOW_AT: &str = "2222222222222222222222222222222222222222";
const NOW: u64 = 1_800_000_000;

fn dev() -> Reference {
    Reference::Branch("dev".into())
}

/// A checkout, a cache and a state, with the lock of `dev` naming [`NOW_AT`], whose engine is not
/// kept.
struct Fixture {
    dir:       tempfile::TempDir,
    root:      PathBuf,
    said:      RefCell<Vec<u8>>,
    /// The resolution each start of a build was handed.
    started:   RefCell<Vec<String>>,
    /// How many builds were made here.
    built:     RefCell<usize>,
    toolchain: String,
}

impl Fixture {
    fn new() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("repo");
        std::fs::create_dir_all(&root).unwrap();
        let toolchain = rustc_fingerprint(Some(&root));
        Fixture {
            root,
            toolchain,
            dir,
            said: RefCell::default(),
            started: RefCell::default(),
            built: RefCell::default(),
        }
    }

    fn at(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    /// An engine kept for `pin` at `commit`, had by the checkout at `root` as `row` says.
    fn had(&self, root: &Path, reference: Reference, row: Row<'_>) -> PathBuf {
        let pin = Pin {
            url: row.url.to_owned(),
            reference,
        };
        let toolchain = row.toolchain.unwrap_or(&self.toolchain);
        let key = compute_key(&pin.url, row.commit, toolchain);
        let bin = builds_dir(&self.at("cache")).join(&key).join("bin/engine");
        std::fs::create_dir_all(bin.parent().unwrap()).unwrap();
        std::fs::write(&bin, row.commit).unwrap();
        let built = Built {
            resolved: Resolved::had(
                pin.clone(),
                row.commit,
                Revision::as_written(row.commit),
                row.commit,
            ),
            toolchain: toolchain.to_owned(),
            key,
            bin: bin.clone(),
            from: row.from,
        };
        let before = crate::registry::key_of(&self.at("state"), root);
        had_apart(
            &self.at("state"),
            &Ran {
                root,
                workdir: root,
                pin: &pin,
                source: PinSource::Config,
                untracked: row.untracked,
                built: &built,
            },
            before.as_deref(),
        );
        bin
    }

    fn pin_at(&self, reference: Reference, untracked: bool) -> PinAt {
        PinAt {
            pin:       Pin {
                url: "u".into(),
                reference,
            },
            lock:      self.root.join("widget.lock"),
            untracked: untracked.then(|| "widget.local.toml".to_owned()),
            built:     Table::default(),
        }
    }

    /// The run of a pin of `reference` whose lock names [`NOW_AT`]: the engine it comes to, by the
    /// commit written in its file, `here` for one built in the foreground.
    fn run(&self, reference: Reference) -> String {
        self.run_with(reference, true, |_, _, _, text, held| {
            self.started.borrow_mut().push(text.to_owned());
            drop(held);
            Ok(())
        })
    }

    fn run_with(&self, reference: Reference, able: bool, start: impl Start) -> String {
        let at = self.pin_at(reference.clone(), false);
        Locked::new(reference, "u", Revision::as_written(NOW_AT), None, None)
            .write(&at.lock, "widget")
            .unwrap();
        self.resolved(&at, able, start).unwrap()
    }

    fn resolved(&self, at: &PinAt, able: bool, start: impl Start) -> Result<String, String> {
        let state = self.at("state");
        let unkept = StandsIn {
            state_root: &state,
            untracked: at.untracked.is_some(),
            able,
            now: NOW,
            start,
        };
        let asking = Asking::new(&crate::ask::ThisProcess, std::time::Duration::from_secs(5));
        let build = |_: &Tool, cache: &Path, key: &str, _: &Resolved, _: &Path| {
            *self.built.borrow_mut() += 1;
            let bin = builds_dir(cache).join(key).join("bin/engine");
            std::fs::create_dir_all(bin.parent().unwrap()).unwrap();
            std::fs::write(&bin, "here").unwrap();
            Ok(bin)
        };
        let cache = self.at("cache");
        let means = Means {
            build,
            unkept: &unkept,
        };
        let had = had(&T, at, &cache, &self.root, &asking, &self.said, means)?;
        let built = match had {
            Had::Pinned(built) => *built,
            Had::StandIn(StandIn(built)) => built,
        };
        Ok(std::fs::read_to_string(built.bin).unwrap())
    }

    fn said(&self) -> String {
        String::from_utf8(self.said.borrow().clone()).unwrap()
    }
}

/// What a row is written of, each field the ordinary case unless a test changes it.
struct Row<'a> {
    commit:    &'a str,
    url:       &'a str,
    untracked: bool,
    toolchain: Option<&'a str>,
    from:      EngineFrom,
}

const ROW: Row<'_> = Row {
    commit:    BEFORE,
    url:       "u",
    untracked: false,
    toolchain: None,
    from:      EngineFrom::Source,
};

// Fails if the run waits for a build where an engine had before may stand in, says nothing, starts no
// build or one of another commit, or writes the lock.
#[test]
fn the_engine_had_before_runs_while_the_pins_is_built_apart() {
    let f = Fixture::new();
    f.had(&f.root, dev(), ROW);
    assert_eq!(f.run(dev()), BEFORE);
    assert_eq!(*f.built.borrow(), 0, "nothing is built in the foreground");
    let started = f.started.borrow();
    let handed = Locked::parse(&started[0]).unwrap();
    assert_eq!(started.len(), 1);
    assert_eq!(handed.commit().as_str(), NOW_AT);
    assert_eq!(
        f.said(),
        format!(
            "widget: the pin branch dev is at {NOW_AT}, which is being built; running the engine at \
             {BEFORE} until it is; `widget pin build` waits for it\n"
        )
    );
}

// Fails if a second run starts a second build, waits for the first, or runs another engine.
#[test]
fn a_run_while_the_build_is_under_way_starts_none_and_says_the_same() {
    let f = Fixture::new();
    f.had(&f.root, dev(), ROW);
    let key = compute_key("u", NOW_AT, &f.toolchain);
    let _under_way = Apart::of(&f.at("cache"), &key).take().unwrap().unwrap();
    assert_eq!(f.run(dev()), BEFORE);
    assert!(f.started.borrow().is_empty());
    assert!(
        f.said().contains("which is being built; running"),
        "{}",
        f.said()
    );
}

// Fails if a commit that did not build is built again by every run, or its failure is not said with
// its log, or if it is never tried again.
#[test]
fn a_commit_that_did_not_build_is_said_and_not_started_again_for_an_hour() {
    let f = Fixture::new();
    f.had(&f.root, dev(), ROW);
    let apart = Apart::of(&f.at("cache"), &compute_key("u", NOW_AT, &f.toolchain));
    apart.failed(NOW - 60);
    assert_eq!(f.run(dev()), BEFORE);
    assert!(f.started.borrow().is_empty());
    let line = format!(
        "is at {NOW_AT}, which did not build ({} says why); running the engine at {BEFORE}; `widget \
         pin build` tries again\n",
        apart.log().display()
    );
    assert!(f.said().ends_with(&line), "{}", f.said());
    apart.failed(NOW - crate::apart::AGAIN_AFTER);
    assert_eq!(f.run(dev()), BEFORE);
    assert_eq!(f.started.borrow().len(), 1, "an hour later it is tried");
}

// Fails if a build that could not be started fails the run, or is not said with why.
#[test]
fn a_build_that_could_not_be_started_is_said_and_the_engine_runs() {
    let f = Fixture::new();
    f.had(&f.root, dev(), ROW);
    let ran = f.run_with(dev(), true, |_, _, _, _, _| Err("no room".to_owned()));
    assert_eq!(ran, BEFORE);
    let line = "which could not be set building (no room); running the engine at";
    assert!(f.said().contains(line), "{}", f.said());
}

// Fails if an engine stands in that a rule keeps out, so a run is on another program, another
// machine's override, another compiler's build, or an engine nothing is known of.
#[test]
fn an_engine_a_rule_keeps_out_does_not_stand_in() {
    let kept_out: [(&str, Reference, Row<'_>); 4] = [
        ("another url", dev(), Row {
            url: "elsewhere",
            ..ROW
        }),
        (
            "an override of another pin",
            Reference::Branch("mine".into()),
            Row {
                untracked: true,
                ..ROW
            },
        ),
        ("another toolchain", dev(), Row {
            toolchain: Some("older"),
            ..ROW
        }),
        ("no commit", dev(), Row {
            commit: "",
            ..ROW
        }),
    ];
    for (why, reference, row) in kept_out {
        let f = Fixture::new();
        f.had(&f.root, reference, row);
        assert_eq!(f.run(dev()), "here", "{why}");
        assert!(f.started.borrow().is_empty(), "{why}");
    }
}

// Fails if the engine of a version before does not stand in for the version a pull brought, or a built
// file is held to a toolchain no part of it was made by.
#[test]
fn another_tracked_pin_of_the_checkout_and_a_built_file_stand_in() {
    let f = Fixture::new();
    f.had(&f.root, Reference::Tag("v1".into()), ROW);
    assert_eq!(f.run(dev()), BEFORE);
    let f = Fixture::new();
    f.had(&f.root, dev(), Row {
        toolchain: Some(""),
        from: EngineFrom::Built,
        ..ROW
    });
    assert_eq!(f.run(dev()), BEFORE);
}

// Fails if an engine whose file is gone stands in, so the run starts nothing at all.
#[test]
fn an_engine_that_is_gone_does_not_stand_in() {
    let f = Fixture::new();
    std::fs::remove_file(f.had(&f.root, dev(), ROW)).unwrap();
    assert_eq!(f.run(dev()), "here");
}

// Fails if anything stands in inside a build script, or for a tool with no verb to build by.
#[test]
fn nothing_stands_in_where_no_build_may_be_started() {
    let f = Fixture::new();
    f.had(&f.root, dev(), ROW);
    let ran = f.run_with(dev(), false, |_, _, _, _, _| panic!("a build was started"));
    assert_eq!(ran, "here");
}

fn git(at: &Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args(args)
        .current_dir(at)
        .output()
        .expect("git did not run");
    assert!(out.status.success(), "git {args:?}");
}

/// The fixture with its root a linked worktree of `main`, beside another, `second`.
fn in_a_worktree() -> Fixture {
    let mut f = Fixture::new();
    let main = f.at("main");
    std::fs::create_dir(&main).unwrap();
    git(&main, &["init", "-q"]);
    git(&main, &["commit", "-q", "--allow-empty", "-m", "one"]);
    git(&main, &["worktree", "add", "-q", "../tree"]);
    git(&main, &["worktree", "add", "-q", "../second"]);
    f.root = f.at("tree");
    f
}

// Fails if a fresh worktree waits for a build where another checkout had an engine for the very pin,
// takes one had for another pin there, or takes one from a repository that is not its own.
#[test]
fn a_fresh_worktree_takes_the_engine_another_checkout_had_for_the_very_pin() {
    let f = in_a_worktree();
    f.had(&f.at("main"), dev(), ROW);
    assert_eq!(f.run(dev()), BEFORE);
    let f = in_a_worktree();
    f.had(&f.at("second"), Reference::Tag("v1".into()), ROW);
    assert_eq!(f.run(dev()), "here", "another pin of another checkout");
    let f = in_a_worktree();
    let stranger = f.at("stranger");
    std::fs::create_dir(&stranger).unwrap();
    f.had(&stranger, dev(), ROW);
    assert_eq!(f.run(dev()), "here", "another repository");
}

// Fails if a run whose remote does not answer is refused where an engine of the very pin is kept, runs
// one of another pin, or sets something building with no commit to build.
#[test]
fn with_no_remote_only_an_engine_of_the_very_pin_stands_in() {
    let start = |_: &Apart, _: &Tool, _: &Path, _: &str, _: BuildLock| panic!("nothing to build");
    let f = Fixture::new();
    f.had(&f.root, dev(), ROW);
    let at = f.pin_at(dev(), false);
    assert_eq!(f.resolved(&at, true, start).as_deref(), Ok(BEFORE));
    let line = format!("so the engine this repository had last for it runs, at {BEFORE}\n");
    assert!(f.said().ends_with(&line), "{}", f.said());
    assert!(!at.lock.exists());
    let f = Fixture::new();
    f.had(&f.root, Reference::Tag("v1".into()), ROW);
    let refused = f.resolved(&f.pin_at(dev(), false), true, start);
    assert!(
        refused
            .unwrap_err()
            .contains("there is no lock to run from")
    );
}
