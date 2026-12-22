//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! What the tests of more than one module install: a fixture crate with nothing to fetch, and
//! the walk that finds a `target` left behind.

use std::ffi::OsString;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use notko::Outcome;
use renki_config::Commit;

use crate::ask::SshSources;
use crate::lock::Locked;
use crate::manifest::Reference;
use crate::revision::Revision;

/// A command for `curl` whose `PATH`, and the `PATH` of nothing else, has a
/// `curl` of `body` first. The test process's own environment is not touched,
/// so no other test can reach the stand-in.
pub(crate) fn curl_standing_in(dir: &Path, body: &str) -> Command {
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let curl = bin.join("curl");
    // A call that sets the probe variable ends before the body, so the wait below runs nothing
    // of it.
    std::fs::write(
        &curl,
        format!("#!/bin/sh\nif [ -n \"$RENKI_STANDING_IN_PROBE\" ]; then exit 0; fi\n{body}\n"),
    )
    .unwrap();
    std::fs::set_permissions(&curl, std::fs::Permissions::from_mode(0o755)).unwrap();
    runs_once_started(&curl);
    let mut path = OsString::from(&bin);
    path.push(":");
    path.push(std::env::var_os("PATH").unwrap_or_default());
    let mut command = Command::new("curl");
    command.env("PATH", path);
    command
}

/// Wait until `script`, only just written, can be run.
///
/// Another test's child forked while the script was open for writing may still hold it, and the
/// file is then busy to run until that child has started: the script is run, with the probe
/// variable set so it ends at once, until it starts.
fn runs_once_started(script: &Path) {
    for _ in 0 .. 500 {
        let started = Command::new(script)
            .env("RENKI_STANDING_IN_PROBE", "1")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        match started {
            Err(e) if e.raw_os_error() == Some(26) => std::thread::sleep(Duration::from_millis(10)),
            _ => break,
        }
    }
}

/// A `git` a test hands to the launcher's questions of a remote in place of the one on the path.
///
/// A script of its own that writes each call's arguments, one line a call, to a log, then runs
/// `body`; where `body` does not end the call, the call goes to the real `git`. Only the calls that
/// are handed this source reach it, so no other test can.
pub(crate) struct GitStandingIn {
    script: PathBuf,
    log:    PathBuf,
}

impl GitStandingIn {
    /// A stand-in in `dir` that runs `body` before it hands a call on.
    pub(crate) fn new(dir: &Path, body: &str) -> GitStandingIn {
        let script = dir.join("git-standing-in");
        let log = dir.join("git-calls");
        std::fs::write(&log, "").unwrap();
        std::fs::write(
            &script,
            format!(
                "#!/bin/sh\nif [ -n \"$RENKI_STANDING_IN_PROBE\" ]; then exit 0; fi\nprintf '%s\\n' \
                 \"$*\" >> '{}'\n{body}\nexec git \"$@\"\n",
                log.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        runs_once_started(&script);
        GitStandingIn {
            script,
            log,
        }
    }

    /// The arguments of each call so far, one string a call.
    pub(crate) fn calls(&self) -> impl Iterator<Item = String> {
        std::fs::read_to_string(&self.log)
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect::<Vec<_>>()
            .into_iter()
    }
}

impl SshSources for GitStandingIn {
    fn ssh_command(&self) -> Option<OsString> {
        None
    }

    fn ssh(&self) -> Option<OsString> {
        None
    }

    fn core_ssh_command(&self, _deadline: Duration) -> Option<OsString> {
        None
    }

    fn git(&self) -> OsString {
        self.script.clone().into_os_string()
    }
}

/// The full commit `text` spells.
pub(crate) fn full(text: &str) -> Commit {
    match Commit::parse(text) {
        Outcome::Ok(commit) => commit,
        Outcome::Err(bad) => panic!("{bad}"),
    }
}

/// The lock of `reference` on `url` at `commit`, read as a rev as written is, so a test names a commit
/// by its text.
pub(crate) fn locked_at(
    reference: Reference,
    url: &str,
    commit: &str,
    tag: Option<String>,
    version: Option<String>,
) -> Locked {
    Locked::new(reference, url, Revision::as_written(commit), tag, version)
}

/// A crate called `engine` with one binary and nothing to fetch, outside any workspace, at
/// `<at>/engine-src`.
pub(crate) fn fixture_engine(at: &Path) -> PathBuf {
    let src = at.join("engine-src");
    std::fs::create_dir_all(src.join("src")).unwrap();
    std::fs::write(
        src.join("Cargo.toml"),
        "[package]\nname = \"engine\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .unwrap();
    std::fs::write(src.join("src/main.rs"), "fn main() {}\n").unwrap();
    std::fs::write(
        src.join("Cargo.lock"),
        "version = 4\n\n[[package]]\nname = \"engine\"\nversion = \"0.0.0\"\n",
    )
    .unwrap();
    src
}

/// Every directory called `target` at or under `root`.
pub(crate) fn targets_under(root: &Path) -> impl Iterator<Item = PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if entry.file_name() == "target" {
                    found.push(path.clone());
                }
                stack.push(path);
            }
        }
    }
    found.into_iter()
}

/// The variable that names the file a counted `rustc` writes a line in each time it is started.
const CALLS: &str = "RENKI_TEST_COUNT_THE_TOOLCHAIN";

/// Run the test `name` of this binary in a process of its own, where a `rustc` that only writes
/// down that it was started comes first on the path. The test reads the count by [`rustc_calls`].
pub(crate) fn run_counting_rustc(name: &str) {
    let dir = tempfile::tempdir().unwrap();
    let rustc = dir.path().join("rustc");
    std::fs::write(&rustc, format!("#!/bin/sh\necho started >> \"${CALLS}\"\n")).unwrap();
    std::fs::set_permissions(&rustc, std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = std::env::var_os("PATH").unwrap_or_default();
    let path = std::iter::once(dir.path().to_path_buf()).chain(std::env::split_paths(&path));
    let out = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture", "--test-threads=1"])
        .env("PATH", std::env::join_paths(path).unwrap())
        .env(CALLS, dir.path().join("calls"))
        .output()
        .unwrap();
    let said =
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{said}");
    assert!(said.contains("1 passed"), "the test did not run: {said}");
}

/// How often `rustc` was started so far, where [`run_counting_rustc`] runs the test asking; none
/// where the test is run as any other is.
pub(crate) fn rustc_calls() -> Option<impl Fn() -> usize> {
    let calls = std::env::var_os(CALLS)?;
    Some(move || std::fs::read_to_string(&calls).map_or(0, |text| text.lines().count()))
}
