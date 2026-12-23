//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The `Cargo` backend: `cargo install` into a root, per attempt, with the plan it is told.
//! Split from the backend contract by subject; its paths are re-exported from `extension`.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::Backend;
use crate::retry::{Attempt, BuildError, RETRY_PAUSE, cargo_is_on_path, install_with_retry};

/// What a [`Cargo`] build is told to install.
///
/// `attempts` are argument lists tried in order until one succeeds, source
/// selector and package name included; `--root` and `--force` are added here.
/// A version pin has two, the registry and then the matching git tag.
#[derive(Debug, Clone)]
pub struct CargoPlan {
    /// The argument lists, tried in order.
    pub attempts:   Vec<Vec<String>>,
    /// The binary the install must produce under `<root>/bin`, checked because
    /// cargo reporting success is not the same as cargo having built the thing
    /// that was wanted.
    pub bin:        String,
    /// Named in the failure message, so an operator reads the crate that did
    /// not build rather than the launcher that asked for it.
    pub crate_name: String,
    /// The install's own target directory, passed as `--target-dir`. Cargo's own
    /// install otherwise compiles in a temporary directory that is gone with the
    /// process, so a killed build starts over; named, it resumes. One directory
    /// belongs to one build: two builds that compile into the same one race on
    /// cargo's copy of the finished binary, and nothing here keeps them apart, so
    /// a plan names a directory no other plan uses at the same time.
    ///
    /// Removed once the install has put the binary in place, so what stays is the
    /// binary and not a second copy of it and of everything it was built from.
    pub target_dir: PathBuf,
    /// Where the intermediates go, the consuming repository's build directory,
    /// given to cargo as `CARGO_BUILD_BUILD_DIR`. With one, `target_dir` holds
    /// only the final artifacts, and the install reuses every unit that comes out
    /// the same as the repository's own. The install does not read the
    /// repository's `[patch]`, its flags or its profile overrides, so a unit those
    /// change is compiled again. `None` compiles everything in `target_dir`.
    pub build_dir:  Option<PathBuf>,
    /// The directory the build runs in, when it is not the process's own:
    /// cargo is started with it as its working directory, so a relative path in
    /// the install arguments, `--root` and `--target-dir` among them, resolves
    /// there and not against the launcher. A toolchain file decides which rustc
    /// answers in a directory, so the build runs where the cache key's
    /// fingerprint was taken, the repository's root, or one revision is built
    /// under two toolchains and keyed twice.
    pub dir:        Option<PathBuf>,
}

/// Building something with cargo.
///
/// The launcher half's backend, and the reason [`Backend`] is a contract rather
/// than the one thing this crate happens to do. It is picked at compile time by
/// the launcher, so it goes through [`materialise_once`] directly and is not in
/// any [`Registry`]: its [`Plan`](Backend::Plan) is a [`CargoPlan`] rather than
/// a [`Descriptor`], and a table dispatched by a descriptor's `backend =` field
/// has nothing to hand it.
pub struct Cargo;

/// The whole argument list of one install: the attempt's own source selector
/// and package, then `--locked`, the root and `--force`.
///
/// `--locked` because the source's lockfile is what its author built and
/// tested, and an install that resolves afresh takes whatever the registry
/// published since. One such crate, released the same morning, did not build
/// on the toolchain the source pins, and every launcher on the machine stopped
/// until the engine was installed by hand. A pin names a revision so the build
/// is the same one every time; a fresh resolution is a different build wearing
/// the revision's name.
///
/// Holds where the source commits a lockfile. A source without one gets a
/// warning from cargo and the fresh resolution anyway, which is cargo's rule
/// and not this crate's to change; `build_failure` names it as a cause.
///
/// The units come back as cargo's JSON messages on standard output, the
/// diagnostics still rendered to the operator, so [`path_units`] can tell
/// whether an install from git took a unit another revision left.
// lint:allow(trait-first-signatures) reason: an argument list handed to `Command::args`, at the launcher's std boundary. FIXME: an iterator once the callers take one.
pub(crate) fn install_args(attempt: &[String], into: &Path, target_dir: &Path) -> Vec<String> {
    let mut args = Vec::with_capacity(attempt.len() + 9);
    args.push("install".into());
    args.extend(attempt.iter().cloned());
    args.push("--locked".into());
    args.push("--root".into());
    args.push(into.display().to_string());
    args.push("--force".into());
    args.push("--target-dir".into());
    args.push(target_dir.display().to_string());
    args.push("--message-format".into());
    args.push("json-render-diagnostics".into());
    args
}

/// One path package an install's messages name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PathUnit {
    /// The `package_id` the artifact carried, verbatim, the spec `cargo clean -p` is given.
    pub(crate) id:    String,
    /// The package's name.
    pub(crate) name:  String,
    /// The package's directory, inside the install's checkout for an install from git.
    pub(crate) dir:   PathBuf,
    /// Whether cargo took the unit as it was rather than compiling it.
    pub(crate) fresh: bool,
}

/// Each path package an install's `compiler-artifact` messages name, with its directory and
/// whether its unit came back fresh. A package from the registry or from git as a dependency is
/// not a path package and is left out.
///
/// `cargo install --git` loads its checkout as a path workspace, so the packages of the
/// repository being installed are the path packages here, and a unit of one hashed by its path
/// inside the checkout is the same unit for every revision. Cargo does not check the files under
/// `$CARGO_HOME`, so such a unit coming back fresh may be another revision's.
// lint:allow(trait-first-signatures) reason: the units are read once by `Cargo::build_with`, at the launcher's std boundary.
pub(crate) fn path_units(messages: &str) -> Vec<PathUnit> {
    messages
        .lines()
        .filter(|l| l.contains("\"reason\":\"compiler-artifact\""))
        .filter_map(|l| {
            let id = json_text(l, "package_id")?;
            let (dir, name) = path_package(id)?;
            Some(PathUnit {
                id: id.to_owned(),
                name,
                dir,
                fresh: l.contains("\"fresh\":true"),
            })
        })
        .collect()
}

/// The text of the string field `key` of a one-line JSON object, none where it is not there.
fn json_text<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let open = format!("\"{key}\":\"");
    let start = line.find(&open)? + open.len();
    let len = line[start ..].find('"')?;
    Some(&line[start .. start + len])
}

/// The directory and package name of a path package id: `path+file://<dir>#<name>@<version>`, or
/// `path+file://<dir>#<version>` where the name is the directory's own. None for any other source.
fn path_package(id: &str) -> Option<(PathBuf, String)> {
    let (dir, fragment) = id.strip_prefix("path+file://")?.rsplit_once('#')?;
    let name = match fragment.split_once('@') {
        Some((name, _)) => name.to_owned(),
        None => dir.rsplit('/').next().filter(|n| !n.is_empty())?.to_owned(),
    };
    Some((PathBuf::from(dir), name))
}

/// Have cargo forget the units of the path packages `units` name: `cargo clean --release -p
/// <id>...` once for each workspace root the units belong to, against that root's manifest, whose
/// resolve holds every package of it, run through `cargo` in the directory, toolchain, build
/// directory and target directory of `plan`, as the install was.
///
/// The roots are asked of cargo rather than taken from the installed package, because a failed
/// install reports nothing for the package it could not compile, and in a checkout with no
/// `[workspace]` a path dependency under the root package is a workspace of its own.
///
/// Cargo is asked rather than its directories removed here, because where cargo keeps a unit is
/// cargo's and has moved: `release/.fingerprint/<name>-<hash>` up to 1.98, and
/// `release/build/<name>/<hash>/fingerprint` from 1.100.
///
/// A clean writes nothing into the checkout: `--frozen` where its root has a `Cargo.lock`, and
/// where it has none, `--offline` with the lockfile that clean wrote removed. A clean that cannot
/// start or exits non-zero is [`failed_clean`].
fn forget_units(
    cargo: &impl Fn() -> Command,
    units: &[PathUnit],
    plan: &CargoPlan,
) -> Result<(), String> {
    let in_the_install = |mut cmd: Command| {
        crate::cache::in_selected_toolchain(&mut cmd, plan.dir.as_deref());
        set_build_dir(&mut cmd, plan.build_dir.as_deref(), &plan.target_dir);
        cmd
    };
    let mut roots: Vec<Root<'_>> = Vec::new();
    for unit in units {
        let own = unit.dir.join("Cargo.toml");
        // Where the root cannot be found, the unit's own manifest under `--frozen`, which writes
        // nothing and fails loudly if it must resolve.
        let (manifest, lock) = match workspace_root(in_the_install(cargo()), &own) {
            Some(root) => {
                let lock = root.parent().map(|dir| dir.join("Cargo.lock"));
                (root, lock)
            },
            None => (own, None),
        };
        match roots.iter_mut().find(|r| r.manifest == manifest) {
            Some(root) => root.ids.push(&unit.id),
            None => {
                roots.push(Root {
                    manifest,
                    lock,
                    ids: vec![&unit.id],
                })
            },
        }
    }
    roots.sort_by(|a, b| a.manifest.cmp(&b.manifest));
    for root in &mut roots {
        root.ids.sort_unstable();
        root.ids.dedup();
        clean(in_the_install(cargo()), root, &plan.target_dir)?;
    }
    Ok(())
}

/// The path units of one workspace root, and the clean that forgets them.
struct Root<'a> {
    /// The root's manifest, which the clean is run against.
    manifest: PathBuf,
    /// Where the root's `Cargo.lock` belongs, none where cargo could not name the root.
    lock:     Option<PathBuf>,
    /// The `package_id`s of the units, each one `-p`.
    ids:      Vec<&'a str>,
}

/// Run `cmd` as `cargo clean --release` of `root`'s units into `target_dir`, leaving no lockfile
/// it wrote.
fn clean(mut cmd: Command, root: &Root<'_>, target_dir: &Path) -> Result<(), String> {
    let written = root.lock.as_ref().filter(|l| !l.is_file());
    cmd.args([
        "clean",
        "--release",
        if written.is_some() { "--offline" } else { "--frozen" },
        "--manifest-path",
    ])
    .arg(&root.manifest)
    .arg("--target-dir")
    .arg(target_dir);
    for id in &root.ids {
        cmd.args(["-p", id]);
    }
    let out = cmd.stdin(Stdio::null()).output();
    if let Some(lock) = written {
        let _ = std::fs::remove_file(lock);
    }
    match out {
        Ok(out) if out.status.success() => Ok(()),
        Ok(out) => {
            Err(failed_clean(
                &out.status.to_string(),
                &String::from_utf8_lossy(&out.stderr),
            ))
        },
        Err(e) => Err(failed_clean("it did not start", &e.to_string())),
    }
}

/// The root manifest of the workspace `manifest` belongs to, from `cargo locate-project
/// --workspace`, which resolves nothing and writes nothing. None where cargo cannot say.
fn workspace_root(mut cmd: Command, manifest: &Path) -> Option<PathBuf> {
    cmd.args(["locate-project", "--workspace", "--message-format", "plain", "--manifest-path"])
        .arg(manifest)
        .stdin(Stdio::null());
    let out = cmd.output().ok().filter(|o| o.status.success())?;
    Some(PathBuf::from(String::from_utf8_lossy(&out.stdout).trim()))
}

/// The refusal of an install whose clean failed, `status` how and `stderr` what it said.
fn failed_clean(status: &str, stderr: &str) -> String {
    format!(
        "cargo clean, run to forget the units another revision left before compiling this one, \
         failed ({status}): {}. The install is refused and its binary removed, since it may be \
         another revision's.",
        stderr.trim()
    )
}

/// The refusal of an install whose path units `stale` came back fresh after cargo was told to
/// forget them: this cargo kept another revision's compile in `build_dir`, whether the install
/// after the forgetting succeeded or failed.
fn stale_units(stale: &[String], build_dir: &Path) -> String {
    format!(
        "cargo kept another revision's compile of {} in {} after it was told to forget them, so \
         what it built is not this revision's, and any binary it installed was removed. Remove \
         those packages' \
         units from that build directory, or the directory, and run again.",
        stale.join(", "),
        build_dir.display()
    )
}

/// The environment variable a backend's build is handed the revision in, for the backend to
/// read with `option_env!` and print.
const REVISION_VAR: &str = "RENKI_REVISION";

/// The revision an attempt names: the value after `--rev`, `--tag`, `--branch` or `--version`.
/// None for an attempt that names none, a `--path` build among them.
pub(crate) fn named_revision(attempt: &[String]) -> Option<&str> {
    attempt
        .windows(2)
        .find(|pair| {
            matches!(
                pair[0].as_str(),
                "--rev" | "--tag" | "--branch" | "--version"
            )
        })
        .map(|pair| pair[1].as_str())
}

impl Cargo {
    /// `cargo install <attempt> --locked --root <into> --force`, per attempt, first success
    /// wins, answering whether a failure is a build that was refused or one that never started.
    /// [`Backend::materialise`] is this with the answer read as its message.
    pub(crate) fn build(plan: &CargoPlan, into: &Path) -> Result<(), BuildError> {
        Self::build_with(
            plan,
            into,
            || Command::new("cargo"),
            crate::nested::process_var,
        )
    }

    /// [`Cargo::build`] for a resolved pin, each attempt that names a revision handed `label`
    /// as `RENKI_REVISION` in place of what it names.
    pub(crate) fn build_labelled(
        plan: &CargoPlan,
        into: &Path,
        label: &str,
    ) -> Result<(), BuildError> {
        Self::build_as(
            plan,
            into,
            Some(label),
            || Command::new("cargo"),
            crate::nested::process_var,
        )
    }

    /// [`Cargo::build`] with `cargo` the command each attempt starts from, so a test can hand
    /// the install an environment of its own, and `var` the environment read for whether this
    /// run is a build script's, where no attempt starts.
    pub(crate) fn build_with(
        plan: &CargoPlan,
        into: &Path,
        cargo: impl Fn() -> Command,
        var: impl Fn(&str) -> Option<std::ffi::OsString>,
    ) -> Result<(), BuildError> {
        Self::build_as(plan, into, None, cargo, var)
    }

    /// The build, `label` what an attempt naming a revision is told it is, where the
    /// revision it names is not: `None` for a host's plan, whose attempt says it.
    pub(crate) fn build_as(
        plan: &CargoPlan,
        into: &Path,
        label: Option<&str>,
        cargo: impl Fn() -> Command,
        var: impl Fn(&str) -> Option<std::ffi::OsString>,
    ) -> Result<(), BuildError> {
        let root = plan.dir.as_deref().unwrap_or(into);
        crate::nested::refuse_inside_a_build_script(crate::nested::THE_SAME_COMMAND, root, var)?;
        cargo_is_on_path()?;
        let build_dir = plan.build_dir.as_deref().unwrap_or(&plan.target_dir);
        // Beside the engine's place and not in it: a run looks there before it takes any lock,
        // and what the first install makes may be another revision's until its units are read.
        let installing = into.join(INSTALLING);
        let made = installing.join("bin").join(&plan.bin);
        let install = |attempt: &[String]| -> Result<(bool, String), String> {
            let mut cmd = cargo();
            cmd.args(install_args(attempt, &installing, &plan.target_dir));
            crate::cache::in_selected_toolchain(&mut cmd, plan.dir.as_deref());
            set_build_dir(&mut cmd, plan.build_dir.as_deref(), &plan.target_dir);
            match named_revision(attempt) {
                Some(revision) => cmd.env(REVISION_VAR, label.unwrap_or(revision)),
                None => cmd.env_remove(REVISION_VAR),
            };
            cmd.stderr(Stdio::inherit());
            let out = cmd
                .output()
                .map_err(|e| format!("could not run cargo install: {e}"))?;
            Ok((
                out.status.success(),
                String::from_utf8_lossy(&out.stdout).into_owned(),
            ))
        };
        // Whether this build has forgotten its path units: after once, every path unit in the
        // build directory is this revision's, and a retry finding them fresh finds its own.
        let mut forgotten = false;
        let run = |attempt: &[String]| -> Result<Attempt, String> {
            let (mut ok, messages) = install(attempt)?;
            // An install from git that took a fresh path unit may have taken another
            // revision's, whether it then succeeded or failed to compile against it: forget
            // that install's path packages and compile them from this one. A unit that comes
            // back fresh again was not forgotten, and what was built is not this revision's.
            if !forgotten && attempt.iter().any(|a| a == "--git") {
                let units = path_units(&messages);
                if units.iter().any(|u| u.fresh) {
                    forgotten = true;
                    if let Err(failed) = forget_units(&cargo, &units, plan) {
                        let _ = std::fs::remove_file(&made);
                        return Err(failed);
                    }
                    let (again, messages) = install(attempt)?;
                    ok = again;
                    let mut stale: Vec<String> = path_units(&messages)
                        .into_iter()
                        .filter(|u| u.fresh)
                        .map(|u| u.name)
                        .collect();
                    if !stale.is_empty() {
                        stale.sort_unstable();
                        stale.dedup();
                        let _ = std::fs::remove_file(&made);
                        return Err(stale_units(&stale, build_dir));
                    }
                }
            }
            Ok(if !ok {
                Attempt::Failed
            } else if made.is_file() {
                Attempt::Built
            } else {
                Attempt::NoBinary
            })
        };
        install_with_retry(&plan.attempts, &plan.crate_name, run, || {
            std::thread::sleep(RETRY_PAUSE);
        })?;
        move_in(&installing, into, &plan.bin)?;
        drop_target(&plan.target_dir);
        Ok(())
    }
}

/// The directory inside an install root cargo installs into, until what it made is known to be
/// what was asked for.
pub(crate) const INSTALLING: &str = "installing";

/// Move what a checked install made in `installing` into its place in `into`: cargo's record of it
/// first and the binary `bin` last, each by a rename, so an engine is in place whole and with its
/// record or not at all.
fn move_in(installing: &Path, into: &Path, bin: &str) -> Result<(), String> {
    let moved = |from: &Path, to: &Path| {
        std::fs::rename(from, to)
            .map_err(|e| format!("could not move {} into place: {e}", from.display()))
    };
    for record in crate::install_record::RECORDS {
        let made = installing.join(record);
        if made.is_file() {
            moved(&made, &into.join(record))?;
        }
    }
    let place = into.join("bin");
    std::fs::create_dir_all(&place)
        .map_err(|e| format!("could not create {}: {e}", place.display()))?;
    moved(&installing.join("bin").join(bin), &place.join(bin))?;
    let _ = std::fs::remove_dir_all(installing);
    Ok(())
}

/// Give an install its build directory, always: `build_dir` where one was read for the
/// repository, and the install's own `target_dir` where none was.
///
/// Never left to cargo, because `cargo install` still reads `$CARGO_HOME`'s configuration and
/// an inherited `CARGO_BUILD_BUILD_DIR`, and a `{workspace-path-hash}` in either is expanded
/// against the installed package's checkout, a build directory per revision kept for good.
/// The target directory is removed with the install's other leavings once the binary is in.
pub(crate) fn set_build_dir(cmd: &mut Command, build_dir: Option<&Path>, target_dir: &Path) {
    cmd.env("CARGO_BUILD_BUILD_DIR", build_dir.unwrap_or(target_dir));
}

/// Remove an install's own target directory once the binary is in place.
///
/// Best-effort: a target that cannot be removed costs disk and not the run, and the next run
/// that finds the binary tries again.
pub(crate) fn drop_target(target_dir: &Path) {
    let _ = std::fs::remove_dir_all(target_dir);
}

impl Backend for Cargo {
    type Plan = CargoPlan;

    const NAME: &'static str = "cargo";

    /// `rustc -vV`, which carries the version, the commit hash, the host triple
    /// and the LLVM version.
    ///
    /// rustc is part of the compilation input, so a toolchain change re-keys and
    /// forces a coherent rebuild. A frozen binary paired with a moved toolchain
    /// is the failure this prevents.
    ///
    /// Read in the launcher's own directory, which is not where the build runs:
    /// the build runs in [`CargoPlan::dir`], where a `rust-toolchain.toml` can
    /// select another rustc. [`Backend::fingerprint`] takes no plan, and it is
    /// held as a function pointer by [`Registered`], so the directory cannot
    /// reach it without changing the contract every backend implements. The
    /// launcher's own key does not use this method; it reads rustc in the
    /// repository's root directly, the directory the build runs in, so the key
    /// and the build agree. A host that keys a [`Cargo`] build by this method
    /// gets the launcher's directory's toolchain and not the build's.
    fn fingerprint() -> String {
        crate::cache::rustc_fingerprint(None)
    }

    /// `cargo install <attempt> --locked --root <into> --force`, per attempt,
    /// first success wins.
    fn materialise(plan: &Self::Plan, into: &Path) -> Result<(), String> {
        Self::build(plan, into).map_err(BuildError::into_message)
    }

    /// `cargo install --root` takes cargo's own lock on the install root and
    /// moves the binary in itself, so a scratch and a rename would stack a
    /// second, weaker mechanism on a working one. The compiled state is in the
    /// plan's `build_dir` or `target_dir`, which the plan names and this backend
    /// does not move.
    fn places_itself() -> bool {
        true
    }
}
