//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! Keeping the launcher itself current.
//!
//! When the launcher was installed from a git branch (`cargo install --git …
//! --branch dev <launcher>`), that branch keeps moving. On invocation, at most
//! once an hour, it checks whether its branch has a newer head and,
//! if so, reinstalls itself and re-execs into the new binary. This is the
//! launcher-side twin of the engine's short branch-pin TTL: a repo tracking a
//! branch picks up new engine heads within the hour, and the launcher that
//! drives it stays current on the same cadence.
//!
//! It is deliberately conservative:
//!
//! - Best-effort. Any failure (offline, no cargo, a build break on the branch)
//!   leaves the current launcher running; an invocation never fails because
//!   self-update could not run.
//! - Opt-out with the tool's `<SHORT>_NO_SELF_UPDATE` (a CI job or a pinned
//!   developer sets it).
//! - Only for a git-branch install under the cargo home bin. A version, tag,
//!   or rev install is immutable and never chased; a binary built elsewhere
//!   (`cargo run`, a dev checkout) is left alone.
//! - Throttled by a one-hour TTL marker written before the reinstall, so the
//!   re-exec'd new binary finds a fresh marker and does not re-check in a loop.

use std::path::{Path, PathBuf};

use notko::Maybe;
use renki_config::Walk;
use renki_manifest::Toml;

use crate::tool::{SelfUpdate, Tool};

/// Re-check the launcher's branch at most this often.
const SELF_UPDATE_TTL_SECS: u64 = 60 * 60;

/// The git-branch source a `cargo install` recorded for the launcher.
#[derive(Debug, Clone, PartialEq, Eq)]
struct InstalledSource {
    url:    String,
    branch: String,
    rev:    String,
}

/// Check for and apply a launcher update. May reinstall and re-exec, in which
/// case it never returns; otherwise returns having done nothing user-visible.
pub(crate) fn maybe_self_update(tool: &Tool, state_root: &Path) {
    // The tool's own call comes first. A user turning it off for themselves is
    // the second door and the narrower one: it cannot be the only door, or the
    // default for a tool whose author wants none of this is the behaviour they
    // rejected.
    if tool.self_update == SelfUpdate::Never {
        return;
    }
    if skipped_for_this_run(tool, crate::nested::process_var) {
        return;
    }
    // Only an actually-installed binary self-updates; a dev build is left alone.
    let Some(exe) = current_exe_if_installed() else {
        return;
    };
    let now = crate::now_secs();
    // Under the state root rather than the cache: a cleanup that emptied the
    // cache would otherwise also reset the throttle, and the next run of every
    // launcher on the machine would go to the network at once.
    let marker = state_root.join("launcher-selfupdate");
    if recently_checked(&marker, now) {
        return;
    }
    // Write the marker BEFORE anything else, so a re-exec'd new binary sees a
    // fresh check and does not loop, and so a failed attempt still backs off.
    mark_checked(&marker, now);

    let Some(src) = installed_source(tool) else {
        return; // not a git-branch install: nothing to chase.
    };
    let Ok(head) = crate::pin::ls_remote_head(&src.url, &src.branch) else {
        return; // offline or branch gone: keep the current launcher.
    };
    if head == src.rev {
        return; // already current.
    }
    eprintln!(
        "{}: newer launcher on {}, updating ...",
        tool.short, src.branch
    );
    if let Ok(true) = reinstall(tool, &src.url, &src.branch) {
        // Replace this process with the freshly-installed binary, same argv. On
        // success this never returns; on failure it falls through and the
        // current launcher carries on (the new binary is installed for next time).
        reexec(tool, &exe);
    }
}

/// Whether this run skips the check, by what `var` reads: the person's opt-out variable, or a
/// build script's environment, where the reinstall would wait on the build that started the
/// script the way an engine build would. A skipped check comes round on the next run.
fn skipped_for_this_run(tool: &Tool, var: impl Fn(&str) -> Option<std::ffi::OsString>) -> bool {
    var(&tool.no_self_update_env()).is_some() || crate::nested::inside_a_build_script(var)
}

/// `current_exe()` when it lives under the cargo home bin, else `None`.
fn current_exe_if_installed() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let bin = cargo_home_bin()?;
    exe.starts_with(&bin).then_some(exe)
}

/// `$CARGO_HOME/bin` or `~/.cargo/bin`.
fn cargo_home_bin() -> Option<PathBuf> {
    cargo_home().map(|h| h.join("bin"))
}

fn cargo_home() -> Option<PathBuf> {
    std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cargo")))
}

/// The launcher's install source from cargo's `.crates.toml`, if it is a
/// git-branch install.
fn installed_source(tool: &Tool) -> Option<InstalledSource> {
    let content = std::fs::read_to_string(cargo_home()?.join(".crates.toml")).ok()?;
    installed_source_from(tool.launcher_crate, &content)
}

/// Parse the launcher's own install entry out of a `.crates.toml`, returning
/// its source only when it is a git-branch install. Pure, for testing.
///
/// Every name under `[v1]` holds dots, `name 0.1.0 (source)`, which a dotted
/// key cannot reach, so the table is walked by its entries, each named by its
/// key as the file wrote it.
fn installed_source_from(launcher: &str, crates_toml: &str) -> Option<InstalledSource> {
    let mut shelves = crate::toml::Shelved::for_text(crates_toml);
    let doc = crate::toml::parse(".crates.toml", crates_toml, &mut shelves).ok()?;
    let Maybe::Is(v1) = Toml::entry(&doc, "v1") else {
        return None;
    };
    let prefix = format!("{launcher} ");
    let mut decoded = vec![0u8; crates_toml.len()];
    let mut children = v1.children();
    while let Maybe::Is(child) = children.step() {
        let Some(key) = child.parsed().key() else {
            continue;
        };
        let name = key.name();
        let spec = match name.as_borrowed() {
            Some(s) => s,
            None => {
                let Ok(s) = name.decode_into(&mut decoded) else {
                    continue;
                };
                s
            },
        };
        if !spec.starts_with(&prefix) {
            continue;
        }
        // `<launcher> 0.1.0 (git+<url>?branch=<b>#<rev>)`
        let inner = spec.split_once('(')?.1;
        let inner = inner.strip_suffix(')').unwrap_or(inner);
        return parse_git_branch_spec(inner);
    }
    None
}

/// Parse a cargo git source spec, returning `Some` only for a `?branch=` pin.
fn parse_git_branch_spec(spec: &str) -> Option<InstalledSource> {
    let git = spec.strip_prefix("git+")?;
    let (loc, rev) = git.rsplit_once('#')?;
    let (url, query) = loc.split_once('?')?; // a branch pin always carries a query
    let branch = query.split('&').find_map(|kv| kv.strip_prefix("branch="))?;
    if branch.is_empty() || rev.is_empty() {
        return None;
    }
    Some(InstalledSource {
        url:    url.to_string(),
        branch: branch.to_string(),
        rev:    rev.to_string(),
    })
}

/// Whether the launcher checked its branch within the TTL.
fn recently_checked(marker: &Path, now: u64) -> bool {
    std::fs::read_to_string(marker)
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .map(|ts| now.saturating_sub(ts) < SELF_UPDATE_TTL_SECS)
        .unwrap_or(false)
}

fn mark_checked(marker: &Path, now: u64) {
    if let Some(parent) = marker.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(marker, now.to_string());
}

/// The whole argument list of a launcher reinstall: the branch it was
/// installed from, the launcher crate, `--locked` for the reason
/// `extension::install_args` gives, and `--target-dir`, which keeps the build in
/// the cache instead of a temporary directory cargo would leave behind.
// lint:allow(trait-first-signatures) reason: an argument list handed to `Command::args`, at the launcher's std boundary. FIXME: an iterator once the callers take one.
pub(crate) fn reinstall_args(
    url: &str,
    branch: &str,
    launcher_crate: &str,
    target_dir: &Path,
) -> Vec<String> {
    let mut args: Vec<String> = [
        "install",
        "--git",
        url,
        "--branch",
        branch,
        launcher_crate,
        "--locked",
        "--force",
        "--target-dir",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    args.push(target_dir.display().to_string());
    args
}

use crate::retry::{Attempt, BuildError, RETRY_PAUSE, cargo_is_on_path, install_with_retry};

/// The launcher's own reinstall goes through the same retry as the engine's
/// build, after the same check: a registry deleted under it is as likely here
/// as there, and the second attempt is what mends it. There is no install root
/// to look in afterwards, since cargo places the launcher where it always did,
/// so cargo's own exit status is the whole answer.
fn reinstall(tool: &Tool, url: &str, branch: &str) -> Result<bool, String> {
    cargo_is_on_path()?;
    // Absolute, as `ensure_built` makes it: cargo resolves it in its own directory.
    let cache = crate::cache::cache_root(tool)?;
    let cache = std::path::absolute(&cache)
        .map_err(|e| format!("could not resolve {}: {e}", cache.display()))?;
    // The build directory of the directory the launcher runs in, as for the engine.
    let cwd = std::env::current_dir().map_err(|e| format!("no working directory: {e}"))?;
    let build_dir = crate::build_dir::build_dir(&cwd)?;
    let reinstall = Reinstall {
        url,
        branch,
        launcher_crate: tool.launcher_crate,
        cache: &cache,
        build_dir: build_dir.as_deref(),
    };
    reinstall.run(|| std::process::Command::new("cargo"))
}

/// One reinstall of the launcher: what it installs, the cache its target is in, and the build
/// directory its intermediates go to.
pub(crate) struct Reinstall<'a> {
    pub url:            &'a str,
    pub branch:         &'a str,
    pub launcher_crate: &'a str,
    pub cache:          &'a Path,
    pub build_dir:      Option<&'a Path>,
}

impl Reinstall<'_> {
    /// Install, with `cargo` the command each attempt starts from, then remove the target.
    ///
    /// The target is one directory for every reinstall on the machine, so the whole of it is
    /// held under `<cache>/launcher.lock`: without it the first reinstall to finish removed the
    /// directory the second was compiling into. The lock is not waited on, since the command
    /// the person ran would sit silent behind a whole reinstall: a held lock is another
    /// launcher updating, and this run skips its own and answers `Ok(false)`. `Ok(true)` is a
    /// reinstall done.
    pub(crate) fn run(&self, cargo: impl Fn() -> std::process::Command) -> Result<bool, String> {
        let Some(_held) = crate::cache::BuildLock::try_take(self.cache, "launcher")? else {
            return Ok(false);
        };
        let target = crate::cache::launcher_target_dir(self.cache);
        let attempts = [reinstall_args(self.url, self.branch, self.launcher_crate, &target)];
        let build_dir = self.build_dir;
        let run = |attempt: &[String]| -> Result<Attempt, String> {
            let mut cmd = cargo();
            cmd.args(attempt);
            crate::extension::set_build_dir(&mut cmd, build_dir, &target);
            let status = cmd
                .status()
                .map_err(|e| format!("could not run cargo install: {e}"))?;
            Ok(if status.success() { Attempt::Built } else { Attempt::Failed })
        };
        install_with_retry(&attempts, self.launcher_crate, run, || {
            std::thread::sleep(RETRY_PAUSE);
        })
        .map_err(BuildError::into_message)?;
        crate::extension::drop_target(&target);
        Ok(true)
    }
}

/// Replace this process with `exe`, forwarding the original argv (minus the
/// program name; the new process re-derives its own). On success `exec` never
/// returns; on failure it returns and the caller continues with this process.
fn reexec(tool: &Tool, exe: &Path) {
    use std::os::unix::process::CommandExt;
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let err = std::process::Command::new(exe).args(&args).exec();
    eprintln!(
        "{}: could not re-exec updated launcher ({err}); continuing",
        tool.short
    );
}

#[cfg(test)]
#[path = "selfupdate_tests.rs"]
mod tests;
