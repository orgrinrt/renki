//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! Which engine stands in for the pin's, over rows and engines written for the
//! test, the start of the build handed in, so nothing is built or started.

use std::cell::RefCell;

use super::*;
use crate::apart::Want;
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

fn dev() -> Reference {
    Reference::Branch("dev".into())
}

/// A checkout, a cache and a state, with the lock of `dev` naming [`NOW_AT`], whose engine is not
/// kept.
struct Fixture {
    dir:       tempfile::TempDir,
    root:      PathBuf,
    said:      RefCell<Vec<u8>>,
    /// What each start of a build found the checkout to want.
    started:   RefCell<Vec<Want>>,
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
        let key = row.key.map_or_else(
            || compute_key(&pin.url, row.commit, toolchain),
            str::to_owned,
        );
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
        had_apart(&self.at("state"), &Ran {
            root,
            workdir: root,
            pin: &pin,
            source: PinSource::Config,
            untracked: row.untracked,
            wanted: 1,
            built: &built,
        });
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
        self.run_with(reference, true, |apart, _, _, held| {
            self.started.borrow_mut().push(apart.wanted().unwrap());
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
            now: SystemTime::now(),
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

    /// What the run of `at` comes to where its pin is resolved to [`NOW_AT`], whoever resolved it,
    /// said as [`Fixture::run`] says it.
    fn have(&self, at: &PinAt) -> String {
        let (state, cache) = (self.at("state"), self.at("cache"));
        let locked = Locked::new(
            at.pin.reference.clone(),
            "u",
            Revision::as_written(NOW_AT),
            None,
            None,
        );
        let run = Run {
            tool:       &T,
            pin:        &at.pin,
            cache_root: &cache,
            root:       &self.root,
            built:      &at.built,
            say:        &self.said,
        };
        let unkept = StandsIn {
            state_root: &state,
            untracked:  at.untracked.is_some(),
            able:       true,
            now:        SystemTime::now(),
            start:      |_: &Apart, _: &Tool, _: &Path, _: BuildLock| Ok(()),
        };
        let mut build =
            |_: &Tool, _: &Path, _: &str, _: &Resolved, _: &Path| Ok(self.at("built here"));
        match run.have(&locked, &mut build, &unkept) {
            Ok(Had::Pinned(_)) => "here".to_owned(),
            Ok(Had::StandIn(StandIn(built))) => std::fs::read_to_string(built.bin).unwrap(),
            Err(_) => panic!("refused"),
        }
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
    /// The key it is kept under where that is not a git build's.
    key:       Option<&'a str>,
    from:      EngineFrom,
}

const ROW: Row<'_> = Row {
    commit:    BEFORE,
    url:       "u",
    untracked: false,
    toolchain: None,
    key:       None,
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
    let asked = Locked::parse(&started[0].text).unwrap();
    assert_eq!(started.len(), 1);
    assert_eq!(asked.commit().as_str(), NOW_AT);
    assert_eq!(started[0].key, compute_key("u", NOW_AT, &f.toolchain));
    assert_eq!(
        f.said(),
        format!(
            "widget: the pin branch dev is at {NOW_AT}, which is being built; running the engine at \
             {BEFORE} until it is; `widget pin build` waits for it\n"
        )
    );
}

// Fails if a run while a build of the checkout is under way starts a second, waits for it, runs another
// engine, or does not leave word of what it wants for the build to go on with.
#[test]
fn a_run_while_a_build_is_under_way_starts_none_and_leaves_word_of_what_it_wants() {
    let f = Fixture::new();
    f.had(&f.root, dev(), ROW);
    let apart = Apart::of(&f.at("cache"), &f.root);
    apart.want("0123456789abcdef", "another").unwrap();
    let _under_way = apart.take().unwrap().unwrap();
    assert_eq!(f.run(dev()), BEFORE);
    assert!(f.started.borrow().is_empty());
    assert_eq!(
        apart.wanted().unwrap().key,
        compute_key("u", NOW_AT, &f.toolchain)
    );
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
    let apart = Apart::of(&f.at("cache"), &f.root);
    let failure = apart.failure(&compute_key("u", NOW_AT, &f.toolchain));
    failure.keep(&apart.log());
    assert_eq!(f.run(dev()), BEFORE);
    assert!(f.started.borrow().is_empty());
    let line = format!(
        "is at {NOW_AT}, which did not build ({} says why); running the engine at {BEFORE}; `widget \
         pin build` tries again\n",
        failure.log().display()
    );
    assert!(f.said().ends_with(&line), "{}", f.said());
    let an_hour_ago = SystemTime::now() - crate::apart::AGAIN_AFTER;
    let log = std::fs::OpenOptions::new()
        .append(true)
        .open(failure.log())
        .unwrap();
    log.set_modified(an_hour_ago).unwrap();
    assert_eq!(f.run(dev()), BEFORE);
    assert_eq!(f.started.borrow().len(), 1, "an hour later it is tried");
}

// Fails if a build that could not be started fails the run, or is not said with why.
#[test]
fn a_build_that_could_not_be_started_is_said_and_the_engine_runs() {
    let f = Fixture::new();
    f.had(&f.root, dev(), ROW);
    let ran = f.run_with(dev(), true, |_, _, _, _| Err("no room".to_owned()));
    assert_eq!(ran, BEFORE);
    let line = "which could not be set building (no room); running the engine at";
    assert!(f.said().contains(line), "{}", f.said());
}

// Fails if an engine stands in that a rule keeps out, so a run is on another program, another
// machine's override, another compiler's build, or an engine nothing is known of.
#[test]
fn an_engine_a_rule_keeps_out_does_not_stand_in() {
    let kept_out: [(&str, Reference, Row<'_>); 5] = [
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
        // The very pin by form and text, and still the machine's and not the repository's.
        ("an override of the same branch", dev(), Row {
            untracked: true,
            ..ROW
        }),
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

// Fails if the repository's engine runs for a machine's override of the same branch, or an override's
// before it does not.
#[test]
fn an_override_is_stood_in_for_by_an_override_alone() {
    for (untracked, ran) in [(false, "here"), (true, BEFORE)] {
        let f = Fixture::new();
        f.had(&f.root, dev(), Row {
            untracked,
            ..ROW
        });
        assert_eq!(f.have(&f.pin_at(dev(), true)), ran);
    }
}

// Fails if a built file runs for a person who takes none, or after the repository's row names another
// file for its commit; or if it does not where the row has moved on to the next commit.
#[test]
fn a_built_file_stands_in_only_while_nothing_says_that_it_is_not_to_run() {
    let row = |rev: &str, digest: &str| {
        crate::built_table::Row {
            rev:    crate::test_fixtures::full(rev),
            url:    "https://example.invalid/engine".into(),
            sha256: match renki_config::Sha256::parse(digest) {
                notko::Outcome::Ok(digest) => digest,
                notko::Outcome::Err(bad) => panic!("{bad}"),
            },
        }
    };
    let (kept, other) = ("ab".repeat(32), "cd".repeat(32));
    let cases = [
        ("no table", None, false, BEFORE),
        ("its own row", Some(row(BEFORE, &kept)), false, BEFORE),
        (
            "the next commit's row",
            Some(row(NOW_AT, &other)),
            false,
            BEFORE,
        ),
        (
            "another file of its commit",
            Some(row(BEFORE, &other)),
            false,
            "here",
        ),
        ("none is taken", None, true, "here"),
    ];
    for (why, row, off, ran) in cases {
        let f = Fixture::new();
        f.had(&f.root, dev(), Row {
            toolchain: Some(""),
            from: EngineFrom::Built,
            key: Some(&kept),
            ..ROW
        });
        let mut at = f.pin_at(dev(), false);
        at.built = Table {
            present: row.is_some(),
            row,
            off,
            file: String::new(),
        };
        assert_eq!(f.have(&at), ran, "{why}");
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
    let ran = f.run_with(dev(), false, |_, _, _, _| panic!("a build was started"));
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
    let start = |_: &Apart, _: &Tool, _: &Path, _: BuildLock| panic!("nothing to build");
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
