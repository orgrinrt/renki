//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The kinds a pin is written in: a commit, a target, an address, a digest, a
//! version and a requirement, and the one line each refusal is.
//!
//! Each test names, in a comment, the change of the source that fails it.

mod common;

use std::cmp::Ordering;
use std::process::Command;

use common::Toy;
use renki_config::{
    Address,
    BadPin,
    BadValue,
    Commit,
    Got,
    Kind,
    Literal,
    Requirement,
    Sha256,
    Target,
    Version,
    VersionPin,
};

const SHA1: &str = "0123456789abcdef0123456789abcdef01234567";
const SHA2: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn address_why(text: &str) -> &'static str {
    match Address::parse(text) {
        notko::Outcome::Err(BadPin::Address(_, why)) => why,
        other => panic!("{text:?} was not refused as an address: {other:?}"),
    }
}

fn version(text: &str) -> Version<'_> {
    Version::parse(text).expect(text)
}

fn requirement(text: &str) -> Requirement<'_> {
    Requirement::parse(text).expect(text)
}

fn matches(req: &str, ver: &str) -> bool {
    requirement(req).matches(&version(ver))
}

// Fails to compile when a commit borrows the text it was read from, and when one of
// 40 digits says it holds more, or is taken for one of 64 it begins.
#[test]
fn a_commit_outlives_the_text_it_was_read_from() {
    let read = |text: String| Commit::parse(&text).expect("a commit");
    let (short, long) = (read(SHA1.to_owned()), read(SHA2.to_owned()));
    assert_eq!((short.as_str(), long.as_str()), (SHA1, SHA2));
    assert_eq!(
        (short.to_string(), long.to_string()),
        (SHA1.to_owned(), SHA2.to_owned())
    );
    let padded = read(format!("{SHA1}{}", "0".repeat(24)));
    assert_ne!(short, padded);
    assert_eq!(short, read(SHA1.to_owned()));
}

// Fails when the length test takes any run of lowercase hex, or when uppercase
// is let through, or when 41 digits pass.
#[test]
fn a_commit_is_forty_or_sixty_four_lowercase_hex_digits() {
    assert_eq!(Commit::parse(SHA1).expect("sha1").as_str(), SHA1);
    assert_eq!(Commit::parse(SHA2).expect("sha256").as_str(), SHA2);
    for bad in [
        "",
        "abc1234",
        &SHA1[.. 39],
        &SHA2[.. 63],
        &format!("{SHA1}0"),
        &SHA1.to_uppercase(),
        &SHA1.replace('0', "g"),
    ] {
        let e = Commit::parse(bad).unwrap_err();
        assert_eq!(e, BadPin::Commit(bad));
        assert_eq!(
            e.to_string(),
            format!("{bad:?} is no full commit: 40 or 64 lowercase hex digits")
        );
    }
}

// Fails when the segment count is not held to two through four, when an empty
// segment is let through, or when a capital letter is.
#[test]
fn a_target_is_two_to_four_segments_of_the_grammar() {
    for good in [
        "x86_64-unknown-linux-gnu",
        "wasm32-unknown-unknown",
        "thumbv7em-none-eabihf",
        "aarch64-apple-ios13.0",
        "a-b",
    ] {
        assert_eq!(Target::parse(good).expect(good).as_str(), good);
    }
    for bad in [
        "x86_64",
        "a-b-c-d-e",
        "x86_64--linux",
        "-a",
        "a-",
        "X86_64-unknown-linux-gnu",
        "x86_64-unknown-linux gnu",
        "",
    ] {
        let e = Target::parse(bad).unwrap_err();
        assert_eq!(
            e.to_string(),
            format!(
                "{bad:?} is no target triple: two to four segments of a-z, 0-9, _ and . joined by -"
            )
        );
    }
}

// Fails when the grammar is replaced by a list of names, or tightened past a
// name the installed toolchain prints.
#[test]
fn a_target_takes_every_name_the_toolchain_lists() {
    let out = Command::new("rustc")
        .args(["--print", "target-list"])
        .output()
        .expect("rustc did not run");
    assert!(out.status.success(), "rustc --print target-list failed");
    let list = String::from_utf8(out.stdout).expect("utf-8");
    let mut read = 0;
    for name in list.lines() {
        assert!(Target::parse(name).is_ok(), "{name} is refused");
        read += 1;
    }
    assert!(read > 100, "the toolchain listed {read} targets");
}

// Fails when the six shapes of an https address, or the file shape, stop being
// taken.
#[test]
fn an_address_is_an_https_one_or_a_local_one() {
    for good in [
        "https://example.com",
        "https://example.com/",
        "https://example.com/a/b.tar?x=1%20y",
        "https://example.com:8443/x",
        "https://example.com:65535/x",
        "https://[::1]:8080/x",
        "https://[2001:db8::1]/x",
        "https://192.0.2.1/x",
        "https://example.com/a@b",
        "https://example.com?x=1",
        "file:///tmp/engine",
        "file:///",
    ] {
        let a = Address::parse(good).expect(good);
        assert_eq!(a.as_str(), good);
        assert_eq!(a.is_local(), good.starts_with("file:"), "{good}");
    }
}

// Fails when an address with no path is read as holding none instead of `/`.
#[test]
fn an_https_address_with_no_path_is_taken_as_a_slash() {
    assert_eq!(
        Address::parse("https://example.com").expect("a").path(),
        "/"
    );
    assert_eq!(
        Address::parse("https://example.com?x=1").expect("a").path(),
        "/"
    );
    assert_eq!(
        Address::parse("https://example.com:81/a/b?x=1")
            .expect("a")
            .path(),
        "/a/b"
    );
    // the control: a path is kept as written
    assert_eq!(
        Address::parse("https://example.com/a%20b")
            .expect("a")
            .path(),
        "/a%20b"
    );
}

// Fails when any one reason is dropped, reworded or given to another input.
#[test]
fn every_reason_an_address_is_refused_has_its_line() {
    let cases: [(&str, &[&str]); 9] = [
        (
            "it holds user information, which would be sent as a credential",
            &["https://user@host/x", "https://user:secret@host/"],
        ),
        ("it holds a fragment, which is never sent", &[
            "https://host/x#frag",
            "file:///a#b",
        ]),
        ("a file: address names a host", &["file://host/x"]),
        ("a file: path holds a %, which is not decoded", &[
            "file:///a%20b",
        ]),
        ("its scheme is not https or file", &[
            "http://host/",
            "HTTPS://host/",
            "ftp://host/x",
            "host/x",
            "File:///x",
        ]),
        ("its port is not a number from 1 to 65535", &[
            "https://host:0/",
            "https://host:65536/",
            "https://host:abc/",
            "https://host:/",
            "https://[::1]:99999/",
        ]),
        ("it holds a space or a control character", &[
            "https://host/a b",
            "https://host/a\nb",
            "file:///a\tb",
        ]),
        ("an https address names no host", &[
            "https://",
            "https:///x",
            "https://:443/",
            "https://[]/",
        ]),
        ("a file: address is not file:/// and an absolute path", &[
            "file:x",
            "file:/x",
            "file:relative/path",
        ]),
    ];
    for (why, inputs) in cases {
        for input in inputs {
            assert_eq!(address_why(input), why, "{input:?}");
            assert_eq!(
                Address::parse(input).unwrap_err().to_string(),
                format!("{input:?} is neither an https address nor a file:/// one: {why}")
            );
        }
    }
}

// Fails when an upper-case digit is read, or a short or long text is padded.
#[test]
fn a_sha256_is_sixty_four_lowercase_digits_and_gives_its_bytes_back() {
    let d = Sha256::parse(SHA2).expect("digest");
    assert_eq!(d.to_string(), SHA2);
    assert_eq!(d.bytes()[0], 0x01);
    assert_eq!(d.bytes()[31], 0xEF);
    assert_eq!(Sha256::from_bytes(*d.bytes()), d);
    assert_eq!(Sha256::from_bytes([0; 32]).to_string(), "0".repeat(64));
    assert_eq!(Sha256::from_bytes([255; 32]).to_string(), "f".repeat(64));
    for bad in ["", &SHA2[.. 63], &format!("{SHA2}0"), &SHA2.to_uppercase()] {
        assert_eq!(
            Sha256::parse(bad).unwrap_err().to_string(),
            format!("{bad:?} is no sha256: 64 lowercase hex digits")
        );
    }
}

// Fails when the grammar takes a leading zero, a missing component, or an empty
// pre-release identifier.
#[test]
fn a_version_is_major_minor_patch_with_pre_and_build() {
    for good in [
        "0.0.0",
        "1.2.3",
        "1.2.3-alpha.1",
        "1.2.3+build.5",
        "1.2.3-rc.1+build",
        "10.20.30",
        "1.0.0-0.3.7",
    ] {
        assert_eq!(version(good).to_string(), good);
    }
    for bad in [
        "",
        "1",
        "1.2",
        "1.2.3.4",
        "01.2.3",
        "1.2.3-",
        "1.2.3-a..b",
        "1.2.3+",
        "v1.2.3",
        "1.2.-3",
        "1.2.3-01",
    ] {
        assert_eq!(
            Version::parse(bad).unwrap_err().to_string(),
            format!("{bad:?} is no version: major.minor.patch, with an optional -pre and +build")
        );
    }
}

// Fails when a pre-release sorts above its release, when numeric identifiers
// compare as text, or when the build takes part.
#[test]
fn versions_are_ordered_by_precedence_and_the_build_is_ignored() {
    let chain = [
        "1.0.0-alpha",
        "1.0.0-alpha.1",
        "1.0.0-alpha.beta",
        "1.0.0-beta",
        "1.0.0-beta.2",
        "1.0.0-beta.11",
        "1.0.0-rc.1",
        "1.0.0",
        "1.0.1",
        "1.1.0",
        "2.0.0",
    ];
    for pair in chain.windows(2) {
        assert_eq!(
            version(pair[0]).cmp(&version(pair[1])),
            Ordering::Less,
            "{pair:?}"
        );
        assert_eq!(version(pair[1]).cmp(&version(pair[0])), Ordering::Greater);
    }
    assert_eq!(version("1.0.0+a").cmp(&version("1.0.0+b")), Ordering::Equal);
    assert_eq!(version("1.0.0+a"), version("1.0.0+b"));
}

// Fails when an operator, a wildcard or the default caret changes its range.
#[test]
fn a_requirement_matches_by_the_syntax_of_a_rust_manifest() {
    let table: [(&str, &str, bool); 36] = [
        ("1.2.3", "1.2.3", true),
        ("1.2.3", "1.9.0", true),
        ("1.2.3", "2.0.0", false),
        ("1.2.3", "1.2.2", false),
        ("^0.2.3", "0.2.9", true),
        ("^0.2.3", "0.3.0", false),
        ("^0.0.3", "0.0.3", true),
        ("^0.0.3", "0.0.4", false),
        ("^0.0", "0.0.9", true),
        ("^0.0", "0.1.0", false),
        ("^0", "0.9.0", true),
        ("^0", "1.0.0", false),
        ("~1.2.3", "1.2.9", true),
        ("~1.2.3", "1.3.0", false),
        ("~1.2", "1.2.0", true),
        ("~1", "1.9.9", true),
        ("~1", "2.0.0", false),
        ("=1.2.3", "1.2.3", true),
        ("=1.2.3", "1.2.4", false),
        ("=1.2", "1.2.7", true),
        ("=1.2", "1.3.0", false),
        (">1.2.3", "1.2.4", true),
        (">1.2.3", "1.2.3", false),
        (">1.2", "1.2.9", false),
        (">1.2", "1.3.0", true),
        (">=1.2", "1.2.0", true),
        ("<1.2", "1.1.9", true),
        ("<1.2", "1.2.0", false),
        ("<=1.2", "1.2.9", true),
        ("<=1.2.3", "1.2.4", false),
        ("0.4.*", "0.4.7", true),
        ("0.4.*", "0.5.0", false),
        ("1.*", "1.9.9", true),
        ("*", "7.7.7", true),
        (">=0.4, <0.6", "0.5.9", true),
        (">=0.4, <0.6", "0.6.0", false),
    ];
    for (req, ver, want) in table {
        assert_eq!(matches(req, ver), want, "{req} against {ver}");
    }
    // the wildcard in either spelling
    assert!(matches("1.x", "1.4.0"));
    assert!(matches("1.2.X", "1.2.9"));
}

// Fails when a pre-release is matched by a range that names none, or when a
// comparator naming one of another patch lets it through.
#[test]
fn a_requirement_passes_over_a_pre_release_unless_a_comparator_names_one() {
    assert!(!matches("^1.2", "1.3.0-alpha"));
    assert!(!matches("*", "1.0.0-alpha"));
    assert!(!matches(">=1.0.0", "1.0.0-rc.1"));
    assert!(matches("^1.3.0-alpha", "1.3.0-beta"));
    assert!(matches("^1.3.0-alpha", "1.3.0"));
    assert!(matches("^1.3.0-alpha", "1.4.0"));
    assert!(!matches("^1.3.0-alpha", "1.4.0-alpha"));
    assert!(matches(">=1.0.0-rc.1, <2", "1.0.0-rc.2"));
    assert!(!matches(">=1.0.0-rc.1, <2", "1.1.0-rc.2"));
    assert!(!matches("^1.3.0-beta", "1.3.0-alpha"));
    assert!(matches("=1.0.0-rc.1", "1.0.0-rc.1"));
    assert!(!matches("=1.0.0-rc.1", "1.0.0-rc.2"));
}

// Fails when a refused comparator is not named, or is named by a reason that
// does not say what is wrong with it.
#[test]
fn a_requirement_refusal_names_the_first_comparator_and_what_is_wrong() {
    let cases = [
        ("", "\"\"", "holds nothing"),
        ("^1.2, ", "\"\"", "holds nothing"),
        (">=", "\">=\"", "names no version"),
        ("^", "\"^\"", "names no version"),
        ("1.2.3.4", "\"1.2.3.4\"", "names more than three components"),
        ("1.x.3", "\"1.x.3\"", "names a number after a wildcard"),
        (
            "01.2",
            "\"01.2\"",
            "holds a component that is not a number without a leading zero",
        ),
        (
            "~> 1.2",
            "\"~> 1.2\"",
            "holds a component that is not a number without a leading zero",
        ),
        (
            "1.2, banana",
            "\"banana\"",
            "holds a component that is not a number without a leading zero",
        ),
        (
            "1.2-rc.1",
            "\"1.2-rc.1\"",
            "names a pre-release on a version of fewer than three components",
        ),
    ];
    for (text, comparator, reason) in cases {
        assert_eq!(
            Requirement::parse(text).unwrap_err().to_string(),
            format!("{text:?} is no version requirement: the comparator {comparator} {reason}"),
            "{text:?}"
        );
    }
}

// Fails when a bare full version is taken as a range, or a range as a version.
#[test]
fn a_version_pin_is_exact_for_a_bare_version_and_within_otherwise() {
    assert!(matches!(
        VersionPin::parse("0.4.1"),
        notko::Outcome::Ok(VersionPin::Exact(_))
    ));
    assert!(matches!(
        VersionPin::parse("0.4.1-rc.1"),
        notko::Outcome::Ok(VersionPin::Exact(_))
    ));
    for ranged in ["^0.4", "0.4.*", ">=0.4, <0.6", "=0.4.1", "0.4", "~0.4.1"] {
        assert!(
            matches!(
                VersionPin::parse(ranged),
                notko::Outcome::Ok(VersionPin::Within(_))
            ),
            "{ranged}"
        );
    }
    assert_eq!(
        VersionPin::parse("garbage").unwrap_err().to_string(),
        "\"garbage\" is no version requirement: the comparator \"garbage\" holds a component \
         that is not a number without a leading zero"
    );
}

// Fails when a kind of this crate takes text its own parse refuses, or refuses
// the shape of a literal by anything but what it is.
#[test]
fn each_kind_is_read_from_text_and_from_a_literal() {
    fn bad<'a, K: Kind>(text: &'a str) -> BadValue<'a> {
        match K::from_text::<Toy>(text) {
            notko::Outcome::Err(e) => e,
            notko::Outcome::Ok(_) => panic!("{text:?} was taken"),
        }
    }
    assert!(Commit::from_text::<Toy>(SHA1).is_ok());
    assert!(Target::<'static>::from_text::<Toy>("wasm32-unknown-unknown").is_ok());
    assert!(Address::<'static>::from_text::<Toy>("https://example.com/x").is_ok());
    assert!(Sha256::from_text::<Toy>(SHA2).is_ok());
    assert!(Version::<'static>::from_text::<Toy>("1.2.3").is_ok());
    assert!(Requirement::<'static>::from_text::<Toy>("^1.2").is_ok());
    assert_eq!(
        bad::<Commit>("abc"),
        BadValue::new("commit", Got::Text("abc"))
    );
    assert_eq!(
        bad::<Target<'static>>("x"),
        BadValue::new("target", Got::Text("x"))
    );
    assert_eq!(
        bad::<Address<'static>>("http://x"),
        BadValue::new("address", Got::Text("http://x"))
    );
    assert_eq!(
        bad::<Sha256>("00"),
        BadValue::new("sha256", Got::Text("00"))
    );
    assert_eq!(
        bad::<Version<'static>>("1"),
        BadValue::new("version", Got::Text("1"))
    );
    assert_eq!(
        bad::<Requirement<'static>>("^"),
        BadValue::new("requirement", Got::Text("^"))
    );
    assert!(Commit::from_literal::<Toy>(Literal::Str(SHA1)).is_ok());
    assert_eq!(
        Commit::from_literal::<Toy>(Literal::Int(1)).unwrap_err(),
        BadValue::new("commit", Got::Int)
    );
    assert_eq!(
        Sha256::from_literal::<Toy>(Literal::Bool(true)).unwrap_err(),
        BadValue::new("sha256", Got::Bool)
    );
    const { assert!(Commit::QUOTED) };
}
