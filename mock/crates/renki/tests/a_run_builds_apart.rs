//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A real launcher, the crate's example, over a repository, a remote, a home
//! and a cache of its own: what a run prints while the pin's engine is built
//! apart, and what that build holds, leaves and hands on.
//!
//! The engine prints one word and has nothing to fetch, and its build script
//! waits for a file where a test holds the build, for a minute at the most. Each
//! test waits for the build it started and ends it where it is still there.

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// How long a test waits for anything before it fails.
const PATIENCE: Duration = Duration::from_secs(60);

/// The example launcher, built once.
fn launcher() -> &'static Path {
    static BUILT: OnceLock<PathBuf> = OnceLock::new();
    BUILT.get_or_init(|| {
        let out = Command::new(env!("CARGO"))
            .args(["build", "--quiet", "--example", "widget", "--manifest-path"])
            .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"))
            .output()
            .expect("cargo did not run");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        // This test is `<target>/<profile>/deps/<name>`, and the example is beside `deps`.
        let test = std::env::current_exe().expect("this test's own file");
        let profile = test.ancestors().nth(2).expect("a profile's directory");
        profile.join("examples/widget")
    })
}

/// A repository `repo` pinning the branch `dev` of `remote`, with everything a launcher reads of the
/// person in the same scratch.
struct World {
    dir: tempfile::TempDir,
    /// The commit of each engine, in the order they were made.
    at:  Vec<String>,
}

impl World {
    /// The world with one engine, `one`, that a first run has built and locked.
    fn new() -> World {
        let dir = tempfile::tempdir().unwrap();
        let mut world = World {
            dir,
            at: Vec::new(),
        };
        for made in ["repo/.cargo", "remote/src", "home"] {
            std::fs::create_dir_all(world.path(made)).unwrap();
        }
        world.git("remote", &["init", "-q", "-b", "dev"]);
        world.engine("one", "");
        world.git("repo", &["init", "-q"]);
        world.write(
            "repo/.cargo/config.toml",
            "[build]\nbuild-dir = \"target\"\n",
        );
        world.write(
            "repo/widget.toml",
            &format!(
                "widget_branch = \"dev\"\nwidget_git = \"file://{}\"\n",
                world.path("remote").display()
            ),
        );
        assert_eq!(world.run(&[]).0, "one");
        world
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.path(name), text).unwrap();
    }

    fn git(&self, at: &str, args: &[&str]) -> String {
        let out = self
            .command("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(args)
            .current_dir(self.path(at))
            .output()
            .expect("git did not run");
        assert!(out.status.success(), "git {args:?}: {out:?}");
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    }

    /// One more commit of the engine, printing `word`, with `more` after its `main`.
    fn engine(&mut self, word: &str, more: &str) {
        self.write(
            "remote/Cargo.toml",
            "[package]\nname = \"widget-engine\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n[workspace]\n",
        );
        self.write(
            "remote/Cargo.lock",
            "version = 4\n\n[[package]]\nname = \"widget-engine\"\nversion = \"0.0.0\"\n",
        );
        self.write(
            "remote/src/main.rs",
            &format!("fn main() {{ println!(\"{word}\"); }}\n{more}\n"),
        );
        self.write(
            "remote/build.rs",
            "fn main() {\n    println!(\"cargo:rerun-if-changed=build.rs\");\n    let held = std::path::Path::new(env!(\"CARGO_HOME\")).join(\"held\");\n    \
             for _ in 0..600 {\n        if !held.exists() { return; }\n        \
             std::thread::sleep(std::time::Duration::from_millis(100));\n    }\n}\n",
        );
        self.git("remote", &["add", "."]);
        self.git("remote", &["commit", "-qm", word]);
        self.at.push(self.git("remote", &["rev-parse", "HEAD"]));
    }

    /// The lock moved to the last engine, as a pull moves it.
    fn pull(&self) {
        let lock = std::fs::read_to_string(self.path("repo/widget.lock")).unwrap();
        let moved = lock.replace(&self.at[self.at.len() - 2], self.at.last().unwrap());
        assert_ne!(lock, moved);
        self.write("repo/widget.lock", &moved);
    }

    /// Date every unit in the build directory after whatever is checked out next, so cargo takes
    /// the units of the engine before for the next one's.
    fn date_the_units_ahead(&self) {
        let ahead = std::time::SystemTime::now() + Duration::from_secs(3600);
        let mut left = vec![self.path("repo/target")];
        while let Some(at) = left.pop() {
            if at.is_dir() {
                left.extend(
                    std::fs::read_dir(&at)
                        .unwrap()
                        .map(|entry| entry.unwrap().path()),
                );
            } else {
                let file = std::fs::File::options().append(true).open(&at).unwrap();
                file.set_modified(ahead).unwrap();
            }
        }
    }

    /// Hold every build of an engine at its build script.
    fn hold(&self) {
        self.write("home/held", "");
    }

    fn release(&self) {
        std::fs::remove_file(self.path("home/held")).unwrap();
    }

    /// `program` with this world's directories and nothing of the machine's cargo or launcher.
    fn command(&self, program: impl AsRef<std::ffi::OsStr>) -> Command {
        let mut cmd = Command::new(program);
        for (var, _) in std::env::vars_os() {
            let name = var.to_string_lossy();
            if name.starts_with("CARGO") || name.starts_with("WIDGET_") {
                cmd.env_remove(&var);
            }
        }
        cmd.env("CARGO_HOME", self.path("home"))
            .env("WIDGET_CACHE", self.path("cache"))
            .env("WIDGET_STATE", self.path("state"))
            .env("WIDGET_CONFIG", self.path("config"))
            .env("WIDGET_NO_SELF_UPDATE", "1");
        cmd
    }

    fn widget(&self, args: &[&str]) -> Command {
        let mut cmd = self.command(launcher());
        cmd.args(args).current_dir(self.path("repo"));
        cmd
    }

    /// What a run printed and what it said.
    fn run(&self, args: &[&str]) -> (String, String) {
        let Output {
            status,
            stdout,
            stderr,
        } = self.widget(args).stdin(Stdio::null()).output().unwrap();
        let said = String::from_utf8(stderr).unwrap();
        assert!(status.success(), "{said}");
        (String::from_utf8(stdout).unwrap().trim().to_owned(), said)
    }

    /// The processes started with this world's cache.
    fn running(&self) -> Vec<u32> {
        let cache = format!("WIDGET_CACHE={}", self.path("cache").display()).into_bytes();
        std::fs::read_dir("/proc")
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| entry.file_name().to_str()?.parse().ok())
            .filter(|pid| {
                std::fs::read(format!("/proc/{pid}/environ"))
                    .is_ok_and(|env| env.split(|b| *b == 0).any(|var| var == cache))
            })
            .collect()
    }

    /// How many of them run a program whose path holds `program`.
    fn running_as(&self, program: &str) -> usize {
        self.running()
            .iter()
            .filter(|pid| {
                std::fs::read(format!("/proc/{pid}/cmdline")).is_ok_and(|line| {
                    let path = line.split(|b| *b == 0).next().unwrap_or_default();
                    String::from_utf8_lossy(path).contains(program)
                })
            })
            .count()
    }

    /// Wait until `done`, and fail where it does not come.
    fn until(&self, what: &str, done: impl Fn() -> bool) {
        let started = Instant::now();
        while !done() {
            assert!(started.elapsed() < PATIENCE, "{what} did not come");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Wait until no build is under way.
    fn settle(&self) {
        self.until("the end of the build", || self.running().is_empty());
    }

    fn kill(&self) {
        for pid in self.running() {
            let _ = Command::new("kill").args(["-9", &pid.to_string()]).status();
        }
        self.settle();
    }
}

impl Drop for World {
    /// A test that failed leaves no build behind.
    fn drop(&mut self) {
        for pid in self.running() {
            let _ = Command::new("kill").args(["-9", &pid.to_string()]).status();
        }
    }
}

// Fails if a run waits for the build, runs the pin's engine before it is there or never after, starts
// a second build of it, or writes the lock.
#[cfg(target_os = "linux")]
#[test]
fn a_run_goes_on_with_the_engine_before_until_the_pins_is_built() {
    let mut w = World::new();
    w.engine("two", "");
    w.pull();
    let lock = std::fs::read_to_string(w.path("repo/widget.lock")).unwrap();
    w.hold();
    let (printed, said) = w.run(&[]);
    assert_eq!(printed, "one");
    let line = format!(
        "is at {}, which is being built; running the engine at",
        w.at[1]
    );
    assert!(said.contains(&line), "{said}");
    w.until("the build", || !w.running().is_empty());
    assert_eq!(w.run(&[]).0, "one");
    let launcher = launcher().to_str().unwrap();
    w.until("the launcher that starts it to end", || {
        w.running_as(launcher) == 1
    });
    w.release();
    w.settle();
    assert_eq!(w.run(&[]).0, "two");
    let after = std::fs::read_to_string(w.path("repo/widget.lock")).unwrap();
    assert_eq!(after, lock);
}

// Fails if the build stays in the run's process group, where a key pressed in the terminal ends it, is
// left a child of the engine, or keeps a pipe the run was given.
#[cfg(target_os = "linux")]
#[test]
fn the_build_holds_nothing_of_the_run() {
    let mut w = World::new();
    w.engine("two", "");
    w.pull();
    w.hold();
    // Descriptor 3 is a pipe this test reads, as a shell's `3>&1` makes one.
    let mut run = w
        .command("sh")
        .args(["-c", "exec 3>&1 >/dev/null; exec \"$0\""])
        .arg(launcher())
        .current_dir(w.path("repo"))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut rest = String::new();
    run.stdout
        .take()
        .unwrap()
        .read_to_string(&mut rest)
        .unwrap();
    assert!(run.wait().unwrap().success());
    w.until("the build", || !w.running().is_empty());
    let us = std::process::id();
    for pid in w.running() {
        // `<pid> (<name>) <state> <parent> <group> <session> <terminal>`
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
        let Some((_, fields)) = stat.rsplit_once(") ") else {
            continue;
        };
        let fields: Vec<i64> = fields
            .split(' ')
            .skip(1)
            .take(4)
            .map(|f| f.parse().unwrap())
            .collect();
        let ours = std::fs::read_to_string(format!("/proc/{us}/stat")).unwrap();
        let ours = ours.rsplit_once(") ").unwrap().1.split(' ').nth(3).unwrap();
        assert_ne!(
            fields[2].to_string(),
            ours,
            "in the run's own session: {stat}"
        );
        assert_eq!(fields[3], 0, "on a terminal: {stat}");
    }
    w.release();
    w.settle();
}

// Fails if a build that was killed leaves something a run takes for the engine, says it failed, or
// holds the next one up.
#[cfg(target_os = "linux")]
#[test]
fn a_killed_build_is_started_again_and_leaves_no_engine() {
    let mut w = World::new();
    w.engine("two", "");
    w.pull();
    w.date_the_units_ahead();
    w.hold();
    assert_eq!(w.run(&[]).0, "one");
    // The first install takes the units of `one` as they are, its binary with them. Only the one
    // after the units are forgotten runs the script, which is where it is held.
    w.until("the second install", || {
        w.running_as("build-script-build") == 1
    });
    w.kill();
    let (printed, said) = w.run(&[]);
    assert_eq!(printed, "one");
    assert!(said.contains("which is being built"), "{said}");
    w.release();
    w.settle();
    assert_eq!(w.run(&[]).0, "two");
}

// Fails if a commit that does not build refuses the run, is built again by the next, or leaves its log
// empty, or if `pin build` answers with the engine before.
#[cfg(target_os = "linux")]
#[test]
fn a_commit_that_does_not_build_leaves_the_engine_before_running() {
    let mut w = World::new();
    w.engine("two", "compile_error!(\"broken on purpose\");");
    w.pull();
    assert_eq!(w.run(&[]).0, "one");
    w.settle();
    let (printed, said) = w.run(&[]);
    assert_eq!(printed, "one");
    assert!(said.contains("which did not build ("), "{said}");
    assert!(w.running().is_empty(), "it was started again");
    let log = said.split_once("did not build (").unwrap().1;
    let log = std::fs::read_to_string(log.split_once(" says why").unwrap().0).unwrap();
    assert!(log.contains("broken on purpose"), "{log}");
    let waited = w.widget(&["pin", "build"]).output().unwrap();
    assert!(!waited.status.success());
}

// Fails if `pin build` returns before the engine is there, runs it, or leaves the next run on another.
#[test]
fn the_verb_that_waits_has_the_pins_engine() {
    let mut w = World::new();
    w.engine("two", "");
    w.pull();
    let (printed, said) = w.run(&["pin", "build"]);
    assert_eq!(printed, "");
    assert!(said.contains("the pin branch dev has its engine"), "{said}");
    assert_eq!(w.run(&[]).0, "two");
}

// Fails if a fresh worktree waits for a build of its own, or its engine compiles into a directory
// inside it.
#[cfg(target_os = "linux")]
#[test]
fn a_fresh_worktree_runs_at_once_and_builds_in_the_main_checkout() {
    let mut w = World::new();
    w.git("repo", &["add", "widget.toml", ".cargo"]);
    w.git("repo", &["commit", "-qm", "pinned"]);
    w.git("repo", &["worktree", "add", "-q", "../tree"]);
    w.engine("two", "");
    let run = || {
        let out = w.widget(&[]).current_dir(w.path("tree")).output().unwrap();
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    };
    assert_eq!(run(), "one");
    w.settle();
    assert!(
        !w.path("tree/widget.lock").exists(),
        "locked before it was had"
    );
    assert_eq!(run(), "two");
    assert!(w.path("tree/widget.lock").is_file());
    assert!(!w.path("tree/target").exists());
}
