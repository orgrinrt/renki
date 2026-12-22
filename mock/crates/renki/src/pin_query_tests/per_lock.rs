//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! What the query prints of the last ask is the record of its own lock, and each of the two newer
//! versions it prints is one version. The fixtures are the parent module's.

use super::*;

// Fails if the query prints the record of another lock on the same pin: the repository whose lock
// is at the newest version is then told what is newer than the other's lock.
#[test]
fn each_repository_on_one_pin_is_answered_against_its_own_lock() {
    let f = Fixture::new();
    let one = f.remote.commit("one");
    f.remote.tag("0.4.1");
    let three = f.remote.commit("three");
    f.remote.tag("0.4.3");
    f.remote.commit("five");
    f.remote.tag("0.5.0");
    let reference = Reference::Range("^0.4".into());
    f.lock(reference.clone(), &f.remote.url(), &one, Some("0.4.1"));
    let a = f.at(reference.clone());
    let other = f.root.join("other");
    std::fs::create_dir_all(&other).unwrap();
    let lock = other.join("widget.lock");
    let (tag, version) = (Some("0.4.3".to_string()), Some("0.4.3".to_string()));
    crate::test_fixtures::locked_at(reference, &f.remote.url(), &three, tag, version)
        .write(&lock, "widget")
        .unwrap();
    let b = PinAt {
        lock,
        ..a.clone()
    };
    let read = |at: &PinAt| {
        let said = f.show(at).unwrap();
        let fields = ["asked", "newer_inside", "newer_outside"];
        fields.map(|k| field(&said, k).to_string())
    };
    assert_eq!(read(&a)[0], "never");
    f.check(&a, NOW).unwrap();
    assert_eq!(read(&a), [NOW.to_string(), "0.4.3".into(), "0.5.0".into()]);
    assert_eq!(
        read(&b)[0],
        "never",
        "the record of another lock was printed"
    );
    f.check(&b, NOW + 5).unwrap();
    assert_eq!(read(&b), [
        (NOW + 5).to_string(),
        String::new(),
        "0.5.0".into()
    ]);
    assert_eq!(read(&a), [NOW.to_string(), "0.4.3".into(), "0.5.0".into()]);
    // The lock moves to the commit the other stands at: what was recorded was asked of the old one.
    f.lock(a.pin.reference.clone(), &a.pin.url, &three, Some("0.4.3"));
    assert_eq!(
        read(&a)[0],
        "never",
        "the record of the lock's earlier commit was printed"
    );
}

// Fails if a field of the query holds anything but the highest version newer than the lock, each
// side of the requirement: the lowest, or every version found, prints something else.
#[test]
fn the_two_newer_fields_each_hold_the_highest_version_alone() {
    let f = Fixture::new();
    let commit = f.remote.commit("one");
    f.remote.tag("0.4.1");
    for tag in ["0.4.2", "0.4.3", "0.5.0", "0.6.0"] {
        f.remote.commit(tag);
        f.remote.tag(tag);
    }
    let reference = Reference::Range("^0.4".into());
    f.lock(reference.clone(), &f.remote.url(), &commit, Some("0.4.1"));
    let said = f.check(&f.at(reference), NOW).unwrap();
    assert_eq!(field(&said, "newer_inside"), "0.4.3");
    assert_eq!(field(&said, "newer_outside"), "0.6.0");
}
