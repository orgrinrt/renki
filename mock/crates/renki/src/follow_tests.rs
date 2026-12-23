//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The daily ask of newer engines against a local bare repository as the remote. The day and the
//! clock are handed in, so no test waits or sets the machine's clock.

use super::*;
use crate::ask::{ASK_DEADLINE, ThisProcess};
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

const NOW: u64 = 1_800_000_000;

/// A remote, a state root, and the lock a repository would have committed.
struct Fixture {
    remote: Remote,
    state:  PathBuf,
    lock:   PathBuf,
}

impl Fixture {
    fn new() -> Fixture {
        let remote = Remote::new();
        let state = remote.scratch("state");
        let lock = remote.scratch("repo").join("widget.lock");
        Fixture {
            remote,
            state,
            lock,
        }
    }

    fn at(&self, reference: Reference) -> PinAt {
        self.at_url(reference, &self.remote.url())
    }

    fn at_url(&self, reference: Reference, url: &str) -> PinAt {
        PinAt {
            pin:       Pin {
                url: url.to_string(),
                reference,
            },
            lock:      self.lock.clone(),
            untracked: None,
            built:     Default::default(),
        }
    }

    /// The lock holding `reference` on `url` at `commit`, found by `tag` and `version`.
    fn lock(&self, reference: Reference, url: &str, commit: &str, tag: &str, version: &str) {
        let (tag, version) = (Some(tag.to_string()), Some(version.to_string()));
        crate::test_fixtures::locked_at(reference, url, commit, tag, version)
            .write(&self.lock, "widget")
            .unwrap();
    }

    /// A range pin locked to the tag `0.4.1` on the remote, answering the pin.
    fn range_locked(&self) -> PinAt {
        let commit = self.remote.commit("one");
        self.remote.tag("0.4.1");
        let reference = Reference::Range("^0.4".into());
        self.lock(
            reference.clone(),
            &self.remote.url(),
            &commit,
            "0.4.1",
            "0.4.1",
        );
        self.at(reference)
    }

    /// A new commit on the remote under the tag `name`.
    fn release(&self, name: &str) {
        self.remote.commit(name);
        self.remote.tag(name);
    }

    fn daily(&self, at: &PinAt, now: u64) -> Option<String> {
        daily(&T, at, &self.state, false, &ThisProcess, now, ASK_DEADLINE)
    }

    /// The record kept for the lock of `at`, whatever pin and commit it was made for.
    fn record(&self, at: &PinAt) -> Option<Record> {
        let path = record_path(&self.state, &at.lock)?;
        Record::parse(&std::fs::read_to_string(path).ok()?)
    }

    /// The commit the lock of `at` holds.
    fn locked_commit(&self, at: &PinAt) -> String {
        Locked::read(&at.lock)
            .unwrap()
            .unwrap()
            .commit()
            .to_string()
    }

    /// How many records the state root holds.
    fn records(&self) -> usize {
        std::fs::read_dir(self.state.join("follows"))
            .map(|d| d.count())
            .unwrap_or(0)
    }
}

fn lock_name(f: &Fixture) -> String {
    f.lock.display().to_string()
}

// Fails if a newer version the requirement matches is not said as inside, or if the line is not
// the design's, with the lock's path.
#[test]
fn a_newer_version_inside_the_range_is_said_to_be_moved_to() {
    let f = Fixture::new();
    let at = f.range_locked();
    f.release("0.4.2");
    assert_eq!(
        f.daily(&at, NOW),
        Some(format!(
            "widget: 0.4.2 is out, inside ^0.4; `widget pin update` moves {} to it",
            lock_name(&f)
        ))
    );
}

// Fails if a version past the requirement is said as inside, or is not said at all.
#[test]
fn a_newer_version_outside_the_range_says_the_pin_has_to_change() {
    let f = Fixture::new();
    let at = f.range_locked();
    f.release("0.5.0");
    assert_eq!(
        f.daily(&at, NOW).as_deref(),
        Some("widget: 0.5.0 is out, outside ^0.4; the pin itself has to change for it")
    );
    let held = f.record(&at).unwrap();
    assert_eq!(
        (held.newer_inside.as_str(), held.newer_outside.as_str()),
        ("", "0.5.0")
    );
}

// Fails if the one line is the outside one where both an inside and an outside version exist,
// or if either is dropped from the record.
#[test]
fn an_inside_version_is_said_before_an_outside_one_and_both_are_recorded() {
    let f = Fixture::new();
    let at = f.range_locked();
    f.release("0.5.0");
    f.release("0.4.2");
    f.release("0.4.3");
    let said = f.daily(&at, NOW).unwrap();
    assert!(said.contains("0.4.3 is out, inside ^0.4"), "{said}");
    let held = f.record(&at).unwrap();
    assert_eq!(
        (held.newer_inside.as_str(), held.newer_outside.as_str()),
        ("0.4.3", "0.5.0")
    );
}

// Fails if nothing newer says anything, or is recorded as an ask that did not answer, or if a
// pre-release that no comparator names counts as a newer version.
#[test]
fn nothing_newer_says_nothing_and_a_prerelease_is_not_newer() {
    let f = Fixture::new();
    let at = f.range_locked();
    f.release("0.5.0-rc.1");
    f.release("0.3.9");
    assert_eq!(f.daily(&at, NOW), None);
    let held = f.record(&at).unwrap();
    assert!(held.answered, "an ask that found nothing is an answer");
    assert_eq!(
        (&held.newer_inside, &held.newer_outside, &held.newer_head),
        (&String::new(), &String::new(), &None)
    );
}

// Fails if a version pin, whose requirement is itself, counts a newer version as inside.
#[test]
fn a_newer_version_than_an_exact_pin_is_outside() {
    let f = Fixture::new();
    let commit = f.remote.commit("one");
    f.remote.tag("0.4.1");
    let reference = Reference::Version("0.4.1".into());
    f.lock(
        reference.clone(),
        &f.remote.url(),
        &commit,
        "0.4.1",
        "0.4.1",
    );
    let at = f.at(reference);
    f.release("0.4.2");
    assert_eq!(
        f.daily(&at, NOW).as_deref(),
        Some("widget: 0.4.2 is out, outside 0.4.1; the pin itself has to change for it")
    );
}

// Fails if a branch that moved past its lock is not said, with the lock's path and the head,
// or if a branch at its lock says anything.
#[test]
fn a_branch_moved_past_its_lock_says_so_and_one_at_it_does_not() {
    let f = Fixture::new();
    let first = f.remote.commit("one");
    let reference = Reference::Branch("dev".into());
    crate::test_fixtures::locked_at(reference.clone(), &f.remote.url(), &first, None, None)
        .write(&f.lock, "widget")
        .unwrap();
    let at = f.at(reference);
    assert_eq!(f.daily(&at, NOW), None);
    let second = f.remote.commit("two");
    assert_eq!(
        f.daily(&at, NOW + DAY),
        Some(format!(
            "widget: dev on {} is at {second}, past what {} holds; `widget pin update` moves {} \
             to it",
            f.remote.url(),
            lock_name(&f),
            lock_name(&f)
        ))
    );
}

// Fails if a branch head that is no commit is kept without being read as a `Commit`: taking the
// `Commit::parse` out of `ask` writes the record and says the head as newer, and the assertions on
// the line and on no record fail.
#[test]
fn a_branch_head_that_is_no_commit_is_said_and_writes_no_record() {
    let f = Fixture::new();
    let first = f.remote.commit("one");
    let reference = Reference::Branch("dev".into());
    crate::test_fixtures::locked_at(reference.clone(), &f.remote.url(), &first, None, None)
        .write(&f.lock, "widget")
        .unwrap();
    let at = f.at(reference);
    let git = crate::test_fixtures::GitStandingIn::new(
        &f.remote.scratch("git"),
        "case \" $* \" in *\" ls-remote \"*) printf 'abc1234\\trefs/heads/dev\\n'; exit 0;; esac",
    );
    let said = daily(&T, &at, &f.state, false, &git, NOW, ASK_DEADLINE);
    assert_eq!(
        said,
        Some(format!(
            "widget: {} answered abc1234 for branch dev, which is no commit: \"abc1234\" is no full \
             commit: 40 or 64 lowercase hex digits",
            f.remote.url()
        ))
    );
    assert_eq!(f.record(&at), None);
    assert_eq!(f.records(), 0);
}

// Fails if the ask is made again within the day, or is not made when the day is up: the
// boundary is a whole day since the last ask, read through the clock handed in.
#[test]
fn the_ask_is_made_once_a_day() {
    let f = Fixture::new();
    let at = f.range_locked();
    f.release("0.4.2");
    assert!(f.daily(&at, NOW).is_some());
    f.release("0.4.3");
    assert_eq!(
        f.daily(&at, NOW + DAY - 1),
        None,
        "asked twice inside a day"
    );
    assert_eq!(f.record(&at).unwrap().asked, NOW);
    let said = f.daily(&at, NOW + DAY).unwrap();
    assert!(said.contains("0.4.3 is out"), "{said}");
    assert_eq!(f.record(&at).unwrap().asked, NOW + DAY);
}

// Fails if a record from after the clock holds the ask back: a clock set back is not trusted.
#[test]
fn a_record_from_the_future_does_not_hold_the_ask_back() {
    let f = Fixture::new();
    let at = f.range_locked();
    f.release("0.4.2");
    let path = record_path(&f.state, &at.lock).unwrap();
    write(&path, &Record {
        of:            Asked::new(&at.pin, Some(&Revision::as_written(&f.locked_commit(&at)))),
        asked:         NOW + 10 * DAY,
        answered:      true,
        known:         Some(NOW),
        newer_inside:  String::new(),
        newer_outside: String::new(),
        newer_head:    None,
    })
    .unwrap();
    assert!(f.daily(&at, NOW).is_some());
}

// Fails if a build script is told, or if the ask is recorded there: the run says nothing and
// leaves no record, so the next run outside it asks.
#[test]
fn nothing_is_asked_inside_a_build_script() {
    let f = Fixture::new();
    let at = f.range_locked();
    f.release("0.4.2");
    assert_eq!(
        daily(&T, &at, &f.state, true, &ThisProcess, NOW, ASK_DEADLINE),
        None
    );
    assert_eq!(f.record(&at), None);
}

// Fails if a remote that cannot be asked says anything, or leaves no record: an unreachable
// remote costs one deadline a day, so the failed ask is recorded as not answered.
#[test]
fn a_failed_ask_says_nothing_and_is_recorded_as_unanswered() {
    let f = Fixture::new();
    let gone = f
        .remote
        .scratch("gone")
        .join("remote.git")
        .display()
        .to_string();
    let reference = Reference::Range("^0.4".into());
    f.lock(reference.clone(), &gone, &"a".repeat(40), "0.4.1", "0.4.1");
    let at = f.at_url(reference, &gone);
    assert_eq!(f.daily(&at, NOW), None);
    let held = f.record(&at).unwrap();
    assert_eq!((held.asked, held.answered), (NOW, false));
    assert_eq!(f.daily(&at, NOW + 1), None);
    assert_eq!(
        f.record(&at).unwrap().asked,
        NOW,
        "asked again inside the day"
    );
}

// Fails if a tag or a rev, which name one commit, is asked, or a pin from an untracked layer,
// whose lock is not read, or a pin with no lock to compare to.
#[test]
fn a_pin_that_follows_nothing_or_has_no_tracked_lock_is_not_asked() {
    let f = Fixture::new();
    let commit = f.remote.commit("one");
    f.remote.tag("0.4.1");
    f.release("0.4.2");
    let url = f.remote.url();
    for reference in [Reference::Tag("0.4.1".into()), Reference::Rev(commit.clone())] {
        let (form, value) = (reference.form(), reference.value().to_string());
        crate::test_fixtures::locked_at(reference.clone(), &url, &commit, None, None)
            .write(&f.lock, "widget")
            .unwrap();
        let at = f.at(reference);
        assert_eq!(f.daily(&at, NOW), None, "{form} {value}");
        assert_eq!(f.record(&at), None, "{form} {value} was recorded");
    }
    let range = Reference::Range("^0.4".into());
    f.lock(range.clone(), &url, &commit, "0.4.1", "0.4.1");
    let mut untracked = f.at(range.clone());
    untracked.untracked = Some("widget.local.toml".into());
    assert_eq!(f.daily(&untracked, NOW), None);
    assert_eq!(f.record(&untracked), None);
    std::fs::remove_file(&f.lock).unwrap();
    let unlocked = f.at(range);
    assert_eq!(f.daily(&unlocked, NOW), None);
    assert_eq!(f.record(&unlocked), None);
}

// Fails if a lock of another pin is compared to: the pin changed, and the lock moves first.
#[test]
fn a_lock_of_another_pin_is_not_compared_to() {
    let f = Fixture::new();
    let commit = f.remote.commit("one");
    f.remote.tag("0.4.1");
    f.release("0.4.2");
    f.lock(
        Reference::Range("^0.3".into()),
        &f.remote.url(),
        &commit,
        "0.4.1",
        "0.4.1",
    );
    let at = f.at(Reference::Range("^0.4".into()));
    assert_eq!(f.daily(&at, NOW), None);
    assert_eq!(f.record(&at), None);
}

// Fails if a record does not read back as it was written, or if text that is not a record reads
// as one.
#[test]
fn a_record_reads_back_and_garbage_is_no_record() {
    let held = Record {
        of:            Asked::new(&pin(), Some(&Revision::as_written("c0ffee"))),
        asked:         42,
        answered:      true,
        known:         Some(NOW),
        newer_inside:  "0.4.2".into(),
        newer_outside: String::new(),
        newer_head:    None,
    };
    assert_eq!(Record::parse(&held.render()), Some(held.clone()));
    let text = held.render();
    for cut in ["form=", "value=", "url=", "commit="] {
        let without: String = text
            .lines()
            .filter(|l| !l.starts_with(cut))
            .map(|l| format!("{l}\n"))
            .collect();
        assert_eq!(Record::parse(&without), None, "{cut}");
    }
    for bad in ["", "asked=x\n", "asked=1\nanswered=maybe\n", "answered=yes\nasked=1\n"] {
        assert_eq!(Record::parse(bad), None, "{bad:?}");
    }
}

fn pin() -> Pin {
    Pin {
        url:       "u".to_string(),
        reference: Reference::Range("^0.4".into()),
    }
}

// Fails if an ask is not due with no record, due a day on, or due inside the day.
#[test]
fn an_ask_is_due_with_no_record_and_a_day_after_the_last() {
    let held = Record {
        of:            Asked::new(&pin(), Some(&Revision::as_written("c0ffee"))),
        asked:         NOW,
        answered:      false,
        known:         None,
        newer_inside:  String::new(),
        newer_outside: String::new(),
        newer_head:    None,
    };
    assert!(Record::due(None, NOW));
    assert!(!Record::due(Some(&held), NOW));
    assert!(!Record::due(Some(&held), NOW + DAY - 1));
    assert!(Record::due(Some(&held), NOW + DAY));
}

// The record of a lock: its path made canonical, the pin and the locked commit.
#[path = "follow_tests/per_lock.rs"]
mod per_lock;

// Fails if a record whose newer head is no full commit is read as one that found nothing newer, or
// is kept with the text it holds.
#[test]
fn a_record_of_a_newer_head_that_is_no_commit_is_no_record() {
    let mut held = Record {
        of:            Asked::new(&pin(), Some(&Revision::as_written("c0ffee"))),
        asked:         NOW,
        answered:      true,
        known:         Some(NOW),
        newer_inside:  String::new(),
        newer_outside: String::new(),
        newer_head:    Some(crate::test_fixtures::full(&"a".repeat(40))),
    };
    let text = held.render();
    assert_eq!(Record::parse(&text), Some(held.clone()));
    let cut = text.replace(&"a".repeat(40), "aaaaaaa");
    assert_eq!(Record::parse(&cut), None);
    // The control: an empty one is nothing newer.
    held.newer_head = None;
    assert_eq!(Record::parse(&held.render()), Some(held));
}

// Fails if an ask that is not answered takes away the newer version one before it found, says that
// one again, or is written as though it had answered.
#[test]
fn a_failed_ask_keeps_what_the_last_answered_one_found() {
    let f = Fixture::new();
    let at = f.range_locked();
    f.release("0.4.2");
    assert!(f.daily(&at, NOW).is_some(), "found and said");
    std::fs::rename(&at.pin.url, format!("{}-gone", at.pin.url)).unwrap();
    assert_eq!(f.daily(&at, NOW + DAY), None);
    let held = f.record(&at).unwrap();
    assert_eq!((held.asked, held.answered), (NOW + DAY, false));
    assert_eq!(
        (held.known, held.newer_inside.as_str()),
        (Some(NOW), "0.4.2")
    );
    // An answered one writes all of it anew.
    std::fs::rename(format!("{}-gone", at.pin.url), &at.pin.url).unwrap();
    f.release("0.4.3");
    assert!(f.daily(&at, NOW + 2 * DAY).is_some());
    let held = f.record(&at).unwrap();
    assert_eq!((held.answered, held.known), (true, Some(NOW + 2 * DAY)));
    assert_eq!(held.newer_inside, "0.4.3");
}

// Fails if a record of the release before, which has no line for when it was known, is read as none,
// or as known where its ask was not answered.
#[test]
fn a_record_from_before_was_known_when_it_was_asked_where_it_was_answered() {
    for (answered, known) in [("yes", Some(5)), ("no", None)] {
        let text = format!(
            "form=branch\nvalue=dev\nurl=u\ncommit=\nasked=5\nanswered={answered}\nnewer_inside=\n\
             newer_outside=\nnewer_head=\n"
        );
        assert_eq!(Record::parse(&text).map(|r| r.known), Some(known));
    }
}
