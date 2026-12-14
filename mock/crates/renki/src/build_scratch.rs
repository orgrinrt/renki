//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The sweep of what a killed read left under `builds/`: the scratch directory
//! a placement reads into, named with a leading dot, its key and its process,
//! beside the keys.
//!
//! A scratch is removed only where the build lock of its key can be taken, and
//! the lock is held while it goes. Every read of a built file holds that lock
//! from its start to its rename, so a read in progress, however long its
//! deadline, is never swept, and no age is asked.

use std::path::Path;

use crate::cache::{BuildLock, builds_dir};
use crate::registry::is_build_key;

/// The key and the process a scratch directory of `name` is named by, where
/// `name` is `.<key>.<pid>.<nth>` and the key is one this crate writes.
fn named_by(name: &str) -> Option<(&str, u32)> {
    let mut parts = name.strip_prefix('.')?.split('.');
    let (key, pid, nth) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || !is_build_key(key) || nth.parse::<u64>().is_err() {
        return None;
    }
    Some((key, pid.parse().ok()?))
}

/// Remove every scratch under the cache's `builds/` whose key's build lock can
/// be taken now, except the running process's own. Best-effort: what cannot be
/// read, locked or removed is left for a later pass.
pub(crate) fn sweep(cache_root: &Path) {
    sweep_through(cache_root, |scratch| {
        let _ = std::fs::remove_dir_all(scratch);
    });
}

/// [`sweep`] with the removal handed in, called with the lock of the scratch's
/// key held.
pub(crate) fn sweep_through(cache_root: &Path, remove: impl Fn(&Path)) {
    let builds = builds_dir(cache_root);
    let Ok(entries) = std::fs::read_dir(&builds) else {
        return;
    };
    for entry in entries.flatten() {
        if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some((key, pid)) = named_by(&name) else {
            continue;
        };
        if pid == std::process::id() {
            continue;
        }
        if let Ok(Some(_held)) = BuildLock::try_take(&builds, key) {
            remove(&entry.path());
        }
    }
}

#[cfg(test)]
#[path = "build_scratch_tests.rs"]
mod tests;
