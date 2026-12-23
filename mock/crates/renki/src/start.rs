//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! Starting the engine: what it is told of where it came from, the `exec`, and
//! which errors of a failed start are the built file's own.

use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

use crate::pin::Resolved;
use crate::revision::Revision;
use crate::tool::Tool;

/// The variable that makes a run take no row of a built file.
pub(crate) fn no_built_engine_env(tool: &Tool) -> String {
    format!("{}_NO_BUILT_ENGINE", tool.short.to_uppercase())
}

/// The variable that tells the engine where it came from.
pub(crate) fn engine_from_env(tool: &Tool) -> String {
    format!("{}_ENGINE_FROM", tool.short.to_uppercase())
}

/// The variable that tells the engine the commit it runs.
pub(crate) fn engine_commit_env(tool: &Tool) -> String {
    format!("{}_ENGINE_COMMIT", tool.short.to_uppercase())
}

/// The variable that tells the engine the source its commit is of.
pub(crate) fn engine_url_env(tool: &Tool) -> String {
    format!("{}_ENGINE_URL", tool.short.to_uppercase())
}

/// Where an engine came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EngineFrom {
    /// A file built elsewhere and read from an address.
    Built,
    /// A build of the pin's commit from its source.
    Source,
    /// The registry's build of the pin's version.
    Registry,
}

impl EngineFrom {
    /// The word the engine is told.
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            EngineFrom::Built => "built",
            EngineFrom::Source => "source",
            EngineFrom::Registry => "registry",
        }
    }

    /// The origin [`EngineFrom::as_str`] spells `word`, or none.
    pub(crate) fn of(word: &str) -> Option<EngineFrom> {
        [EngineFrom::Built, EngineFrom::Source, EngineFrom::Registry]
            .into_iter()
            .find(|from| from.as_str() == word)
    }
}

/// What the engine is told of itself: where it came from, the commit it runs
/// where it has one, and the url the pin resolved that commit against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Told {
    pub(crate) from:   EngineFrom,
    pub(crate) commit: Option<Revision>,
    /// The pin's url, wherever there is a commit and never where there is none.
    pub(crate) url:    Option<String>,
}

impl Told {
    /// What an engine had for `resolved` from `from` is told. An engine the
    /// registry built is told no commit, since none was asked of it, and
    /// neither is one kept from before a lock, which has none; the url goes
    /// with the commit, so the two always name one source and one commit of it.
    /// It is the pin's url, never the address of the row of a built file.
    pub(crate) fn of(from: EngineFrom, resolved: &Resolved) -> Told {
        let commit = resolved
            .commit
            .clone()
            .filter(|_| from != EngineFrom::Registry);
        let url = commit.as_ref().map(|_| resolved.pin.url.clone());
        Told {
            from,
            commit,
            url,
        }
    }

    /// Hand it to `cmd`: the commit and the url are removed from the
    /// environment where there are none, so an inherited one never names
    /// another engine's.
    pub(crate) fn hand(&self, tool: &Tool, cmd: &mut Command) {
        cmd.env(engine_from_env(tool), self.from.as_str());
        match &self.commit {
            Some(commit) => cmd.env(engine_commit_env(tool), commit.as_str()),
            None => cmd.env_remove(engine_commit_env(tool)),
        };
        match &self.url {
            Some(url) => cmd.env(engine_url_env(tool), url),
            None => cmd.env_remove(engine_url_env(tool)),
        };
    }
}

/// The command that starts the engine at `bin`. An engine had for a pin is
/// `told` where it came from. One built from a working tree by `--engine` was
/// resolved from no pin, so it is handed neither variable, and one inherited
/// from an engine that called the launcher is removed from its environment.
pub(crate) fn engine_command(
    tool: &Tool,
    bin: &Path,
    workdir: &Path,
    extra: &[String],
    args: &[OsString],
    envs: &[(String, OsString)],
    told: Option<&Told>,
) -> Command {
    use std::os::unix::process::CommandExt;
    let argv = crate::cache::engine_command_line(tool, workdir, extra, args);
    let mut cmd = Command::new(bin);
    cmd.arg0(&argv[0])
        .args(&argv[1 ..])
        .envs(envs.iter().map(|(k, v)| (k.as_str(), v.as_os_str())));
    match told {
        Some(told) => told.hand(tool, &mut cmd),
        None => {
            cmd.env_remove(engine_from_env(tool))
                .env_remove(engine_commit_env(tool))
                .env_remove(engine_url_env(tool));
        },
    }
    cmd
}

/// Replace this process with the engine, answering the error where the `exec`
/// itself fails, which is the only way it returns.
pub(crate) fn exec(
    tool: &Tool,
    bin: &Path,
    workdir: &Path,
    extra: &[String],
    args: &[OsString],
    envs: &[(String, OsString)],
    told: Option<&Told>,
) -> std::io::Error {
    use std::os::unix::process::CommandExt;
    engine_command(tool, bin, workdir, extra, args, envs, told).exec()
}

/// The target families whose errors of a failed start differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Family {
    /// Linux, android and emscripten, on the architectures sharing the common
    /// errno table: `ELIBBAD` is there.
    Linux,
    /// Solaris and illumos: `ELIBBAD` is there, with its own number.
    Solaris,
    /// The apple targets: no `ELIBBAD`, and three errors of their own say the
    /// file is one this machine does not run.
    Apple,
    /// Every other target: only the errors every unix has.
    Other,
}

/// The family of the target this launcher was built for.
pub(crate) const THIS: Family = if cfg!(all(
    any(
        target_os = "linux",
        target_os = "android",
        target_os = "emscripten"
    ),
    not(any(
        target_arch = "mips",
        target_arch = "mips64",
        target_arch = "sparc",
        target_arch = "sparc64"
    ))
)) {
    Family::Linux
} else if cfg!(any(target_os = "solaris", target_os = "illumos")) {
    Family::Solaris
} else if cfg!(target_vendor = "apple") {
    Family::Apple
} else {
    Family::Other
};

/// `ENOEXEC`: a format this machine does not run.
const ENOEXEC: i32 = 8;
/// `ENOENT`: the file, or its loader or interpreter, is not there.
const ENOENT: i32 = 2;

impl Family {
    /// The number of `ELIBBAD` where the family has it.
    const fn lib_bad(self) -> Option<i32> {
        match self {
            Family::Linux => Some(80),
            Family::Solaris => Some(84),
            Family::Apple | Family::Other => None,
        }
    }

    /// The errors that say, as `ENOEXEC` does, that the file's format is not
    /// one this machine runs.
    const fn bad_format(self) -> &'static [i32] {
        match self {
            // `EBADEXEC`, `EBADARCH` and `EBADMACHO`.
            Family::Apple => &[85, 86, 88],
            Family::Linux | Family::Solaris | Family::Other => &[],
        }
    }
}

/// Whether the error `errno` of a failed `exec` is the built file's own, so
/// that the file is removed and the commit built from source: `ENOEXEC`, the
/// family's bad formats, and `ENOENT` or the family's `ELIBBAD` while the file
/// is `in_place`, its loader or interpreter missing or bad. Every other error
/// is the machine's or the moment's.
pub(crate) fn is_the_files(errno: i32, in_place: bool, family: Family) -> bool {
    errno == ENOEXEC
        || family.bad_format().contains(&errno)
        || (in_place && (errno == ENOENT || family.lib_bad() == Some(errno)))
}

#[cfg(test)]
#[path = "start_tests.rs"]
mod tests;
