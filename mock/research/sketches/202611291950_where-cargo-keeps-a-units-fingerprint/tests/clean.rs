//! What the clean an install runs to forget its path packages does, per toolchain: the exact
//! invocation renki ships, `cargo clean --release --offline --manifest-path <manifest>
//! --target-dir <target> -p <spec>...`, run in the install's directory with its environment.
//!
//! For each toolchain in `PROBE_TOOLCHAINS` (comma separated), each scenario in a scratch
//! directory with a cargo home and a build directory of its own. `<name>+new-layout` runs with
//! `RUSTC_BOOTSTRAP=1` and `CARGO_UNSTABLE_BUILD_DIR_NEW_LAYOUT=true`.
//!
//! - A. A workspace, `probe-a` on a path `probe-b`: the clean with each artifact's `package_id`
//!   as the spec, against the installed package's manifest.
//! - B. No `[workspace]`: the root package `probe-a` with a path dependency `probe-b` under it.
//!   The clean against the leaf's manifest with bare names, then against the root's with ids.
//! - C. A path `probe-b` and a git `probe-b` in one resolve: bare names, then ids.
//! - D. A consuming workspace building its own `probe-b`, same name and version, and a path
//!   dependency `helper`, in the same build directory: what the clean leaves of it, and whether
//!   the clean waits while that workspace builds.
//! - E. A checkout with no `Cargo.lock`: whether the install or a clean writes one into it, under
//!   `--locked`, `--frozen` and `--offline`.
//!
//! The report goes to `clean-output-<toolchain>.txt` beside this crate's manifest.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

struct Env {
    toolchain:  String,
    new_layout: bool,
    scratch:    PathBuf,
    home:       PathBuf,
    build:      PathBuf,
}

impl Env {
    fn new(spec: &str, scenario: &str) -> Self {
        let (toolchain, new_layout) = match spec.strip_suffix("+new-layout") {
            Some(t) => (t, true),
            None => (spec, false),
        };
        let scratch = std::env::temp_dir().join(format!(
            "clean-probe-{spec}-{scenario}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&scratch);
        std::fs::create_dir_all(&scratch).unwrap();
        Self {
            toolchain: toolchain.to_owned(),
            new_layout,
            home: scratch.join("home"),
            build: scratch.join("build"),
            scratch,
        }
    }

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
}

impl Drop for Env {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.scratch);
    }
}

struct Ran {
    ok:     bool,
    stdout: String,
    stderr: String,
}

fn run(mut cmd: Command) -> Ran {
    let out = cmd.output().unwrap();
    Ran {
        ok:     out.status.success(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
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

fn commit(repo: &Path, msg: &str) -> String {
    if !repo.join(".git").exists() {
        git(repo, &["init", "-q"]);
    }
    git(repo, &["add", "-A", "."]);
    git(repo, &["commit", "-q", "-m", msg]);
    git(repo, &["rev-parse", "HEAD"])
}

/// `b/src/lib.rs` of `repo` set to `word`, committed.
fn word(repo: &Path, word: &str) -> String {
    write(
        &repo.join("b/src/lib.rs"),
        &format!("pub const WORD: &str = \"{word}\";\n"),
    );
    commit(repo, word)
}

const LOCK_AB: &str = "version = 4\n\n[[package]]\nname = \"probe-a\"\nversion = \"0.0.1\"\n\
                       dependencies = [\n \"probe-b\",\n]\n\n[[package]]\nname = \"probe-b\"\n\
                       version = \"0.0.1\"\n";
const MAIN_A: &str = "fn main() { println!(\"{}\", probe_b::WORD); }\n";
const B_TOML: &str = "[package]\nname = \"probe-b\"\nversion = \"0.0.1\"\nedition = \"2021\"\n";

fn workspace_repo(repo: &Path, lock: bool) {
    write(
        &repo.join("Cargo.toml"),
        "[workspace]\nmembers = [\"a\", \"b\"]\nresolver = \"2\"\n",
    );
    write(
        &repo.join("a/Cargo.toml"),
        "[package]\nname = \"probe-a\"\nversion = \"0.0.1\"\nedition = \"2021\"\n\n\
         [dependencies]\nprobe-b = { path = \"../b\" }\n",
    );
    write(&repo.join("a/src/main.rs"), MAIN_A);
    write(&repo.join("b/Cargo.toml"), B_TOML);
    if lock {
        write(&repo.join("Cargo.lock"), LOCK_AB);
    }
}

struct Installed {
    ok:      bool,
    ids:     Vec<String>,
    fresh:   Vec<bool>,
    printed: String,
    stderr:  String,
}

fn install(e: &Env, repo: &Path, rev: &str, tag: &str) -> Installed {
    let root = e.scratch.join(format!("root-{tag}"));
    let mut cmd = e.cargo(&e.scratch);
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
    .arg(e.scratch.join("target"));
    let ran = run(cmd);
    let mut ids = Vec::new();
    let mut fresh = Vec::new();
    for l in ran.stdout.lines() {
        if !l.contains("\"reason\":\"compiler-artifact\"") {
            continue;
        }
        let Some(start) = l.find("\"package_id\":\"") else { continue };
        let rest = &l[start + 14 ..];
        let id = &rest[.. rest.find('"').unwrap()];
        if id.starts_with("path+file://") {
            ids.push(id.to_owned());
            fresh.push(l.contains("\"fresh\":true"));
        }
    }
    let printed = Command::new(root.join("bin/probe-a"))
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_else(|_| "<no binary>".into());
    Installed {
        ok: ran.ok,
        ids,
        fresh,
        printed,
        stderr: ran.stderr,
    }
}

/// The directory a path package id names.
fn id_dir(id: &str) -> PathBuf {
    PathBuf::from(
        id.strip_prefix("path+file://")
            .unwrap()
            .rsplit_once('#')
            .unwrap()
            .0,
    )
}

/// The clean renki ships, against `manifest`, naming `specs`.
fn clean(e: &Env, manifest: &Path, specs: &[String], extra: &[&str]) -> (Ran, Duration) {
    let mut cmd = e.cargo(&e.scratch);
    cmd.args(["clean", "--release"])
        .args(extra)
        .arg("--manifest-path")
        .arg(manifest)
        .arg("--target-dir")
        .arg(e.scratch.join("target"));
    for spec in specs {
        cmd.args(["-p", spec]);
    }
    let started = Instant::now();
    let ran = run(cmd);
    (ran, started.elapsed())
}

/// The units in the build directory, by package, with a count: `release/.fingerprint/<name>-<h>`
/// on the older layout, `release/build/<name>/<h>` on the newer.
fn units(build: &Path) -> String {
    let mut names: Vec<String> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(build.join("release/.fingerprint")) {
        for e in entries.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            let name = n
                .rsplit_once('-')
                .map_or(n.clone(), |(name, _)| name.to_owned());
            names.push(name);
        }
    }
    if let Ok(entries) = std::fs::read_dir(build.join("release/build")) {
        for e in entries.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.contains('-') && n.rsplit_once('-').unwrap().1.len() >= 16 {
                continue; // an older layout's build script directory
            }
            let count = std::fs::read_dir(e.path()).map_or(0, |d| d.count());
            for _ in 0 .. count {
                names.push(n.clone());
            }
        }
    }
    names.sort();
    let mut out = Vec::new();
    for n in names.iter() {
        let c = names.iter().filter(|m| *m == n).count();
        let row = format!("{n} x{c}");
        if !out.contains(&row) {
            out.push(row);
        }
    }
    if out.is_empty() { "none".into() } else { out.join(", ") }
}

fn first_line(s: &str) -> String {
    s.lines()
        .filter(|l| l.contains("error") || l.contains("warning") || l.contains("Removed"))
        .collect::<Vec<_>>()
        .join(" | ")
}

fn verdict(r: &(Ran, Duration)) -> String {
    format!(
        "exit {}, {:.1}s, stderr: {}",
        if r.0.ok { "0" } else { "non-zero" },
        r.1.as_secs_f32(),
        first_line(&r.0.stderr)
    )
}

fn masked(s: &str, scratch: &Path) -> String {
    s.replace(&scratch.display().to_string(), "<scratch>")
}

fn scenario_a(spec: &str, r: &mut String) {
    let e = Env::new(spec, "a");
    let repo = e.scratch.join("repo");
    workspace_repo(&repo, true);
    let one = word(&repo, "one");
    let two = word(&repo, "two");
    install(&e, &repo, &one, "one");
    let i = install(&e, &repo, &two, "two");
    let _ = writeln!(
        r,
        "== A. a workspace; ids as specs, against the installed package's manifest"
    );
    let _ = writeln!(r, "   two: prints {:?}, fresh {:?}", i.printed, i.fresh);
    for id in &i.ids {
        let _ = writeln!(r, "   id {}", masked(id, &e.scratch));
    }
    let manifest = id_dir(i.ids.last().unwrap()).join("Cargo.toml");
    let c = clean(&e, &manifest, &i.ids, &["--offline"]);
    let _ = writeln!(
        r,
        "   clean --offline: {}",
        masked(&verdict(&c), &e.scratch)
    );
    let i = install(&e, &repo, &two, "two-again");
    let _ = writeln!(
        r,
        "   two again: prints {:?}, fresh {:?}",
        i.printed, i.fresh
    );
    install(&e, &repo, &one, "one-again");
    let i = install(&e, &repo, &two, "two-third");
    let c = clean(&e, &manifest, &i.ids, &["--frozen"]);
    let _ = writeln!(
        r,
        "   clean --frozen, the checkout has a Cargo.lock: {}",
        masked(&verdict(&c), &e.scratch)
    );
    let i = install(&e, &repo, &two, "two-fourth");
    let _ = writeln!(
        r,
        "   two again: prints {:?}, fresh {:?}",
        i.printed, i.fresh
    );
}

fn scenario_b(spec: &str, r: &mut String) {
    let e = Env::new(spec, "b");
    let repo = e.scratch.join("repo");
    write(
        &repo.join("Cargo.toml"),
        "[package]\nname = \"probe-a\"\nversion = \"0.0.1\"\nedition = \"2021\"\n\n\
         [dependencies]\nprobe-b = { path = \"b\" }\n",
    );
    write(&repo.join("src/main.rs"), MAIN_A);
    write(&repo.join("b/Cargo.toml"), B_TOML);
    write(&repo.join("Cargo.lock"), LOCK_AB);
    let one = word(&repo, "one");
    let two = word(&repo, "two");
    install(&e, &repo, &one, "one");
    let i = install(&e, &repo, &two, "two");
    let _ = writeln!(
        r,
        "== B. no [workspace], the root package on a path dependency under it"
    );
    let _ = writeln!(r, "   two: prints {:?}, fresh {:?}", i.printed, i.fresh);
    for id in &i.ids {
        let _ = writeln!(r, "   id {}", masked(id, &e.scratch));
    }
    let names = vec!["probe-b".to_owned(), "probe-a".to_owned()];
    let leaf = id_dir(&i.ids[0]).join("Cargo.toml");
    let c = clean(&e, &leaf, &names, &["--offline"]);
    let _ = writeln!(
        r,
        "   clean against the first unit's manifest, bare names: {}",
        masked(&verdict(&c), &e.scratch)
    );
    let root = id_dir(i.ids.last().unwrap()).join("Cargo.toml");
    let c = clean(&e, &root, &i.ids, &["--offline"]);
    let _ = writeln!(
        r,
        "   clean against the installed package's manifest, ids: {}",
        masked(&verdict(&c), &e.scratch)
    );
    let i = install(&e, &repo, &two, "two-again");
    let _ = writeln!(
        r,
        "   two again: prints {:?}, fresh {:?}",
        i.printed, i.fresh
    );
}

fn scenario_c(spec: &str, r: &mut String) {
    let e = Env::new(spec, "c");
    let dep = e.scratch.join("dep");
    write(
        &dep.join("Cargo.toml"),
        "[package]\nname = \"probe-b\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    );
    write(
        &dep.join("src/lib.rs"),
        "pub const OTHER: &str = \"dep\";\n",
    );
    commit(&dep, "dep");
    let repo = e.scratch.join("repo");
    workspace_repo(&repo, false);
    write(
        &repo.join("a/Cargo.toml"),
        &format!(
            "[package]\nname = \"probe-a\"\nversion = \"0.0.1\"\nedition = \"2021\"\n\n\
             [dependencies]\nprobe-b = {{ path = \"../b\" }}\n\
             other = {{ package = \"probe-b\", git = \"file://{}\" }}\n",
            dep.display()
        ),
    );
    write(
        &repo.join("a/src/main.rs"),
        "fn main() { println!(\"{} {}\", probe_b::WORD, other::OTHER); }\n",
    );
    write(
        &repo.join("b/src/lib.rs"),
        "pub const WORD: &str = \"zero\";\n",
    );
    let mut cmd = e.cargo(&repo);
    cmd.arg("generate-lockfile");
    let g = run(cmd);
    assert!(g.ok, "generate-lockfile: {}", g.stderr);
    let one = word(&repo, "one");
    let two = word(&repo, "two");
    install(&e, &repo, &one, "one");
    let i = install(&e, &repo, &two, "two");
    let _ = writeln!(r, "== C. a path probe-b and a git probe-b in one resolve");
    let _ = writeln!(r, "   two: prints {:?}, fresh {:?}", i.printed, i.fresh);
    let manifest = id_dir(i.ids.last().unwrap()).join("Cargo.toml");
    let names = vec!["probe-b".to_owned(), "probe-a".to_owned()];
    let c = clean(&e, &manifest, &names, &["--offline"]);
    let _ = writeln!(
        r,
        "   clean, bare names: {}",
        masked(&verdict(&c), &e.scratch)
    );
    let c = clean(&e, &manifest, &i.ids, &["--offline"]);
    let _ = writeln!(r, "   clean, ids: {}", masked(&verdict(&c), &e.scratch));
    let i = install(&e, &repo, &two, "two-again");
    let _ = writeln!(
        r,
        "   two again: prints {:?}, fresh {:?}",
        i.printed, i.fresh
    );
}

fn consumer(dir: &Path, sleep_note: &str) {
    write(
        &dir.join("Cargo.toml"),
        "[workspace]\nmembers = [\"app\", \"pb\", \"helper\"]\nresolver = \"2\"\n",
    );
    write(
        &dir.join("app/Cargo.toml"),
        "[package]\nname = \"app\"\nversion = \"0.0.1\"\nedition = \"2021\"\n\n\
         [dependencies]\nprobe-b = { path = \"../pb\" }\nhelper = { path = \"../helper\" }\n",
    );
    write(
        &dir.join("app/src/main.rs"),
        "fn main() { println!(\"{} {}\", probe_b::WORD, helper::H); }\n",
    );
    write(&dir.join("pb/Cargo.toml"), B_TOML);
    write(
        &dir.join("pb/src/lib.rs"),
        "pub const WORD: &str = \"consumer\";\n",
    );
    write(
        &dir.join("helper/Cargo.toml"),
        "[package]\nname = \"helper\"\nversion = \"0.0.1\"\nedition = \"2021\"\n",
    );
    write(
        &dir.join("helper/src/lib.rs"),
        "pub const H: &str = \"helper\";\n",
    );
    write(
        &dir.join("helper/build.rs"),
        &format!(
            "// {sleep_note}\nfn main() {{\n    println!(\"cargo:rerun-if-changed=build.rs\");\n    \
             std::thread::sleep(std::time::Duration::from_secs(4));\n}}\n"
        ),
    );
}

fn consumer_build(e: &Env, dir: &Path) -> String {
    let mut cmd = e.cargo(dir);
    cmd.args(["build", "--release", "--message-format", "json-render-diagnostics"])
        .arg("--target-dir")
        .arg(e.scratch.join("consumer-target"));
    let ran = run(cmd);
    let mut rows: Vec<String> = ran
        .stdout
        .lines()
        .filter(|l| l.contains("\"reason\":\"compiler-artifact\""))
        .map(|l| {
            let name = ["app", "probe-b", "helper"]
                .into_iter()
                .find(|n| l.contains(&format!("#{n}@")) || l.contains(&format!("/{n}#")))
                .unwrap_or("?");
            format!("{name} fresh={}", l.contains("\"fresh\":true"))
        })
        .collect();
    rows.sort();
    rows.dedup();
    format!("ok={} [{}]", ran.ok, rows.join(", "))
}

fn scenario_d(spec: &str, r: &mut String) {
    let e = Env::new(spec, "d");
    let dir = e.scratch.join("consumer");
    consumer(&dir, "first");
    let _ = writeln!(
        r,
        "== D. a consuming workspace with its own probe-b and helper, same build directory"
    );
    let _ = writeln!(r, "   consumer build: {}", consumer_build(&e, &dir));
    let repo = e.scratch.join("repo");
    workspace_repo(&repo, true);
    let one = word(&repo, "one");
    let two = word(&repo, "two");
    install(&e, &repo, &one, "one");
    let i = install(&e, &repo, &two, "two");
    let _ = writeln!(
        r,
        "   install two: prints {:?}, fresh {:?}",
        i.printed, i.fresh
    );
    let _ = writeln!(r, "   units before the clean: {}", units(&e.build));
    let manifest = id_dir(i.ids.last().unwrap()).join("Cargo.toml");
    let c = clean(&e, &manifest, &i.ids, &["--offline"]);
    let _ = writeln!(r, "   clean, ids: {}", masked(&verdict(&c), &e.scratch));
    let _ = writeln!(r, "   units after the clean: {}", units(&e.build));
    let _ = writeln!(r, "   consumer build after: {}", consumer_build(&e, &dir));

    // The lock: the consumer builds (its build script sleeps four seconds) while the clean runs.
    consumer(&dir, "second");
    let mut child = e.cargo(&dir);
    child
        .args(["build", "--release", "--quiet", "--target-dir"])
        .arg(e.scratch.join("consumer-target"));
    let mut child = child.spawn().unwrap();
    std::thread::sleep(Duration::from_secs(1));
    let c = clean(&e, &manifest, &i.ids, &["--offline"]);
    let status = child.wait().unwrap();
    let _ = writeln!(
        r,
        "   clean while the consumer builds: {}; the consumer build exit {}",
        masked(&verdict(&c), &e.scratch),
        if status.success() { "0" } else { "non-zero" }
    );
    let i = install(&e, &repo, &two, "two-again");
    let _ = writeln!(
        r,
        "   two again: prints {:?}, fresh {:?}",
        i.printed, i.fresh
    );
}

fn scenario_e(spec: &str, r: &mut String) {
    let e = Env::new(spec, "e");
    let repo = e.scratch.join("repo");
    workspace_repo(&repo, false);
    let one = word(&repo, "one");
    let i = install(&e, &repo, &one, "one");
    let _ = writeln!(r, "== E. a checkout with no Cargo.lock");
    let _ = writeln!(
        r,
        "   install --locked: ok={}, prints {:?}, stderr: {}",
        i.ok,
        i.printed,
        masked(&first_line(&i.stderr), &e.scratch)
    );
    let Some(last) = i.ids.last() else {
        return;
    };
    let manifest = id_dir(last).join("Cargo.toml");
    let checkout = id_dir(last).parent().unwrap().to_path_buf();
    let lock = checkout.join("Cargo.lock");
    let _ = writeln!(
        r,
        "   Cargo.lock in the checkout after the install: {}",
        lock.exists()
    );
    let mut cmd = e.cargo(&e.scratch);
    cmd.args(["locate-project", "--workspace", "--message-format", "plain", "--manifest-path"])
        .arg(&manifest);
    let located = run(cmd);
    let _ = writeln!(
        r,
        "   locate-project --workspace: ok={}, {}; Cargo.lock after: {}",
        located.ok,
        masked(located.stdout.trim(), &e.scratch),
        lock.exists()
    );
    for flags in [&["--locked"][..], &["--frozen"][..], &["--offline"][..]] {
        let c = clean(&e, &manifest, &i.ids, flags);
        let _ = writeln!(
            r,
            "   clean {flags:?}: {}; Cargo.lock in the checkout after: {}",
            masked(&verdict(&c), &e.scratch),
            lock.exists()
        );
    }
}

fn probe(spec: &str) {
    let mut r = String::new();
    let e = Env::new(spec, "version");
    let mut cmd = e.cargo(&e.scratch);
    cmd.arg("--version");
    let _ = writeln!(r, "toolchain {spec}: {}", run(cmd).stdout.trim());
    drop(e);
    scenario_a(spec, &mut r);
    scenario_b(spec, &mut r);
    scenario_c(spec, &mut r);
    scenario_d(spec, &mut r);
    scenario_e(spec, &mut r);
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("clean-output-{spec}.txt"));
    std::fs::write(out, r).unwrap();
}

#[test]
fn clean_each_toolchain() {
    let list = std::env::var("PROBE_TOOLCHAINS").unwrap_or_else(|_| {
        "stable,nightly-2026-05-28,nightly-2026-05-28+new-layout,1.100.1".into()
    });
    for spec in list.split(',') {
        probe(spec);
    }
}
