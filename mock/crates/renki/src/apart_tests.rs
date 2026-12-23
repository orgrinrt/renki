//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The lock, the mark and the sweep of builds apart. The start itself needs a
//! launcher and is tested over one, in `tests/a_run_builds_apart.rs`.

use super::*;

const KEY: &str = "0123456789abcdef";
const NOW: u64 = 1_800_000_000;

fn at(dir: &tempfile::TempDir) -> Apart {
    Apart::of(dir.path(), KEY)
}

// Fails if two builds of one key may be started at once, or if a build of another key is held up.
#[test]
fn one_build_of_a_key_is_started_at_a_time() {
    let dir = tempfile::tempdir().unwrap();
    let held = at(&dir).take().unwrap().expect("nobody holds it");
    assert!(at(&dir).take().unwrap().is_none());
    let other = Apart::of(dir.path(), "fedcba9876543210");
    assert!(other.take().unwrap().is_some());
    drop(held);
    assert!(at(&dir).take().unwrap().is_some());
}

// Fails if a lock handed to another process goes with the value it was taken as, or stays after that
// process is gone.
#[test]
fn a_lock_handed_on_is_held_until_the_process_it_went_to_ends() {
    let dir = tempfile::tempdir().unwrap();
    let held = at(&dir).take().unwrap().expect("nobody holds it");
    // The other process waits for a file, for ten seconds at the most.
    let end = dir.path().join("end");
    let mut other = Command::new("sh")
        .args([
            "-c",
            "n=0; until [ -e \"$1\" ] || [ $n -ge 1000 ]; do sleep 0.01; n=$((n + 1)); done",
            "sh",
        ])
        .arg(&end)
        .stdin(held.hand_on().unwrap())
        .spawn()
        .unwrap();
    assert!(at(&dir).take().unwrap().is_none(), "the other holds it");
    std::fs::write(&end, "").unwrap();
    other.wait().unwrap();
    assert!(at(&dir).take().unwrap().is_some(), "nobody holds it now");
}

// Fails if a failure is forgotten before its hour is over, kept after it, or read from a time that has
// not come.
#[test]
fn a_failure_holds_for_an_hour_and_not_from_a_time_to_come() {
    let dir = tempfile::tempdir().unwrap();
    let apart = at(&dir);
    assert!(!apart.failed_lately(NOW));
    apart.failed(NOW);
    assert!(apart.failed_lately(NOW));
    assert!(apart.failed_lately(NOW + AGAIN_AFTER - 1));
    assert!(!apart.failed_lately(NOW + AGAIN_AFTER));
    assert!(!apart.failed_lately(NOW - 1), "the clock was set back");
    apart.forget();
    assert!(!apart.failed_lately(NOW));
}

// Fails if the sweep takes the log of a build under way, a file written today, or a lock, or leaves
// what is old.
#[test]
fn the_sweep_takes_what_is_a_day_old_and_not_of_a_build_under_way() {
    let dir = tempfile::tempdir().unwrap();
    let apart = at(&dir);
    let running = Apart::of(dir.path(), "fedcba9876543210");
    let _held = running.take().unwrap().expect("nobody holds it");
    apart.failed(NOW);
    for log in [apart.log(), running.log()] {
        std::fs::write(log, "said").unwrap();
    }
    let today = SystemTime::now();
    sweep(dir.path(), today);
    assert!(apart.log().is_file() && apart.mark().is_file());
    sweep(dir.path(), today + KEPT + Duration::from_secs(60));
    assert!(!apart.log().exists() && !apart.mark().exists());
    assert!(running.log().is_file(), "its build is under way");
    assert!(dir.path().join("apart/fedcba9876543210.lock").is_file());
}
