//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The end of a run with the `exec` and the build handed in: a built file that cannot be run
//! here is removed and the commit built from source, and every other failure leaves it.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;

use super::*;
use crate::manifest::Reference;
use crate::retry::BuildError;

const T: Tool = Tool {
    short: "widget",
    config_file: "widget.toml",
    pin_keys: crate::pin_keys!("widget"),
    engine_crate: "engine",
    cache_namespace: "widget",
    default_url: "u",
    launcher_crate: "widget",
    ..Tool::CONVENTIONS
};

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
const KEY: &str = "89abcdef0123456789abcdef0123456789abcdef0123456789abcdef01234567";

/// A run ready to hand over: a built file kept under `KEY`, in a cache of its own.
struct Fixture {
    dir:        tempfile::TempDir,
    pin:        Pin,
    envs:       Vec<(String, OsString)>,
    calls:      RefCell<Vec<(PathBuf, Told)>>,
    built:      Cell<usize>,
    /// The key the registry held for the repository at each start.
    registered: RefCell<Vec<Option<String>>>,
    /// Every line the run said, as it was written.
    said:       RefCell<Vec<u8>>,
}

impl Fixture {
    fn new() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("cache/builds").join(KEY).join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join("engine"), "kept").unwrap();
        // The registry drops a repository whose root is not there.
        std::fs::create_dir_all(dir.path().join("repo")).unwrap();
        Fixture {
            dir,
            pin: Pin {
                url:       "u".into(),
                reference: Reference::Rev(COMMIT.into()),
            },
            envs: Vec::new(),
            calls: RefCell::new(Vec::new()),
            built: Cell::new(0),
            registered: RefCell::new(Vec::new()),
            said: RefCell::new(Vec::new()),
        }
    }

    /// Every line the run said, as it was written.
    fn said(&self) -> String {
        String::from_utf8(self.said.borrow().clone()).unwrap()
    }

    /// The registry as the run has left it so far.
    fn registry(&self) -> crate::registry::Registry {
        crate::registry::Registry::load(&crate::registry::registry_path(
            &self.dir.path().join("state"),
        ))
    }

    fn cache(&self) -> PathBuf {
        self.dir.path().join("cache")
    }

    fn kept(&self) -> PathBuf {
        self.cache().join("builds").join(KEY)
    }

    fn built(&self, from: EngineFrom) -> Built {
        let resolved = Resolved::without_network(&T, &self.pin, None).unwrap();
        Built {
            resolved,
            toolchain: String::new(),
            key: KEY.into(),
            bin: self.kept().join("bin/engine"),
            from,
        }
    }

    /// The run, each `exec` failing with the next of `errnos` and every build answering a file.
    fn run(&self, from: EngineFrom, errnos: &[i32]) -> Result<(), String> {
        let (cache, state, root) = (
            self.cache(),
            self.dir.path().join("state"),
            self.dir.path().join("repo"),
        );
        let h = Handover {
            tool:       &T,
            cache_root: &cache,
            state_root: &state,
            root:       &root,
            workdir:    &root,
            pin:        &self.pin,
            source:     PinSource::Config,
            untracked:  false,
            wanted:     1,
            args:       &[],
            envs:       &self.envs,
            say:        &self.said,
        };
        let calls = &self.calls;
        run_with(
            &h,
            self.built(from),
            |bin, _, told| {
                calls.borrow_mut().push((bin.to_path_buf(), told.clone()));
                let held = self.registry().consumers.first().map(|c| c.key.clone());
                self.registered.borrow_mut().push(held);
                let nth = calls.borrow().len() - 1;
                // A start past those listed fails with an error that is not the file's, so a
                // run that starts again answers by the assertions of the test and not by a panic.
                std::io::Error::from_raw_os_error(errnos.get(nth).copied().unwrap_or(13))
            },
            |_, cache_root: &Path, key: &str, _, _| {
                self.built.set(self.built.get() + 1);
                let bin = cache_root.join("builds").join(key).join("bin/engine");
                std::fs::create_dir_all(bin.parent().unwrap()).unwrap();
                std::fs::write(&bin, "source").unwrap();
                Ok::<PathBuf, BuildError>(bin)
            },
        )
    }

    fn froms(&self) -> Vec<EngineFrom> {
        self.calls.borrow().iter().map(|(_, t)| t.from).collect()
    }
}

// Fails if a built file whose start fails with ENOEXEC is kept, run again, or not replaced by a
// build of the commit from source, which is run: the file is removed under its key, the commit is
// built once, and the engine is started twice, the second time told it came from source.
#[test]
fn a_built_file_that_is_no_format_this_machine_runs_is_removed_and_the_commit_run_from_source() {
    let f = Fixture::new();
    let err = f.run(EngineFrom::Built, &[8, 13]).unwrap_err();
    assert!(err.starts_with("failed to exec "), "{err}");
    assert!(!f.kept().exists(), "the file was kept");
    assert_eq!(f.built.get(), 1);
    assert_eq!(f.froms(), [EngineFrom::Built, EngineFrom::Source]);
    let calls = f.calls.borrow();
    assert_eq!(calls[0].0, f.kept().join("bin/engine"));
    assert_ne!(calls[1].0, calls[0].0, "the same engine was run again");
    assert_eq!(
        calls[0]
            .1
            .commit
            .as_ref()
            .map(crate::revision::Revision::as_str),
        Some(COMMIT)
    );
    assert_eq!(
        calls[1]
            .1
            .commit
            .as_ref()
            .map(crate::revision::Revision::as_str),
        Some(COMMIT)
    );
}

// Fails if the line of a removed file is not said, is said after the registry's line of the source
// build that replaced it, or words the error other than the one the start returned.
#[test]
fn a_file_removed_for_a_failed_start_says_so_before_it_builds_from_source() {
    let f = Fixture::new();
    f.run(EngineFrom::Built, &[8, 13]).unwrap_err();
    let err = std::io::Error::from_raw_os_error(8);
    assert_eq!(
        f.said(),
        format!(
            "widget: the built engine for {TARGET} at {COMMIT} could not be run here ({err}); \
             removed, and building {COMMIT} from source\nwidget: removed 1 superseded engine build(s)\n"
        )
    );
}

// Fails if the registry is not told of the source build before it is started, in place of the
// file's: the repository's row names the file's key at the first start and the source build's at
// the second, and the rows of builds name the source build's alone once the run is over.
#[test]
fn the_registry_names_the_source_build_in_place_of_a_file_removed_for_a_failed_start() {
    let f = Fixture::new();
    f.run(EngineFrom::Built, &[8, 13]).unwrap_err();
    let calls = f.calls.borrow();
    let source_key = calls[1]
        .0
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .file_name()
        .unwrap();
    let source_key = source_key.to_string_lossy().into_owned();
    assert_ne!(source_key, KEY);
    assert_eq!(*f.registered.borrow(), [
        Some(KEY.to_string()),
        Some(source_key.clone())
    ]);
    let builds: Vec<String> = f.registry().builds.iter().map(|b| b.key.clone()).collect();
    assert_eq!(builds, [source_key]);
}

// Fails if the registry keeps naming a built file a collection pass took, once its commit is built
// from source: the row names the source build's key at the one start.
#[test]
fn the_registry_names_the_source_build_in_place_of_a_file_that_is_gone() {
    let f = Fixture::new();
    std::fs::remove_dir_all(f.kept()).unwrap();
    f.run(EngineFrom::Built, &[13]).unwrap_err();
    let calls = f.calls.borrow();
    let source_key = calls[0]
        .0
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .file_name()
        .unwrap();
    let source_key = source_key.to_string_lossy().into_owned();
    assert_ne!(source_key, KEY);
    assert_eq!(*f.registered.borrow(), [Some(source_key.clone())]);
    let builds: Vec<String> = f.registry().builds.iter().map(|b| b.key.clone()).collect();
    assert_eq!(builds, [source_key]);
}

// Fails if an error of the machine or the moment removes the file: each is refused as a failed
// exec is, and the file stays, with nothing built. The mutation that treats every error as the
// file's fails the assertion on the file kept, on the builds and on the starts, never a panic.
#[test]
fn an_error_that_is_not_the_files_leaves_it_and_builds_nothing() {
    for errno in [7, 12, 26, 13, 1] {
        let f = Fixture::new();
        let err = f.run(EngineFrom::Built, &[errno]).unwrap_err();
        assert!(err.starts_with("failed to exec "), "{errno}: {err}");
        assert!(f.kept().join("bin/engine").is_file(), "{errno}");
        assert_eq!((f.built.get(), f.calls.borrow().len()), (0, 1), "{errno}");
    }
}

// Fails if a missing loader or interpreter, ENOENT while the file is in place, does not remove
// the file.
#[test]
fn a_missing_interpreter_removes_the_file_while_it_is_in_place() {
    let f = Fixture::new();
    f.run(EngineFrom::Built, &[2, 13]).unwrap_err();
    assert!(!f.kept().exists());
    assert_eq!(f.built.get(), 1);
}

/// The error the kernel gives a real start of `bin`, for a file whose loader is missing. The
/// child never starts, and one that does is ended and called out. A file of no executable format
/// is not tried: on a glibc target the standard library's start hands such a file to `/bin/sh`.
fn started(bin: &Path) -> std::io::Error {
    match std::process::Command::new(bin).spawn() {
        Err(e) => e,
        Ok(mut child) => {
            let _ = child.kill();
            let _ = child.wait();
            std::io::Error::other("the file started")
        },
    }
}

/// The run, each `exec` really started against the file it is handed.
fn run_started(f: &Fixture, body: &[u8]) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt as _;
    let engine = f.kept().join("bin/engine");
    std::fs::write(&engine, body).unwrap();
    std::fs::set_permissions(&engine, std::fs::Permissions::from_mode(0o755)).unwrap();
    let (cache, state, root) = (
        f.cache(),
        f.dir.path().join("state"),
        f.dir.path().join("repo"),
    );
    let h = Handover {
        tool:       &T,
        cache_root: &cache,
        state_root: &state,
        root:       &root,
        workdir:    &root,
        pin:        &f.pin,
        source:     PinSource::Config,
        untracked:  false,
        wanted:     1,
        args:       &[],
        envs:       &[],
        say:        &f.said,
    };
    run_with(
        &h,
        f.built(EngineFrom::Built),
        |bin, _, _| started(bin),
        |_, cache_root: &Path, key: &str, _, _| {
            f.built.set(f.built.get() + 1);
            let bin = cache_root.join("builds").join(key).join("bin/engine");
            std::fs::create_dir_all(bin.parent().unwrap()).unwrap();
            std::fs::write(&bin, "source").unwrap();
            Ok::<PathBuf, BuildError>(bin)
        },
    )
}

// Fails if a script naming an interpreter that is not there, started for real, is kept.
#[test]
fn a_script_naming_a_missing_interpreter_is_removed_by_the_kernels_own_error() {
    let f = Fixture::new();
    run_started(&f, b"#!/no/such/interpreter\n").unwrap_err();
    assert!(!f.kept().join("bin/engine").exists(), "the script was kept");
    assert_eq!(f.built.get(), 1);
}

// Fails if the eviction reaches an engine that was built from source: only a built file is
// removed for a start that failed with the file's errors.
#[test]
fn an_engine_built_from_source_is_never_removed_for_a_failed_start() {
    let f = Fixture::new();
    let err = f.run(EngineFrom::Source, &[8]).unwrap_err();
    assert!(err.starts_with("failed to exec "), "{err}");
    assert!(f.kept().join("bin/engine").is_file());
    assert_eq!((f.built.get(), f.calls.borrow().len()), (0, 1));
}

// Fails if a built file a collection pass took is fetched again, or run from nothing: the
// commit is built from source and that is started, told it came from source.
#[test]
fn a_built_file_that_is_gone_falls_to_a_source_build() {
    let f = Fixture::new();
    std::fs::remove_dir_all(f.kept()).unwrap();
    f.run(EngineFrom::Built, &[13]).unwrap_err();
    assert_eq!(f.built.get(), 1);
    assert_eq!(f.froms(), [EngineFrom::Source]);
}

#[cfg(all(
    target_os = "linux",
    not(any(
        target_arch = "mips",
        target_arch = "mips64",
        target_arch = "sparc",
        target_arch = "sparc64"
    ))
))]
// Fails if ELIBBAD, a bad loader, does not remove a file that is in place on a target that has it.
#[test]
fn a_bad_loader_removes_the_file_on_linux() {
    let f = Fixture::new();
    f.run(EngineFrom::Built, &[80, 13]).unwrap_err();
    assert!(!f.kept().exists());
    assert_eq!(f.built.get(), 1);
}

/// A run on an engine standing in, whose `exec` fails with `errno`, and what it was told.
fn standing_in(f: &Fixture, from: EngineFrom, errno: i32) -> (Result<Gone, String>, Option<Told>) {
    let (cache, state, root) = (
        f.cache(),
        f.dir.path().join("state"),
        f.dir.path().join("repo"),
    );
    let now = Pin {
        url:       "u".into(),
        reference: Reference::Branch("dev".into()),
    };
    let h = Handover {
        tool:       &T,
        cache_root: &cache,
        state_root: &state,
        root:       &root,
        workdir:    &root,
        pin:        &now,
        source:     PinSource::Config,
        untracked:  false,
        wanted:     1,
        args:       &[],
        envs:       &[],
        say:        &f.said,
    };
    let mut told = None;
    let answer = run_standing_in_with(&h, StandIn(f.built(from)), |_, _, t| {
        told = Some(t.clone());
        std::io::Error::from_raw_os_error(errno)
    });
    (answer, told)
}

// Fails if an engine standing in is told the pin's commit in place of its own, is recorded as had for
// the pin it stands in for, or if a failure of the machine's is taken for the engine being gone.
#[test]
fn an_engine_standing_in_is_told_and_recorded_as_what_it_is() {
    let f = Fixture::new();
    let (answer, told) = standing_in(&f, EngineFrom::Source, 13);
    assert!(answer.unwrap_err().starts_with("failed to exec "));
    let told = told.expect("it was started");
    assert_eq!(told.commit.as_ref().map(|c| c.as_str()), Some(COMMIT));
    let row = f.registry().consumers.remove(0);
    assert_eq!(
        (row.pin_form.as_str(), row.pin_value.as_str()),
        ("rev", COMMIT)
    );
    assert_eq!((row.key.as_str(), row.commit.as_str()), (KEY, COMMIT));
}

// Fails if a run is refused where the engine standing in was collected, or is a built file this
// machine does not run, in place of having the pin's own.
#[test]
fn an_engine_standing_in_that_cannot_be_started_is_gone() {
    let f = Fixture::new();
    let (answer, _) = standing_in(&f, EngineFrom::Built, 8);
    assert_eq!(answer, Ok(Gone));
    assert!(!f.kept().exists(), "a file this machine does not run goes");
    let (answer, told) = standing_in(&f, EngineFrom::Source, 2);
    assert_eq!((answer, told), (Ok(Gone), None), "it is not there to start");
}
