//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The end of a run: the registry told of the engine, a build a collection pass
//! took made again, and the `exec`. A built file that cannot be run here is
//! removed under its lock and the commit built from source and run in its place.

use std::ffi::OsString;
use std::path::Path;

use crate::cache::{self, BuildLock, builds_dir};
use crate::pin::{Pin, Resolved};
use crate::pin_source::PinSource;
use crate::registry::{Ran, Recording, Registry, record_and_collect};
use crate::resolution::{Build, Built, message_forgetting_a_refusal};
use crate::say::Say;
use crate::stand_in::StandIn;
use crate::start::{self, EngineFrom, Told};
use crate::target::TARGET;
use crate::tool::Tool;

/// How many times a build evicted from under the run is re-materialised before
/// the run gives up.
///
/// Each attempt is a full `cargo install` when it fires at all, so this is not
/// a busy loop; it is the number of collection passes that would have to land
/// in the same narrow gap for a run to fail.
pub(crate) const EVICTION_RETRIES: usize = 3;

/// What a build that keeps vanishing says on the way out.
///
/// A function of its own so a test reads it: reaching the branch needs a build
/// that disappears three times in a row. `run_without_sanitizing` puts the
/// tool's name in front of every error, so the message carries none.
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
pub(crate) struct Handover<'a, S> {
    pub(crate) tool:       &'a Tool,
    pub(crate) cache_root: &'a Path,
    pub(crate) state_root: &'a Path,
    pub(crate) root:       &'a Path,
    pub(crate) workdir:    &'a Path,
    pub(crate) pin:        &'a Pin,
    pub(crate) source:     PinSource,
    /// Whether a layer git does not track holds the pin.
    pub(crate) untracked:  bool,
    /// When the run wanted the pin's engine, in unix milliseconds.
    pub(crate) wanted:     u64,
    pub(crate) args:       &'a [OsString],
    pub(crate) envs:       &'a [(String, OsString)],
    pub(crate) say:        &'a S,
}

/// Record the run, make the engine again where a collection pass took it, and
/// `exec` it. Returns only with why it could not.
///
/// A built file the `exec` of which fails with an error of the file's own, as
/// `start::is_the_files` says, is removed, the commit built from source, and
/// that build run. Every other error is refused and the file stays.
pub(crate) fn run(h: &Handover<'_, impl Say>, built: Built) -> Result<(), String> {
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
    h: &Handover<'_, impl Say>,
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
    let mut built = built;

    // Record this repo and build in the registry, remove on every run the builds
    // no repository resolves to any more, and at most once a day those every
    // repository resolving to has left idle past the retention. Best-effort
    // throughout: the registry is a cache, never a reason to fail a run.
    record(h, &built);

    // A concurrent launcher's collection pass protects only its own resolved
    // key, so it could have evicted this build between the run's build and its
    // exec. The build is made again if so, a bounded number of times: a build that keeps
    // vanishing is a fault rather than a race. A built file is not fetched
    // again, its commit is built from source, and the registry is told of that
    // build in place of the file's.
    for _ in 0 .. EVICTION_RETRIES {
        if built.bin.is_file() {
            break;
        }
        if built.from == EngineFrom::Built {
            built = from_source(h, built.resolved, &mut build)?;
            record(h, &built);
            continue;
        }
        built.bin = build(tool, cache_root, &built.key, &built.resolved, root)
            .map_err(|e| message_forgetting_a_refusal(e, pin, cache_root, &built.resolved))?;
    }
    if !built.bin.is_file() {
        return Err(eviction_exhausted(&built.bin));
    }

    let extra = extra_args(h, &built);
    let err = exec(&built.bin, &extra, &Told::of(built.from, &built.resolved));
    if !is_the_files(&built, &err) {
        return Err(failed(&built.bin, &err));
    }
    let commit = built.resolved.commit_text();
    remove(h, &built.key);
    h.say.say(&format!(
        "{}: the built engine for {TARGET} at {commit} could not be run here ({err}); removed, \
         and building {commit} from source",
        tool.short
    ));
    let built = from_source(h, built.resolved, &mut build)?;
    record(h, &built);
    let err = exec(&built.bin, &extra, &Told::of(built.from, &built.resolved));
    Err(failed(&built.bin, &err))
}

/// The engine standing in is gone, and the run is to have the pin's own.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Gone;

/// Record the run and `exec` the engine standing in for the pin's. Returns with
/// [`Gone`] where a collection pass took it or, for a built file, where it cannot
/// be run here, and with why where the `exec` failed otherwise.
pub(crate) fn run_standing_in(h: &Handover<'_, impl Say>, engine: StandIn) -> Result<Gone, String> {
    run_standing_in_with(h, engine, |bin, extra, told| {
        start::exec(h.tool, bin, h.workdir, extra, h.args, h.envs, Some(told))
    })
}

/// [`run_standing_in`] with the `exec` handed in, so a test starts nothing.
pub(crate) fn run_standing_in_with(
    h: &Handover<'_, impl Say>,
    StandIn(built): StandIn,
    exec: impl FnOnce(&Path, &[String], &Told) -> std::io::Error,
) -> Result<Gone, String> {
    // The row is of the pin the engine was had for, not of the one it stands in for.
    // Wanted before everything, so the build of that one takes a row made here.
    tell(h, &built.resolved.pin, &built, 0, Registry::seen);
    if !built.bin.is_file() {
        return Ok(Gone);
    }
    let extra = extra_args(h, &built);
    let err = exec(&built.bin, &extra, &Told::of(built.from, &built.resolved));
    if is_the_files(&built, &err) {
        remove(h, &built.key);
        return Ok(Gone);
    }
    if built.bin.is_file() { Err(failed(&built.bin, &err)) } else { Ok(Gone) }
}

/// What the tool adds to the arguments of `built`.
// lint:allow(trait-first-signatures) reason: the arguments a tool's hook gives, at the launcher's std boundary. FIXME: an iterator once the callers take one.
fn extra_args(h: &Handover<'_, impl Say>, built: &Built) -> Vec<String> {
    h.tool
        .hooks
        .engine_args
        .map(|f| f(&built.resolved))
        .unwrap_or_default()
}

/// Whether `err` of a failed start is the built file's own.
fn is_the_files(built: &Built, err: &std::io::Error) -> bool {
    built.from == EngineFrom::Built
        && err
            .raw_os_error()
            .is_some_and(|errno| start::is_the_files(errno, built.bin.is_file(), start::THIS))
}

/// Tell the registry which build this run resolved to.
fn record(h: &Handover<'_, impl Say>, built: &Built) {
    tell(h, h.pin, built, h.wanted, Registry::record);
}

/// Tell the registry of a run on `built`, had for `pin` and wanted at `wanted`, by `how`.
fn tell(
    h: &Handover<'_, impl Say>,
    pin: &Pin,
    built: &Built,
    wanted: u64,
    how: fn(&mut Registry, &Recording<'_>),
) {
    let ran = Ran {
        root: h.root,
        workdir: h.workdir,
        pin,
        source: h.source,
        untracked: h.untracked,
        wanted,
        built,
    };
    record_and_collect(h.tool, h.cache_root, h.state_root, &ran, how, h.say);
}

/// The commit of `resolved` built from source.
fn from_source(
    h: &Handover<'_, impl Say>,
    resolved: Resolved,
    build: &mut impl Build,
) -> Result<Built, String> {
    let toolchain = cache::rustc_fingerprint(Some(h.root));
    let key = cache::compute_key(&h.pin.url, &resolved.key_rev, &toolchain);
    let bin = build(h.tool, h.cache_root, &key, &resolved, h.root)
        .map_err(|e| message_forgetting_a_refusal(e, h.pin, h.cache_root, &resolved))?;
    Ok(Built {
        resolved,
        toolchain,
        key,
        bin,
        from: EngineFrom::Source,
    })
}

/// Remove the directory of the built file kept as `key`, under its lock.
/// Best-effort: a lock that cannot be taken leaves the file for a later run.
fn remove(h: &Handover<'_, impl Say>, key: &str) {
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
