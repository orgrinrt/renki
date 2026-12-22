//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The record of an ask is one per lock: named by the lock's path made canonical, and holding the
//! pin and the locked commit it was asked for. The fixtures are the parent module's.

use super::*;

/// `at` held by the lock at `lock`, which holds `commit` found by `version`.
fn at_lock(f: &Fixture, lock: &Path, commit: &str, version: &str) -> PinAt {
    let reference = Reference::Range("^0.4".into());
    std::fs::create_dir_all(lock.parent().unwrap()).unwrap();
    let (tag, version) = (Some(version.to_string()), Some(version.to_string()));
    crate::test_fixtures::locked_at(reference.clone(), &f.remote.url(), commit, tag, version)
        .write(lock, "widget")
        .unwrap();
    PinAt {
        lock: lock.to_path_buf(),
        ..f.at(reference)
    }
}

// Fails if the record is kept per pin and not per lock: the second repository, on the same pin
// with another lock, is then held back for the day by the first one's ask.
#[test]
fn two_repositories_on_one_pin_with_different_locks_are_each_told_on_one_day() {
    let f = Fixture::new();
    let one = f.remote.commit("one");
    f.remote.tag("0.4.1");
    let two = f.remote.commit("two");
    f.remote.tag("0.4.2");
    let a = at_lock(
        &f,
        &f.remote.scratch("a").join("widget.lock"),
        &one,
        "0.4.1",
    );
    let b = at_lock(
        &f,
        &f.remote.scratch("b").join("widget.lock"),
        &two,
        "0.4.2",
    );
    f.release("0.4.3");
    for at in [&a, &b] {
        let said = f.daily(at, NOW).unwrap();
        assert!(said.contains("0.4.3 is out, inside ^0.4"), "{said}");
        assert!(said.contains(&at.lock.display().to_string()), "{said}");
    }
    assert_eq!(f.records(), 2);
    assert_eq!(
        f.record(&a).unwrap().of,
        Asked::new(&a.pin, Some(&Revision::as_written(&one)))
    );
    assert_eq!(
        f.record(&b).unwrap().of,
        Asked::new(&b.pin, Some(&Revision::as_written(&two)))
    );
}

// Fails if the record is named by the lock's path as it was written and not made canonical: the
// lock reached through a link then asks again, and keeps a record of its own.
#[test]
fn one_lock_reached_by_a_link_and_by_its_own_path_keeps_one_record() {
    let f = Fixture::new();
    let at = f.range_locked();
    f.release("0.4.2");
    let directory = f.lock.parent().unwrap();
    let by_directory = f.remote.scratch("by-directory").join("link");
    std::os::unix::fs::symlink(directory, &by_directory).unwrap();
    let by_file = f.remote.scratch("by-file").join("widget.lock");
    std::os::unix::fs::symlink(&f.lock, &by_file).unwrap();
    assert!(f.daily(&at, NOW).is_some());
    for (n, link) in [by_directory.join("widget.lock"), by_file]
        .into_iter()
        .enumerate()
    {
        let linked = PinAt {
            lock: link,
            ..at.clone()
        };
        assert_eq!(
            f.daily(&linked, NOW + 1 + n as u64),
            None,
            "asked again by a link"
        );
        assert_eq!(f.record(&linked).unwrap().asked, NOW);
    }
    assert_eq!(f.records(), 1);
}

// Fails if the record of a lock not yet written is named by a path the lock will not have, so the
// check of a pin before its lock is written and the run after it keep two.
#[test]
fn a_lock_not_yet_written_is_named_as_it_will_be() {
    let f = Fixture::new();
    f.range_locked();
    let before = record_path(&f.state, &f.lock).unwrap();
    std::fs::remove_file(&f.lock).unwrap();
    assert_eq!(record_path(&f.state, &f.lock), Some(before));
    let nowhere = f
        .state
        .join("no")
        .join("such")
        .join("directory")
        .join("widget.lock");
    assert_eq!(record_path(&f.state, &nowhere), None);
}

// Fails if a record of the lock's earlier commit holds the ask back after the lock moved: the lock
// is moved by `pin update` and the next run asks what is newer than where it now stands.
#[test]
fn a_record_of_another_locked_commit_is_asked_again() {
    let f = Fixture::new();
    let at = f.range_locked();
    let one = f.locked_commit(&at);
    let two = f.remote.commit("two");
    f.remote.tag("0.4.2");
    let said = f.daily(&at, NOW).unwrap();
    assert!(said.contains("0.4.2 is out"), "{said}");
    f.lock(
        at.pin.reference.clone(),
        &at.pin.url,
        &two,
        "0.4.2",
        "0.4.2",
    );
    assert_eq!(f.daily(&at, NOW + 1), None);
    let held = f.record(&at).unwrap();
    assert_eq!(
        (held.asked, held.of),
        (
            NOW + 1,
            Asked::new(&at.pin, Some(&Revision::as_written(&two)))
        )
    );
    assert_ne!(one, two);
}

// Fails if a record of the lock's earlier pin holds the ask back after the pin changed and the lock
// was written again for it, at the commit it already held.
#[test]
fn a_record_of_another_pin_is_asked_again() {
    let f = Fixture::new();
    let at = f.range_locked();
    let commit = f.locked_commit(&at);
    f.release("0.4.2");
    assert!(f.daily(&at, NOW).is_some());
    let narrower = Reference::Range("~0.4".into());
    f.lock(narrower.clone(), &at.pin.url, &commit, "0.4.1", "0.4.1");
    let changed = PinAt {
        pin: Pin {
            url:       at.pin.url.clone(),
            reference: narrower,
        },
        ..at
    };
    let said = f.daily(&changed, NOW + 1).unwrap();
    assert!(said.contains("0.4.2 is out, inside ~0.4"), "{said}");
    assert_eq!(f.record(&changed).unwrap().asked, NOW + 1);
}
