//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The checkouts of one repository, as git names them: the main one and its
//! linked worktrees.
//!
//! git is asked and none of its files are read here. A root git knows no
//! checkout of, or a git that does not answer, has none, and a caller then keeps
//! to the root it has.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The checkouts of the repository a root is in, and the root's place in its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Checkouts {
    /// The main checkout, none where the repository is bare or git does not name it.
    main:   Option<PathBuf>,
    /// The linked worktrees, in git's order.
    linked: Vec<PathBuf>,
    /// The checkout the root is in.
    own:    PathBuf,
    /// Where in it the root is, empty where it is the checkout itself.
    within: PathBuf,
}

impl Checkouts {
    /// The checkouts of the repository `root` is in, asked of git there.
    pub(crate) fn of(root: &Path) -> Option<Checkouts> {
        let mut git = Command::new("git");
        for var in crate::env::GIT_REPO_ENV {
            git.env_remove(var);
        }
        let out = git
            .args(["worktree", "list", "--porcelain"])
            .current_dir(root)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()
            .filter(|out| out.status.success())?;
        Self::read(std::str::from_utf8(&out.stdout).ok()?, &whole(root))
    }

    /// `listing`, git's own, read for `root`, a path followed on disk. The first
    /// entry is the main checkout, or the repository itself where it is bare.
    fn read(listing: &str, root: &Path) -> Option<Checkouts> {
        let mut entries = listing.split("\n\n").filter_map(|entry| {
            let mut lines = entry.lines();
            let path = lines.next()?.strip_prefix("worktree ")?;
            Some((whole(Path::new(path)), lines.any(|line| line == "bare")))
        });
        let (first, bare) = entries.next()?;
        let linked: Vec<PathBuf> = entries.map(|(path, _)| path).collect();
        // For a submodule, and where the git directory is kept elsewhere, git names that
        // directory, which has no `.git` in it as every checkout has.
        let main = (!bare && first.join(".git").exists()).then_some(first);
        // A worktree may be inside another checkout, so the deepest one the root is in is its own.
        let own = main
            .iter()
            .chain(&linked)
            .filter(|checkout| root.starts_with(checkout))
            .max_by_key(|checkout| checkout.components().count())?
            .clone();
        let within = root.strip_prefix(&own).ok()?.to_path_buf();
        Some(Checkouts {
            main,
            linked,
            own,
            within,
        })
    }

    /// The root's place in every other checkout, the main one first.
    pub(crate) fn others(&self) -> impl Iterator<Item = PathBuf> + '_ {
        self.main
            .iter()
            .chain(&self.linked)
            .filter(|checkout| **checkout != self.own)
            .map(|checkout| at(checkout, &self.within))
    }

    /// `path`, or where it is inside a linked worktree, the same place in the
    /// main checkout, none where there is none that is known.
    pub(crate) fn in_the_main(&self, path: PathBuf) -> Option<PathBuf> {
        if self.main.as_ref() == Some(&self.own) {
            return Some(path);
        }
        match whole(&path).strip_prefix(&self.own) {
            Ok(inside) => self.main.as_ref().map(|main| at(main, inside)),
            Err(_) => Some(path),
        }
    }
}

/// `inside` under `checkout`, the checkout itself where `inside` is empty, so no
/// path ends in a separator.
fn at(checkout: &Path, inside: &Path) -> PathBuf {
    if inside.as_os_str().is_empty() {
        checkout.to_path_buf()
    } else {
        checkout.join(inside)
    }
}

/// `path` followed on disk as far as it is there, what is not there yet after it
/// as written.
pub(crate) fn whole(path: &Path) -> PathBuf {
    path.ancestors()
        .find_map(|there| {
            let followed = there.canonicalize().ok()?;
            Some(at(&followed, path.strip_prefix(there).ok()?))
        })
        .unwrap_or_else(|| path.to_path_buf())
}

#[cfg(test)]
#[path = "checkouts_tests.rs"]
mod tests;
