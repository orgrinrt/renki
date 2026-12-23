//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The per-version build cache.
//!
//! Each distinct compilation input (the engine's url and rev) is built once into
//! `<cache>/builds/<key>/bin/<engine>` and shared by every repo pinned to it.
//! One build per key at a time. `cargo install --root` locks the install root
//! only for the final move of the finished binary, so the compile itself would
//! run once per launcher; [`ensure_built`] therefore holds an advisory lock on
//! `<cache>/builds/<key>.lock` across the whole build, and a launcher that
//! waited on it finds the binary already there. Keys differ per url, revision
//! and toolchain, and share nothing while they build.
//!
//! The toolchain in the key and the toolchain that builds are the one that
//! answers in the repo's root, so a toolchain file there decides both and a
//! caller's `RUSTUP_TOOLCHAIN` decides neither ([`in_selected_toolchain`]). The
//! build keeps its cargo target directory at `<cache>/builds/<key>/target`, so a
//! killed build of that key resumes, and the collector removes the directory
//! together with the key.
//!
//! The one interleaving that is handled beside the lock is a collection pass
//! evicting a build between the build and the exec, which the run
//! re-materialises a bounded number of times.
//!
//! Where the cache is, and the state beside it, is `renki-dirs`'s table: the
//! platform's own directory for each, with the tool's `<SHORT>_CACHE` and
//! `<SHORT>_STATE` naming a whole path over it and the XDG variable for the
//! kind over the default. The cache holds what a cleanup may take at any time
//! and the launcher rebuilds. The state holds the registry and the self-update
//! marker, which the launcher would behave differently without, so they do
//! not sit where a cleanup takes them.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use notko::{Maybe, Outcome};
use renki_dirs::{DirKind, EnvName, Host, Namespace, Root, Sources};

use crate::extension::CargoPlan;
use crate::hash::Fnv;
use crate::pin::Resolved;
use crate::retry::BuildError;
use crate::tool::Tool;

/// The cache root on this machine: `<SHORT>_CACHE`, else the XDG cache
/// directory with the namespace under it, else the platform's default.
pub(crate) fn cache_root(tool: &Tool) -> Result<PathBuf, String> {
    root_of::<renki_dirs::Cache>(tool)
}

/// The state root on this machine, by the same precedence over `<SHORT>_STATE`
/// and `XDG_STATE_HOME`.
pub(crate) fn state_root(tool: &Tool) -> Result<PathBuf, String> {
    root_of::<renki_dirs::State>(tool)
}

/// The config root on this machine, by the same precedence over `<SHORT>_CONFIG`
/// and `XDG_CONFIG_HOME`; the person's settings file sits under it.
pub(crate) fn config_root(tool: &Tool) -> Result<PathBuf, String> {
    root_of::<renki_dirs::Config>(tool)
}

/// One kind's root, read off the environment. The table and the precedence are
/// `renki-dirs`'s; what is this crate's is the reading and the one refusal the
/// table cannot make, a value that is not text.
fn root_of<K: DirKind>(tool: &Tool) -> Result<PathBuf, String> {
    let own = std::env::var_os(EnvName::<K>::of(tool.short_typed()).to_string());
    let xdg = std::env::var_os(K::XDG_VAR);
    let home = std::env::var_os("HOME");
    root_from::<K>(tool, own.as_deref(), xdg.as_deref(), home.as_deref())
}

/// Pure core of [`root_of`]: the values passed in so it is testable without
/// mutating process env (cargo runs tests in parallel threads, where `set_var`
/// is a data race).
///
/// A value that is not text is refused by name rather than replaced. The table
/// prints a path as text, and a directory whose bytes do not decode would come
/// back as a different directory, one that does not exist, reported under a
/// name the operator cannot find on disk.
fn root_from<K: DirKind>(
    tool: &Tool,
    own: Option<&std::ffi::OsStr>,
    xdg: Option<&std::ffi::OsStr>,
    home: Option<&std::ffi::OsStr>,
) -> Result<PathBuf, String> {
    fn text<'a>(name: &str, v: Option<&'a std::ffi::OsStr>) -> Result<Maybe<&'a str>, String> {
        match v {
            None => Ok(Maybe::Isnt),
            Some(s) => {
                s.to_str()
                    .map(Maybe::Is)
                    .ok_or_else(|| format!("{name} is set to something that is not text"))
            },
        }
    }
    let sources = Sources {
        own:  text(&EnvName::<K>::of(tool.short_typed()).to_string(), own)?,
        xdg:  text(K::XDG_VAR, xdg)?,
        home: text("HOME", home)?,
    };
    let ns = match Namespace::new(tool.cache_namespace) {
        Outcome::Ok(ns) => ns,
        Outcome::Err(e) => {
            return Err(format!(
                "the tool's cache namespace {:?} is not a directory name: {e:?}",
                tool.cache_namespace
            ));
        },
    };
    match Root::<K, Host>::resolve(ns, sources) {
        Outcome::Ok(root) => Ok(PathBuf::from(root.to_string())),
        Outcome::Err(e) => Err(e.to_string()),
    }
}

/// Where an earlier launcher kept everything: one directory under the XDG
/// cache column on every platform, with the registry and the self-update
/// marker in it beside the builds.
///
/// The same sources, the XDG table rather than the host's, which is exactly
/// the old answer on a mac and the current one everywhere else.
fn old_cache_root(tool: &Tool) -> Option<PathBuf> {
    let k = EnvName::<renki_dirs::Cache>::of(tool.short_typed()).to_string();
    let own = std::env::var_os(&k);
    let xdg = std::env::var_os(renki_dirs::Cache::XDG_VAR);
    let home = std::env::var_os("HOME");
    let text = |v: Option<OsString>| v.and_then(|s| s.into_string().ok());
    let (own, xdg, home) = (text(own), text(xdg), text(home));
    let sources = Sources {
        own:  own.as_deref().map_or(Maybe::Isnt, Maybe::Is),
        xdg:  xdg.as_deref().map_or(Maybe::Isnt, Maybe::Is),
        home: home.as_deref().map_or(Maybe::Isnt, Maybe::Is),
    };
    let Outcome::Ok(ns) = Namespace::new(tool.cache_namespace) else {
        return None;
    };
    match Root::<renki_dirs::Cache, renki_dirs::Xdg>::resolve(ns, sources) {
        Outcome::Ok(r) => Some(PathBuf::from(r.to_string())),
        Outcome::Err(_) => None,
    }
}

/// Carry what an earlier launcher left under the old layout into the current
/// one, once. Best-effort and silent: a run is never blocked on housekeeping.
pub(crate) fn adopt_old_layout(tool: &Tool) {
    if let (Some(old), Ok(cache), Ok(state)) =
        (old_cache_root(tool), cache_root(tool), state_root(tool))
    {
        move_old_layout(&old, &cache, &state);
    }
}

/// The pure half of [`adopt_old_layout`], on paths so it runs on a tempdir.
///
/// The registry and the marker move from the old cache root into the state
/// root, unless the state root already has a registry, in which case the old
/// pair is a leftover and is deleted. Where the cache root itself moved, which
/// it did on a mac, the builds and the tools move with it when the new root
/// has none yet, and are deleted otherwise, since a build is rebuildable and a
/// second copy nobody registered would sit on disk for good: the collector
/// evicts by registry row and never by listing the directory.
pub(crate) fn move_old_layout(old: &Path, cache_root: &Path, state_root: &Path) {
    use std::fs;
    for file in ["registry.toml", "launcher-selfupdate"] {
        let from = old.join(file);
        if !from.is_file() {
            continue;
        }
        let to = state_root.join(file);
        if to.exists() {
            let _ = fs::remove_file(&from);
        } else if fs::create_dir_all(state_root).is_ok() && fs::rename(&from, &to).is_err() {
            // Across volumes a rename refuses; copy then remove is the same
            // move in two steps.
            if fs::copy(&from, &to).is_ok() {
                let _ = fs::remove_file(&from);
            }
        }
    }
    if old != cache_root {
        for dir in ["builds", "tools"] {
            let from = old.join(dir);
            if !from.is_dir() {
                continue;
            }
            let to = cache_root.join(dir);
            if to.exists()
                || fs::create_dir_all(cache_root).is_err()
                || fs::rename(&from, &to).is_err()
            {
                let _ = fs::remove_dir_all(&from);
            }
        }
        // Only ever an empty directory by now, and `remove_dir` refuses
        // anything else, which is the right refusal.
        let _ = fs::remove_dir(old);
    }
}

pub(crate) fn builds_dir(root: &Path) -> PathBuf {
    root.join("builds")
}

/// Where the launcher's own reinstall puts its target: one directory in the
/// cache, removed once the reinstall is done, the intermediates going to the
/// build directory of where the launcher runs.
///
/// Beside `builds` rather than under it, because the collector removes a key's
/// directory with its target, and this one belongs to no key. Without it cargo
/// builds in a fresh temporary directory each time and leaves it behind.
pub(crate) fn launcher_target_dir(root: &Path) -> PathBuf {
    root.join("launcher").join("target")
}

/// The toolchain identity to fold into the cache key: `rustc -vV`, which
/// carries the version, the commit hash, the host triple and the LLVM version.
///
/// rustc is part of the real compilation input, so a toolchain change must
/// re-key the cached engine. A frozen engine binary paired with anything
/// compiled later by a different rustc is at best a rebuild nobody asked for,
/// and at worst unsound where the two share a type across a dynamic library
/// boundary, since neither the layout nor the vtable of a trait object is
/// stable between compilers.
///
/// The empty string when rustc cannot be run at all. The key then omits it, and
/// the build that follows would fail for the same reason anyway.
pub(crate) fn rustc_fingerprint(dir: Option<&Path>) -> String {
    fingerprint_of(Command::new("rustc"), dir)
}

/// The variables through which a caller's environment picks a toolchain over the one the
/// directory selects. A launcher started under a cargo pinned to another toolchain inherits
/// `RUSTUP_TOOLCHAIN` from rustup's proxy, so without this the key and the build follow
/// whoever started the launcher, and one pin is built once per caller's toolchain.
pub(crate) const CALLER_TOOLCHAIN_VARS: [&str; 4] =
    ["RUSTUP_TOOLCHAIN", "RUSTUP_TOOLCHAIN_SOURCE", "RUSTC", "CARGO_BUILD_RUSTC"];

/// Run `cmd` under the toolchain `dir` selects and none the caller's environment picks:
/// the key's `rustc -vV` and the build's `cargo install` both go through this, so they
/// agree with each other and with every other caller on the machine.
pub(crate) fn in_selected_toolchain(cmd: &mut Command, dir: Option<&Path>) {
    for var in CALLER_TOOLCHAIN_VARS {
        cmd.env_remove(var);
    }
    if let Some(dir) = dir {
        cmd.current_dir(dir);
    }
}

/// [`rustc_fingerprint`] from `cmd`, so a test can hand it a caller's environment.
pub(crate) fn fingerprint_of(mut cmd: Command, dir: Option<&Path>) -> String {
    cmd.arg("-vV");
    in_selected_toolchain(&mut cmd, dir);
    cmd.output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

/// The cache key: a hash of the full compilation input. The engine's url, the
/// resolved rev, and the toolchain identity (see [`rustc_fingerprint`]). A
/// change in any of the three re-keys and forces a coherent rebuild.
///
/// Nothing else goes in. A tool whose engine build depends on inputs of its own
/// would need them here, and when one exists it arrives as a hook and as a
/// fourth field. It is not anticipated: an unreachable parameter reads as a
/// feature the crate has, and this one carried two tests no caller could
/// exercise.
pub(crate) fn compute_key(url: &str, key_rev: &str, toolchain: &str) -> String {
    let mut h = Fnv::new();
    h.write_field(url);
    h.write_field(key_rev);
    h.write_field(toolchain);
    h.hex()
}

/// The exclusive lock over building one key's engine: an advisory lock on
/// `<builds>/<key>.lock`, beside the install root so evicting a build does not
/// remove what a waiting launcher holds.
///
/// `cargo install --root` locks only for the final move of the binary, so
/// without this two launchers resolving one key compile the engine twice. The
/// lock is the operating system's, so it goes when its holder does and a
/// killed build leaves nothing to detect as stale.
pub(crate) struct BuildLock {
    file: std::fs::File,
    /// Whether the lock goes with this value, or was handed on with its file.
    ours: bool,
}

impl BuildLock {
    /// The lock file for `key`, created if it is not there yet, and its path.
    fn open(builds: &Path, key: &str) -> Result<(std::fs::File, PathBuf), String> {
        std::fs::create_dir_all(builds)
            .map_err(|e| format!("could not create {}: {e}", builds.display()))?;
        let path = builds.join(format!("{key}.lock"));
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .map_err(|e| format!("could not open the build lock {}: {e}", path.display()))?;
        Ok((file, path))
    }

    /// Take the lock, waiting for its holder when there is one.
    pub(crate) fn take(builds: &Path, key: &str, short: &str) -> Result<Self, String> {
        let (file, path) = Self::open(builds, key)?;
        match file.try_lock() {
            Ok(()) => {},
            Err(std::fs::TryLockError::WouldBlock) => {
                crate::say::to_stderr(&format!(
                    "{short}: another launcher is building ({key}), waiting for it ..."
                ));
                file.lock()
                    .map_err(|e| format!("could not lock {}: {e}", path.display()))?;
            },
            Err(std::fs::TryLockError::Error(e)) => {
                return Err(format!("could not lock {}: {e}", path.display()));
            },
        }
        Ok(Self::held(file))
    }

    /// Take the lock on `<dir>/<name>.lock`, waiting for its holder without a word.
    ///
    /// For what is held briefly or rarely and has nothing to tell the person while it
    /// waits: the registry between its load and its save, and the launcher's reinstall.
    pub(crate) fn hold(dir: &Path, name: &str) -> Result<Self, String> {
        let (file, path) = Self::open(dir, name)?;
        file.lock()
            .map_err(|e| format!("could not lock {}: {e}", path.display()))?;
        Ok(Self::held(file))
    }

    /// Take the lock if nobody holds it, and say so with `None` if somebody
    /// does. Never waits, which is what the collector needs: a key being built
    /// is not its to remove, and a pass that blocked on one would stop on the
    /// longest build in the cache.
    pub(crate) fn try_take(builds: &Path, key: &str) -> Result<Option<Self>, String> {
        let (file, path) = Self::open(builds, key)?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Self::held(file))),
            Err(std::fs::TryLockError::WouldBlock) => Ok(None),
            Err(std::fs::TryLockError::Error(e)) => {
                Err(format!("could not lock {}: {e}", path.display()))
            },
        }
    }
}

impl BuildLock {
    /// The lock `file` holds.
    const fn held(file: std::fs::File) -> Self {
        BuildLock {
            file,
            ours: true,
        }
    }

    /// The locked file, for a process started with it to hold the lock on. The
    /// lock is on the open file and stays while anything has it open, so this
    /// value lets go of it without unlocking.
    pub(crate) fn hand_on(mut self) -> Result<std::fs::File, String> {
        let file = self
            .file
            .try_clone()
            .map_err(|e| format!("could not hand the lock on: {e}"))?;
        self.ours = false;
        Ok(file)
    }
}

impl Drop for BuildLock {
    fn drop(&mut self) {
        if self.ours {
            let _ = self.file.unlock();
        }
    }
}

/// Remove what a refused build of `key` left where it left no engine: its
/// directory, under its lock. Best-effort, and a key being built is left.
pub(crate) fn drop_unbuilt(tool: &Tool, cache_root: &Path, key: &str) {
    let builds = builds_dir(cache_root);
    let root = builds.join(key);
    if let Ok(Some(_held)) = BuildLock::try_take(&builds, key)
        && !root.join("bin").join(tool.engine_bin_name()).is_file()
    {
        let _ = std::fs::remove_dir_all(root);
    }
}

/// The cached engine binary for `key`, building it once if missing.
///
/// The resolved pin carries one or more install attempts (a `version` pin
/// tries crates.io first, then the git tag); the first that succeeds wins.
/// `cargo install --root` locks the install root and moves the finished binary
/// into place, so a second launcher on the same key either blocks on that lock
/// or finds the binary already there.
///
/// A failure is a [`BuildError`]: [`BuildError::Refused`] when the build ran and came to
/// nothing, [`BuildError::NotStarted`] for everything before that, which says nothing about
/// the revision being built.
pub(crate) fn ensure_built(
    tool: &Tool,
    cache_root: &Path,
    key: &str,
    resolved: &Resolved,
    dir: &Path,
) -> Result<PathBuf, BuildError> {
    ensure_built_in(
        tool,
        cache_root,
        key,
        resolved,
        dir,
        crate::nested::process_var,
    )
}

/// [`ensure_built`] with `var` the environment it reads, so a test hands in a build script's.
pub(crate) fn ensure_built_in(
    tool: &Tool,
    cache_root: &Path,
    key: &str,
    resolved: &Resolved,
    dir: &Path,
    var: impl Fn(&str) -> Option<OsString>,
) -> Result<PathBuf, BuildError> {
    // Absolute, because the build runs in `dir` and cargo resolves `--root` and
    // `--target-dir` there, while the lookups here resolve in this process's
    // directory. A relative `<SHORT>_CACHE` would otherwise name two places.
    let cache_root = &std::path::absolute(cache_root)
        .map_err(|e| format!("could not resolve {}: {e}", cache_root.display()))?;
    let root = builds_dir(cache_root).join(key);
    let bin = root.join("bin").join(tool.engine_bin_name());
    if bin.is_file() {
        drop_leftover_target(cache_root, key, &root);
        return Ok(bin);
    }
    // Before the key's directory and its lock: a launcher outside the build holding the lock
    // can itself be waiting on the build directory's, which the build that started this
    // build script holds until the script returns.
    crate::nested::refuse_inside_a_build_script(&crate::nested::the_tool(tool.short), dir, var)?;
    std::fs::create_dir_all(&root)
        .map_err(|e| format!("could not create cache dir {}: {e}", root.display()))?;

    // One build per key across every launcher on the machine. Held until this
    // function returns, and released by the kernel if the process dies.
    let _held = BuildLock::take(&builds_dir(cache_root), key, tool.short)?;
    // Whoever held the key may have built the engine while this waited.
    if bin.is_file() {
        return Ok(bin);
    }

    crate::say::to_stderr(&format!(
        "{}: building the engine for this pin (once per version) ...",
        tool.short
    ));
    crate::extension::build_with_cargo(
        &build_plan(tool, resolved, &root, dir)?,
        &root,
        resolved.label(),
    )?;
    Ok(bin)
}

/// The target a launcher before the build directory left beside a built key's binary.
///
/// Removed only while the key's lock is free, so a build of the key in progress keeps it.
/// Best-effort: a lock that cannot be tried or a removal that fails leaves it for the next run.
fn drop_leftover_target(cache_root: &Path, key: &str, root: &Path) {
    let target = root.join("target");
    if !target.is_dir() {
        return;
    }
    if let Ok(Some(_held)) = BuildLock::try_take(&builds_dir(cache_root), key) {
        crate::extension::drop_target(&target);
    }
}

/// What one key's build is told: the attempts to try, the binary to expect, and
/// where cargo works.
///
/// The target directory is inside the key's own directory, so a killed build of
/// the key resumes, nothing else compiles into it, and the collector removes it
/// together with the key. `dir` is the directory cargo runs in, and the build
/// directory is the one cargo would use there.
fn build_plan(
    tool: &Tool,
    resolved: &Resolved,
    root: &Path,
    dir: &Path,
) -> Result<CargoPlan, String> {
    Ok(CargoPlan {
        attempts:   resolved.attempts.clone(),
        bin:        tool.engine_bin_name().into(),
        crate_name: tool.engine_crate.into(),
        target_dir: root.join("target"),
        build_dir:  crate::build_dir::build_dir(dir)?,
        dir:        Some(dir.to_path_buf()),
    })
}

/// What the operator reads when no attempt produced a binary.
///
/// The toolchain is named because it is a real cause the message otherwise
/// hides. The install is locked to the engine's committed lockfile, and a
/// dependency that lockfile names can still want a rustc above the one in
/// effect, so the build fails on a crate nobody in this repo named. The
/// toolchain in effect is the one the plan's directory selects, the consuming
/// repo's root, so its `rust-toolchain.toml` governs, not the engine's.
///
/// The lockfile is named for the same reason. An engine that commits none
/// gets a warning from cargo and a fresh resolution, which takes whatever the
/// registry published since, and the operator cannot tell that from the
/// output of a build that merely failed.
///
/// Measured rather than reasoned: installing one engine over `--git` failed
/// under rustc 1.94 on a transitive crate requiring 1.96, and succeeded
/// unchanged from a directory pinning a newer toolchain.
pub(crate) fn build_failure(engine_crate: &str, failures: &[String]) -> String {
    format!(
        "could not build the {} engine for this pin; nothing was cached.\n  \
         tried, in order:\n    - {}\n  \
         the pin may be wrong, the release may not exist yet, the build may have broken, \
         the engine may commit no lockfile and so have resolved fresh, \
         or the toolchain in effect here ({}) may be older than one of the engine's \
         dependencies requires.",
        engine_crate,
        failures.join("\n    - "),
        rustc_version_line()
    )
}

/// The `rustc --version` line, for a diagnostic. Falls back to a phrase that
/// reads correctly in the sentence above rather than to an empty string, which
/// would leave the operator with an empty pair of brackets.
fn rustc_version_line() -> String {
    Command::new("rustc")
        .arg("--version")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "no rustc on PATH".to_string())
}

/// The arguments the engine is run with: the tool's own directory flag and the
/// absolute working directory so cwd is irrelevant, then whatever the tool's
/// hooks add, then the caller's forwarded arguments.
///
/// The whole command line, argv[0] first, because an `exec` cannot be observed
/// from a test and this is the half worth observing.
///
/// argv[0] is the launcher's own short name rather than the engine binary's
/// path, so an engine that prints its own usage prints the name the user
/// typed. `Command::new` alone puts the path there, and the engine then tells
/// the user about a binary they have never heard of and cannot invoke.
// lint:allow(trait-first-signatures) reason: the argv handed to `exec`, at the launcher's std boundary. FIXME: an iterator once the callers take one.
pub(crate) fn engine_command_line(
    tool: &Tool,
    workdir: &Path,
    extra: &[String],
    args: &[OsString],
) -> Vec<OsString> {
    let mut argv = Vec::with_capacity(3 + extra.len() + args.len());
    argv.push(tool.short.into());
    argv.push(tool.dir_flag.into());
    argv.push(workdir.as_os_str().to_os_string());
    argv.extend(extra.iter().map(Into::into));
    argv.extend(args.iter().cloned());
    argv
}

/// Replace this process with the engine. On unix `exec` never returns on
/// success; it returns only if the exec itself fails.
pub(crate) fn exec_engine(
    tool: &Tool,
    bin: &Path,
    workdir: &Path,
    extra: &[String],
    args: &[OsString],
    envs: &[(String, OsString)],
) -> Result<std::convert::Infallible, String> {
    let err = crate::start::exec(tool, bin, workdir, extra, args, envs, None);
    Err(format!("failed to exec {}: {err}", bin.display()))
}

#[cfg(test)]
#[path = "cache_tests.rs"]
mod tests;
