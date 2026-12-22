//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! What a local bare repository answers each form of a pin, and a fetch of one commit.

use super::*;
use crate::ask::{ASK_DEADLINE, ThisProcess};
use crate::test_remote::Remote;

const S: &str = "widget";

fn requirement(text: &str) -> Requirement<'_> {
    match Requirement::parse(text) {
        Outcome::Ok(r) => r,
        Outcome::Err(e) => panic!("{e}"),
    }
}

fn full(text: &str) -> Commit<'_> {
    match Commit::parse(text) {
        Outcome::Ok(c) => c,
        Outcome::Err(e) => panic!("{e}"),
    }
}

fn not_there(answer: Result<Answer, Unanswered>) -> String {
    match answer {
        Err(Unanswered::NotThere(line)) => line,
        other => panic!("a pin the remote has nothing for was answered {other:?}"),
    }
}

#[test]
fn an_annotated_and_a_lightweight_tag_each_resolve_to_their_commit() {
    // Mutation: taking `refs/tags/<t>` before its peel fails the annotated case, which then
    // resolves to the tag object and no commit.
    let r = Remote::new();
    let first = r.commit("one");
    r.tag("light");
    let second = r.commit("two");
    let object = r.annotated("heavy");
    assert_ne!(object, second, "the fixture made no tag object");
    let light = tag(&ThisProcess, &r.url(), "light", S, ASK_DEADLINE).unwrap();
    assert_eq!(light.commit, first);
    let heavy = tag(&ThisProcess, &r.url(), "heavy", S, ASK_DEADLINE).unwrap();
    assert_eq!(heavy.commit, second);
    assert_eq!(heavy.tag.as_deref(), Some("heavy"));
}

#[test]
fn a_moved_tag_resolves_to_its_new_commit() {
    // Mutation: an answer cached by tag name fails this.
    let r = Remote::new();
    r.commit("one");
    r.tag("v1");
    let before = tag(&ThisProcess, &r.url(), "v1", S, ASK_DEADLINE).unwrap();
    let moved = r.commit("two");
    r.tag("v1");
    let after = tag(&ThisProcess, &r.url(), "v1", S, ASK_DEADLINE).unwrap();
    assert_ne!(before.commit, after.commit);
    assert_eq!(after.commit, moved);
}

#[test]
fn a_range_takes_the_highest_version_it_matches() {
    // Mutation: taking the first match the listing gives, or the highest tag whatever the
    // requirement says, fails this.
    let r = Remote::new();
    r.commit("a");
    r.tag("0.4.1");
    let want = r.commit("b");
    r.tag("0.4.7");
    r.commit("c");
    r.tag("0.5.0");
    r.commit("d");
    r.tag("0.4.9-rc.1");
    r.tag("not-a-version");
    let a = range(
        &ThisProcess,
        &r.url(),
        &requirement("^0.4"),
        None,
        S,
        ASK_DEADLINE,
    )
    .unwrap();
    assert_eq!(
        (a.commit.as_str(), a.version.as_deref()),
        (want.as_str(), Some("0.4.7"))
    );
    assert_eq!(a.tag.as_deref(), Some("0.4.7"));
}

#[test]
fn a_v_prefixed_tag_is_a_version_only_where_the_hook_spells_it_so() {
    // Mutation: taking a leading `v` off without asking the hook whether the version is
    // spelled so fails the first assertion.
    // A `v0.4.2` the tool does not spell so would shadow the `0.4.1` it does.
    let r = Remote::new();
    r.commit("a");
    r.tag("0.4.1");
    r.commit("b");
    r.tag("v0.4.2");
    let plain = range(
        &ThisProcess,
        &r.url(),
        &requirement("^0.4"),
        None,
        S,
        ASK_DEADLINE,
    )
    .unwrap();
    assert_eq!(plain.tag.as_deref(), Some("0.4.1"));
    let hook: fn(&str) -> Vec<String> = |v| vec![format!("v{v}")];
    let a = range(
        &ThisProcess,
        &r.url(),
        &requirement("^0.4"),
        Some(hook),
        S,
        ASK_DEADLINE,
    )
    .unwrap();
    assert_eq!(a.tag.as_deref(), Some("v0.4.2"));
    assert_eq!(a.version.as_deref(), Some("0.4.2"));
}

#[test]
fn of_two_spellings_of_one_version_the_hooks_first_wins() {
    // Mutation: taking whichever spelling the listing gives first fails one of the two hooks.
    let r = Remote::new();
    let at_v = {
        r.commit("a");
        r.tag("v0.4.1");
        r.commit("b")
    };
    r.tag("0.4.1");
    let v_first: fn(&str) -> Vec<String> = |v| vec![format!("v{v}"), v.to_string()];
    let bare_first: fn(&str) -> Vec<String> = |v| vec![v.to_string(), format!("v{v}")];
    let req = requirement("^0.4");
    let a = range(&ThisProcess, &r.url(), &req, Some(v_first), S, ASK_DEADLINE).unwrap();
    assert_eq!(a.tag.as_deref(), Some("v0.4.1"));
    let b = range(
        &ThisProcess,
        &r.url(),
        &req,
        Some(bare_first),
        S,
        ASK_DEADLINE,
    )
    .unwrap();
    assert_eq!(
        (b.tag.as_deref(), b.commit.as_str()),
        (Some("0.4.1"), at_v.as_str())
    );
    // And an exact version asks its spellings in the hook's order the same way.
    let mut tags = Vec::new();
    tags_of(Some(v_first), "0.4.1", &mut tags);
    let e = version(&ThisProcess, &r.url(), "0.4.1", &tags, S, ASK_DEADLINE).unwrap();
    assert_eq!(e.tag.as_deref(), Some("v0.4.1"));
}

#[test]
fn each_pin_the_remote_has_nothing_for_is_refused_by_its_line() {
    // Mutation: answering any of these as unasked, or with another line, fails it.
    let r = Remote::new();
    r.commit("a");
    let url = r.url();
    assert_eq!(
        not_there(tag(&ThisProcess, &url, "v9", S, ASK_DEADLINE)),
        format!("widget: the tag v9 is not on {url}")
    );
    let tags = vec!["v1.2.3".to_string(), "1.2.3".to_string()];
    assert_eq!(
        not_there(version(&ThisProcess, &url, "1.2.3", &tags, S, ASK_DEADLINE)),
        format!("widget: none of the tags v1.2.3, 1.2.3 of version 1.2.3 is on {url}")
    );
    assert_eq!(
        not_there(range(
            &ThisProcess,
            &url,
            &requirement("^7"),
            None,
            S,
            ASK_DEADLINE
        )),
        format!("widget: no tag on {url} is a version inside ^7")
    );
    assert_eq!(
        not_there(branch(&ThisProcess, &url, "main", S, ASK_DEADLINE)),
        format!("widget: the branch main is not on {url}")
    );
}

#[test]
fn a_remote_that_cannot_be_asked_is_no_refusal_of_the_pin() {
    // Mutation: reading a failed ask as the remote holding nothing fails this, and the upgrade
    // and the branch's fallback would never be reached.
    let d = tempfile::tempdir().unwrap();
    let nowhere = d.path().join("nowhere").display().to_string();
    let asked = tag(&ThisProcess, &nowhere, "v9", S, ASK_DEADLINE);
    assert!(matches!(asked, Err(Unanswered::Unasked(_))), "{asked:?}");
}

#[test]
fn only_a_commit_the_remote_never_had_is_lost() {
    // Mutation: reading any refusal of the fetch as a lost commit fails the second assertion;
    // a fetch under version 0 fails the first, since version 0 refuses every unadvertised one.
    let r = Remote::new();
    let old = r.commit("one");
    r.commit("two");
    let scratch = r.scratch("cache");
    let never = "1".repeat(40);
    assert!(lacks_commit(
        &ThisProcess,
        &r.url(),
        &full(&never),
        &scratch,
        ASK_DEADLINE
    ));
    assert!(!lacks_commit(
        &ThisProcess,
        &r.url(),
        &full(&old),
        &scratch,
        ASK_DEADLINE
    ));
    // Any other refusal, of a remote that is not there, is no lost commit.
    let gone = r.scratch("gone").join("remote.git").display().to_string();
    assert!(!lacks_commit(
        &ThisProcess,
        &gone,
        &full(&never),
        &scratch,
        ASK_DEADLINE
    ));
    // The scratch repository is removed after every answer.
    assert_eq!(std::fs::read_dir(&scratch).unwrap().count(), 0);
}

#[test]
fn the_scratch_repository_of_a_lost_commit_is_made_by_the_git_the_fetch_runs() {
    // Mutation: making the scratch repository with the `git` on the path and not the one
    // `SshSources::git` names leaves the init out of the stand-in's calls and fails this.
    let r = Remote::new();
    r.commit("one");
    let scratch = r.scratch("cache");
    let git = crate::test_fixtures::GitStandingIn::new(&r.scratch("git"), "");
    let never = "1".repeat(40);
    assert!(lacks_commit(
        &git,
        &r.url(),
        &full(&never),
        &scratch,
        ASK_DEADLINE
    ));
    let calls: Vec<String> = git.calls().collect();
    assert!(
        calls.iter().any(|c| c.starts_with("init -q --bare ")),
        "{calls:?}"
    );
    assert!(calls.iter().any(|c| c.contains(" fetch ")), "{calls:?}");
}

#[test]
fn a_deadline_passed_in_the_ask_is_no_lost_commit() {
    // Mutation: reading an ask the deadline cut short as `not our ref` fails this.
    let r = Remote::new();
    r.commit("one");
    let scratch = r.scratch("cache");
    let never = "1".repeat(40);
    assert!(!lacks_commit(
        &ThisProcess,
        &r.url(),
        &full(&never),
        &scratch,
        Duration::ZERO
    ));
    assert_eq!(std::fs::read_dir(&scratch).unwrap().count(), 0);
}

/// The variable that tells the test binary, started again by the next test, to run the ask.
const ELSEWHERE: &str = "RENKI_TEST_ANOTHER_LOCALE";

// Fails if the fetch of a lost commit is left to the person's locale: the test binary is started
// again with every variable of the locale naming another one, to run the test below, whose git
// words the refusal by them.
#[test]
fn a_lost_commit_is_found_under_another_locale() {
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "remote::tests::the_ask_another_locale_is_set_for",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("LC_ALL", "fi_FI.UTF-8")
        .env("LC_MESSAGES", "fi_FI.UTF-8")
        .env("LANG", "fi_FI.UTF-8")
        .env("LANGUAGE", "fi")
        .env(ELSEWHERE, "1")
        .output()
        .unwrap();
    let said =
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{said}");
    assert!(said.contains("1 passed"), "the ask did not run: {said}");
}

// Runs the ask of the test above where the variable is set, and is no check where it is not.
//
// The git it hands in words the refusal of a fetch as gettext picks a message: `LC_ALL` first, then
// `LC_MESSAGES`, then `LANG`, and English for `C` alone. So the test says the same on a machine
// with no translation of git.
#[test]
fn the_ask_another_locale_is_set_for() {
    if std::env::var_os(ELSEWHERE).is_none() {
        return;
    }
    let r = Remote::new();
    r.commit("one");
    let git = crate::test_fixtures::GitStandingIn::new(
        &r.scratch("git"),
        "case \" $* \" in *\" fetch \"*)\n\
         locale=\"${LC_ALL:-${LC_MESSAGES:-$LANG}}\"\n\
         case \"$locale\" in C) echo 'fatal: remote error: upload-pack: not our ref 1' >&2 ;;\n\
         *) echo 'kohtalokas: etävirhe: upload-pack: ei meidän viitteemme 1' >&2 ;; esac\n\
         exit 128 ;; esac",
    );
    let lacks = |git: &crate::test_fixtures::GitStandingIn| {
        lacks_commit(
            git,
            &r.url(),
            &full(&"1".repeat(40)),
            &r.scratch("cache"),
            ASK_DEADLINE,
        )
    };
    assert!(
        lacks(&git),
        "the refusal was worded for the person's locale"
    );
    // The control: a refusal in another language is no lost commit.
    let foreign = crate::test_fixtures::GitStandingIn::new(
        &r.scratch("foreign"),
        "case \" $* \" in *\" fetch \"*) echo 'ei meidän viitteemme' >&2; exit 128 ;; esac",
    );
    assert!(!lacks(&foreign));
}
