//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A local bare repository a test makes and asks as a pin's remote, with a
//! working repository beside it to commit, tag and push from. Everything is in
//! one temporary directory, removed when the fixture is dropped.

use std::path::{Path, PathBuf};
use std::process::Command;

/// A remote and the working repository that feeds it.
pub(crate) struct Remote {
    dir:  tempfile::TempDir,
    bare: PathBuf,
    work: PathBuf,
}

impl Remote {
    /// An empty remote, its working repository on the branch `dev`.
    pub(crate) fn new() -> Remote {
        let dir = tempfile::tempdir().unwrap();
        let bare = dir.path().join("remote.git");
        let work = dir.path().join("work");
        git(dir.path(), &[
            "init",
            "-q",
            "--bare",
            "-b",
            "dev",
            "remote.git",
        ]);
        git(dir.path(), &["init", "-q", "-b", "dev", "work"]);
        git(&work, &["remote", "add", "origin", bare.to_str().unwrap()]);
        Remote {
            dir,
            bare,
            work,
        }
    }

    /// The remote's address, as a pin names it.
    pub(crate) fn url(&self) -> String {
        self.bare.display().to_string()
    }

    /// A directory beside the remote for whatever else the test needs.
    pub(crate) fn scratch(&self, name: &str) -> PathBuf {
        let p = self.dir.path().join(name);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    /// A commit on the working branch, pushed, answering its full sha.
    pub(crate) fn commit(&self, message: &str) -> String {
        git(&self.work, &[
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            message,
        ]);
        git(&self.work, &["push", "-q", "origin", "HEAD:refs/heads/dev"]);
        git(&self.work, &["rev-parse", "HEAD"])
    }

    /// A lightweight tag on the working head, pushed.
    pub(crate) fn tag(&self, name: &str) {
        git(&self.work, &["tag", "-f", name]);
        git(&self.work, &[
            "push",
            "-q",
            "-f",
            "origin",
            &format!("refs/tags/{name}"),
        ]);
    }

    /// An annotated tag on the working head, pushed, answering the tag object's sha.
    pub(crate) fn annotated(&self, name: &str) -> String {
        git(&self.work, &["tag", "-f", "-a", "-m", name, name]);
        git(&self.work, &[
            "push",
            "-q",
            "-f",
            "origin",
            &format!("refs/tags/{name}"),
        ]);
        git(&self.work, &["rev-parse", &format!("refs/tags/{name}")])
    }
}

/// `git <args>` in `dir`, with an identity of its own, answering what it printed.
pub(crate) fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "tag.gpgSign=false"])
        .args(["-c", "commit.gpgSign=false"])
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}
