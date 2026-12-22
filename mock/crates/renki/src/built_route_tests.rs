//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The order of the cases, through `resolved_and_built` with a `rev` pin, which asks no remote,
//! the build handed in as a function so no test needs `cargo`, and a built file read from a
//! `file:` path so no test needs `curl` or a network.

use std::cell::{Cell, RefCell};
use std::path::Path;

use renki_config::Sha256;

use super::*;
use crate::ask::{ASK_DEADLINE, ThisProcess};
use crate::digest::EngineDigest;
use crate::manifest::{Pin, Reference};
use crate::resolution::{Asking, PinAt, resolved_and_built};
use crate::tool::Tool;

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

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
const OTHER: &str = "fedcba9876543210fedcba9876543210fedcba98";
const BODY: &[u8] = b"#!/bin/sh\nexit 0\n";

fn digest_of(text: &[u8]) -> Sha256 {
    let mut digest = EngineDigest::new();
    digest.update(text);
    digest.finish()
}

/// A run's surroundings: a cache, a root, and a file to be read as the built engine.
struct Fixture {
    _dir:   tempfile::TempDir,
    cache:  PathBuf,
    root:   PathBuf,
    source: PathBuf,
    said:   RefCell<Vec<u8>>,
}

impl Fixture {
    fn new() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let (cache, root, source) = (
            dir.path().join("cache"),
            dir.path().join("repo"),
            dir.path().join("source"),
        );
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(&source, BODY).unwrap();
        Fixture {
            _dir: dir,
            cache,
            root,
            source,
            said: RefCell::new(Vec::new()),
        }
    }

    /// The row of the commit `rev`, read from the fixture's file, of the digest `sha`.
    fn row(&self, rev: &str, sha: Sha256) -> Row {
        Row {
            rev:    crate::test_fixtures::full(rev),
            url:    format!("file://{}", self.source.display()),
            sha256: sha,
        }
    }

    fn table(&self, row: Option<Row>) -> Table {
        Table {
            present: true,
            row,
            off: false,
            file: "widget.toml".into(),
        }
    }

    fn at(&self, reference: &str, built: Table) -> PinAt {
        PinAt {
            pin: Pin {
                url:       "u".into(),
                reference: Reference::Rev(reference.into()),
            },
            lock: crate::lock::lock_path(&self.root.join("widget.toml")),
            untracked: None,
            built,
        }
    }

    fn run(&self, at: &PinAt, build: impl Build) -> Result<Built, String> {
        resolved_and_built(
            &T,
            at,
            &self.cache,
            &self.root,
            &Asking::new(&ThisProcess, ASK_DEADLINE),
            &self.said,
            build,
        )
    }

    /// Every line the runs of this fixture said, as it was written.
    fn said(&self) -> String {
        String::from_utf8(self.said.borrow().clone()).unwrap()
    }

    fn builds(&self) -> PathBuf {
        self.cache.join("builds")
    }

    /// An engine kept under the source build's key of the pin at `COMMIT`.
    fn kept_source(&self) {
        let toolchain = crate::cache::rustc_fingerprint(Some(&self.root));
        let key = crate::cache::compute_key("u", COMMIT, &toolchain);
        let bin = self.builds().join(&key).join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("engine"), "kept").unwrap();
    }
}

/// A build that must not be asked for.
fn never(_: &Tool, _: &Path, _: &str, _: &Resolved, _: &Path) -> Result<PathBuf, BuildError> {
    panic!("a build was asked for")
}

/// A build that counts how often it is asked for and answers a path.
fn counting(
    asked: &Cell<usize>,
) -> impl FnMut(&Tool, &Path, &str, &Resolved, &Path) -> Result<PathBuf, BuildError> + '_ {
    move |_, _, key, _, _| {
        asked.set(asked.get() + 1);
        Ok(PathBuf::from(format!("built/{key}")))
    }
}

// Fails if a row of the pin's commit is not read, checked and placed under its digest, if the
// run is not of the built kind, or if anything is built or any toolchain keys the engine.
#[test]
fn a_row_taken_is_placed_under_its_digest_and_builds_nothing() {
    let f = Fixture::new();
    let sha = digest_of(BODY);
    let at = f.at(COMMIT, f.table(Some(f.row(COMMIT, sha))));
    let built = f.run(&at, never).unwrap();
    assert_eq!(built.from, EngineFrom::Built);
    assert_eq!(built.key, sha.to_string());
    assert_eq!(built.toolchain, "");
    assert_eq!(
        built.bin,
        f.builds().join(sha.to_string()).join("bin").join("engine")
    );
    assert_eq!(std::fs::read(&built.bin).unwrap(), BODY);
}

// Fails if an engine had as a built file is told the address of the row it was read from, or no url,
// where the pin names another: the pin's url is where its commit is, and the row's address only says
// where the bytes were read.
#[test]
fn a_built_engine_is_told_the_pins_url_and_not_the_rows_address() {
    let f = Fixture::new();
    let mut at = f.at(COMMIT, f.table(Some(f.row(COMMIT, digest_of(BODY)))));
    at.pin.url = "ssh://pin.example/engine".into();
    let built = f.run(&at, never).unwrap();
    assert_eq!(built.from, EngineFrom::Built);
    let told = crate::start::Told::of(built.from, &built.resolved);
    assert_eq!(told.commit.as_ref().map(Revision::as_str), Some(COMMIT));
    assert_eq!(told.url.as_deref(), Some("ssh://pin.example/engine"));
    assert_ne!(
        told.url.as_deref(),
        Some(format!("file://{}", f.source.display()).as_str())
    );
}

// Fails if a kept file is read again: the source is gone, so a second read could not pass, and
// a build is refused. A placed file is run on later runs by its place and not digested again.
#[test]
fn a_second_run_runs_the_kept_file_and_reads_nothing() {
    let f = Fixture::new();
    let at = f.at(COMMIT, f.table(Some(f.row(COMMIT, digest_of(BODY)))));
    let first = f.run(&at, never).unwrap();
    std::fs::remove_file(&f.source).unwrap();
    let second = f.run(&at, never).unwrap();
    assert_eq!((second.from, &second.bin), (EngineFrom::Built, &first.bin));
}

// Fails if bytes that are not the row's digest are kept, or run, instead of building the commit
// from source.
#[test]
fn a_digest_that_does_not_pass_leaves_nothing_and_builds_from_source() {
    let f = Fixture::new();
    let wrong = digest_of(b"not the engine");
    let at = f.at(COMMIT, f.table(Some(f.row(COMMIT, wrong))));
    let asked = Cell::new(0);
    let built = f.run(&at, counting(&asked)).unwrap();
    assert_eq!((built.from, asked.get()), (EngineFrom::Source, 1));
    assert!(!f.builds().join(wrong.to_string()).exists());
    let kept: Vec<String> = std::fs::read_dir(f.builds())
        .map(|d| {
            d.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    assert!(
        kept.iter()
            .all(|n| !n.starts_with('.') && n != &wrong.to_string()),
        "a scratch was left: {kept:?}"
    );
}

// Fails if a file that cannot be read is run, or is not built from source.
#[test]
fn a_file_that_cannot_be_read_builds_from_source() {
    let f = Fixture::new();
    let at = f.at(COMMIT, f.table(Some(f.row(COMMIT, digest_of(BODY)))));
    std::fs::remove_file(&f.source).unwrap();
    let asked = Cell::new(0);
    let built = f.run(&at, counting(&asked)).unwrap();
    assert_eq!((built.from, asked.get()), (EngineFrom::Source, 1));
}

// Fails if a file of the row's digest that this target cannot run is kept, run, or not replaced
// by the build of the commit from source: a text file with no `#!`, an empty one, bytes of no
// format and the launcher's own header with its machine changed, each refused and left nowhere.
#[test]
fn a_file_this_target_cannot_run_is_removed_and_the_commit_built_from_source() {
    let mut other_machine = crate::look::launcher_header().as_bytes().to_vec();
    other_machine[18] ^= 0xFF;
    let mut contents = vec![b"echo hi\n".to_vec(), Vec::new(), vec![0; 64]];
    if other_machine.starts_with(b"\x7fELF") {
        contents.push(other_machine);
    }
    for content in contents {
        let f = Fixture::new();
        std::fs::write(&f.source, &content).unwrap();
        let sha = digest_of(&content);
        let at = f.at(COMMIT, f.table(Some(f.row(COMMIT, sha))));
        let asked = Cell::new(0);
        let built = f.run(&at, counting(&asked)).unwrap();
        assert_eq!(
            (built.from, asked.get()),
            (EngineFrom::Source, 1),
            "{content:?}"
        );
        let kept: Vec<String> = std::fs::read_dir(f.builds())
            .map(|d| {
                d.flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        assert!(
            kept.iter()
                .all(|n| !n.starts_with('.') && *n != sha.to_string()),
            "{content:?} left {kept:?}"
        );
    }
}

// Fails if a script, or a file of the launcher's own header, is refused by the look: each is taken
// and run as the built engine.
#[test]
fn a_script_and_a_file_of_the_launchers_own_header_are_taken() {
    for content in [BODY.to_vec(), crate::look::launcher_header().as_bytes().to_vec()] {
        let f = Fixture::new();
        std::fs::write(&f.source, &content).unwrap();
        let at = f.at(COMMIT, f.table(Some(f.row(COMMIT, digest_of(&content)))));
        let built = f.run(&at, never).unwrap();
        assert_eq!(built.from, EngineFrom::Built, "{content:?}");
        assert_eq!(std::fs::read(&built.bin).unwrap(), content);
    }
}

// Fails if the line of a file this target cannot run is worded other than the design's, or says
// nothing of the reason.
#[test]
fn the_line_of_a_file_this_target_cannot_run_names_the_url_the_target_and_the_reason() {
    use crate::look::Unrunnable;
    let line = refused_line(
        "widget",
        "https://example.test/engine",
        &Refusal::NotRunnable(Unrunnable::Machine),
        COMMIT,
    );
    assert_eq!(
        line,
        format!(
            "widget: https://example.test/engine is no executable {TARGET} runs (it is for \
             another machine); building {COMMIT} from source"
        )
    );
}

// Fails if any of the four reasons no row is taken still reads the file, or does not build the
// commit from source.
#[test]
fn where_no_row_is_taken_the_commit_is_built_from_source_and_the_file_is_not_read() {
    let f = Fixture::new();
    let sha = digest_of(BODY);
    let row = f.row(COMMIT, sha);
    let off = Table {
        off: true,
        ..f.table(Some(row.clone()))
    };
    for (what, table, commit) in [
        ("no table", Table::default(), COMMIT),
        ("no row", f.table(None), COMMIT),
        ("another commit", f.table(Some(f.row(OTHER, sha))), COMMIT),
        ("a short commit", f.table(Some(row)), "0123456"),
        ("switched off", off, COMMIT),
    ] {
        let at = f.at(commit, table);
        let asked = Cell::new(0);
        let built = f.run(&at, counting(&asked)).unwrap();
        assert_eq!((built.from, asked.get()), (EngineFrom::Source, 1), "{what}");
        assert!(!f.builds().join(sha.to_string()).exists(), "{what}");
    }
}

// Fails if the file is read where an engine is already kept under the source build's key: the
// kept one runs, and the fixture's file would otherwise have been placed.
#[test]
fn an_engine_kept_under_the_source_key_runs_before_the_file_is_read() {
    let f = Fixture::new();
    f.kept_source();
    let sha = digest_of(BODY);
    let at = f.at(COMMIT, f.table(Some(f.row(COMMIT, sha))));
    let asked = Cell::new(0);
    let built = f.run(&at, counting(&asked)).unwrap();
    assert_eq!(built.from, EngineFrom::Source);
    assert!(
        !f.builds().join(sha.to_string()).exists(),
        "the file was read"
    );
}

// Fails if an engine kept under the row's built key does not run before the one kept under the
// source's, or the toolchain is asked of a built key.
#[test]
fn an_engine_kept_under_the_built_key_runs_before_the_source_key() {
    let f = Fixture::new();
    let sha = digest_of(BODY);
    let at = f.at(COMMIT, f.table(Some(f.row(COMMIT, sha))));
    f.run(&at, never).unwrap();
    f.kept_source();
    let built = f.run(&at, never).unwrap();
    assert_eq!(built.from, EngineFrom::Built);
}

// Fails if a tag, a rev or a branch whose head is the row's commit does not take the row, or if a
// branch whose head has moved past it still does: the pin resolves to a commit and the row is of
// one, so the form of the pin decides nothing.
#[test]
fn a_tag_a_rev_and_a_branch_at_the_rows_commit_take_it_and_a_moved_branch_does_not() {
    let remote = crate::test_remote::Remote::new();
    let commit = remote.commit("one");
    remote.tag("v1");
    let f = Fixture::new();
    let sha = digest_of(BODY);
    let table = f.table(Some(f.row(&commit, sha)));
    let at = |reference| {
        PinAt {
            pin: Pin {
                url: remote.url(),
                reference,
            },
            ..f.at(&commit, table.clone())
        }
    };
    for reference in [
        Reference::Tag("v1".into()),
        Reference::Rev(commit.clone()),
        Reference::Branch("dev".into()),
    ] {
        let form = reference.form();
        let built = f.run(&at(reference), never).unwrap();
        assert_eq!(built.from, EngineFrom::Built, "{form}");
    }
    remote.commit("two");
    // A tracked branch stays at its lock, so the moved head is asked of the pin as an override
    // is, which resolves again on every run.
    let moved = PinAt {
        untracked: Some("widget.local.toml".into()),
        ..at(Reference::Branch("dev".into()))
    };
    let asked = Cell::new(0);
    let built = f.run(&moved, counting(&asked)).unwrap();
    assert_eq!((built.from, asked.get()), (EngineFrom::Source, 1));
}

// Fails if the query's word for each standing is not the design's four.
#[test]
fn the_query_has_a_word_for_each_standing() {
    let f = Fixture::new();
    let sha = digest_of(BODY);
    let row = f.row(COMMIT, sha);
    let word =
        |table: &Table, commit: &str| standing(table, Some(&Revision::as_written(commit))).word();
    assert_eq!(word(&f.table(Some(row.clone())), COMMIT), "taken");
    assert_eq!(word(&Table::default(), COMMIT), "no-table");
    assert_eq!(word(&f.table(None), COMMIT), "none");
    assert_eq!(word(&f.table(Some(f.row(OTHER, sha))), COMMIT), "none");
    assert_eq!(word(&f.table(Some(row.clone())), "0123456"), "none");
    assert_eq!(word(&f.table(Some(row.clone())), ""), "none");
    let off = Table {
        off: true,
        ..f.table(Some(row))
    };
    assert_eq!(word(&off, COMMIT), "off");
}

// Fails if the lines say anything but the design's, which are what an operator reads to know why
// a source build is running.
#[test]
fn the_lines_are_the_designs() {
    let f = Fixture::new();
    let sha = digest_of(BODY);
    let say = |table: &Table, commit: &str| {
        standing(table, Some(&Revision::as_written(commit))).why_not(
            "widget",
            "widget.toml",
            commit,
        )
    };
    assert_eq!(
        say(&f.table(None), COMMIT).as_deref(),
        Some(
            format!(
                "widget: widget.toml has no built engine for {TARGET}; building {COMMIT} from source"
            )
            .as_str()
        )
    );
    assert_eq!(
        say(&f.table(Some(f.row(OTHER, sha))), COMMIT).as_deref(),
        Some(
            format!(
                "widget: the built engine for {TARGET} is of {OTHER}, and the pin is at {COMMIT}; \
                 building {COMMIT} from source"
            )
            .as_str()
        )
    );
    assert_eq!(
        say(&f.table(Some(f.row(COMMIT, sha))), "0123456").as_deref(),
        Some(
            "widget: the pin's commit 0123456 is not a full commit, so no built engine is taken; \
             building it from source"
        )
    );
    assert_eq!(say(&f.table(Some(f.row(COMMIT, sha))), COMMIT), None);
    assert_eq!(say(&Table::default(), COMMIT), None);
    assert_eq!(
        refused_line(
            "widget",
            "https://e.example/x",
            &Refusal::Unread("it stalled".into()),
            COMMIT
        ),
        format!(
            "widget: https://e.example/x could not be read (it stalled); building {COMMIT} from source"
        )
    );
    assert_eq!(
        refused_line(
            "widget",
            "https://e.example/x",
            &Refusal::NotTheFile,
            COMMIT
        ),
        format!(
            "widget: https://e.example/x is not the file its sha256 names; building {COMMIT} from source"
        )
    );
}

/// The engine the query would show for `at`, whatever is kept.
fn kept(f: &Fixture, at: &PinAt) -> Option<PathBuf> {
    let toolchain = crate::cache::rustc_fingerprint(Some(&f.root));
    let run = Run {
        tool:       &T,
        pin:        &at.pin,
        cache_root: &f.cache,
        root:       &f.root,
        toolchain:  &toolchain,
        built:      &at.built,
        say:        &f.said,
    };
    run.kept_engine(&Resolved::without_network(&T, &at.pin, None).unwrap())
}

// Fails if the query's engine is the source's where the pin takes a row whose file is kept, if
// it is the built file's where none is kept, or if nothing kept is said to be kept.
#[test]
fn the_kept_engine_is_the_built_files_where_the_row_is_taken_and_kept() {
    let sha = digest_of(BODY);
    let f = Fixture::new();
    let at = f.at(COMMIT, f.table(Some(f.row(COMMIT, sha))));
    assert_eq!(kept(&f, &at), None, "nothing is kept yet");
    f.kept_source();
    let source = kept(&f, &at).expect("the source's engine");
    assert!(!source.starts_with(f.builds().join(sha.to_string())));

    let g = Fixture::new();
    let at = g.at(COMMIT, g.table(Some(g.row(COMMIT, sha))));
    let placed = g.run(&at, never).unwrap().bin;
    g.kept_source();
    assert_eq!(kept(&g, &at), Some(placed), "the built file comes first");
}

#[path = "built_route_lines_tests.rs"]
mod lines;
