//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! What the sweep takes and what it leaves, over scratch directories the tests make under a
//! temporary cache.

use std::cell::Cell;
use std::path::PathBuf;

use super::*;

const DIGEST: &str = "89abcdef0123456789abcdef0123456789abcdef0123456789abcdef01234567";
const OTHER: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const SOURCE_KEY: &str = "00112233445566aa";
/// A process that is not this one.
const ANOTHER: u32 = 4_000_000_000;

/// A scratch directory named `name` under `<cache>/builds`, holding a file.
fn scratch(cache: &Path, name: &str) -> PathBuf {
    let dir = cache.join("builds").join(name);
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    std::fs::write(dir.join("bin").join("engine"), b"half").unwrap();
    dir
}

// Fails if a scratch a killed read left, of a built file's digest or of a source build's key, is
// kept where nothing holds its key's lock.
#[test]
fn a_killed_reads_scratch_is_swept() {
    let cache = tempfile::tempdir().unwrap();
    let built = scratch(cache.path(), &format!(".{DIGEST}.{ANOTHER}.0"));
    let source = scratch(cache.path(), &format!(".{SOURCE_KEY}.{ANOTHER}.7"));
    sweep(cache.path());
    assert!(!built.exists());
    assert!(!source.exists());
}

// Fails if the sweep takes what is no scratch: a placed build, its lock, a directory named with a
// dot that is no key's scratch, a name of the wrong parts, a file named as a scratch is.
#[test]
fn what_is_no_scratch_is_left() {
    let cache = tempfile::tempdir().unwrap();
    let placed = scratch(cache.path(), DIGEST);
    let lock = cache.path().join("builds").join(format!("{DIGEST}.lock"));
    std::fs::write(&lock, b"").unwrap();
    let kept: Vec<PathBuf> = [
        ".git".to_string(),
        format!(".not-a-key.{ANOTHER}.0"),
        format!(".{DIGEST}.not-a-process.0"),
        format!(".{DIGEST}.{ANOTHER}.not-a-count"),
        format!(".{DIGEST}.{ANOTHER}"),
        format!(".{DIGEST}.{ANOTHER}.0.extra"),
        format!("{DIGEST}.{ANOTHER}.0"),
    ]
    .iter()
    .map(|name| scratch(cache.path(), name))
    .collect();
    let file = cache
        .path()
        .join("builds")
        .join(format!(".{OTHER}.{ANOTHER}.0"));
    std::fs::write(&file, b"not a directory").unwrap();
    sweep(cache.path());
    assert!(placed.exists() && lock.exists() && file.exists());
    for dir in kept {
        assert!(dir.exists(), "{} was swept", dir.display());
    }
}

// Fails if a scratch is swept while the build lock of its key is held, which is a read in
// progress: it is kept, the other key's is not, and it goes once the lock is let go. The lock is
// the operating system's per open file, so a second open of it in this process meets it as another
// process would.
#[test]
fn a_scratch_whose_keys_build_lock_is_held_is_kept() {
    let cache = tempfile::tempdir().unwrap();
    let builds = cache.path().join("builds");
    let reading = scratch(cache.path(), &format!(".{DIGEST}.{ANOTHER}.0"));
    let killed = scratch(cache.path(), &format!(".{OTHER}.{ANOTHER}.0"));
    let held = BuildLock::take(&builds, DIGEST, "widget").unwrap();
    sweep(cache.path());
    assert!(reading.exists(), "a read in progress was swept");
    assert!(!killed.exists());
    drop(held);
    sweep(cache.path());
    assert!(!reading.exists());
}

// Fails if the running process's own scratch is swept, with its key's lock free.
#[test]
fn the_running_processs_own_scratch_is_kept() {
    let cache = tempfile::tempdir().unwrap();
    let own = scratch(cache.path(), &format!(".{DIGEST}.{}.0", std::process::id()));
    sweep(cache.path());
    assert!(own.exists());
}

// Fails if the lock is let go before the scratch is removed: the lock of its key is held at the
// moment of every removal.
#[test]
fn the_lock_is_held_while_the_scratch_is_removed() {
    let cache = tempfile::tempdir().unwrap();
    let builds = cache.path().join("builds");
    let dir = scratch(cache.path(), &format!(".{DIGEST}.{ANOTHER}.0"));
    let removals = Cell::new(0);
    sweep_through(cache.path(), |scratch| {
        removals.set(removals.get() + 1);
        assert!(
            matches!(BuildLock::try_take(&builds, DIGEST), Ok(None)),
            "the lock was free during the removal"
        );
        std::fs::remove_dir_all(scratch).unwrap();
    });
    assert_eq!(removals.get(), 1);
    assert!(!dir.exists());
    assert!(
        matches!(BuildLock::try_take(&builds, DIGEST), Ok(Some(_))),
        "the lock was kept after the sweep"
    );
}

// Fails if a cache with no `builds` is made one, or answered with a failure.
#[test]
fn a_cache_with_no_builds_is_left_as_it_is() {
    let cache = tempfile::tempdir().unwrap();
    sweep(cache.path());
    assert!(!cache.path().join("builds").exists());
}

// Fails if the collector's daily pass does not sweep: a run that records itself in a registry that
// has never been collected removes a killed read's scratch.
#[test]
fn the_collectors_pass_sweeps_a_killed_reads_scratch() {
    use crate::manifest::{Pin, Reference};
    use crate::pin::Resolved;
    use crate::tool::Tool;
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
    let dir = tempfile::tempdir().unwrap();
    let (cache, state, repo) = (
        dir.path().join("cache"),
        dir.path().join("state"),
        dir.path().join("repo"),
    );
    std::fs::create_dir_all(&repo).unwrap();
    let killed = scratch(&cache, &format!(".{DIGEST}.{ANOTHER}.0"));
    let pin = Pin {
        url:       "u".into(),
        reference: Reference::Branch("dev".into()),
    };
    let resolved = Resolved::without_network(
        &T,
        &Pin {
            url:       "u".into(),
            reference: Reference::Rev("0123456789abcdef0123456789abcdef01234567".into()),
        },
        None,
    )
    .unwrap();
    crate::registry::record_and_collect(
        &T,
        &cache,
        &state,
        &crate::registry::Ran {
            root:      &repo,
            workdir:   &repo,
            pin:       &pin,
            source:    crate::PinSource::Config,
            untracked: false,
            wanted:    1,
            built:     &crate::resolution::Built {
                resolved,
                toolchain: String::new(),
                key: SOURCE_KEY.into(),
                bin: cache.join("builds").join(SOURCE_KEY).join("bin/engine"),
                from: crate::start::EngineFrom::Source,
            },
        },
        crate::registry::Registry::record,
        &crate::say::stderr(),
    );
    assert!(!killed.exists());
}
