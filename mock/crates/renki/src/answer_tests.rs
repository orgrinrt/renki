//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! What a remote answers that is no commit, and the one fetch of a lost commit, through a `git` the
//! test stands in for, so the answer and the refusal are the test's own. A run and `pin update` are
//! asked with the build handed in as a function, so no test runs `cargo`.

use std::cell::Cell;

use super::*;
use crate::ask::ASK_DEADLINE;
use crate::pin_update::updated;
use crate::test_fixtures::GitStandingIn;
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

/// What the stand-in answers every listing with: a tag and a branch that name no commit, and a
/// version that names text spelled as a commit but for its capitals.
const NO_COMMIT: &str = r#"case " $* " in *" ls-remote "*)
printf 'zz\trefs/tags/v1\nzz\trefs/tags/v1^{}\nabc1234\trefs/heads/dev\n'
printf '0123456789ABCDEF0123456789ABCDEF01234567\trefs/tags/1.2.3\n'
exit 0;; esac"#;

/// What the stand-in does to a fetch that holds `--end-of-options`, as a git older than 2.24 does.
const OLD_GIT: &str = r#"case " $* " in *" --end-of-options "*)
echo "error: unknown option end-of-options" >&2
exit 129;; esac"#;

const BAD_COMMIT: &str = "is no full commit: 40 or 64 lowercase hex digits";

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
        PinAt {
            pin:       Pin {
                url: self.remote.url(),
                reference,
            },
            lock:      self.lock.clone(),
            untracked: None,
            built:     Table::default(),
        }
    }

    fn run(&self, at: &PinAt, git: &GitStandingIn, build: impl Build) -> Result<Built, String> {
        let say = crate::say::stderr();
        resolved_and_built(
            &T,
            at,
            &self.cache,
            &self.root,
            &Asking::new(git, ASK_DEADLINE),
            &say,
            build,
        )
    }

    fn update(&self, at: &PinAt, git: &GitStandingIn, build: impl Build) -> Result<String, String> {
        let say = crate::say::stderr();
        updated(
            &T,
            at,
            &self.cache,
            &self.root,
            &Asking::new(git, ASK_DEADLINE),
            &say,
            build,
        )
    }
}

/// A build that counts its calls and answers `answer`.
fn build(
    calls: &Cell<usize>,
    answer: Result<(), BuildError>,
) -> impl FnMut(&Tool, &Path, &str, &Resolved, &Path) -> Result<PathBuf, BuildError> + '_ {
    move |_, _, key, _, _| {
        calls.set(calls.get() + 1);
        answer
            .clone()
            .map(|()| PathBuf::from(format!("built/{key}")))
    }
}

/// The line of a remote's answer `text` for the pin `form` `value` on `url`.
fn line_of(url: &str, text: &str, form: &str, value: &str) -> String {
    format!(
        "widget: {url} answered {text} for {form} {value}, which is no commit: \"{text}\" {BAD_COMMIT}"
    )
}

// Fails if an answer is built or locked without being read as a full commit, if any form is let
// through unread, or if the line names another text, form or value than the pin's and the answer's.
#[test]
fn an_answer_that_is_no_commit_is_refused_and_nothing_is_built_or_locked() {
    let f = Fixture::new();
    let url = f.remote.url();
    let upper = "0123456789ABCDEF0123456789ABCDEF01234567";
    for (reference, text) in [
        (Reference::Tag("v1".into()), "zz"),
        (Reference::Branch("dev".into()), "abc1234"),
        (Reference::Version("1.2.3".into()), upper),
        (Reference::Range("^1".into()), upper),
    ] {
        let git = GitStandingIn::new(&f.remote.scratch("stand-in"), NO_COMMIT);
        let (form, value) = (reference.form(), reference.value().to_string());
        let calls = Cell::new(0);
        let err = f
            .run(&f.at(reference), &git, build(&calls, Ok(())))
            .err()
            .unwrap_or_else(|| panic!("{form} {value}: an answer that is no commit was taken"));
        assert_eq!(err, line_of(&url, text, form, &value));
        assert_eq!(calls.get(), 0, "{form} {value}: built an engine for it");
        assert!(!f.lock.exists(), "{form} {value}: locked it");
    }
}

// Fails if a rev, which asks nothing and is built as written, is read as a remote's answer and
// refused for being short, or if the remote is asked for it.
#[test]
fn a_short_rev_is_no_answer_of_a_remote_and_is_not_refused() {
    let f = Fixture::new();
    let git = GitStandingIn::new(&f.remote.scratch("stand-in"), NO_COMMIT);
    let calls = Cell::new(0);
    let built = f
        .run(
            &f.at(Reference::Rev("abc1234".into())),
            &git,
            build(&calls, Ok(())),
        )
        .unwrap();
    assert_eq!(built.resolved.git_ref(), Some(("rev", "abc1234")));
    assert_eq!(calls.get(), 1);
    let asked: Vec<String> = git.calls().collect();
    assert!(asked.is_empty(), "a rev asked a remote: {asked:?}");
}

// Fails if `pin update` builds, writes the lock, or says anything but the line a run says, for an
// answer that is no commit.
#[test]
fn update_refuses_an_answer_that_is_no_commit_and_leaves_the_lock() {
    let f = Fixture::new();
    let at = f.at(Reference::Tag("v1".into()));
    let held = "a".repeat(40);
    crate::test_fixtures::locked_at(
        at.pin.reference.clone(),
        &at.pin.url,
        &held,
        Some("v1".into()),
        None,
    )
    .write(&f.lock, "widget")
    .unwrap();
    let before = std::fs::read(&f.lock).unwrap();
    let git = GitStandingIn::new(&f.remote.scratch("stand-in"), NO_COMMIT);
    let calls = Cell::new(0);
    let err = f.update(&at, &git, build(&calls, Ok(()))).unwrap_err();
    assert_eq!(err, line_of(&at.pin.url, "zz", "tag", "v1"));
    assert_eq!(calls.get(), 0, "built an engine for it");
    assert_eq!(std::fs::read(&f.lock).unwrap(), before, "the lock moved");
}

// Fails if the fetch of a lost commit is asked with the url or the commit before
// `--end-of-options`, without it, or with anything but the options named.
#[test]
fn a_lost_commit_is_asked_by_one_fetch_with_the_end_of_options_before_the_url() {
    let f = Fixture::new();
    f.remote.commit("one");
    let at = f.at(Reference::Branch("dev".into()));
    let never = "1".repeat(40);
    crate::test_fixtures::locked_at(at.pin.reference.clone(), &at.pin.url, &never, None, None)
        .write(&f.lock, "widget")
        .unwrap();
    let git = GitStandingIn::new(&f.remote.scratch("stand-in"), "");
    let calls = Cell::new(0);
    let err = f
        .run(
            &at,
            &git,
            build(&calls, Err(BuildError::Refused("broke".into()))),
        )
        .unwrap_err();
    assert!(
        err.contains("which") && err.contains("does not have"),
        "{err}"
    );
    let fetches: Vec<String> = git.calls().filter(|c| c.contains(" fetch ")).collect();
    assert_eq!(fetches, [format!(
        "-c credential.interactive=never -c protocol.version=2 fetch --depth=1 --no-tags \
             --end-of-options {} {never}",
        at.pin.url
    )]);
}

// Fails if a git that does not know `--end-of-options`, whose refusal is no `not our ref`, is
// taken for a remote that lost the commit: the build's own refusal is all that is said.
#[test]
fn a_git_that_refuses_the_end_of_options_leaves_the_builds_own_refusal() {
    let f = Fixture::new();
    f.remote.commit("one");
    let at = f.at(Reference::Branch("dev".into()));
    crate::test_fixtures::locked_at(
        at.pin.reference.clone(),
        &at.pin.url,
        &"1".repeat(40),
        None,
        None,
    )
    .write(&f.lock, "widget")
    .unwrap();
    let git = GitStandingIn::new(&f.remote.scratch("stand-in"), OLD_GIT);
    let calls = Cell::new(0);
    let err = f
        .run(
            &at,
            &git,
            build(&calls, Err(BuildError::Refused("broke".into()))),
        )
        .unwrap_err();
    assert_eq!(err, "broke");
    let asked: Vec<String> = git.calls().collect();
    assert!(
        asked.iter().any(|c| c.contains("--end-of-options")),
        "the fetch was never asked: {asked:?}"
    );
}

// Fails if a rev pin's short rev, locked as written, is asked of the remote as a lost commit, which
// git would read as a name and not as a commit.
#[test]
fn a_short_rev_is_never_asked_as_a_lost_commit() {
    let f = Fixture::new();
    f.remote.commit("one");
    let at = f.at(Reference::Rev("abc1234".into()));
    crate::test_fixtures::locked_at(at.pin.reference.clone(), &at.pin.url, "abc1234", None, None)
        .write(&f.lock, "widget")
        .unwrap();
    let git = GitStandingIn::new(&f.remote.scratch("stand-in"), "");
    let calls = Cell::new(0);
    let err = f
        .run(
            &at,
            &git,
            build(&calls, Err(BuildError::Refused("broke".into()))),
        )
        .unwrap_err();
    assert_eq!(err, "broke");
    let asked: Vec<String> = git.calls().collect();
    assert!(asked.is_empty(), "a short rev was asked: {asked:?}");
}

// Fails if the real git, not the stand-in, is asked, which would make every other test here pass
// for the wrong reason.
#[test]
fn the_stand_in_is_the_git_that_is_asked() {
    let f = Fixture::new();
    f.remote.commit("one");
    f.remote.tag("v1");
    let git = GitStandingIn::new(&f.remote.scratch("stand-in"), "");
    let calls = Cell::new(0);
    f.run(
        &f.at(Reference::Tag("v1".into())),
        &git,
        build(&calls, Ok(())),
    )
    .unwrap();
    let asked: Vec<String> = git.calls().collect();
    assert!(asked.iter().any(|c| c.contains(" ls-remote ")), "{asked:?}");
}
