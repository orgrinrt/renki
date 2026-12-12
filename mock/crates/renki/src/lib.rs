//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The launcher half of a command-line tool whose engine each repo pins.
//!
//! A tool built this way has two pieces. The engine does the work and is
//! version-pinned by each repo that uses it. The launcher is what sits on
//! `PATH`: it finds the repo, reads the pin, builds that exact engine once into
//! a shared per-version cache, and execs it with an absolute working directory
//! so the shell's cwd never matters.
//!
//! The point is that a repo's tooling cannot drift from what the repo asked
//! for. A launcher installed from a git branch also keeps itself current; one
//! installed from a registry, a tag or a revision is pinned to what was asked
//! for and stays there.
//!
//! # Using it
//!
//! Declare a [`Tool`] as a `const`, and hand it over:
//!
//! ```no_run
//! use renki::{Tool, pin_keys};
//!
//! const TOOL: Tool = Tool {
//!     short: "widget",
//!     config_file: "widget.toml",
//!     pin_keys: pin_keys!("widget"),
//!     engine_crate: "widget-engine",
//!     cache_namespace: "widget",
//!     default_url: "https://github.com/o/widget.git",
//!     launcher_crate: "widget",
//!     ..Tool::CONVENTIONS
//! };
//!
//! // The descriptor is checked at build time rather than on the first run.
//! // Every name in it ends up in a path, a command line or a config key, and
//! // an empty one produces a launcher that runs and does the wrong thing
//! // quietly. Put this beside the descriptor.
//! const _: () = assert!(TOOL.defect().is_none());
//!
//! fn main() -> std::process::ExitCode {
//!     // SAFETY: the first statement of main, before any thread exists.
//!     unsafe { renki::run(&TOOL) }
//! }
//! ```
//!
//! Everything that is one tool's and no other's goes through [`Hooks`] rather
//! than into this crate.
//!
//! # Backends and extensions
//!
//! Fetching and building is a contract, [`extension::Backend`], with
//! [`extension::Cargo`], [`extension::Local`] and [`extension::Git`] shipped
//! and a host's own going in the same table.
//!
//! The extension half is for a host reading tool descriptors out of its own
//! configuration, where the backends are named by a string rather than known at
//! compile time and listing what a tool offers must not fetch anything.
//! [`extension::Descriptor`] is a parsed `tool.toml`, and
//! [`extension::locate`] is what turns one into something on disk. The whole of
//! it is in [`extension`].
//!
//! # The name
//!
//! `renki` is finnish for a farmhand, the sort who does the fetching and the
//! carrying so that somebody else can get on with the actual work. Which is
//! more or less the whole of this crate's job, so it seemed to fit.

// The crate's whole selling point is a small honest surface, and all three of
// these guard exactly that claim, so all three refuse rather than complain.
// `unreachable_pub` caught thirty-one items marked public inside private
// modules, and one genuinely public type hiding in that noise that the crate
// root had forgotten to re-export. An undocumented public item and a dead
// intra-doc link both land on the page a stranger reads, and a published
// version's documentation cannot be replaced.
#![deny(unreachable_pub, missing_docs, rustdoc::broken_intra_doc_links)]

// The README's `rust` block is compiled as a doctest. Only that one: the shell
// and toml blocks are prose as far as this is concerned, and changing the fence
// would drop the check with nothing saying so.
//
// It went out of date once already, when `Tool` grew fields and the block kept
// the old shape, which read as correct and did not build.
#[cfg(doctest)]
#[doc = include_str!("../../../../README.md")]
struct Readme;

// The launcher's whole job ends in `CommandExt::exec`, which replaces the
// process rather than spawning a child, and unix is the only place that call
// exists. Without this, a non-unix build fails on `use
// std::os::unix::process::CommandExt` in two files and says nothing about why,
// leaving the reader to work out that the design assumes a handover rather
// than that an import went missing.
#[cfg(not(unix))]
compile_error!(
    "renki execs the engine in place of itself, which is a unix operation. \
     There is no portable equivalent, so a port needs a different handover \
     rather than a different import."
);

mod args;
mod ask;
mod build_dir;
mod cache;
mod command;
pub mod config;
mod digest;
mod discover;
mod engine;
mod env;
pub mod extension;
mod fetch;
mod hash;
mod manifest;
mod nested;
mod pin;
mod read;
mod registry;
mod retry;
mod selfupdate;
#[cfg(test)]
mod test_fixtures;
mod toml;
mod tool;

use std::ffi::OsString;
use std::io::Write as _;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::args::{is_the_locate_query, normalize_args};
pub use crate::command::{Command, Invocation};
pub use crate::env::{GIT_REPO_ENV, sanitize_git_env};
pub use crate::manifest::{Header, Pin, Reference, package_name};
pub use crate::pin::Resolved;
use crate::retry::BuildError;
pub use crate::tool::{
    Anchor,
    Check,
    Cli,
    Hooks,
    Locate,
    PinKeys,
    SelfUpdate,
    Tool,
    VersionSource,
    Workdir,
};

/// Where a resolved pin came from, so the registry can tell a repo that has
/// adopted an explicit pin from one still on whatever legacy fallback the tool
/// honours. That difference is the migration-detection signal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PinSource {
    Config,
    Legacy,
}

/// The launcher entry. A tool's `main` is this and nothing else.
///
/// A launcher usually runs as a child of a git hook, whose exported
/// repo-location `GIT_*` variables would poison every `git` this process and
/// the engine it spawns invoke from a different working directory. This drops
/// them, which is what makes it unsafe: the environment is process-global and
/// unsynchronised, so the removal is sound only in a process that has not
/// started a thread yet. That is a fact about the caller, which is why the
/// caller states it.
///
/// # Safety
///
/// Call as the first statement of `main`, before anything spawns a thread and
/// before anything reads the environment. See [`sanitize_git_env`], whose
/// contract this inherits whole.
///
/// ```no_run
/// # const TOOL: renki::Tool = renki::Tool {
/// #     anchor: renki::Anchor::ConfigFile, short: "w", config_file: "w.toml",
/// #     pin_keys: renki::pin_keys!("w"), engine_crate: "w-engine",
/// #     cache_namespace: "w", default_url: "https://example.invalid/w.git",
/// #     launcher_crate: "w", ..renki::Tool::CONVENTIONS
/// # };
/// fn main() -> std::process::ExitCode {
///     // SAFETY: the first statement of main, before any thread exists.
///     unsafe { renki::run(&TOOL) }
/// }
/// ```
///
/// [`run_without_sanitizing`] is the safe door, for a caller that has already
/// scrubbed or that is not a hook descendant and wants its environment left
/// alone.
pub unsafe fn run(tool: &Tool) -> ExitCode {
    // SAFETY: forwarded to this function's own caller, unchanged.
    unsafe { sanitize_git_env() };
    run_without_sanitizing(tool)
}

/// The launcher entry, without touching the environment.
///
/// Safe, and correspondingly narrower: a launcher reached from a git hook needs
/// the scrub [`run`] performs, or every `git` it and its engine run reads the
/// hook's repository rather than the one under the working directory. Reach for
/// this when the caller has already sanitised, or when it knows it is not a
/// hook descendant.
pub fn run_without_sanitizing(tool: &Tool) -> ExitCode {
    // `args_os`, never `args`. The latter panics on an argument that is not
    // valid UTF-8, and on unix argv is arbitrary bytes: a latin-1 filename
    // handed through by a script would kill the launcher with a std panic
    // before any of its own diagnostics ran. Everything below compares against
    // ASCII flags and forwards the rest untouched, so nothing here needs the
    // bytes to be text, and the engine gets exactly what the shell passed.
    //
    // The type stops the obvious way back: `args()` yields `String` and
    // `Vec<OsString>` has no `FromIterator<String>`, so swapping the call here
    // does not compile. It does not stop a deliberate `.map(OsString::from)`,
    // which compiles and panics exactly as before, so the guard is this one
    // line rather than the class.
    let raw: Vec<std::ffi::OsString> = std::env::args_os().collect();
    match outcome(tool, &raw) {
        Ok(()) => ExitCode::SUCCESS, // unreachable when the exec succeeds
        Err(e) => {
            eprintln!("{}: {e}", tool.short);
            ExitCode::FAILURE
        },
    }
}

/// What the launcher did, as a value rather than as an exit code and a line on
/// stderr.
///
/// Split out because an exit code cannot say why, and both failures below
/// produce the same one. A test asserting that a broken descriptor is refused
/// passes just as well against a launcher that got as far as looking for a
/// repository and did not find one, which is not the same thing at all and is
/// how the check ends up unwired without anything reporting it.
fn outcome(tool: &Tool, raw: &[OsString]) -> Result<(), String> {
    // Refused before anything else, because what a bad descriptor produces is
    // silence rather than an error: a short name no shell can spell leaves both
    // overrides unsettable, and an empty engine binary name rebuilds the engine
    // on every run forever. `Tool::defect` is const, so a tool can settle this
    // at build time instead of shipping and finding out.
    if let Some(defect) = tool.defect() {
        return Err(format!(
            "this launcher's descriptor is not usable: {defect}"
        ));
    }
    // The settings table is checked here rather than in `defect`, since a
    // kind's parser is not const: a key that names no variable, a key declared
    // twice, or a default the row's own kind refuses.
    if let notko::Maybe::Is(bad) = renki_config::Declared::defect(tool.settings) {
        return Err(format!(
            "this launcher's settings table is not usable: {bad}"
        ));
    }
    dispatch(tool, &normalize_args(tool, raw))
}

/// Print where this checkout keeps its config and working directory, as
/// shell-assignable lines.
///
/// [`discover::locate`] is the authority on the search. Every other consumer of
/// that answer should ask here rather than walking the tree itself: a tool's
/// git hooks typically carry a shell reimplementation that has to be kept in
/// step, and a third copy is how the three drift apart.
///
/// ```text
/// root=/path/to/repo
/// config=/path/to/repo/widget.toml
/// workdir=/path/to/repo/work
/// ```
///
/// `config` is empty when the repo has a working directory but no config, which
/// is a real shape rather than a broken one.
///
/// The three names come from [`Locate`], which is what lets a tool keep the
/// spelling its existing readers already parse.
///
/// One value per line, in the tool's own bytes, with no quoting and no
/// escaping. That is the whole format, and it is injective over every path it
/// accepts: the first `=` separates, so a later one in a directory name is
/// unambiguous, and a reader splitting on the first `=` is correct. A newline
/// is the one legal path byte the format cannot carry, since a reader would
/// see two records and the second would have no `=`, so a path containing one
/// is refused by name rather than answered wrongly.
fn locate_query(tool: &Tool, locate: &Locate) -> Result<(), String> {
    let root = discover::repo_root(tool).ok_or_else(|| discover::no_root(tool))?;
    let located = discover::locate(tool, &root)?;
    let (config, workdir) = match located {
        Some(l) => (l.config_path, l.workdir),
        // No config, so the conventional directory if it is there at all. The
        // caller distinguishes by the empty `config`.
        None => (PathBuf::new(), tool.workdir_default(&root)),
    };
    let answer = locate_answer(locate, &root, &config, &workdir)?;
    // Written as bytes rather than printed, because a path is bytes and
    // `Display` replaces whatever is not text with a character that names no
    // file. A reader `cd`ing into the answer has to get the directory that is
    // there.
    std::io::stdout()
        .write_all(&answer)
        .map_err(|e| format!("could not write the answer: {e}"))
}

/// The locate answer as text, so the keys can be checked without a subprocess.
///
/// Separate from the printing because the keys were fields nothing read: all
/// three were hardcoded here while [`Locate`] documented them as a contract
/// with a tool's shell helpers, so any tool that set them got the conventional
/// spellings and its own readers found nothing.
fn locate_answer(
    locate: &Locate,
    root: &Path,
    config: &Path,
    workdir: &Path,
) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut line = |key: &str, value: &Path| -> Result<(), String> {
        let bytes = value.as_os_str().as_bytes();
        if bytes.contains(&b'\n') {
            return Err(format!(
                "{key} is a path containing a newline, which this answer has no way to \
                 carry: a reader would see it as two records. {}",
                value.display()
            ));
        }
        out.extend_from_slice(key.as_bytes());
        out.push(b'=');
        out.extend_from_slice(bytes);
        out.push(b'\n');
        Ok(())
    };
    line(locate.root_key, root)?;
    line(locate.config_key, config)?;
    // An absent working directory answers with the key and no value rather than
    // omitting the line, so a reader can tell "no such directory" from "this
    // launcher is too old to answer".
    if workdir.is_dir() {
        line(locate.workdir_key, workdir)?;
    } else {
        line(locate.workdir_key, Path::new(""))?;
    }
    Ok(out)
}

/// How many times a build evicted out from under us is re-materialised before
/// the run gives up.
///
/// Each attempt is a full `cargo install` when it fires at all, so this is not
/// a busy loop; it is the number of collection passes that would have to land
/// in the same narrow gap for a run to fail.
const EVICTION_RETRIES: usize = 3;

/// What a build that keeps vanishing says on the way out.
///
/// Extracted so it can be asserted on. Reaching the branch itself needs a build
/// that disappears three times in a row, which nothing here can arrange, and the
/// message went out doubly prefixed for exactly as long as that was true:
/// [`run_without_sanitizing`] already puts the tool's name in front of every
/// error, and this one carried a second copy of its own.
fn eviction_exhausted(bin: &std::path::Path) -> String {
    format!(
        "the engine was rebuilt {EVICTION_RETRIES} times and was gone again each \
         time, at {}. A collection pass landing in that gap once is a race; landing \
         in it repeatedly is a fault, so this stops rather than rebuilding forever.",
        bin.display()
    )
}

fn dispatch(tool: &Tool, args: &[OsString]) -> Result<(), String> {
    // `--engine <path>` is the launcher's, so it comes off before anything
    // reads the arguments, the same as `--dir`.
    let (engine_override, args) = engine::take_flag(args.to_vec(), tool.engine_flag);
    // Passed with nothing after it. Running the pinned engine here is the exact
    // opposite of what was asked, and it is the silent kind of wrong: the
    // override path announces itself on stderr and this path would not.
    if engine_override == engine::Flag::Missing {
        return Err(format!(
            "{} needs a path to an engine checkout, and none followed it",
            tool.engine_flag
        ));
    }
    let engine_override = engine_override.value();
    // `--cfg key=value` is the launcher's too, and the tool's own variables
    // are read with it, so the settings can be resolved once below and the
    // engine never sees the flag.
    let (cli, args) = config::Cli::take(tool, args)?;
    let args = args.as_slice();

    // Answered before anything else: it is a question about this checkout
    // rather than a run of the engine, so it skips the self-update, the pin
    // resolution and the build.
    if let Some(locate) = tool.locate.as_ref()
        && is_the_locate_query(Some(locate), args)
    {
        return locate_query(tool, locate);
    }

    // The same for the configuration: the engine is what is being configured
    // and may not build, so its settings are answered without it. A repository
    // is not needed for the person's file, and is used for the repository's
    // where one is found.
    if config::query::is_the_config_query(tool, args) {
        let root = discover::repo_root(tool);
        return config::query::answer(tool, root.as_deref(), &cli, args);
    }

    // And the tool's own, tried last of the three so the crate's queries keep
    // their names. A root is looked for and not required: the command this
    // exists for is the one that makes the repository, so `None` is handed
    // on as an answer rather than turned into the refusal below.
    if let Some(command) = tool.command_named(args) {
        let root = discover::repo_root(tool);
        return run_command(tool, command, root.as_deref(), &cli, &args[1 ..]);
    }

    let root = discover::repo_root(tool).ok_or_else(|| discover::no_root(tool))?;

    // Keep the launcher itself current: branch installs only, hourly, opt-out.
    // May reinstall and re-exec into the new binary, never returning.
    //
    // After the root, deliberately. Typing the tool's name somewhere that is
    // not a repository is the fastest-failing invocation it has, and running
    // this first made it one of the slowest: a network round trip, and
    // possibly a full reinstall and re-exec, before failing with "no .git
    // found in this directory or any above it".
    //
    // Skipped under `--engine`, which says which engine to run: replacing the
    // launcher underneath a deliberate override is the one moment an automatic
    // update is unwelcome.
    // Ahead of the self-update, because the marker that throttles it may still
    // be where an earlier launcher left it.
    cache::adopt_old_layout(tool);
    if engine_override.is_none()
        && let Ok(state_root) = cache::state_root(tool)
    {
        selfupdate::maybe_self_update(tool, &state_root);
    }

    // `locate` hard-errors, blocking the run, when a marker-anchored repo has
    // more than one config. `None` means none, `Some` exactly one.
    let located = discover::locate(tool, &root)?;
    let workdir = located
        .as_ref()
        .map(|l| l.workdir.clone())
        .unwrap_or_else(|| tool.workdir_default(&root));

    // A repo state that would silently route the user somewhere else is refused
    // rather than tolerated. A retired cargo alias shadowing the launcher is the
    // case this exists for: the two spellings must be the same tool.
    // Every run that found a root, config or none. A repo with no config is a
    // repo that has not adopted the launcher, which is where a stale route left
    // over from whatever it used before is most likely to still be in place, so
    // gating this on a config found would skip the case it exists for.
    if let Some(verify) = tool.hooks.verify_repo_state {
        verify(&root)?;
    }

    // Whatever the tool keeps planted in a repo goes in BEFORE the engine is
    // built.
    //
    // Leaving it to the engine leaves a window nothing covers: every way the
    // engine can fail to run also leaves the repo unprepared, silently. Its
    // build can fail on a bad pin, on no network, or on a compile error in the
    // pinned revision. The launcher cannot fail for any of those reasons.
    //
    // Best-effort by contract: it must not stop the command the user ran.
    if located.is_some()
        && let Some(prepare) = tool.hooks.prepare_repo
    {
        prepare(&root);
    }

    let cache_root = cache::cache_root(tool)?;
    let state_root = cache::state_root(tool)?;

    // The settings, resolved once: the flag, the variable, the repository's
    // file, the person's file, the default. The engine gets the result as its
    // environment and never has two answers to choose from.
    let user_file = config::user_file(tool)?;
    let repo_file = located.as_ref().map(|l| l.config_path.clone());
    let settings = config::resolve_files(tool, &cli, &user_file, repo_file.as_deref())?;
    let envs = config::engine_env(tool, &user_file, &settings);

    // The scratch path: build the engine from a checkout on disk and run this
    // repo against it. No pin is resolved, nothing is recorded in the registry
    // and nothing is keyed by revision, because the source is a working tree
    // and the question is what it does right now.
    if let Some(raw) = engine_override {
        let source = engine::locate(tool, &raw)?;
        eprintln!(
            "{}: ENGINE OVERRIDE: running the engine at {} instead of this repo's pinned engine",
            tool.short,
            source.display()
        );
        let bin = engine::build(tool, &cache_root, &source, &root)?;
        let extra = tool
            .hooks
            .engine_args_local
            .map(|f| f(&source))
            .unwrap_or_default();
        return cache::exec_engine(tool, &bin, &workdir, &extra, args, &envs).map(|_never| ());
    }

    let (pin, source) = resolve_pin(tool, located.as_ref(), &root, &workdir)?;
    let Built {
        resolved,
        toolchain,
        key,
        bin,
    } = resolved_and_built(tool, &pin, &cache_root, &root, cache::ensure_built)?;

    // Record this repo and build in the registry, remove on every run the builds
    // no repository resolves to any more, and at most once a day those every
    // repository resolving to has left idle past the retention. Best-effort
    // throughout: the registry is a cache, never a reason to fail a run.
    registry::record_and_collect(
        tool,
        &cache_root,
        &state_root,
        &root,
        &workdir,
        &pin,
        source,
        &resolved,
        &toolchain,
        &key,
    );

    // A concurrent launcher's collection pass protects only its own resolved
    // key, so it could have evicted this build between our build and this exec.
    // Re-materialise if so.
    //
    // Bounded rather than unbounded, and bounded rather than the single retry
    // this used to be. One retry narrows the window and the comment above it
    // claimed the window was closed: the same collection can evict the rebuilt
    // binary between the retry and the exec, and then the run fails. A few
    // attempts make that need a collection pass landing in the same gap
    // repeatedly, which is not something to keep trying forever either, since
    // a build that keeps vanishing is a fault rather than a race.
    let mut bin = bin;
    for _ in 0 .. EVICTION_RETRIES {
        if bin.is_file() {
            break;
        }
        bin = cache::ensure_built(tool, &cache_root, &key, &resolved, &root)
            .map_err(|e| message_forgetting_a_refusal(e, &pin, &cache_root, &resolved))?;
    }
    if !bin.is_file() {
        return Err(eviction_exhausted(&bin));
    }

    let extra = tool
        .hooks
        .engine_args
        .map(|f| f(&resolved))
        .unwrap_or_default();
    cache::exec_engine(tool, &bin, &workdir, &extra, args, &envs).map(|_never| ())
}

/// The pin resolved, the toolchain and key it is cached under, and the engine binary built for it.
struct Built {
    resolved:  pin::Resolved,
    toolchain: String,
    key:       String,
    bin:       PathBuf,
}

/// Resolve `pin`, key it, and build the engine for it, `build` being the build
/// (`cache::ensure_built`; a test hands in one that fails).
///
/// A build that was refused forgets the branch resolution it was built from, so that the next
/// run asks the remote for the branch's tip and does not build the same revision again for as
/// long as the resolution would have lasted (`pin::forget_resolution`). A build that could not
/// start says nothing about the revision and forgets nothing.
fn resolved_and_built(
    tool: &Tool,
    pin: &pin::Pin,
    cache_root: &Path,
    root: &Path,
    build: impl FnOnce(&Tool, &Path, &str, &pin::Resolved, &Path) -> Result<PathBuf, BuildError>,
) -> Result<Built, String> {
    let resolved = pin::resolve(tool, pin, cache_root)?;
    let toolchain = cache::rustc_fingerprint(Some(root));
    let key = cache::compute_key(&pin.url, &resolved.key_rev, &toolchain);
    match build(tool, cache_root, &key, &resolved, root) {
        Ok(bin) => {
            Ok(Built {
                resolved,
                toolchain,
                key,
                bin,
            })
        },
        Err(e) => Err(message_forgetting_a_refusal(e, pin, cache_root, &resolved)),
    }
}

/// The text of a failed build, after a refused one has forgotten the resolution it was built
/// from. The one path both the first build and the rebuild after an eviction take, so neither
/// is an exception to the other.
fn message_forgetting_a_refusal(
    e: BuildError,
    pin: &pin::Pin,
    cache_root: &Path,
    resolved: &pin::Resolved,
) -> String {
    if e.is_refused() {
        pin::forget_resolution(pin, cache_root, &resolved.key_rev);
    }
    e.into_message()
}

/// Unix seconds now, or 0 if the clock is before the epoch, which is impossible
/// in practice and which the registry reads as very old.
fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Run one of the tool's own commands with everything the launcher knows at
/// this point: the settings resolved from the two files, the root where one
/// was found, and the arguments after the name.
///
/// The repository's file is read only where a root was found, the way the
/// `config` query reads it, so a command run outside any repository sees the
/// person's file and the defaults and nothing else.
fn run_command(
    tool: &Tool,
    command: &Command,
    root: Option<&Path>,
    cli: &config::Cli,
    args: &[OsString],
) -> Result<(), String> {
    let cwd = std::env::current_dir()
        .map_err(|e| format!("the working directory cannot be read: {e}"))?;
    let user_file = config::user_file(tool)?;
    let repo_file = root.map(|r| r.join(tool.config_file));
    let settings = config::resolve_files(tool, cli, &user_file, repo_file.as_deref())?;
    (command.run)(&Invocation::new(tool, &cwd, root, &settings, args))
}

/// The pin: the config's own key, then whatever legacy fallback the tool
/// honours, which keeps a repo mid-migration running until it adopts one.
fn resolve_pin(
    tool: &Tool,
    located: Option<&discover::Located>,
    root: &Path,
    workdir: &Path,
) -> Result<(Pin, PinSource), String> {
    // The repository's file is read with its layers, so a layer overrides a pin
    // as it overrides a setting. A file that cannot be read is told below, with
    // the repair its refusal wants.
    let read = located.map(|l| crate::manifest::read_header(tool, &l.config_path));
    if let Some(Ok(header)) = &read
        && let Some(p) = header.to_pin(tool)
    {
        return Ok((p, PinSource::Config));
    }
    if let Some(legacy) = tool.hooks.legacy_pin
        && let Some(p) = legacy(workdir)
    {
        return Ok((p, PinSource::Legacy));
    }
    let where_to = located
        .map(|l| l.config_path.clone())
        .unwrap_or_else(|| root.join(tool.config_file));
    // A config that is not TOML parses to an empty header, which reaches here
    // looking exactly like a config that names no pin. The repair for the two
    // is not the same, and telling somebody to add a key that is sitting in
    // front of them sends them looking in the wrong place.
    if let Some(l) = located
        && let Ok(s) = std::fs::read_to_string(&l.config_path)
        && let Some(why) = crate::manifest::syntax_error(&s)
    {
        return Err(format!(
            "{} is not readable as TOML, so no pin could be read from it:\n\n{why}\n",
            l.config_path.display()
        ));
    }
    // A file the layers refuse is not a file with no pin either: say what the
    // read refused.
    if let Some(Err(why)) = read {
        return Err(why);
    }
    // A key that was aimed at this tool and missed. Telling somebody to add a
    // pin to a file that, to them, already carries one sends them looking in
    // the wrong place, so name what is actually sitting there.
    let nearly = located
        .and_then(|l| std::fs::read_to_string(&l.config_path).ok())
        .and_then(|s| crate::manifest::near_miss(tool, &s))
        .map(|k| {
            format!(
                "\n{} carries `{k}`, which is not one of the keys read for a pin. If \
                 that was meant to be the pin, the spelling is below.\n",
                where_to.display(),
            )
        })
        .unwrap_or_default();
    Err(format!(
        "no {} pin found. add one to {}:\n{nearly}\n    {} = \"0.1.0\"   # the released \
         engine version\n",
        tool.engine_crate,
        where_to.display(),
        tool.pin_keys.version
    ))
}

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "prose_tests.rs"]
mod prose_tests;
