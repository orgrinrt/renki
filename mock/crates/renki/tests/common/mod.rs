//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! What the tests that run a real launcher share: an example of the crate built,
//! and programs run in a scratch directory with nothing of the machine's.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The launcher the crate's example `name` is, built.
pub fn example(name: &str) -> PathBuf {
    let out = Command::new(env!("CARGO"))
        .args(["build", "--quiet", "--example", name, "--manifest-path"])
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"))
        .output()
        .expect("cargo did not run");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    // A test is `<target>/<profile>/deps/<name>`, and the examples are beside `deps`.
    let test = std::env::current_exe().expect("this test's own file");
    let profile = test.ancestors().nth(2).expect("a profile's directory");
    profile.join("examples").join(name)
}

/// `program` with the home of cargo, the cache, the state and the settings in `scratch`, and nothing
/// of the machine's cargo or launcher.
pub fn clean(scratch: &Path, program: impl AsRef<OsStr>) -> Command {
    let mut cmd = Command::new(program);
    for (var, _) in std::env::vars_os() {
        let name = var.to_string_lossy();
        if name.starts_with("CARGO") || name.starts_with("WIDGET_") {
            cmd.env_remove(&var);
        }
    }
    cmd.env("CARGO_HOME", scratch.join("home"))
        .env("WIDGET_CACHE", scratch.join("cache"))
        .env("WIDGET_STATE", scratch.join("state"))
        .env("WIDGET_CONFIG", scratch.join("config"))
        .env("WIDGET_NO_SELF_UPDATE", "1");
    cmd
}

/// `git <args>` in `at`, a directory of `scratch`, answering what it printed.
pub fn git(scratch: &Path, at: &str, args: &[&str]) -> String {
    let out = clean(scratch, "git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(["-c", "commit.gpgSign=false"])
        .args(args)
        .current_dir(scratch.join(at))
        .output()
        .expect("git did not run");
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}
