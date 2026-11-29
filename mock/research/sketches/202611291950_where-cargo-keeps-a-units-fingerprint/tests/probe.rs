//! Where each toolchain's cargo keeps a release unit's fingerprint and outputs in a build
//! directory, and what a moved `--git` pin installs over it.
//!
//! For each toolchain in `PROBE_TOOLCHAINS` (comma separated, default `stable,1.100.1`), in a
//! scratch directory of its own with a cargo home of its own. A toolchain written
//! `<name>+new-layout` runs with `RUSTC_BOOTSTRAP=1` and `CARGO_UNSTABLE_BUILD_DIR_NEW_LAYOUT=true`,
//! cargo's unstable switch to the layout a newer cargo uses by default.
//!
//! 1. `cargo build --release` of a two-package workspace, `probe-a` on a path `probe-b`, with
//!    `CARGO_BUILD_BUILD_DIR`, then every directory of the build directory, hashes masked.
//! 2. Revision one and two of that workspace installed by `--git` over the one build directory,
//!    and what each binary prints.
//! 3. The old guard: every `<build>/release/.fingerprint/<name>-<hash>` of the two packages
//!    removed and revision two installed again.
//! 4. `cargo clean -p probe-a -p probe-b --release` against revision two's checkout, and revision
//!    two installed again.
//!
//! The report goes to `probe-output-<toolchain>.txt` beside this crate's manifest.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Probe {
    toolchain:  String,
    new_layout: bool,
    scratch:    PathBuf,
    home:       PathBuf,
    build:      PathBuf,
    report:     String,
}

impl Probe {
    fn cargo(&self, dir: &Path) -> Command {
        let mut cmd = Command::new("cargo");
        cmd.env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("HOME", std::env::var_os("HOME").unwrap())
            .env("CARGO_HOME", &self.home)
            .env("RUSTUP_TOOLCHAIN", &self.toolchain)
            .env("CARGO_BUILD_BUILD_DIR", &self.build)
            .current_dir(dir);
        if let Some(rustup_home) = std::env::var_os("RUSTUP_HOME") {
            cmd.env("RUSTUP_HOME", rustup_home);
        }
        if self.new_layout {
            cmd.env("RUSTC_BOOTSTRAP", "1")
                .env("CARGO_UNSTABLE_BUILD_DIR_NEW_LAYOUT", "true");
        }
        cmd
    }

    fn run(&mut self, mut cmd: Command) -> String {
        let out = cmd.output().unwrap();
        if !out.status.success() {
            let _ = writeln!(
                self.report,
                "   ! {:?} failed: {}",
                cmd.get_args().collect::<Vec<_>>(),
                String::from_utf8_lossy(&out.stderr).trim()
            );
        }
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    }

    fn line(&mut self, text: impl AsRef<str>) {
        self.report.push_str(text.as_ref());
        self.report.push('\n');
    }
}

fn git(repo: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.email=p@p", "-c", "user.name=p", "-c", "core.hooksPath=/dev/null"])
        .args(args)
        .current_dir(repo)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn word(repo: &Path, word: &str) -> String {
    std::fs::write(
        repo.join("b/src/lib.rs"),
        format!("pub const WORD: &str = \"{word}\";\n"),
    )
    .unwrap();
    git(repo, &["add", "-A", "."]);
    git(repo, &["commit", "-q", "-m", word]);
    git(repo, &["rev-parse", "HEAD"])
}

fn workspace(repo: &Path) {
    std::fs::create_dir_all(repo.join("a/src")).unwrap();
    std::fs::create_dir_all(repo.join("b/src")).unwrap();
    std::fs::write(
        repo.join("Cargo.toml"),
        "[workspace]\nmembers = [\"a\", \"b\"]\nresolver = \"2\"\n",
    )
    .unwrap();
    std::fs::write(
        repo.join("a/Cargo.toml"),
        "[package]\nname = \"probe-a\"\nversion = \"0.0.1\"\nedition = \"2021\"\n\n\
         [dependencies]\nprobe-b = { path = \"../b\" }\n",
    )
    .unwrap();
    std::fs::write(
        repo.join("a/src/main.rs"),
        "fn main() { println!(\"{}\", probe_b::WORD); }\n",
    )
    .unwrap();
    std::fs::write(
        repo.join("b/Cargo.toml"),
        "[package]\nname = \"probe-b\"\nversion = \"0.0.1\"\nedition = \"2021\"\n",
    )
    .unwrap();
    std::fs::write(
        repo.join("Cargo.lock"),
        "version = 4\n\n[[package]]\nname = \"probe-a\"\nversion = \"0.0.1\"\n\
         dependencies = [\n \"probe-b\",\n]\n\n[[package]]\nname = \"probe-b\"\nversion = \"0.0.1\"\n",
    )
    .unwrap();
}

/// Every directory under `dir`, relative, with each run of 8 or more hex digits masked as `<h>`.
fn tree(dir: &Path) -> Vec<String> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        paths.sort();
        for p in paths {
            if p.is_dir() {
                out.push(mask(&p.strip_prefix(base).unwrap().display().to_string()));
                walk(base, &p, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.dedup();
    out
}

fn mask(s: &str) -> String {
    let mut out = String::new();
    let mut run = String::new();
    for c in s.chars().chain(std::iter::once('/')) {
        if c.is_ascii_hexdigit() {
            run.push(c);
            continue;
        }
        if run.len() >= 8 {
            out.push_str("<h>")
        } else {
            out.push_str(&run)
        }
        run.clear();
        out.push(c);
    }
    out.pop();
    out
}

fn install(p: &mut Probe, repo: &Path, rev: &str, tag: &str) -> String {
    let root = p.scratch.join(format!("root-{tag}"));
    let mut cmd = p.cargo(&p.scratch);
    cmd.args([
        "install",
        "--git",
        &format!("file://{}", repo.display()),
        "--rev",
        rev,
        "probe-a",
    ])
    .args(["--locked", "--force", "--message-format", "json-render-diagnostics", "--root"])
    .arg(&root)
    .arg("--target-dir")
    .arg(p.scratch.join("target"));
    let messages = p.run(cmd);
    let fresh: Vec<String> = messages
        .lines()
        .filter(|l| l.contains("\"reason\":\"compiler-artifact\""))
        .map(|l| {
            let name = if l.contains("probe-a") { "probe-a" } else { "probe-b" };
            format!("{name} fresh={}", l.contains("\"fresh\":true"))
        })
        .collect();
    let printed = String::from_utf8_lossy(
        &Command::new(root.join("bin/probe-a"))
            .output()
            .unwrap()
            .stdout,
    )
    .trim()
    .to_owned();
    format!("prints {printed:?}, units [{}]", fresh.join(", "))
}

fn probe(spec: &str) {
    let (toolchain, new_layout) = match spec.strip_suffix("+new-layout") {
        Some(t) => (t, true),
        None => (spec, false),
    };
    let scratch =
        std::env::temp_dir().join(format!("fingerprint-probe-{spec}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch).unwrap();
    let mut p = Probe {
        toolchain: toolchain.to_owned(),
        new_layout,
        home: scratch.join("home"),
        build: scratch.join("build"),
        scratch: scratch.clone(),
        report: String::new(),
    };
    let version = p.run({
        let mut c = p.cargo(&scratch);
        c.arg("--version");
        c
    });
    p.line(format!("toolchain {spec}: {version}"));
    if new_layout {
        p.line("   with RUSTC_BOOTSTRAP=1 CARGO_UNSTABLE_BUILD_DIR_NEW_LAYOUT=true");
    }

    let repo = scratch.join("repo");
    workspace(&repo);
    git(&repo, &["init", "-q"]);
    let one = word(&repo, "one");

    p.line("== 1. the build directory after `cargo build --release`, directories, hashes masked");
    let mut cmd = p.cargo(&repo);
    cmd.args(["build", "--release", "--locked", "--target-dir"])
        .arg(scratch.join("own-target"));
    p.run(cmd);
    for d in tree(&p.build) {
        p.line(format!("   {d}"));
    }
    let _ = std::fs::remove_dir_all(&p.build);

    let two = word(&repo, "two");
    p.line("== 2. revision one, then two, by --git over one build directory");
    let r = install(&mut p, &repo, &one, "one");
    p.line(format!("   one: {r}"));
    let r = install(&mut p, &repo, &two, "two");
    p.line(format!("   two: {r}"));

    p.line("== 3. the old guard: release/.fingerprint/<name>-<hash> removed, two again");
    let mut removed = 0;
    if let Ok(entries) = std::fs::read_dir(p.build.join("release/.fingerprint")) {
        for e in entries.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.starts_with("probe_a-")
                || n.starts_with("probe-a-")
                || n.starts_with("probe-b-")
                || n.starts_with("probe_b-")
            {
                std::fs::remove_dir_all(e.path()).unwrap();
                removed += 1;
            }
        }
    }
    p.line(format!("   removed {removed} fingerprint directories"));
    let r = install(&mut p, &repo, &two, "two-again");
    p.line(format!("   two: {r}"));

    p.line(
        "== 4. `cargo clean -p probe-a -p probe-b --release` in revision two's checkout, two again",
    );
    // Back to revision one's units first, so the clean has something stale to remove.
    let _ = std::fs::remove_dir_all(&p.build);
    install(&mut p, &repo, &one, "one-again");
    let checkouts = p.home.join("git/checkouts");
    let short = &two[.. 7];
    let checkout = std::fs::read_dir(&checkouts)
        .unwrap()
        .flatten()
        .flat_map(|d| std::fs::read_dir(d.path()).unwrap().flatten())
        .map(|e| e.path())
        .find(|e| e.file_name().unwrap().to_string_lossy() == short)
        .unwrap();
    let mut cmd = p.cargo(&scratch);
    cmd.args([
        "clean",
        "--release",
        "--frozen",
        "-p",
        "probe-a",
        "-p",
        "probe-b",
        "--manifest-path",
    ])
    .arg(checkout.join("Cargo.toml"))
    .arg("--target-dir")
    .arg(scratch.join("target"));
    let before = tree(&p.build).len();
    p.run(cmd);
    let after = tree(&p.build);
    p.line(format!(
        "   directories in the build directory: {before} before, {} after",
        after.len()
    ));
    for d in after {
        p.line(format!("   {d}"));
    }
    let r = install(&mut p, &repo, &two, "two-after-clean");
    p.line(format!("   two: {r}"));

    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("probe-output-{spec}.txt"));
    std::fs::write(out, &p.report).unwrap();
    let _ = std::fs::remove_dir_all(&scratch);
}

#[test]
fn probe_each_toolchain() {
    let list = std::env::var("PROBE_TOOLCHAINS").unwrap_or_else(|_| "stable,1.100.1".into());
    for toolchain in list.split(',') {
        probe(toolchain);
    }
}
