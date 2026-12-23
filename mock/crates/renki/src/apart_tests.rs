//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

use std::cell::RefCell;

use super::*;

const KEY: &str = "0123456789abcdef";
const NEXT: &str = "fedcba9876543210";
const LAST: &str = "00112233445566ff";

fn at(dir: &tempfile::TempDir) -> Apart {
    Apart::of(dir.path(), Path::new("/repo"))
}

/// The log a build of `at` writes to, there and holding `text`.
fn said(at: &Apart, text: &str) {
    std::fs::create_dir_all(&at.dir).unwrap();
    std::fs::write(at.log(), text).unwrap();
}

fn dated(path: &Path, at: SystemTime) {
    let file = OpenOptions::new().append(true).open(path).unwrap();
    file.set_modified(at).unwrap();
}

// Fails if two builds of one checkout may be started at once, if a build of another checkout is held
// up, or if a checkout reached by two paths has two.
#[test]
fn a_checkout_has_one_build_at_a_time_and_holds_up_no_other() {
    let dir = tempfile::tempdir().unwrap();
    let held = at(&dir).take().unwrap().expect("nobody holds it");
    assert!(at(&dir).take().unwrap().is_none());
    assert!(
        Apart::of(dir.path(), Path::new("/other"))
            .take()
            .unwrap()
            .is_some()
    );
    drop(held);
    assert!(at(&dir).take().unwrap().is_some());
    let link = dir.path().join("link");
    std::os::unix::fs::symlink(dir.path(), &link).unwrap();
    assert_eq!(
        Apart::of(dir.path(), &link),
        Apart::of(dir.path(), dir.path())
    );
}

// Fails if a lock handed to another process goes with the value it was taken as, or stays after that
// process ends.
#[test]
fn a_lock_handed_on_is_held_until_the_other_process_ends() {
    let dir = tempfile::tempdir().unwrap();
    let held = at(&dir).take().unwrap().expect("nobody holds it");
    let end = dir.path().join("end");
    let mut other = Command::new("sh")
        .args([
            "-c",
            "i=0; while [ ! -e \"$1\" ] && [ $i -lt 600 ]; do i=$((i+1)); sleep 0.05; done",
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

// Fails if what a checkout wants does not read back whole, has no time, or is another checkout's.
#[test]
fn what_a_checkout_wants_reads_back_with_the_time_it_was_asked_for() {
    let dir = tempfile::tempdir().unwrap();
    assert!(at(&dir).wanted().unwrap_err().contains("could not be read"));
    let before = crate::now_millis();
    at(&dir).want(KEY, "a = 1\n\nb = 2\n").unwrap();
    let wanted = at(&dir).wanted().unwrap();
    assert_eq!(
        (wanted.key.as_str(), wanted.text.as_str()),
        (KEY, "a = 1\n\nb = 2\n")
    );
    assert!((before ..= crate::now_millis()).contains(&wanted.at));
    at(&dir).want(NEXT, "c = 3\n").unwrap();
    assert_eq!(at(&dir).wanted().unwrap().key, NEXT);
    let other = Apart::of(dir.path(), Path::new("/other"));
    assert!(other.wanted().is_err());
    std::fs::write(at(&dir).file("wanted"), "half of one").unwrap();
    assert!(at(&dir).wanted().unwrap_err().contains("holds no key"));
}

// Fails if an engine asked for again while it is built is held to the first time it was, or to a time
// another engine was asked for.
#[test]
fn an_engine_is_counted_from_when_it_was_asked_for_last() {
    let dir = tempfile::tempdir().unwrap();
    let apart = at(&dir);
    apart.want(KEY, "text").unwrap();
    let first = apart.wanted().unwrap();
    std::thread::sleep(Duration::from_millis(5));
    apart.want(KEY, "text").unwrap();
    assert!(apart.asked_last(&first) > first.at);
    apart.want(NEXT, "text").unwrap();
    assert_eq!(apart.asked_last(&first), first.at);
}

// Fails if the build ends while something else is wanted, builds what was passed over meanwhile, or
// builds one thing twice.
#[test]
fn the_build_goes_on_with_what_was_asked_for_last_and_passes_over_the_rest() {
    let dir = tempfile::tempdir().unwrap();
    let apart = at(&dir);
    apart.want(KEY, "first").unwrap();
    said(&apart, "");
    let had = RefCell::new(Vec::new());
    let answer = apart.have_the_wanted(&RefCell::new(Vec::new()), |want| {
        had.borrow_mut().push(want.key.clone());
        if want.key == KEY {
            apart.want(NEXT, "second").unwrap();
            apart.want(LAST, "third").unwrap();
        } else {
            // The same again, asked for by a run while it is built.
            apart.want(LAST, "third").unwrap();
        }
        Ok(())
    });
    assert_eq!(answer, Ok(()));
    assert_eq!(*had.borrow(), [KEY, LAST]);
    assert!(!apart.log().exists(), "nothing more to do");
    assert!(!apart.failure(KEY).log().exists());
}

// Fails if a build that was refused leaves no log, its reason is not in it, the next build is not
// gone on with after it, or an earlier failure outlives a build that came to something.
#[test]
fn a_refused_build_leaves_its_log_and_the_next_is_gone_on_with() {
    let dir = tempfile::tempdir().unwrap();
    let apart = at(&dir);
    apart.want(KEY, "first").unwrap();
    said(&apart, "cargo said no\n");
    said_before(&apart, NEXT);
    let log = RefCell::new(OpenOptions::new().append(true).open(apart.log()).unwrap());
    let ended = std::cell::Cell::new(None);
    let answer = apart.have_the_wanted(&log, |want| {
        if want.key == KEY {
            apart.want(NEXT, "second").unwrap();
            // The hour is counted from here, and not from where the build began.
            std::thread::sleep(Duration::from_millis(60));
            ended.set(Some(SystemTime::now()));
            return Err("widget: refused".to_owned());
        }
        Ok(())
    });
    assert_eq!(answer, Ok(()));
    assert_eq!(
        std::fs::read_to_string(apart.failure(KEY).log()).unwrap(),
        "cargo said no\nwidget: refused\n"
    );
    assert!(!apart.failure(NEXT).log().exists(), "it was built since");
    let kept = std::fs::metadata(apart.failure(KEY).log()).unwrap();
    // A file system may date a file by the tick before.
    let tick = Duration::from_millis(20);
    assert!(kept.modified().unwrap() + tick >= ended.get().unwrap());
}

fn said_before(apart: &Apart, key: &str) {
    std::fs::create_dir_all(failed_dir(&apart.dir)).unwrap();
    std::fs::write(apart.failure(key).log(), "an earlier failure").unwrap();
}

// Fails if the log of one build is in the next one's, so a failure is read under the wrong commit.
#[test]
fn the_log_starts_over_with_each_build() {
    let dir = tempfile::tempdir().unwrap();
    let apart = at(&dir);
    apart.want(KEY, "first").unwrap();
    said(&apart, "of the first\n");
    let log = RefCell::new(OpenOptions::new().append(true).open(apart.log()).unwrap());
    let _ = apart.have_the_wanted(&log, |want| {
        if want.key == KEY {
            apart.want(NEXT, "second").unwrap();
            return Ok(());
        }
        Err("of the second".to_owned())
    });
    assert_eq!(
        std::fs::read_to_string(apart.failure(NEXT).log()).unwrap(),
        "of the second\n"
    );
}

// Fails if a build that panics leaves no word of it, so every run starts it again and says that it is
// being built.
#[test]
fn a_build_that_panics_is_a_failure() {
    let dir = tempfile::tempdir().unwrap();
    let apart = at(&dir);
    apart.want(KEY, "first").unwrap();
    let ended = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        apart.have_the_wanted(&RefCell::new(Vec::new()), |_| panic!("on purpose"))
    }));
    assert!(ended.is_err());
    assert!(apart.failure(KEY).is_recent(SystemTime::now()));
}

// Fails if a failure is forgotten before its hour is over, kept after it, or read from a time that has
// not come.
#[test]
fn a_failure_holds_for_an_hour_and_not_from_a_time_to_come() {
    let dir = tempfile::tempdir().unwrap();
    let failure = at(&dir).failure(KEY);
    let now = SystemTime::now();
    assert!(!failure.is_recent(now));
    // No log to keep, as where the disk is full: it is a failure all the same.
    failure.keep(&dir.path().join("none"));
    assert_eq!(std::fs::read_to_string(failure.log()).unwrap(), "");
    assert!(failure.is_recent(SystemTime::now()));
    dated(failure.log(), now);
    let second = Duration::from_secs(1);
    assert!(failure.is_recent(now + AGAIN_AFTER - second));
    assert!(!failure.is_recent(now + AGAIN_AFTER));
    assert!(!failure.is_recent(now - second), "the clock was set back");
}

// Fails if the sweep takes the files of a build under way, a file written today, or a lock, or leaves
// what is old.
#[test]
fn the_sweep_takes_what_is_a_day_old_and_not_of_a_build_under_way() {
    let dir = tempfile::tempdir().unwrap();
    let (apart, running) = (at(&dir), Apart::of(dir.path(), Path::new("/running")));
    let _held = running.take().unwrap().expect("nobody holds it");
    // One with nothing but the lock a build once held.
    let idle = Apart::of(dir.path(), Path::new("/idle"));
    drop(idle.take().unwrap());
    for each in [&apart, &running] {
        each.want(KEY, "text").unwrap();
        said(each, "said");
    }
    apart.failure(KEY).keep(&apart.log());
    let there = |a: &Apart| [a.log(), a.file("wanted")].map(|f| f.exists());
    let today = SystemTime::now();
    sweep(dir.path(), today);
    assert_eq!(there(&apart), [true, true]);
    assert!(apart.failure(KEY).log().exists());
    sweep(dir.path(), today + KEPT + Duration::from_secs(60));
    assert_eq!(there(&apart), [false, false]);
    assert!(!apart.failure(KEY).log().exists());
    assert_eq!(there(&running), [true, true], "its build is under way");
    assert!(running.file("lock").is_file() && idle.file("lock").is_file());
}
