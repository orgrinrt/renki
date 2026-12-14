//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

use super::*;

/// An install root whose record names `engine` from `source`.
fn root_naming(source: &str) -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let text = format!(
        "[v1]\n\"other 0.1.0 (registry+https://x/)\" = [\"other\"]\n\"engine 1.2.3 ({source})\" = [\"engine\"]\n"
    );
    std::fs::write(d.path().join(".crates.toml"), text).unwrap();
    d
}

#[test]
fn a_record_naming_a_registry_or_a_sparse_registry_tells_a_registry_build() {
    // Mutation: taking `registry+` alone fails the sparse case.
    for source in [
        "registry+https://github.com/rust-lang/crates.io-index",
        "sparse+https://index.example.org/",
    ] {
        assert!(
            from_a_registry(root_naming(source).path(), "engine"),
            "{source}"
        );
    }
}

#[test]
fn a_record_naming_git_or_a_path_or_no_record_tells_no_registry_build() {
    // Mutation: a test that reads any record as a registry's fails the git and path cases; one
    // that reads another package's source fails the last.
    for source in [
        "git+https://example.org/engine.git?tag=1.2.3#0123456789abcdef0123456789abcdef01234567",
        "path+file:///somewhere/engine",
    ] {
        assert!(
            !from_a_registry(root_naming(source).path(), "engine"),
            "{source}"
        );
    }
    let none = tempfile::tempdir().unwrap();
    assert!(!from_a_registry(none.path(), "engine"));
    let git = root_naming("git+https://example.org/engine.git#0123456");
    assert!(!from_a_registry(git.path(), "engine"));
    assert!(from_a_registry(git.path(), "other"));
}

/// A record whose names and sources hold dots.
const DOTTED: &str = "[v1]\n\"my.engine 1.2.3 (registry+https://index.example.org/a.b/)\" = [\"my.engine\"]\n\
                      \"my.tool 0.1.0 (git+ssh://git@host.example/o/r.git?branch=dev#abc123)\" = [\"my.tool\"]\n";

#[test]
fn a_name_and_a_source_holding_dots_are_read_whole_as_name_version_and_source() {
    // Mutation: splitting a key by its dots, or reading a name short of its last dot, fails the
    // first and the second half; naming the source with its parentheses fails the last.
    let mut seen = Vec::new();
    let none: Option<()> = first_package(DOTTED, |name, version, source| {
        seen.push((name.to_owned(), version.to_owned(), source.to_owned()));
        None
    });
    assert_eq!(none, None);
    assert_eq!(seen, vec![
        (
            "my.engine".to_owned(),
            "1.2.3".to_owned(),
            "registry+https://index.example.org/a.b/".to_owned()
        ),
        (
            "my.tool".to_owned(),
            "0.1.0".to_owned(),
            "git+ssh://git@host.example/o/r.git?branch=dev#abc123".to_owned()
        ),
    ]);
    // the record as the root's file, read by the caller that asks of a registry
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join(".crates.toml"), DOTTED).unwrap();
    assert!(from_a_registry(d.path(), "my.engine"));
    assert!(!from_a_registry(d.path(), "my.tool"));
    assert!(!from_a_registry(d.path(), "my"));
    // no package of a text that is no record
    assert_eq!(first_package("x = 1\n", |_, _, _| Some(())), None);
    assert_eq!(first_package("not [ toml", |_, _, _| Some(())), None);
}
