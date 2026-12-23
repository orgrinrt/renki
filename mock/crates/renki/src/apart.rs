//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A build that runs apart from the run that wanted it: the lock that lets one
//! be started for one commit, the log and the mark of a failure, and the start.
//!
//! The build is this launcher started again on `pin build`. It is started
//! through one more launcher, which leaves the terminal, starts it and ends, so
//! what the run becomes has no child it did not start and the build holds none
//! of the run's descriptors.

use std::ffi::{OsStr, c_int};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

use crate::cache::BuildLock;
use crate::tool::Tool;

/// How long after a failure no run starts the same build again.
pub(crate) const AGAIN_AFTER: u64 = 60 * 60;

/// How long what a build left is kept.
const KEPT: Duration = Duration::from_secs(24 * 60 * 60);

/// The word after the resolution that tells the launcher to leave the terminal
/// and start the build in place of building.
pub(crate) const LEAVE: &str = "apart";

/// What a cargo hands its children to share its jobs by. It may be gone while a
/// build it had no part in runs.
const JOB_VARS: [&str; 3] = ["CARGO_MAKEFLAGS", "MAKEFLAGS", "MFLAGS"];

/// Where the builds apart of one key keep their lock, log and mark.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Apart {
    dir: PathBuf,
    key: String,
}

impl Apart {
    /// The builds apart of `key`, the key of a git build.
    pub(crate) fn of(cache_root: &Path, key: &str) -> Apart {
        Apart {
            dir: apart_dir(cache_root),
            key: key.to_owned(),
        }
    }

    /// Take the lock that lets a build be started, `None` where one is under way.
    pub(crate) fn take(&self) -> Result<Option<BuildLock>, String> {
        BuildLock::try_take(&self.dir, &self.key)
    }

    /// The file the build writes to.
    pub(crate) fn log(&self) -> PathBuf {
        self.dir.join(format!("{}.log", self.key))
    }

    fn mark(&self) -> PathBuf {
        self.dir.join(format!("{}.failed", self.key))
    }

    /// Whether a build failed so lately at `now` that none is started again. A
    /// mark from after `now` is a clock set back, and is no mark.
    pub(crate) fn failed_lately(&self, now: u64) -> bool {
        std::fs::read_to_string(self.mark())
            .ok()
            .and_then(|text| text.trim().parse::<u64>().ok())
            .is_some_and(|then| then <= now && now - then < AGAIN_AFTER)
    }

    /// Say that a build failed at `now`. Best-effort: a mark that cannot be
    /// written costs a build on the next run.
    pub(crate) fn failed(&self, now: u64) {
        let _ = std::fs::create_dir_all(&self.dir);
        let _ = std::fs::write(self.mark(), now.to_string());
    }

    /// Forget what an earlier build left: its mark and its log.
    pub(crate) fn forget(&self) {
        let _ = std::fs::remove_file(self.mark());
        let _ = std::fs::remove_file(self.log());
    }

    /// Start the build of `text`, a lock's, in `root`, holding `held` until it ends.
    pub(crate) fn start(
        &self,
        tool: &Tool,
        root: &Path,
        text: &str,
        held: BuildLock,
    ) -> Result<(), String> {
        let Some(verb) = tool.pin_query else {
            return Err("this tool answers no question of its pin".to_owned());
        };
        self.forget();
        let log = std::fs::File::create(self.log())
            .map_err(|e| format!("{} could not be written: {e}", self.log().display()))?;
        let said = log
            .try_clone()
            .map_err(|e| format!("{} could not be written: {e}", self.log().display()))?;
        let mut launcher = this_launcher()?;
        launcher
            .args([verb, crate::pin_build::VERB, text, LEAVE])
            .current_dir(root)
            .env(tool.root_env(), root)
            .stdin(held.hand_on()?)
            .stdout(said)
            .stderr(log);
        for var in JOB_VARS {
            launcher.env_remove(var);
        }
        let status = launcher
            .status()
            .map_err(|e| format!("the launcher could not be started again: {e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!(
                "the launcher answered {status}, and {} says why",
                self.log().display()
            ))
        }
    }
}

fn apart_dir(cache_root: &Path) -> PathBuf {
    cache_root.join("apart")
}

/// The file this launcher runs from.
fn this_launcher() -> Result<Command, String> {
    std::env::current_exe()
        .map(Command::new)
        .map_err(|e| format!("this launcher's own file is not known: {e}"))
}

/// The part of the launcher started by [`Apart::start`]: leave the terminal,
/// start the build of `text` with the three descriptors this one was given and
/// no other, and return without waiting for it.
pub(crate) fn leave(tool: &Tool, text: &str) -> Result<(), String> {
    // A process that already leads a group cannot leave it; it was started by a run, which makes
    // none, so a refusal leaves the build in the run's and is worth no failure.
    setsid();
    close_the_rest_on_exec();
    let verb = tool.pin_query.unwrap_or_default();
    this_launcher()?
        .args([verb, crate::pin_build::VERB, text])
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .spawn()
        .map(|_never_waited_for| ())
        .map_err(|e| format!("the build could not be started: {e}"))
}

unsafe extern "C" {
    /// `setsid(2)`: it takes nothing, changes this process alone, and answers -1
    /// where it cannot.
    safe fn setsid() -> c_int;
    /// `fcntl(2)`.
    fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
}

/// `F_SETFD` and `FD_CLOEXEC`, the same two numbers on every unix.
const F_SETFD: c_int = 2;
const FD_CLOEXEC: c_int = 1;

/// Mark every descriptor beyond the first three to be closed when this process
/// starts another. A caller waiting for a pipe on one of them to end would
/// otherwise wait for the whole build.
fn close_the_rest_on_exec() {
    let Ok(open) = std::fs::read_dir("/dev/fd") else {
        return;
    };
    let open: Vec<c_int> = open
        .flatten()
        .filter_map(|entry| entry.file_name().to_str()?.parse().ok())
        .filter(|fd| *fd > 2)
        .collect();
    for fd in open {
        // SAFETY: `F_SETFD` takes one integer and changes a flag of the descriptor and nothing
        // it refers to, so whoever owns it still does; one closed since is answered by an error.
        unsafe { fcntl(fd, F_SETFD, FD_CLOEXEC) };
    }
}

/// Remove the logs and marks written more than a day before `now`, each only
/// where the lock of its key is free, so one of a build under way stays. The
/// locks stay, as the build locks do. Best-effort.
pub(crate) fn sweep(cache_root: &Path, now: SystemTime) {
    let dir = apart_dir(cache_root);
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let left = matches!(
            path.extension().and_then(OsStr::to_str),
            Some("log" | "failed")
        );
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|written| now.duration_since(written).ok())
            .is_some_and(|age| age > KEPT);
        let Some(key) = path
            .file_stem()
            .and_then(OsStr::to_str)
            .filter(|_| left && old)
        else {
            continue;
        };
        if let Ok(Some(_held)) = BuildLock::try_take(&dir, key) {
            let _ = std::fs::remove_file(&path);
        }
    }
}

#[cfg(test)]
#[path = "apart_tests.rs"]
mod tests;
