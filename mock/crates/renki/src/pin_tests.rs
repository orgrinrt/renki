//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

use super::*;

const T: Tool = Tool {
    short: "widget",
    config_file: "t.toml",
    pin_keys: crate::pin_keys!("t"),
    engine_crate: "engine",
    cache_namespace: "t",
    default_url: "u",
    launcher_crate: "t-launcher",
    ..Tool::CONVENTIONS
};

/// The tool that has said the engine's crate name on the registry is its own.
const OWNS: Tool = Tool {
    version_source: VersionSource::RegistryThenGitTag,
    ..T
};

const C: &str = "0123456789abcdef0123456789abcdef01234567";

fn pin(r: Reference) -> Pin {
    Pin {
        url:       "u".into(),
        reference: r,
    }
}

fn answer(tag: Option<&str>, version: Option<&str>) -> Answer {
    Answer {
        commit:  Revision::as_written(C),
        tag:     tag.map(Into::into),
        version: version.map(Into::into),
    }
}

#[test]
fn every_git_build_of_a_resolved_pin_selects_its_commit_by_rev() {
    // Mutation: an attempt by `--tag` for a tag or a version pin fails this. A tag moved on the
    // remote would then change what a repository runs before its lock moved.
    for (reference, a) in [
        (Reference::Tag("v9".into()), answer(Some("v9"), None)),
        (
            Reference::Version("1.2.3".into()),
            answer(Some("1.2.3"), Some("1.2.3")),
        ),
        (
            Reference::Range("^1".into()),
            answer(Some("v1.4.0"), Some("1.4.0")),
        ),
        (Reference::Branch("dev".into()), answer(None, None)),
        (Reference::Rev(C.into()), answer(None, None)),
    ] {
        let r = of_answer(&T, &pin(reference), &a);
        assert_eq!(
            r.attempts,
            vec![vec!["--git", "u", "--rev", C, "engine"]],
            "{r:?}"
        );
        assert_eq!(r.git_ref(), Some(("rev", C)), "{r:?}");
    }
}

#[test]
fn a_tag_or_a_version_is_keyed_by_its_tag_and_its_commit_and_labelled_by_its_tag() {
    // Mutation: a key revision of `tag:<t>` alone fails the first assertion, and a label of
    // the commit fails the second.
    let t = of_answer(
        &T,
        &pin(Reference::Tag("v9".into())),
        &answer(Some("v9"), None),
    );
    assert_eq!(t.key_rev, format!("tag:v9@{C}"));
    assert_eq!(t.label(), "v9");
    let v = of_answer(
        &T,
        &pin(Reference::Version("1.2.3".into())),
        &answer(Some("v1.2.3"), Some("1.2.3")),
    );
    assert_eq!(v.key_rev, format!("tag:v1.2.3@{C}"));
    assert_eq!(v.label(), "v1.2.3");
}

#[test]
fn a_rev_or_a_branch_is_keyed_and_labelled_by_its_commit() {
    // Mutation: a branch keyed by its name fails this, and a tag build and a rev build of one
    // commit would then not be told apart by their keys either.
    for reference in [Reference::Branch("dev".into()), Reference::Rev(C.into())] {
        let r = of_answer(&T, &pin(reference), &answer(None, None));
        assert_eq!((r.key_rev.as_str(), r.label()), (C, C));
    }
    let tag = of_answer(
        &T,
        &pin(Reference::Tag("v9".into())),
        &answer(Some("v9"), None),
    );
    let rev = of_answer(&T, &pin(Reference::Rev(C.into())), &answer(None, None));
    assert_ne!(
        tag.key_rev, rev.key_rev,
        "one commit as a tag and as a rev shared a key"
    );
}

#[test]
fn a_short_rev_is_built_as_written() {
    // Mutation: padding or refusing a short rev fails this.
    let r = of_answer(&T, &pin(Reference::Rev("abc1234".into())), &Answer {
        commit:  Revision::as_written("abc1234"),
        tag:     None,
        version: None,
    });
    assert_eq!(r.git_ref(), Some(("rev", "abc1234")));
    assert_eq!(r.attempts[0][3], "abc1234");
}

#[test]
fn the_registry_is_tried_only_by_a_tool_that_owns_the_name() {
    // Mutation: a registry build for a tool on the default source fails the first assertion; a
    // registry build keyed by anything but the version fails the second.
    let p = pin(Reference::Version("1.2.3".into()));
    let a = answer(Some("v1.2.3"), Some("1.2.3"));
    assert_eq!(of_answer(&T, &p, &a).registry_build(&T), None);
    let (key_rev, reg) = of_answer(&OWNS, &p, &a).registry_build(&OWNS).unwrap();
    assert_eq!(key_rev, "v:1.2.3");
    assert_eq!(reg.attempts, vec![vec!["engine", "--version", "=1.2.3"]]);
    // The registry's build is labelled with the version, the git build with the tag.
    assert_eq!(reg.label(), "1.2.3");
    assert_eq!(of_answer(&OWNS, &p, &a).label(), "v1.2.3");
    // A tag pin names no version and has no registry build.
    let tag = of_answer(
        &OWNS,
        &pin(Reference::Tag("v9".into())),
        &answer(Some("v9"), None),
    );
    assert_eq!(tag.registry_build(&OWNS), None);
}

#[test]
fn an_earlier_launchers_keys_are_the_tag_and_the_version_alone() {
    // Mutation: a key of the upgrade that is not the earlier launcher's `tag:<t>` or `v:<v>`
    // fails this, and the engine kept under it would never be found.
    assert_eq!(
        kept_from_before(&pin(Reference::Tag("v9".into())))
            .unwrap()
            .key_rev,
        "tag:v9"
    );
    let v = kept_from_before(&pin(Reference::Version("1.2.3".into()))).unwrap();
    assert_eq!((v.key_rev.as_str(), v.attempts.len()), ("v:1.2.3", 0));
    assert_eq!(kept_from_before(&pin(Reference::Range("^1".into()))), None);
    assert_eq!(
        kept_from_before(&pin(Reference::Branch("dev".into()))),
        None
    );
}

#[test]
fn a_rev_resolves_without_the_network_and_without_a_lock() {
    // Mutation: refusing a rev with no lock fails this.
    let r = Resolved::without_network(&T, &pin(Reference::Rev(C.into())), None).unwrap();
    assert_eq!(r.git_ref(), Some(("rev", C)));
}

#[test]
fn the_engine_an_earlier_launcher_kept_answers_no_ref() {
    // Mutation: answering `("rev", "")` for it, as the empty commit it holds, fails this, and a
    // hook would then be handed an empty rev to build a dependency at.
    for reference in [Reference::Tag("v9".into()), Reference::Version("1.2.3".into())] {
        let kept = kept_from_before(&pin(reference)).unwrap();
        assert_eq!(kept.git_ref(), None, "{kept:?}");
    }
}

#[test]
fn every_other_pin_resolves_without_the_network_only_from_its_own_lock() {
    // Mutation: resolving from a lock of another pin, or from none, fails this.
    let p = pin(Reference::Tag("v9".into()));
    let lock =
        crate::test_fixtures::locked_at(p.reference.clone(), "u", C, Some("v9".into()), None);
    let r = Resolved::without_network(&T, &p, Some(&lock)).unwrap();
    assert_eq!(r, of_answer(&T, &p, &answer(Some("v9"), None)));

    let other = crate::test_fixtures::locked_at(
        Reference::Tag("v8".into()),
        "u",
        C,
        Some("v8".into()),
        None,
    );
    for held in [None, Some(&other)] {
        let err = Resolved::without_network(&T, &p, held).unwrap_err();
        assert!(err.contains("v9") && err.contains("network"), "{err}");
    }
    for reference in [
        Reference::Version("1.2.3".into()),
        Reference::Range("^1".into()),
        Reference::Branch("dev".into()),
    ] {
        assert!(Resolved::without_network(&T, &pin(reference), None).is_err());
    }
}

/// The hour a resolution used to count as the branch's tip, kept so the sweep's tests still
/// show a resolution that old is not swept.
const AN_HOUR: u64 = 60 * 60;

#[test]
fn a_branchs_last_resolution_is_kept_whatever_its_age() {
    // On a train, or with the forge down: the recorded revision is the offline fallback.
    let d = tempfile::tempdir().unwrap();
    let path = branch_resolution_path(d.path(), "u", "dev");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let stale = unix_now() - AN_HOUR - 1;
    std::fs::write(&path, format!("{stale}\n{C}\n")).unwrap();
    assert_eq!(
        last_resolution(d.path(), "u", "dev"),
        Some(crate::test_fixtures::full(C))
    );

    // The control: with nothing recorded there is nothing to fall back to.
    let empty = tempfile::tempdir().unwrap();
    assert_eq!(last_resolution(empty.path(), "u", "dev"), None);
}

#[test]
fn the_full_ref_is_asked_for_so_a_tag_of_the_same_name_cannot_answer() {
    // A bare name matches `refs/tags/<name>` as well as `refs/heads/<name>`, and which one
    // comes back is then down to the order the remote lists them. `u` is no remote, so git
    // fails at once, and the message names what it was asked.
    let err = ask(
        &T,
        &pin(Reference::Branch("dev".into())),
        &crate::ask::ThisProcess,
        crate::ask::ASK_DEADLINE,
    )
    .unwrap_err();
    let Unanswered::Unasked(why) = err else {
        panic!("a remote that does not answer was taken as one that answered: {err:?}");
    };
    assert!(
        why.contains("ls-remote") && why.contains("refs/heads/dev"),
        "{why}"
    );
}

#[test]
fn a_version_key_that_is_no_version_pin_is_refused_by_its_line_before_any_ask() {
    // Mutation: asking the remote for tags of text that is no version fails this, since `u`
    // is no remote and the answer would then be an unasked one.
    let err = ask(
        &T,
        &pin(Reference::Version("latest".into())),
        &crate::ask::ThisProcess,
        crate::ask::ASK_DEADLINE,
    )
    .unwrap_err();
    assert_eq!(
        err,
        Unanswered::NotThere(
            "widget: \"latest\" is no version requirement: the comparator \"latest\" holds a \
             component that is not a number without a leading zero"
                .into()
        )
    );
}

#[test]
fn a_malformed_or_empty_resolution_is_not_reused() {
    // the control on the reader: a truncated write must not resolve to an
    // empty rev, which would key the cache on nothing and build the default
    // branch instead of the pin.
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("m");
    for bad in ["", "notanumber\nabc\n", &format!("{}\n\n", unix_now()), "123\n"] {
        std::fs::write(&path, bad).unwrap();
        assert_eq!(any_resolution(&path), None, "{bad:?}");
    }
}

#[test]
fn two_branches_on_one_url_do_not_share_a_resolution() {
    let d = tempfile::tempdir().unwrap();
    assert_ne!(
        branch_resolution_path(d.path(), "u", "dev"),
        branch_resolution_path(d.path(), "u", "main")
    );
    assert_ne!(
        branch_resolution_path(d.path(), "u", "dev"),
        branch_resolution_path(d.path(), "v", "dev")
    );
}

#[test]
fn the_sweep_leaves_the_resolution_the_offline_fallback_reads() {
    // The fallback reads a resolution whatever its age; a sweep that deleted anything past the
    // hour a resolution used to count as the tip broke it after the next daily pass.
    let d = tempfile::tempdir().unwrap();
    let path = branch_resolution_path(d.path(), "u", "dev");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let stale = unix_now() - AN_HOUR - 1;
    std::fs::write(&path, format!("{stale}\n{C}\n")).unwrap();
    filetime_back(&path, AN_HOUR + 1);

    sweep_branch_resolutions(d.path(), Duration::from_secs(60 * 60 * 24 * 30));
    assert!(
        path.exists(),
        "the sweep removed the resolution the offline fallback exists to read"
    );
    assert_eq!(
        last_resolution(d.path(), "u", "dev"),
        Some(crate::test_fixtures::full(C))
    );
}

#[test]
fn the_sweep_still_removes_a_resolution_nothing_could_want() {
    // The control on the test above: a resolution older than the retention window names a
    // build the collector has already taken.
    let d = tempfile::tempdir().unwrap();
    let path = branch_resolution_path(d.path(), "u", "dev");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, format!("{}\n{C}\n", unix_now())).unwrap();

    let retention = Duration::from_secs(60 * 60 * 24 * 30);
    filetime_back(&path, retention.as_secs() + 1);
    sweep_branch_resolutions(d.path(), retention);
    assert!(!path.exists(), "a resolution past retention was kept");
}

#[test]
fn a_zero_retention_sweeps_everything_and_a_huge_one_sweeps_nothing() {
    // The two ends, so the comparison is known to be a comparison.
    let d = tempfile::tempdir().unwrap();
    let path = branch_resolution_path(d.path(), "u", "dev");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, format!("{}\n{C}\n", unix_now())).unwrap();
    filetime_back(&path, 60);

    sweep_branch_resolutions(d.path(), Duration::from_secs(60 * 60 * 24 * 3650));
    assert!(path.exists(), "a fresh resolution went under a huge window");

    sweep_branch_resolutions(d.path(), Duration::ZERO);
    assert!(!path.exists(), "nothing went under a zero window");
}

/// Push a file's modification time back by `secs`, since the sweep reads mtime
/// and a file written now is new whatever its contents say.
fn filetime_back(path: &Path, secs: u64) {
    let t = std::time::SystemTime::now() - Duration::from_secs(secs);
    let f = std::fs::File::options().write(true).open(path).unwrap();
    f.set_modified(t).unwrap();
}

#[test]
fn a_kept_resolution_that_is_no_full_commit_is_none() {
    // Mutation: keeping the record's text without reading it as a commit answers the first, and a
    // run with no remote would build whatever the file holds.
    let d = tempfile::tempdir().unwrap();
    let path = branch_resolution_path(d.path(), "u", "dev");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, format!("{}\nabc1234\n", unix_now())).unwrap();
    assert_eq!(last_resolution(d.path(), "u", "dev"), None);
    record_resolution(d.path(), "u", "dev", &crate::test_fixtures::full(C));
    assert_eq!(
        last_resolution(d.path(), "u", "dev"),
        Some(crate::test_fixtures::full(C))
    );
}
