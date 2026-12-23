//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! What the registry holds of an engine for a later run it may stand in on, and
//! what a run on one that stands in changes of it.

use super::*;

const OLD: &str = "0123456789abcdef";
const NEW: &str = "fedcba9876543210";

fn row(key: &'static str, commit: &'static str, now: u64) -> Recording<'static> {
    Recording {
        root: "/r",
        root_exact: true,
        name: "r",
        workdir: "/r",
        engine_url: "u",
        form: PinForm::Branch,
        pin_value: "dev",
        key,
        key_rev: commit,
        toolchain: "tc",
        engine: Engine {
            commit,
            label: commit,
            from: "source",
            untracked: true,
        },
        wanted: now * 1000,
        now,
    }
}

// Fails if what an engine is does not read back from the file as it was written.
#[test]
fn what_an_engine_is_reads_back_as_it_was_recorded() {
    let dir = tempfile::tempdir().unwrap();
    let path = registry_path(dir.path());
    let mut reg = Registry::default();
    reg.record(&row(OLD, "abc", 1));
    reg.save(&path);
    let back = Registry::load(&path).consumers.remove(0);
    assert_eq!(
        (
            back.commit.as_str(),
            back.label.as_str(),
            back.from.as_str()
        ),
        ("abc", "abc", "source")
    );
    assert!(back.untracked);
}

// Fails if a run on the engine before puts it back over one a build recorded since, or if its time and
// its build's are not moved, so it is collected while it is in use.
#[test]
fn a_run_on_an_engine_standing_in_moves_the_time_of_the_row_alone() {
    let mut reg = Registry::default();
    reg.record(&row(OLD, "abc", 1));
    reg.record(&row(NEW, "def", 2));
    reg.seen(&row(OLD, "abc", 9));
    let c = &reg.consumers[0];
    assert_eq!(
        (c.key.as_str(), c.commit.as_str(), c.last_seen),
        (NEW, "def", 9)
    );
    let used = |key: &str| {
        reg.builds
            .iter()
            .find(|b| b.key == key)
            .map(|b| b.last_used)
    };
    assert_eq!((used(OLD), used(NEW)), (Some(9), Some(2)));
}

// Fails if a checkout with no row is given none by its first run on another's engine.
#[test]
fn a_checkout_with_no_row_gets_one_of_the_engine_that_stood_in() {
    let mut reg = Registry::default();
    reg.seen(&row(OLD, "abc", 3));
    assert_eq!(reg.consumers.len(), 1);
    assert_eq!(reg.consumers[0].key, OLD);
}
