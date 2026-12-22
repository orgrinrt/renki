//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The lines a run says of a built file, read back from the writer the run was handed, as they
//! were written: each on a line of its own, in the order of the run, the lock's line last.

use super::*;

/// The line a first run says of the lock it wrote for the rev `commit` of the fixture.
fn locked_line(f: &Fixture, commit: &str) -> String {
    let lock = crate::lock::lock_path(&f.root.join("widget.toml"));
    format!(
        "widget: locked rev {commit} to {commit} at {commit} in {}; commit it, so every clone runs \
         this commit\n",
        lock.display()
    )
}

/// The lines of a run of the fixture whose row is `row`, the commit built from source.
fn said_of(f: &Fixture, commit: &str, table: Table) -> String {
    let asked = Cell::new(0);
    f.run(&f.at(commit, table), counting(&asked)).unwrap();
    assert_eq!(asked.get(), 1, "the commit was not built from source");
    f.said()
}

// Fails if the run's line of a file it placed is left out, is said before the file is checked, or
// comes after the lock's line: the one line is `running the built engine`, then the lock's.
#[test]
fn a_row_taken_says_it_runs_the_built_engine_and_then_that_it_locked() {
    let f = Fixture::new();
    let at = f.at(COMMIT, f.table(Some(f.row(COMMIT, digest_of(BODY)))));
    f.run(&at, never).unwrap();
    assert_eq!(
        f.said(),
        format!(
            "widget: running the built engine for {TARGET} at {COMMIT}, checked against its \
             sha256\n{}",
            locked_line(&f, COMMIT)
        )
    );
}

// Fails if a run that has the file kept says it was placed again: the second run says nothing
// of the file, and the lock it agrees with is not written again.
#[test]
fn a_second_run_of_a_kept_file_says_nothing() {
    let f = Fixture::new();
    let at = f.at(COMMIT, f.table(Some(f.row(COMMIT, digest_of(BODY)))));
    f.run(&at, never).unwrap();
    let before = f.said();
    f.run(&at, never).unwrap();
    assert_eq!(f.said(), before);
}

// Fails if a pin with no table, or one switched off, says anything of a file: the lock's line is
// the only one.
#[test]
fn no_table_and_a_table_switched_off_say_only_the_lock() {
    let off = {
        let f = Fixture::new();
        Table {
            off: true,
            ..f.table(Some(f.row(COMMIT, digest_of(BODY))))
        }
    };
    for table in [Table::default(), off] {
        let f = Fixture::new();
        assert_eq!(said_of(&f, COMMIT, table), locked_line(&f, COMMIT));
    }
}

// Fails if a table with no row for the target says another line, or says it after the build.
#[test]
fn a_table_with_no_row_for_the_target_says_so_before_it_builds() {
    let f = Fixture::new();
    let table = f.table(None);
    assert_eq!(
        said_of(&f, COMMIT, table),
        format!(
            "widget: widget.toml has no built engine for {TARGET}; building {COMMIT} from \
             source\n{}",
            locked_line(&f, COMMIT)
        )
    );
}

// Fails if a row of another commit is taken, or its line names the pin's commit where the design
// names the row's.
#[test]
fn a_row_of_another_commit_says_which_commit_it_is_of() {
    let f = Fixture::new();
    let table = f.table(Some(f.row(OTHER, digest_of(BODY))));
    assert_eq!(
        said_of(&f, COMMIT, table),
        format!(
            "widget: the built engine for {TARGET} is of {OTHER}, and the pin is at {COMMIT}; \
             building {COMMIT} from source\n{}",
            locked_line(&f, COMMIT)
        )
    );
}

// Fails if a pin that is not a full commit takes a row, or says another line than the design's.
#[test]
fn a_pin_that_is_not_a_full_commit_says_so_before_it_builds() {
    let f = Fixture::new();
    let table = f.table(Some(f.row(COMMIT, digest_of(BODY))));
    assert_eq!(
        said_of(&f, "0123456", table),
        format!(
            "widget: the pin's commit 0123456 is not a full commit, so no built engine is taken; \
             building it from source\n{}",
            locked_line(&f, "0123456")
        )
    );
}

// Fails if bytes that are not the row's digest are placed, or the line of them names anything but
// the url, or is said where the file is taken.
#[test]
fn a_file_that_is_not_the_one_its_digest_names_says_so_and_builds() {
    let f = Fixture::new();
    let row = f.row(COMMIT, digest_of(b"not the engine"));
    let url = row.url.clone();
    assert_eq!(
        said_of(&f, COMMIT, f.table(Some(row))),
        format!(
            "widget: {url} is not the file its sha256 names; building {COMMIT} from source\n{}",
            locked_line(&f, COMMIT)
        )
    );
}

// Fails if a file that cannot be read is said to be anything else, or the reason in the parentheses
// is other than the fetch's words over the error the read gave.
#[test]
fn a_file_that_cannot_be_read_says_why_and_builds() {
    let f = Fixture::new();
    let row = f.row(COMMIT, digest_of(BODY));
    let url = row.url.clone();
    std::fs::remove_file(&f.source).unwrap();
    let missing = std::io::Error::from_raw_os_error(2);
    assert_eq!(
        said_of(&f, COMMIT, f.table(Some(row))),
        format!(
            "widget: {url} could not be read ({} could not be read: {missing}); building \
             {COMMIT} from source\n{}",
            f.source.display(),
            locked_line(&f, COMMIT)
        )
    );
}

/// The variable that tells the test binary, started again by the next test, to run the run.
const HIDDEN: &str = "RENKI_TEST_HIDE_THE_TOOLCHAIN";

// Fails if a row is not taken where `rustc` and `cargo` are on no path: the test binary is started
// again with an empty directory as its `PATH`, to run the test below, and the mutation that has a
// row wait for a toolchain fails that run, which this test reads the result of.
#[test]
fn a_run_with_no_toolchain_on_the_path_takes_a_row() {
    let path = tempfile::tempdir().unwrap();
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "built_route::tests::lines::the_run_the_path_hides_the_toolchain_from",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("PATH", path.path())
        .env(HIDDEN, "1")
        .output()
        .unwrap();
    let said =
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{said}");
    assert!(said.contains("1 passed"), "the run did not run: {said}");
}

// Runs the run of the test above where the variable is set, and is no check where it is not.
#[test]
fn the_run_the_path_hides_the_toolchain_from() {
    if std::env::var_os(HIDDEN).is_none() {
        return;
    }
    for tool in ["rustc", "cargo"] {
        let found = std::process::Command::new(tool).arg("-V").output();
        assert!(found.is_err(), "{tool} is on the path");
    }
    let f = Fixture::new();
    let at = f.at(COMMIT, f.table(Some(f.row(COMMIT, digest_of(BODY)))));
    let built = f.run(&at, never).unwrap();
    assert_eq!(
        (built.from, built.toolchain.as_str()),
        (EngineFrom::Built, "")
    );
    assert!(
        f.said().contains("running the built engine for"),
        "{}",
        f.said()
    );
}

/// The variable that names the file a `rustc` of the next test's own counts its calls in.
const ASKED: &str = "RENKI_TEST_COUNT_THE_TOOLCHAIN";

// Fails if a run whose row's file is kept asks for the toolchain: the test binary is started again
// with a `rustc` on its path that writes a line each time it runs, to run the test below.
#[test]
fn a_run_of_a_kept_file_asks_for_no_toolchain() {
    use std::os::unix::fs::PermissionsExt as _;
    let path = tempfile::tempdir().unwrap();
    let rustc = path.path().join("rustc");
    std::fs::write(&rustc, format!("#!/bin/sh\necho asked >> \"${ASKED}\"\n")).unwrap();
    std::fs::set_permissions(&rustc, std::fs::Permissions::from_mode(0o755)).unwrap();
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "built_route::tests::lines::the_runs_a_rustc_counts_its_calls_in",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("PATH", path.path())
        .env(ASKED, path.path().join("asked"))
        .output()
        .unwrap();
    let said =
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{said}");
    assert!(said.contains("1 passed"), "the runs did not run: {said}");
}

// Runs the runs of the test above where the variable is set, and is no check where it is not.
#[test]
fn the_runs_a_rustc_counts_its_calls_in() {
    let Some(asked) = std::env::var_os(ASKED) else {
        return;
    };
    let count = || std::fs::read_to_string(&asked).map_or(0, |text| text.lines().count());
    let f = Fixture::new();
    let at = f.at(COMMIT, f.table(Some(f.row(COMMIT, digest_of(BODY)))));
    // the control: the first run looks for an engine built from source, whose key asks once
    f.run(&at, never).unwrap();
    assert_eq!(count(), 1, "the first run of a row");
    f.run(&at, never).unwrap();
    assert_eq!(count(), 1, "a run of the kept file asked for the toolchain");
    // and the queries, which look for the same engine, ask no more than the run does
    assert!(super::kept(&f, &at).is_some());
    assert_eq!(
        count(),
        1,
        "the query of the kept file asked for the toolchain"
    );
    // a run with no row makes a source key more than once and asks once
    let built = Cell::new(0);
    f.run(&f.at(OTHER, Table::default()), counting(&built))
        .unwrap();
    assert_eq!((built.get(), count()), (1, 2), "a run built from source");
}

// Fails if a file of the row's digest that this target cannot run is said to be anything but a
// file no executable of the target, with the reason the look gives for a text file.
#[test]
fn a_file_this_target_cannot_run_says_why_and_builds() {
    let f = Fixture::new();
    std::fs::write(&f.source, b"echo hi\n").unwrap();
    let row = f.row(COMMIT, digest_of(b"echo hi\n"));
    let url = row.url.clone();
    assert_eq!(
        said_of(&f, COMMIT, f.table(Some(row))),
        format!(
            "widget: {url} is no executable {TARGET} runs (it is neither a script nor of the \
             launcher's executable format); building {COMMIT} from source\n{}",
            locked_line(&f, COMMIT)
        )
    );
}
