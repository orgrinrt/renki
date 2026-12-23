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
            // It stays while a test has it stay, for a minute at the most.
            &format!(
                "fn main() {{\n    println!(\"{word}\");\n    let stay = std::env::var(\"CARGO_HOME\").unwrap() + \"/stay\";\n    \
                 for _ in 0..600 {{\n        if !std::path::Path::new(&stay).exists() {{ return; }}\n        \
                 std::thread::sleep(std::time::Duration::from_millis(100));\n    }}\n}}\n{more}\n"
            ),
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

    /// Whether the process `pid` runs a program whose path holds `program`.
    fn runs(&self, pid: u32, program: &str) -> bool {
        std::fs::read(format!("/proc/{pid}/cmdline")).is_ok_and(|line| {
            let path = line.split(|b| *b == 0).next().unwrap_or_default();
            String::from_utf8_lossy(path).contains(program)
        })
    }

    /// How many of them run a program whose path holds `program`.
    fn running_as(&self, program: &str) -> usize {
        self.running()
            .iter()
            .filter(|pid| self.runs(**pid, program))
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

/// Parent, group, session and terminal of the process `pid`, none where it is gone.
#[cfg(target_os = "linux")]
fn stat(pid: u32) -> Option<[i64; 4]> {
    // `<pid> (<name>) <state> <parent> <group> <session> <terminal>`
    let text = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let mut fields = text.rsplit_once(") ")?.1.split(' ').skip(1);
    let mut next = || fields.next()?.parse().ok();
    Some([next()?, next()?, next()?, next()?])
}

// Fails if the build stays in the run's session, where a key pressed in the terminal ends it, is left a
// child of the engine the run became, or keeps a pipe the run was given.
#[cfg(target_os = "linux")]
#[test]
fn the_build_holds_nothing_of_the_run() {
    let mut w = World::new();
    w.engine("two", "");
    w.pull();
    w.hold();
    w.write("home/stay", "");
    // Descriptor 3 is a pipe this test reads, as a shell's `3>&1` makes one.
    let mut run = w
        .command("sh")
        .args(["-c", "exec 3>&1 >/dev/null; exec \"$0\""])
        .arg(launcher())
        .current_dir(w.path("repo"))
        .env("MAKEFLAGS", "-j --jobserver-auth=8,9")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    // The run is the engine by now, and the build of the next is under way beside it.
    w.until("the build", || w.running_as("build-script-build") == 1);
    w.until("the engine", || {
        std::fs::read_link(format!("/proc/{}/exe", run.id()))
            .is_ok_and(|exe| exe.ends_with("bin/widget-engine"))
    });
    let [_, _, ours, _] = stat(std::process::id()).unwrap();
    let beside: Vec<u32> = w
        .running()
        .into_iter()
        .filter(|pid| *pid != run.id())
        .collect();
    assert!(!beside.is_empty());
    let launcher = launcher().to_str().unwrap();
    for pid in beside.iter().filter(|pid| w.runs(**pid, launcher)) {
        let given = std::fs::read(format!("/proc/{pid}/environ")).unwrap_or_default();
        let given = String::from_utf8_lossy(&given);
        assert!(
            !given.contains("jobserver-auth"),
            "the jobs of a cargo that may be gone"
        );
    }
    for [parent, _, session, terminal] in beside.into_iter().filter_map(stat) {
        assert_ne!(parent, i64::from(run.id()), "a child of the engine");
        assert_ne!(session, ours, "in the run's own session");
        assert_eq!(terminal, 0, "on a terminal");
    }
    std::fs::remove_file(w.path("home/stay")).unwrap();
    let mut rest = String::new();
    run.stdout
        .take()
        .unwrap()
        .read_to_string(&mut rest)
        .unwrap();
    assert!(run.wait().unwrap().success());
    assert!(!w.running().is_empty(), "the pipe was held to the end");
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
// inside it, or is taken away by a run of another checkout before it is run.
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
        let said = String::from_utf8(out.stderr).unwrap();
        let printed = String::from_utf8(out.stdout).unwrap();
        (printed.trim().to_owned(), said.contains("being built"))
    };
    assert_eq!(run(), ("one".to_owned(), true));
    w.settle();
    assert!(
        !w.path("tree/widget.lock").exists(),
        "locked before it was had"
    );
    // A run of the main checkout, whose lock is at `one`, takes away what no checkout has.
    assert_eq!(w.run(&[]).0, "one");
    assert_eq!(run(), ("two".to_owned(), false));
    assert!(w.path("tree/widget.lock").is_file());
    assert!(!w.path("tree/target").exists());
}

// Fails if a machine's override that follows a branch waits for the build of a head that moved, or
// never comes to run it.
#[cfg(target_os = "linux")]
#[test]
fn an_override_that_follows_a_branch_goes_on_with_the_head_before() {
    let mut w = World::new();
    w.write("repo/widget.local.toml", "widget_branch = \"dev\"\n");
    assert_eq!(w.run(&[]).0, "one");
    w.engine("two", "");
    w.hold();
    let (printed, said) = w.run(&[]);
    assert_eq!(printed, "one");
    assert!(said.contains("which is being built"), "{said}");
    w.release();
    w.settle();
    assert_eq!(w.run(&[]).0, "two");
}

// Fails if each head of a branch that moves while one is built is built too, or if the last is not, or
// if a checkout has more than one build at a time.
#[cfg(target_os = "linux")]
#[test]
fn a_branch_that_moves_while_it_is_built_is_built_at_its_last_head() {
    let mut w = World::new();
    w.hold();
    let launcher = launcher().to_str().unwrap();
    for (word, more) in [
        ("two", ""),
        ("three", "compile_error!(\"nobody asks for it any more\");"),
        ("four", ""),
    ] {
        w.engine(word, more);
        w.pull();
        assert_eq!(w.run(&[]).0, "one");
        w.until("one build", || w.running_as(launcher) == 1);
    }
    w.release();
    w.settle();
    let (printed, said) = w.run(&[]);
    assert_eq!(printed, "four");
    assert!(!said.contains("building"), "{said}");
    let failed = std::fs::read_dir(w.path("cache/apart/failed")).map_or(0, Iterator::count);
    assert_eq!(failed, 0, "the head between was built");
}

// Fails if a relative cache or state names one place to the run and another to the build.
#[cfg(target_os = "linux")]
#[test]
fn a_run_below_the_root_with_a_relative_cache_comes_to_run_what_was_built() {
    let mut w = World::new();
    w.engine("two", "");
    w.pull();
    std::fs::create_dir(w.path("repo/below")).unwrap();
    let run = || {
        let out = w
            .widget(&[])
            .current_dir(w.path("repo/below"))
            .env("WIDGET_CACHE", "../../cache")
            .env("WIDGET_STATE", "../../state")
            .output()
            .unwrap();
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    };
    assert_eq!(run(), "one");
    // Built and recorded where the runs look, though none has been on it yet.
    let registry = w.path("state/registry.toml");
    w.until("the engine", || {
        std::fs::read_to_string(&registry)
            .unwrap()
            .contains(&w.at[1])
    });
    assert_eq!(run(), "two");
}

// Fails if a line that cannot be written, as to a log on a full disk, ends the launcher where it is said,
// so nothing after it is done. cargo is refused by the same disk, and that is answered as a refusal.
#[cfg(target_os = "linux")]
#[test]
fn a_line_that_cannot_be_written_ends_nothing() {
    let mut w = World::new();
    w.engine("two", "");
    w.pull();
    let full = std::fs::File::options()
        .write(true)
        .open("/dev/full")
        .unwrap();
    let ended = w
        .widget(&["pin", "build"])
        .stdin(Stdio::null())
        .stderr(full)
        .status()
        .unwrap();
    assert_eq!(ended.code(), Some(1), "{ended}");
    assert!(
        w.path("cache/builds").is_dir() && w.run(&["pin", "build"]).1.contains("has its engine")
    );
}

// Fails if a build takes the checkout from an engine a run had after the build was asked for: the lock
// is moved to `two`, moved back, and `one` is run as its own.
#[cfg(target_os = "linux")]
#[test]
fn an_engine_a_run_had_since_the_build_was_asked_for_stays() {
    let mut w = World::new();
    let lock = std::fs::read_to_string(w.path("repo/widget.lock")).unwrap();
    w.engine("two", "");
    w.pull();
    w.hold();
    assert_eq!(w.run(&[]).0, "one");
    w.write("repo/widget.lock", &lock);
    let (printed, said) = w.run(&[]);
    assert_eq!(printed, "one");
    assert!(!said.contains("being built"), "{said}");
    w.release();
    w.settle();
    let registry = std::fs::read_to_string(w.path("state/registry.toml")).unwrap();
    let row = registry.split("[[").find(|row| row.starts_with("consumer"));
    assert!(row.unwrap().contains(&w.at[0]), "{registry}");
}

// Fails if a remote that does not answer keeps a run with a lock, or one of a branch it has had before,
// from its engine, or starts a build, or if one with neither runs something.
#[cfg(target_os = "linux")]
#[test]
fn a_remote_that_does_not_answer_leaves_the_engine_there_was() {
    let w = World::new();
    std::fs::rename(w.path("remote"), w.path("gone")).unwrap();
    let (printed, said) = w.run(&[]);
    assert_eq!(
        (printed.as_str(), said.as_str()),
        ("one", ""),
        "with a lock"
    );
    std::fs::remove_file(w.path("repo/widget.lock")).unwrap();
    assert_eq!(w.run(&[]).0, "one", "the branch's last head");
    w.write("repo/widget.local.toml", "widget_branch = \"dev\"\n");
    assert_eq!(w.run(&[]).0, "one", "an override of it");
    assert!(w.running().is_empty());
    std::fs::remove_dir_all(w.path("cache")).unwrap();
    std::fs::remove_file(w.path("repo/widget.local.toml")).unwrap();
    let _ = std::fs::remove_file(w.path("repo/widget.lock"));
    let out = w.widget(&[]).stdin(Stdio::null()).output().unwrap();
    assert_eq!((out.status.code(), out.stdout.len()), (Some(1), 0));
    let said = String::from_utf8(out.stderr).unwrap();
    assert!(said.contains("could not be asked for branch dev"), "{said}");
}

// Fails if a build script is given the engine before, or is told to run something that does not leave
// the pin's engine built when it returns.
#[test]
fn what_a_build_script_is_told_to_run_builds_the_engine_it_waits_for() {
    let mut w = World::new();
    w.engine("two", "");
    w.pull();
    let nested = || {
        let mut run = w.widget(&[]);
        for var in ["CARGO", "OUT_DIR", "TARGET", "HOST"] {
            run.env(var, "x");
        }
        let out = run.stdin(Stdio::null()).output().unwrap();
        (
            String::from_utf8(out.stdout).unwrap().trim().to_owned(),
            String::from_utf8(out.stderr).unwrap(),
        )
    };
    let (printed, said) = nested();
    assert_eq!(printed, "");
    assert!(said.contains("Run `widget pin build` once"), "{said}");
    w.run(&["pin", "build"]);
    assert_eq!(nested().0, "two");
}
