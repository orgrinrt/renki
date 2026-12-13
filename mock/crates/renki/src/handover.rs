//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The end of a run: the registry told of the engine, a build a collection pass
//! took made again, and the `exec`. A built file that cannot be run here is
//! removed under its lock and the commit built from source and run in its place.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::cache::{self, BuildLock, builds_dir};
use crate::pin::{Pin, Resolved};
use crate::pin_source::PinSource;
use crate::resolution::{Build, Built, message_forgetting_a_refusal};
use crate::start::{self, EngineFrom, Told};
use crate::target::TARGET;
use crate::tool::Tool;

/// How many times a build evicted out from under us is re-materialised before
/// the run gives up.
///
/// Each attempt is a full `cargo install` when it fires at all, so this is not
/// a busy loop; it is the number of collection passes that would have to land
/// in the same narrow gap for a run to fail.
pub(crate) const EVICTION_RETRIES: usize = 3;

/// What a build that keeps vanishing says on the way out.
///
/// Extracted so it can be asserted on. Reaching the branch itself needs a build
/// that disappears three times in a row, which nothing here can arrange, and the
/// message went out doubly prefixed for exactly as long as that was true:
/// `run_without_sanitizing` already puts the tool's name in front of every
/// error, and this one carried a second copy of its own.
pub(crate) fn eviction_exhausted(bin: &Path) -> String {
    format!(
        "the engine was rebuilt {EVICTION_RETRIES} times and was gone again each \
         time, at {}. A collection pass landing in that gap once is a race; landing \
         in it repeatedly is a fault, so this stops rather than rebuilding forever.",
        bin.display()
    )
}

/// What a run hands over with: where it runs, what it runs, and what the
/// engine is given.
#[derive(Clone, Copy)]
pub(crate) struct Handover<'a> {
    pub(crate) tool:       &'a Tool,
    pub(crate) cache_root: &'a Path,
    pub(crate) state_root: &'a Path,
    pub(crate) root:       &'a Path,
    pub(crate) workdir:    &'a Path,
    pub(crate) pin:        &'a Pin,
    pub(crate) source:     PinSource,
    pub(crate) args:       &'a [OsString],
    pub(crate) envs:       &'a [(String, OsString)],
}

/// Record the run, make the engine again where a collection pass took it, and
/// `exec` it. Returns only with why it could not.
///
/// A built file the `exec` of which fails with an error of the file's own, as
/// `start::is_the_files` says, is removed, the commit built from source, and
/// that build run. Every other error is refused and the file stays.
pub(crate) fn run(h: &Handover<'_>, built: Built) -> Result<(), String> {
    run_with(
        h,
        built,
        |bin, extra, told| start::exec(h.tool, bin, h.workdir, extra, h.args, h.envs, Some(told)),
        cache::ensure_built,
    )
}

/// [`run`] with the `exec` and the build handed in, so a test starts and builds
/// nothing. `exec` is given the engine, what the tool adds to its arguments and
/// what the engine is told, and answers the error of its failure.
pub(crate) fn run_with(
    h: &Handover<'_>,
    built: Built,
    mut exec: impl FnMut(&Path, &[String], &Told) -> std::io::Error,
    mut build: impl Build,
) -> Result<(), String> {
    let Handover {
        tool,
        cache_root,
        root,
        pin,
        ..
    } = *h;
    let Built {
        resolved,
        mut toolchain,
        mut key,
        mut bin,
        mut from,
    } = built;

    // Record this repo and build in the registry, remove on every run the builds
    // no repository resolves to any more, and at most once a day those every
    // repository resolving to has left idle past the retention. Best-effort
    // throughout: the registry is a cache, never a reason to fail a run.
    record(h, &resolved, &toolchain, &key);

    // A concurrent launcher's collection pass protects only its own resolved
    // key, so it could have evicted this build between our build and this exec.
    // Re-materialise if so, a bounded number of times: a build that keeps
    // vanishing is a fault rather than a race. A built file is not fetched
    // again, its commit is built from source, and the registry is told of that
    // build in place of the file's.
    for _ in 0 .. EVICTION_RETRIES {
        if bin.is_file() {
            break;
        }
        if from == EngineFrom::Built {
            (key, bin, toolchain) = from_source(h, &resolved, &mut build)?;
            from = EngineFrom::Source;
            record(h, &resolved, &toolchain, &key);
            continue;
        }
        bin = build(tool, cache_root, &key, &resolved, root)
            .map_err(|e| message_forgetting_a_refusal(e, pin, cache_root, &resolved))?;
    }
    if !bin.is_file() {
        return Err(eviction_exhausted(&bin));
    }

    let extra = tool
        .hooks
        .engine_args
        .map(|f| f(&resolved))
        .unwrap_or_default();
    let err = exec(&bin, &extra, &Told::of(from, &resolved));
    let the_files = from == EngineFrom::Built
        && err
            .raw_os_error()
            .is_some_and(|errno| start::is_the_files(errno, bin.is_file(), start::THIS));
    if !the_files {
        return Err(failed(&bin, &err));
    }
    let commit = resolved.commit.as_str();
    remove(h, &key);
    eprintln!(
        "{}: the built engine for {TARGET} at {commit} could not be run here ({err}); removed, \
         and building {commit} from source",
        tool.short
    );
    let (key, bin, toolchain) = from_source(h, &resolved, &mut build)?;
    record(h, &resolved, &toolchain, &key);
    let err = exec(&bin, &extra, &Told::of(EngineFrom::Source, &resolved));
    Err(failed(&bin, &err))
}

/// Tell the registry which build this run resolved to.
fn record(h: &Handover<'_>, resolved: &Resolved, toolchain: &str, key: &str) {
    crate::registry::record_and_collect(
        h.tool,
        h.cache_root,
        h.state_root,
        h.root,
        h.workdir,
        h.pin,
        h.source,
        resolved,
        toolchain,
        key,
    );
}

/// The commit of `resolved` built from source, and the key and engine of it with
/// the toolchain the key was made from.
fn from_source(
    h: &Handover<'_>,
    resolved: &Resolved,
    build: &mut impl Build,
) -> Result<(String, PathBuf, String), String> {
    let toolchain = cache::rustc_fingerprint(Some(h.root));
    let key = cache::compute_key(&h.pin.url, &resolved.key_rev, &toolchain);
    let bin = build(h.tool, h.cache_root, &key, resolved, h.root)
        .map_err(|e| message_forgetting_a_refusal(e, h.pin, h.cache_root, resolved))?;
    Ok((key, bin, toolchain))
}

/// Remove the directory of the built file kept as `key`, under its lock.
/// Best-effort: a lock that cannot be taken leaves the file for a later run.
fn remove(h: &Handover<'_>, key: &str) {
    let at = std::path::absolute(h.cache_root).unwrap_or_else(|_| h.cache_root.into());
    let builds = builds_dir(&at);
    if let Ok(_held) = BuildLock::take(&builds, key, h.tool.short) {
        let _ = std::fs::remove_dir_all(builds.join(key));
    }
}

/// The refusal of an `exec` that failed.
fn failed(bin: &Path, err: &std::io::Error) -> String {
    format!("failed to exec {}: {err}", bin.display())
}

#[cfg(test)]
#[path = "handover_tests.rs"]
mod tests;
