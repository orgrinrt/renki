//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A build that runs apart from the run that wanted it: what a checkout wants,
//! the lock that keeps it to one build at a time, the log a failure leaves, and
//! the start.
//!
//! The build is this launcher started again on `pin build`. It is started
//! through one more launcher, which leaves the terminal, starts it and ends, so
//! what the run becomes has no child it did not start and the build holds none
//! of the run's descriptors.

use std::ffi::{OsStr, c_int};
use std::fs::{File, OpenOptions};
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

use crate::cache::{self, BuildLock};
use crate::checkouts::whole;
use crate::hash::Fnv;
use crate::tool::Tool;

/// How long after a failure no run has the same commit built again.
pub(crate) const AGAIN_AFTER: Duration = Duration::from_secs(60 * 60);

/// How long what a build left is kept.
const KEPT: Duration = Duration::from_secs(24 * 60 * 60);

/// The word after `pin build` that tells the launcher to leave the terminal and
/// start the build in place of building.
pub(crate) const LEAVE: &str = "apart";

/// The word after `pin build` that tells the launcher to have what its checkout
/// wants.
pub(crate) const WANTED: &str = "wanted";

/// What a cargo hands its children to share its jobs by. It may be gone while a
/// build it had no part in runs.
const JOB_VARS: [&str; 3] = ["CARGO_MAKEFLAGS", "MAKEFLAGS", "MFLAGS"];

/// The build apart of one checkout: where it keeps its lock, what is wanted of
/// it, and its log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Apart {
    dir:      PathBuf,
    checkout: String,
}

/// An engine a run of a checkout wants and has not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Want {
    /// The key of its build from git.
    pub(crate) key:  String,
    /// Its resolution, as the text of a lock.
    pub(crate) text: String,
    /// When it was asked for, in unix milliseconds.
    pub(crate) at:   u64,
}

impl Want {
    /// Whether `other` is the same engine, whenever it was asked for.
    pub(crate) fn is(&self, other: &Want) -> bool {
        self.key == other.key && self.text == other.text
    }
}

impl Apart {
    /// The build apart of the checkout at `root`.
    pub(crate) fn of(cache_root: &Path, root: &Path) -> Apart {
        let mut named = Fnv::new();
        named.write_bytes(whole(root).as_os_str().as_bytes());
        Apart {
            dir:      apart_dir(cache_root),
            checkout: named.hex(),
        }
    }

    /// Take the lock that lets the build be started, `None` where it is under way.
    pub(crate) fn take(&self) -> Result<Option<BuildLock>, String> {
        BuildLock::try_take(&self.dir, &self.checkout)
    }

    fn file(&self, what: &str) -> PathBuf {
        self.dir.join(format!("{}.{what}", self.checkout))
    }

    /// The file the build writes to while it runs.
    pub(crate) fn log(&self) -> PathBuf {
        self.file("log")
    }

    /// Write down that the checkout wants the engine of `key`, whose resolution is
    /// `text`, and that it does now: to a scratch file renamed over what it wanted
    /// before. The time is written and not left to the file system, whose own may be
    /// in whole seconds or by another clock.
    pub(crate) fn want(&self, key: &str, text: &str) -> Result<(), String> {
        let wanted = self.file("wanted");
        let scratch = self.file(&format!("wanted.{}", std::process::id()));
        std::fs::create_dir_all(&self.dir)
            .and_then(|()| {
                let now = crate::now_millis();
                std::fs::write(&scratch, format!("{key}\n{now}\n{text}"))
            })
            .and_then(|()| std::fs::rename(&scratch, &wanted))
            .map_err(|e| {
                let _ = std::fs::remove_file(&scratch);
                format!("{} could not be written: {e}", wanted.display())
            })
    }

    /// What the checkout wants now.
    pub(crate) fn wanted(&self) -> Result<Want, String> {
        let wanted = self.file("wanted");
        let unread = |why: &str| format!("{} could not be read: {why}", wanted.display());
        let written = std::fs::read_to_string(&wanted).map_err(|e| unread(&e.to_string()))?;
        let mut lines = written.splitn(3, '\n');
        let (Some(key), Some(at), Some(text)) = (
            lines.next(),
            lines.next().and_then(|at| at.parse().ok()),
            lines.next(),
        ) else {
            return Err(unread("it holds no key, time and resolution"));
        };
        Ok(Want {
            key: key.to_owned(),
            text: text.to_owned(),
            at,
        })
    }

    /// When the checkout asked for `want` last, which is while it was built where a run
    /// asked for it again.
    pub(crate) fn asked_last(&self, want: &Want) -> u64 {
        match self.wanted() {
            Ok(now) if now.is(want) => now.at,
            _ => want.at,
        }
    }

    /// The failure of the build of `key`, of any checkout.
    pub(crate) fn failure(&self, key: &str) -> Failure {
        Failure {
            log: failed_dir(&self.dir).join(format!("{key}.log")),
        }
    }

    /// Have what the checkout wants by `have`, and then what a run asked for
    /// meanwhile, until nothing more is. One that fails leaves its log as the
    /// failure of its key, whatever ends it but a kill, and `say` is where the
    /// reason goes, which is that log.
    pub(crate) fn have_the_wanted(
        &self,
        say: &impl crate::say::Say,
        mut have: impl FnMut(&Want) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut want = self.wanted()?;
        loop {
            let attempt = Attempt::at(self, &want.key);
            match have(&want) {
                Ok(()) => attempt.came_to_something(),
                Err(why) => {
                    say.say(&why);
                    drop(attempt);
                },
            }
            let now = self.wanted()?;
            if now.is(&want) {
                let _ = std::fs::remove_file(self.log());
                return Ok(());
            }
            // The build writes at the end of the file, so an empty one starts over.
            let _ = OpenOptions::new()
                .write(true)
                .open(self.log())
                .and_then(|log| log.set_len(0));
            want = now;
        }
    }

    /// Start the build of what the checkout at `root` wants, holding `held` until it
    /// ends.
    pub(crate) fn start(&self, tool: &Tool, root: &Path, held: BuildLock) -> Result<(), String> {
        let Some(verb) = tool.pin_query else {
            return Err("this tool answers no question of its pin".to_owned());
        };
        let unwritten = |e| format!("{} could not be written: {e}", self.log().display());
        let log = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.log())
            .map_err(unwritten)?;
        log.set_len(0).map_err(unwritten)?;
        let said = log.try_clone().map_err(unwritten)?;
        let mut launcher = this_launcher()?;
        launcher
            .args([verb, crate::pin_build::VERB, LEAVE])
            .current_dir(root)
            .env(tool.root_env(), root)
            .stdin(held.hand_on()?)
            .stdout(said)
            .stderr(log);
        // A relative one names another place from the root than it does here.
        for (var, dir) in [
            (tool.cache_env(), cache::cache_root(tool)?),
            (tool.state_env(), cache::state_root(tool)?),
            (tool.config_env(), cache::config_root(tool)?),
        ] {
            let whole = std::path::absolute(&dir)
                .map_err(|e| format!("could not resolve {}: {e}", dir.display()))?;
            launcher.env(var, whole);
        }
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

/// The failure of the build of one key: the log it left, whose time is when it
/// failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Failure {
    log: PathBuf,
}

impl Failure {
    pub(crate) fn log(&self) -> &Path {
        &self.log
    }

    /// Whether it was so lately at `now` that no build is started again. One from
    /// after `now` is a clock set back, and is none.
    pub(crate) fn is_recent(&self, now: SystemTime) -> bool {
        std::fs::metadata(&self.log)
            .and_then(|m| m.modified())
            .is_ok_and(|then| now.duration_since(then).is_ok_and(|age| age < AGAIN_AFTER))
    }

    /// Keep `log` as what the failure left. The file is made before anything is
    /// written to it, so it is there on a full disk too. Best-effort: where it
    /// cannot be made the next run starts the build again.
    pub(crate) fn keep(&self, log: &Path) {
        if let Some(dir) = self.log.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = File::create(&self.log);
        let _ = std::fs::copy(log, &self.log);
    }

    fn forget(&self) {
        let _ = std::fs::remove_file(&self.log);
    }
}

/// A build under way, which is a failure where it goes before it came to
/// something: refused, or unwound by a panic.
struct Attempt<'a> {
    apart:   &'a Apart,
    failure: Failure,
    failed:  bool,
}

impl<'a> Attempt<'a> {
    fn at(apart: &'a Apart, key: &str) -> Attempt<'a> {
        let failure = apart.failure(key);
        failure.forget();
        Attempt {
            apart,
            failure,
            failed: true,
        }
    }

    fn came_to_something(mut self) {
        self.failed = false;
    }
}

impl Drop for Attempt<'_> {
    fn drop(&mut self) {
        if self.failed {
            self.failure.keep(&self.apart.log());
        }
    }
}

fn apart_dir(cache_root: &Path) -> PathBuf {
    cache_root.join("apart")
}

fn failed_dir(apart: &Path) -> PathBuf {
    apart.join("failed")
}

/// The file this launcher runs from.
fn this_launcher() -> Result<Command, String> {
    std::env::current_exe()
        .map(Command::new)
        .map_err(|e| format!("this launcher's own file is not known: {e}"))
}

/// The part of the launcher started by [`Apart::start`]: leave the terminal,
/// start the build with the three descriptors this one was given and no other,
/// and return without waiting for it.
pub(crate) fn leave(tool: &Tool) -> Result<(), String> {
    // A process that already leads a group cannot leave it; it was started by a run, which makes
    // none, so a refusal leaves the build in the run's and is worth no failure.
    setsid();
    close_the_rest_on_exec();
    let verb = tool.pin_query.unwrap_or_default();
    this_launcher()?
        .args([verb, crate::pin_build::VERB, WANTED])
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

/// Remove what was written more than a day before `now`: a failure's log, and
/// what a checkout wanted and its log where no build of it is under way. The
/// locks stay, as the build locks do. Best-effort.
pub(crate) fn sweep(cache_root: &Path, now: SystemTime) {
    let dir = apart_dir(cache_root);
    for (path, _) in old_files(&failed_dir(&dir), now) {
        let _ = std::fs::remove_file(&path);
    }
    for (path, checkout) in old_files(&dir, now) {
        if path.extension() != Some(OsStr::new("lock"))
            && let Ok(Some(_held)) = BuildLock::try_take(&dir, &checkout)
        {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// The files in `dir` written more than [`KEPT`] before `now`, each with its name
/// up to the first dot.
fn old_files(dir: &Path, now: SystemTime) -> impl Iterator<Item = (PathBuf, String)> {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(move |entry| {
            entry.metadata().is_ok_and(|m| {
                m.is_file()
                    && m.modified()
                        .is_ok_and(|then| now.duration_since(then).is_ok_and(|age| age > KEPT))
            })
        })
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            Some((entry.path(), name.split('.').next()?.to_owned()))
        })
}

#[cfg(test)]
#[path = "apart_tests.rs"]
mod tests;
