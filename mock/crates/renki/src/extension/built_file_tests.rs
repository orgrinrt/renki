//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A built file read through a stand-in for `curl` or from a `file:` path, checked against its
//! digest and placed.

use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::process::Command;

use super::*;
use crate::digest::EngineDigest;
use crate::fetch::fetch_through;
use crate::test_fixtures::curl_standing_in;

const URL: &str = "https://example.test/engine";
const LONG: Duration = Duration::from_secs(900);
const BODY: &[u8] = b"#!/bin/sh\nexit 0\n";

fn digest_of(text: &[u8]) -> Sha256 {
    let mut digest = EngineDigest::new();
    digest.update(text);
    digest.finish()
}

fn plan(url: &str, digest: Sha256, limit: u64) -> BuiltPlan {
    let address = match Address::parse(url) {
        Outcome::Ok(address) => address,
        Outcome::Err(why) => panic!("{url}: {why}"),
    };
    BuiltPlan::new(address, digest, limit, LONG, "engine")
}

/// Where the placed directory goes, and the directory it is renamed in.
fn target(dir: &Path) -> (PathBuf, PathBuf) {
    let builds = dir.join("builds");
    (builds.clone(), builds.join(digest_of(BODY).to_string()))
}

fn through(curl: Command) -> impl Read {
    move |address: Address<'_>, sink: &mut File, limit, deadline| {
        fetch_through(curl, address, sink, limit, deadline)
    }
}

/// What a directory holds: its entries' names, none where it is not there.
fn names(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
}

// Fails if a file that passes is not placed whole under `bin`, or is not made executable.
#[test]
fn a_file_of_the_digest_is_placed_executable() {
    let dir = tempfile::tempdir().unwrap();
    let (_, root) = target(dir.path());
    let curl = curl_standing_in(dir.path(), "printf '#!/bin/sh\\nexit 0\\n'");
    place_through(&plan(URL, digest_of(BODY), 1024), &root, through(curl)).unwrap();
    let engine = root.join("bin").join("engine");
    assert_eq!(std::fs::read(&engine).unwrap(), BODY);
    assert_ne!(
        engine.metadata().unwrap().permissions().mode() & 0o111,
        0,
        "the placed file is not executable"
    );
}

// Fails if bytes that are not the file the row names are kept, or the refusal names anything but
// the digest, or a scratch is left beside the place.
#[test]
fn bytes_that_are_not_the_digest_are_refused_and_leave_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (builds, root) = target(dir.path());
    let curl = curl_standing_in(dir.path(), "printf 'something else'");
    let refused = place_through(&plan(URL, digest_of(BODY), 1024), &root, through(curl));
    assert_eq!(refused, Err(Refusal::NotTheFile));
    assert!(!root.exists());
    assert_eq!(names(&builds), Vec::<String>::new(), "a scratch was left");
}

// Fails if a read that curl refused is kept or is said to be anything but unread with curl's
// words.
#[test]
fn a_file_that_could_not_be_read_is_unread_with_its_reason_and_leaves_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (builds, root) = target(dir.path());
    let curl = curl_standing_in(dir.path(), "echo 'no such host' >&2\nexit 6");
    let refused = place_through(&plan(URL, digest_of(BODY), 1024), &root, through(curl));
    match refused {
        Err(Refusal::Unread(why)) => assert!(why.contains("no such host"), "{why}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(names(&builds), Vec::<String>::new());
}

// Fails if the limit is not passed to the read, or a file past it is kept.
#[test]
fn a_file_past_the_limit_is_unread_and_leaves_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (builds, root) = target(dir.path());
    let curl = curl_standing_in(dir.path(), "printf '#!/bin/sh\\nexit 0\\n'");
    let refused = place_through(&plan(URL, digest_of(BODY), 4), &root, through(curl));
    match refused {
        Err(Refusal::Unread(why)) => assert!(why.contains("limit"), "{why}"),
        other => panic!("{other:?}"),
    }
    assert_eq!(names(&builds), Vec::<String>::new());
}

// Fails if the file read is not the file of the address, and if a `file:` address wants `curl`:
// this runs with the real reader and no stand-in.
#[test]
fn a_file_address_is_read_and_placed_with_no_curl() {
    let dir = tempfile::tempdir().unwrap();
    let (_, root) = target(dir.path());
    let source = dir.path().join("source");
    std::fs::write(&source, BODY).unwrap();
    let url = format!("file://{}", source.display());
    place_built(&plan(&url, digest_of(BODY), 1024), &root).unwrap();
    assert_eq!(
        std::fs::read(root.join("bin").join("engine")).unwrap(),
        BODY
    );
}

// Fails if a missing file is placed, or its refusal is lost.
#[test]
fn a_file_address_that_is_not_there_is_unread() {
    let dir = tempfile::tempdir().unwrap();
    let (builds, root) = target(dir.path());
    let url = format!("file://{}", dir.path().join("nowhere").display());
    let refused = place_built(&plan(&url, digest_of(BODY), 1024), &root);
    assert!(matches!(refused, Err(Refusal::Unread(_))), "{refused:?}");
    assert_eq!(names(&builds), Vec::<String>::new());
}

// Fails if the backend's name, its fingerprint or where it places itself differ from the
// design's: named `built`, nothing to key on, placed through a scratch and a rename.
#[test]
fn the_backend_is_named_built_keys_on_nothing_and_does_not_place_itself() {
    assert_eq!(BuiltFile::NAME, "built");
    assert_eq!(BuiltFile::fingerprint(), "");
    assert!(!BuiltFile::places_itself());
    assert!(BuiltFile::caches());
}

// Fails if the contract's own door, which answers text, loses the address or the cause.
#[test]
fn the_contract_answers_a_message_naming_the_address() {
    let dir = tempfile::tempdir().unwrap();
    let url = format!("file://{}", dir.path().join("nowhere").display());
    let refused =
        BuiltFile::materialise(&plan(&url, digest_of(BODY), 1024), &dir.path().join("into"));
    let message = refused.unwrap_err();
    assert!(
        message.starts_with(&format!("{url} could not be read (")),
        "{message}"
    );
}
