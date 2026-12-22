//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

use super::*;

const C: &str = "0123456789abcdef0123456789abcdef01234567";

fn of(text: &str) -> String {
    Locked::parse(text).unwrap_err().to_string()
}

#[test]
fn a_text_that_is_no_toml_is_refused_as_the_document_with_the_stores_line() {
    // Mutation: answering the store's refusal as any other variant, or dropping its words,
    // fails the match and the line.
    let bad = Locked::parse("form = \"tag\"\nvalue = \n").unwrap_err();
    let BadLock::Document(text) = &bad else {
        panic!("a text that is no TOML was refused as {bad:?}");
    };
    assert_eq!(text, "the lock is not a document, at line 2");
    assert_eq!(
        bad.to_string(),
        *text,
        "the variant says the store's words and no more"
    );
}

#[test]
fn a_lock_of_every_form_is_written_and_read_back_unchanged() {
    // Mutation: a field left out of the written text, or read under another key, fails this.
    for locked in [
        crate::test_fixtures::locked_at(
            Reference::Version("1.2.3".into()),
            "u",
            C,
            Some("v1.2.3".into()),
            Some("1.2.3".into()),
        ),
        crate::test_fixtures::locked_at(
            Reference::Range("^1".into()),
            "u",
            C,
            Some("1.4.0".into()),
            Some("1.4.0".into()),
        ),
        crate::test_fixtures::locked_at(
            Reference::Tag("v9".into()),
            "u",
            C,
            Some("v9".into()),
            None,
        ),
        crate::test_fixtures::locked_at(Reference::Branch("dev".into()), "u", C, None, None),
        crate::test_fixtures::locked_at(
            Reference::Rev("abc1234".into()),
            "u",
            "abc1234",
            None,
            None,
        ),
    ] {
        let text = locked.render("widget");
        assert!(
            text.starts_with("# written by widget; `widget pin update` moves it\n"),
            "{text}"
        );
        assert_eq!(Locked::parse(&text), Ok(locked));
    }
}

#[test]
fn a_lock_is_written_beside_the_config_and_renamed_into_place() {
    // Mutation: a lock named beside the config by another rule, or a scratch file left behind,
    // fails this.
    let d = tempfile::tempdir().unwrap();
    assert_eq!(
        lock_path(&d.path().join("widget.toml")),
        d.path().join("widget.lock")
    );
    assert_eq!(
        lock_path(&d.path().join("widget")),
        d.path().join("widget.lock")
    );
    let path = lock_path(&d.path().join("widget.toml"));
    let locked = crate::test_fixtures::locked_at(
        Reference::Tag("v9".into()),
        "u",
        C,
        Some("v9".into()),
        None,
    );
    locked.write(&path, "widget").unwrap();
    assert_eq!(Locked::read(&path), Ok(Some(locked)));
    assert_eq!(
        std::fs::read_dir(d.path()).unwrap().count(),
        1,
        "a scratch file was left"
    );
    assert_eq!(Locked::read(&d.path().join("none.lock")), Ok(None));
}

#[test]
fn each_lock_that_does_not_read_is_refused_by_its_line() {
    // Mutation: dropping any one check of `from_held` fails the line that check writes.
    let base =
        format!("form = \"tag\"\nvalue = \"v9\"\nurl = \"u\"\ncommit = \"{C}\"\ntag = \"v9\"\n");
    assert_eq!(
        of(&format!("{base}extra = \"x\"\n")),
        "the lock holds extra, which is none of form, value, url, commit, tag and version"
    );
    assert_eq!(
        of("form = \"tag\"\nvalue = \"v9\"\nurl = \"u\"\n"),
        "the lock has no commit"
    );
    assert_eq!(
        of(&base.replace("form = \"tag\"", "form = \"head\"")),
        "the lock's form is head, which is none of version, range, rev, tag and branch"
    );
    assert_eq!(
        of(&format!("{base}version = \"1.0.0\"\n")),
        "the lock holds version, which a tag pin has not"
    );
    assert_eq!(
        of(&base.replace(C, "abc")),
        "the lock's commit for a tag pin: \"abc\" is no full commit: 40 or 64 lowercase hex digits"
    );
    assert_eq!(
        of("form = \"rev\"\nvalue = \"abc1234\"\nurl = \"u\"\ncommit = \"abc12\"\n"),
        "the lock's commit is abc12, and a rev pin's lock holds the rev as written, abc1234"
    );
    // A version pin's lock needs its tag and its version.
    assert_eq!(
        of(&format!(
            "form = \"version\"\nvalue = \"1.0.0\"\nurl = \"u\"\ncommit = \"{C}\"\ntag = \"1.0.0\"\n"
        )),
        "the lock has no version"
    );
}

#[test]
fn a_field_that_repeats_the_pin_is_refused_where_it_is_not_the_pins() {
    // Mutation: taking a tag pin's tag, or an exact version's version, as the lock holds it fails
    // the line: the engine would be labelled by one the pin does not name, or the registry asked
    // for another version.
    assert_eq!(
        of(&format!(
            "form = \"tag\"\nvalue = \"v9\"\nurl = \"u\"\ncommit = \"{C}\"\ntag = \"v8\"\n"
        )),
        "the lock's tag is v8, and a tag pin's lock holds the tag as written, v9"
    );
    let version = |version: &str| {
        format!(
            "form = \"version\"\nvalue = \"1.2.3\"\nurl = \"u\"\ncommit = \"{C}\"\ntag = \
             \"v1.2.3\"\nversion = \"{version}\"\n"
        )
    };
    assert_eq!(
        of(&version("1.2.4")),
        "the lock's version is 1.2.4, and a version pin's lock holds the version as written, 1.2.3"
    );
    // The control: the pin's own version is read, under a tag spelled as a hook spells it.
    assert!(Locked::parse(&version("1.2.3")).is_ok());
}

#[test]
fn a_version_that_is_none_is_refused_by_the_kinds_line() {
    // Mutation: taking a range's version as any text fails the first two; holding it against the
    // range fails the third.
    let range = |version: &str| {
        format!(
            "form = \"range\"\nvalue = \"^1\"\nurl = \"u\"\ncommit = \"{C}\"\ntag = \
             \"1.4.0\"\nversion = \"{version}\"\n"
        )
    };
    for bad in ["1.4", "any text"] {
        assert_eq!(
            of(&range(bad)),
            format!(
                "the lock's version for a range pin: {bad:?} is no version: major.minor.patch, \
                 with an optional -pre and +build"
            )
        );
    }
    assert!(Locked::parse(&range("2.0.0")).is_ok());
    assert!(Locked::parse(&range("1.4.0")).is_ok());
}

#[test]
fn a_version_pin_that_is_no_full_version_is_locked_and_read_back() {
    // Mutation: reading an exact pin's version against `Version` refuses the lock the launcher
    // wrote for a version a tool's older keys spelled short, on the run after the one that wrote it.
    let locked = crate::test_fixtures::locked_at(
        Reference::Version("0.4".into()),
        "u",
        C,
        Some("0.4".into()),
        Some("0.4".into()),
    );
    assert_eq!(Locked::parse(&locked.render("widget")), Ok(locked));
}

#[test]
fn a_lock_is_of_a_pin_only_where_its_form_value_and_url_are_the_pins() {
    // Mutation: a lock taken for a pin on another url, or of another form, fails this.
    let tag = crate::test_fixtures::locked_at(
        Reference::Tag("v9".into()),
        "u",
        C,
        Some("v9".into()),
        None,
    );
    assert!(tag.is_of(&Reference::Tag("v9".into()), "u"));
    assert!(!tag.is_of(&Reference::Tag("v9".into()), "w"));
    assert!(!tag.is_of(&Reference::Version("v9".into()), "u"));
}
