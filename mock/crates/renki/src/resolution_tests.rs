//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A run's resolution and its lock against a local bare repository as the remote, the build
//! handed in as a function so no test needs `cargo`.

use std::cell::RefCell;

use super::*;
use crate::ask::{ASK_DEADLINE, ThisProcess};
use crate::test_remote::Remote;
use crate::tool::VersionSource;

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

const OWNS: Tool = Tool {
    version_source: VersionSource::RegistryThenGitTag,
    ..T
};

/// What one run had: each build asked for, by key and label, and how it ended.
struct Seen {
    builds: RefCell<Vec<(String, String)>>,
}

impl Seen {
    fn new() -> Seen {
        Seen {
            builds: RefCell::new(Vec::new()),
        }
    }

    /// A build that records what it was asked and answers `answer`.
    fn build(
        &self,
        answer: Result<(), BuildError>,
    ) -> impl FnMut(&Tool, &Path, &str, &Resolved, &Path) -> Result<PathBuf, BuildError> + '_ {
        move |_, _, key, resolved, _| {
            self.builds
                .borrow_mut()
                .push((key.to_string(), resolved.label().to_string()));
            answer
                .clone()
                .map(|()| PathBuf::from(format!("built/{key}")))
        }
    }

    fn labels(&self) -> Vec<String> {
        self.builds
            .borrow()
            .iter()
            .map(|(_, l)| l.clone())
            .collect()
    }
}

/// A run's surroundings: the remote, a cache, a root, and the lock beside `widget.toml`.
struct Fixture {
    remote: Remote,
    cache:  PathBuf,
    root:   PathBuf,
    lock:   PathBuf,
}

impl Fixture {
    fn new() -> Fixture {
        let remote = Remote::new();
        let cache = remote.scratch("cache");
        let root = remote.scratch("repo");
        let lock = crate::lock::lock_path(&root.join("widget.toml"));
        Fixture {
            remote,
            cache,
            root,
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
            built:     Table::default(),
        }
    }

    fn run(&self, tool: &Tool, at: &PinAt, build: impl Build) -> Result<Built, String> {
        self.run_within(tool, at, ASK_DEADLINE, build)
    }

    fn run_within(
        &self,
        tool: &Tool,
        at: &PinAt,
        deadline: Duration,
        build: impl Build,
    ) -> Result<Built, String> {
        let (cache, root, say) = (&self.cache, &self.root, crate::say::stderr());
        let asking = Asking::new(&ThisProcess, deadline);
        resolved_and_built(tool, at, cache, root, &asking, &say, build)
    }

    fn locked(&self) -> Option<Locked> {
        Locked::read(&self.lock).unwrap()
    }

    /// The remote moved away, so nothing can ask it.
    fn unreachable(&self) -> String {
        self.remote
            .scratch("gone")
            .join("remote.git")
            .display()
            .to_string()
    }

    /// An engine kept under `key_rev` with cargo's record naming it from `source`, or with no
    /// record.
    fn kept(&self, tool: &Tool, url: &str, key_rev: &str, source: Option<&str>) -> String {
        let toolchain = crate::cache::rustc_fingerprint(Some(&self.root));
        let key = crate::cache::compute_key(url, key_rev, &toolchain);
        let root = crate::cache::builds_dir(&self.cache).join(&key);
        std::fs::create_dir_all(root.join("bin")).unwrap();
        std::fs::write(root.join("bin").join(tool.engine_bin_name()), "kept").unwrap();
        if let Some(source) = source {
            let record = format!("[v1]\n\"engine 1.2.3 ({source})\" = [\"engine\"]\n");
            std::fs::write(root.join(".crates.toml"), record).unwrap();
        }
        key
    }
}

#[test]
fn a_first_run_writes_the_lock_after_its_engine_and_a_refused_build_writes_none() {
    // Mutation: writing the lock before the build fails the first half; writing it whatever
    // the build answered fails the second.
    let f = Fixture::new();
    let commit = f.remote.commit("one");
    f.remote.tag("v1");
    let at = f.at(Reference::Tag("v1".into()));

    let seen = Seen::new();
    let err = f.run(
        &T,
        &at,
        seen.build(Err(BuildError::Refused("broke".into()))),
    );
    assert_eq!(err.err().as_deref(), Some("broke"));
    assert_eq!(f.locked(), None, "a refused build wrote the lock");

    let built = f.run(&T, &at, seen.build(Ok(()))).unwrap();
    assert_eq!(built.resolved.key_rev, format!("tag:v1@{commit}"));
    let locked = f.locked().unwrap();
    assert_eq!(
        (locked.commit().as_str(), locked.tag()),
        (commit.as_str(), Some("v1"))
    );
    assert_eq!(locked.reference(), &Reference::Tag("v1".into()));
    assert_eq!(seen.labels(), ["v1", "v1"]);
}

#[test]
fn a_locked_run_runs_its_commit_with_no_remote_and_a_moved_tag_changes_nothing() {
    // Mutation: asking the remote where the lock holds the pin fails the moved tag's assertion
    // and the run with no remote.
    let f = Fixture::new();
    let commit = f.remote.commit("one");
    f.remote.tag("v1");
    let at = f.at(Reference::Tag("v1".into()));
    let seen = Seen::new();
    let first = f.run(&T, &at, seen.build(Ok(()))).unwrap();

    f.remote.commit("two");
    f.remote.tag("v1");
    let again = f.run(&T, &at, seen.build(Ok(()))).unwrap();
    assert_eq!(again.key, first.key, "a moved tag moved a locked run");
    assert_eq!(f.locked().unwrap().commit().as_str(), commit);

    // The remote gone: the lock alone answers, under the same url.
    let gone = f.unreachable();
    let lock = crate::test_fixtures::locked_at(
        Reference::Tag("v1".into()),
        &gone,
        &commit,
        Some("v1".into()),
        None,
    );
    lock.write(&f.lock, "widget").unwrap();
    let offline = f.run(
        &T,
        &f.at_url(Reference::Tag("v1".into()), &gone),
        seen.build(Ok(())),
    );
    assert_eq!(
        offline.unwrap().resolved.git_ref(),
        Some(("rev", commit.as_str()))
    );
}

#[test]
fn a_locked_branch_stays_when_its_branch_moves() {
    // Mutation: a locked branch that asks for its head on every run fails this.
    let f = Fixture::new();
    let first = f.remote.commit("one");
    let at = f.at(Reference::Branch("dev".into()));
    let seen = Seen::new();
    f.run(&T, &at, seen.build(Ok(()))).unwrap();
    f.remote.commit("two");
    let again = f.run(&T, &at, seen.build(Ok(()))).unwrap();
    assert_eq!(again.resolved.key_rev, first);
    assert_eq!(f.locked().unwrap().commit().as_str(), first);
}

#[test]
fn an_edited_pin_moves_the_lock() {
    // Mutation: reading a lock of another pin as this pin's fails this.
    let f = Fixture::new();
    f.remote.commit("one");
    f.remote.tag("v1");
    let two = f.remote.commit("two");
    f.remote.tag("v2");
    let seen = Seen::new();
    f.run(&T, &f.at(Reference::Tag("v1".into())), seen.build(Ok(())))
        .unwrap();
    let moved = f
        .run(&T, &f.at(Reference::Tag("v2".into())), seen.build(Ok(())))
        .unwrap();
    assert_eq!(moved.resolved.label(), "v2");
    let locked = f.locked().unwrap();
    assert_eq!(
        (locked.reference(), locked.commit().as_str()),
        (&Reference::Tag("v2".into()), two.as_str())
    );
}

#[test]
fn a_written_lock_says_what_it_locked_what_it_held_or_why_it_could_not_be_written() {
    // Mutation: one line for a first lock and a moved one fails the second assertion; a run
    // that stops where the lock could not be written fails the run below.
    let c = "a".repeat(40);
    let now = crate::test_fixtures::locked_at(
        Reference::Tag("v2".into()),
        "u",
        &c,
        Some("v2".into()),
        None,
    );
    let before = crate::test_fixtures::locked_at(
        Reference::Tag("v1".into()),
        "u",
        &c,
        Some("v1".into()),
        None,
    );
    assert_eq!(
        wrote("widget", "w.lock", &now, None, "v2", Ok(())),
        format!(
            "widget: locked tag v2 to v2 at {c} in w.lock; commit it, so every clone runs this commit"
        )
    );
    assert_eq!(
        wrote("widget", "w.lock", &now, Some(&before), "v2", Ok(())),
        format!(
            "widget: the pin is now tag v2, and w.lock held tag v1; locked to v2 at {c}; commit \
             it, so every clone runs this commit"
        )
    );
    assert_eq!(
        wrote("widget", "w.lock", &now, None, "v2", Err("denied".into())),
        format!("widget: w.lock could not be written (denied); running v2 at {c} without it")
    );

    let f = Fixture::new();
    f.remote.commit("one");
    f.remote.tag("v1");
    let mut at = f.at(Reference::Tag("v1".into()));
    at.lock = f
        .remote
        .scratch("no-such")
        .join("missing")
        .join("widget.lock");
    let seen = Seen::new();
    assert!(
        f.run(&T, &at, seen.build(Ok(()))).is_ok(),
        "a lock not written stopped the run"
    );
}

#[test]
fn a_range_and_a_version_lock_their_tag_and_their_version() {
    // Mutation: a lock that drops the version, or a range resolved to anything but its
    // highest match, fails this.
    let f = Fixture::new();
    f.remote.commit("one");
    f.remote.tag("0.4.1");
    let high = f.remote.commit("two");
    f.remote.tag("0.4.2");
    let seen = Seen::new();
    f.run(
        &T,
        &f.at(Reference::Range("^0.4".into())),
        seen.build(Ok(())),
    )
    .unwrap();
    let l = f.locked().unwrap();
    assert_eq!(
        (l.commit().as_str(), l.version()),
        (high.as_str(), Some("0.4.2"))
    );
    f.run(
        &T,
        &f.at(Reference::Version("0.4.1".into())),
        seen.build(Ok(())),
    )
    .unwrap();
    assert_eq!(f.locked().unwrap().version(), Some("0.4.1"));
}

#[test]
fn an_override_from_an_untracked_layer_neither_reads_nor_writes_the_lock() {
    // Mutation: reading the lock for an untracked pin fails on the unreadable lock; writing it
    // fails the unchanged text.
    let f = Fixture::new();
    f.remote.commit("one");
    f.remote.tag("v1");
    std::fs::write(&f.lock, "not = \"a lock\"\n").unwrap();
    let mut at = f.at(Reference::Tag("v1".into()));
    at.untracked = Some("widget.local.toml".into());
    let seen = Seen::new();
    f.run(&T, &at, seen.build(Ok(()))).unwrap();
    assert_eq!(
        std::fs::read_to_string(&f.lock).unwrap(),
        "not = \"a lock\"\n"
    );
}

#[test]
fn a_lock_that_does_not_read_is_refused_and_left() {
    // Mutation: writing over a lock that does not read fails the unchanged text.
    let f = Fixture::new();
    f.remote.commit("one");
    f.remote.tag("v1");
    std::fs::write(&f.lock, "form = \"head\"\n").unwrap();
    let seen = Seen::new();
    let err = f
        .run(&T, &f.at(Reference::Tag("v1".into())), seen.build(Ok(())))
        .err()
        .unwrap();
    assert!(
        err.contains("does not read: the lock has no value"),
        "{err}"
    );
    assert!(err.contains("`widget pin update` writes it again"), "{err}");
    assert_eq!(
        std::fs::read_to_string(&f.lock).unwrap(),
        "form = \"head\"\n"
    );
    assert!(seen.labels().is_empty());
}

#[test]
fn with_no_remote_an_unlocked_pin_is_refused_naming_the_url_and_the_lock() {
    // Mutation: building with nothing resolved, or one line for both cases, fails this.
    let f = Fixture::new();
    let gone = f.unreachable();
    let seen = Seen::new();
    let at = f.at_url(Reference::Range("^1".into()), &gone);
    let none = f.run(&T, &at, seen.build(Ok(()))).err().unwrap();
    assert!(
        none.starts_with(&format!("widget: {gone} could not be asked for range ^1 (")),
        "{none}"
    );
    assert!(none.ends_with("and there is no lock to run from"), "{none}");
    let other = crate::test_fixtures::locked_at(
        Reference::Range("^0".into()),
        &gone,
        &"a".repeat(40),
        Some("0.1.0".into()),
        Some("0.1.0".into()),
    );
    other.write(&f.lock, "widget").unwrap();
    let held = f.run(&T, &at, seen.build(Ok(()))).err().unwrap();
    assert!(
        held.ends_with("holds range ^0, the pin before it was changed"),
        "{held}"
    );
    assert!(seen.labels().is_empty());
}

#[test]
fn an_engine_an_earlier_launcher_kept_runs_offline_before_a_lock() {
    // Mutation: an upgrade looking under any key but the earlier launcher's fails this, and so
    // does one that writes a lock.
    let f = Fixture::new();
    let gone = f.unreachable();
    let seen = Seen::new();
    for (reference, key_rev) in [
        (Reference::Tag("v1".into()), "tag:v1"),
        (Reference::Version("1.2.3".into()), "v:1.2.3"),
    ] {
        let key = f.kept(&T, &gone, key_rev, None);
        let built = f
            .run(&T, &f.at_url(reference, &gone), seen.build(Ok(())))
            .unwrap();
        assert_eq!(built.key, key);
        assert!(built.bin.is_file());
    }
    assert!(seen.labels().is_empty(), "a kept engine was built again");
    assert_eq!(f.locked(), None);
}

#[test]
fn a_kept_version_key_runs_only_where_cargo_records_a_registry_source() {
    // Mutation: running a kept `v:<v>` whatever its record says fails the git, path and
    // missing cases; reading `registry+` alone fails the sparse case.
    for (source, runs) in [
        (
            Some("registry+https://github.com/rust-lang/crates.io-index"),
            true,
        ),
        (Some("sparse+https://index.example.org/"), true),
        (
            Some("git+https://example.org/e.git?tag=1.2.3#0123456"),
            false,
        ),
        (Some("path+file:///somewhere"), false),
        (None, false),
    ] {
        let f = Fixture::new();
        let commit = f.remote.commit("one");
        f.remote.tag("1.2.3");
        let key = f.kept(&OWNS, &f.remote.url(), "v:1.2.3", source);
        let seen = Seen::new();
        let built = f
            .run(
                &OWNS,
                &f.at(Reference::Version("1.2.3".into())),
                seen.build(Ok(())),
            )
            .unwrap();
        if runs {
            assert_eq!(
                (built.key, built.resolved.label()),
                (key, "1.2.3"),
                "{source:?}"
            );
            assert!(seen.labels().is_empty(), "{source:?}");
        } else {
            assert_ne!(built.key, key, "{source:?}");
            assert_eq!(
                built.resolved.key_rev,
                format!("tag:1.2.3@{commit}"),
                "{source:?}"
            );
            assert_eq!(seen.labels(), ["1.2.3"], "{source:?}");
        }
        assert_eq!(f.locked().unwrap().commit().as_str(), commit, "{source:?}");
    }
}

#[test]
fn the_registry_is_built_first_and_a_refusal_falls_to_the_tags_commit() {
    // Mutation: the git build first, or no git build after a refused registry build, fails this.
    let f = Fixture::new();
    f.remote.commit("one");
    f.remote.tag("v1.2.3");
    const V: Tool = Tool {
        hooks: crate::tool::Hooks {
            version_tags: Some(|v| vec![format!("v{v}")]),
            ..crate::tool::Hooks::NONE
        },
        ..OWNS
    };
    let labels = RefCell::new(Vec::new());
    let build = |_: &Tool, _: &Path, k: &str, r: &Resolved, _: &Path| {
        labels.borrow_mut().push(r.label().to_string());
        match r.label() {
            "1.2.3" => Err(BuildError::Refused("no such version".into())),
            _ => Ok(PathBuf::from(k)),
        }
    };
    let built = f
        .run(&V, &f.at(Reference::Version("1.2.3".into())), build)
        .unwrap();
    assert_eq!(*labels.borrow(), ["1.2.3", "v1.2.3"]);
    assert_eq!(built.resolved.label(), "v1.2.3");
}

#[test]
fn a_lost_commit_is_said_only_where_the_remote_never_had_it() {
    // Mutation: the line on any refused build of a locked commit fails the second and third
    // cases; no line at all fails the first.
    let f = Fixture::new();
    let have = f.remote.commit("one");
    let at = f.at(Reference::Branch("dev".into()));
    let refused = || Err(BuildError::Refused("broke".into()));
    let never = "1".repeat(40);

    crate::test_fixtures::locked_at(at.pin.reference.clone(), &at.pin.url, &never, None, None)
        .write(&f.lock, "widget")
        .unwrap();
    let seen = Seen::new();
    let lost = f.run(&T, &at, seen.build(refused())).err().unwrap();
    let lock = f.lock.display();
    let url = &at.pin.url;
    assert_eq!(
        lost,
        format!(
            "broke\nwidget: {lock} holds {never}, which {url} does not have, so it cannot be \
             built; `widget pin update` resolves branch dev again"
        )
    );

    let zero = f
        .run_within(&T, &at, Duration::ZERO, seen.build(refused()))
        .err()
        .unwrap();
    assert_eq!(
        zero, "broke",
        "a deadline passed in the ask was taken for a lost commit"
    );

    crate::test_fixtures::locked_at(at.pin.reference.clone(), &at.pin.url, &have, None, None)
        .write(&f.lock, "widget")
        .unwrap();
    let own = f.run(&T, &at, seen.build(refused())).err().unwrap();
    assert_eq!(own, "broke");
    assert_eq!(
        f.locked().unwrap().commit().as_str(),
        have,
        "a refused build moved the lock"
    );
}

#[test]
fn a_build_that_could_not_start_asks_nothing_of_the_remote() {
    // Mutation: asking after a build that never started fails this.
    let f = Fixture::new();
    f.remote.commit("one");
    let at = f.at(Reference::Branch("dev".into()));
    let never = "1".repeat(40);
    crate::test_fixtures::locked_at(at.pin.reference.clone(), &at.pin.url, &never, None, None)
        .write(&f.lock, "widget")
        .unwrap();
    let seen = Seen::new();
    let err = f
        .run(
            &T,
            &at,
            seen.build(Err(BuildError::NotStarted("no cargo".into()))),
        )
        .err()
        .unwrap();
    assert_eq!(err, "no cargo");
}
