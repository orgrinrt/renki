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
