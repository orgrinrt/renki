//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A pin resolved to one commit, and the build attempt that selects it.
//!
//! The pin schema lives in [`crate::manifest`], and what the remote is asked in
//! [`crate::remote`]. This is the half that turns a pin and the remote's answer,
//! or a lock's, into the one `cargo install` attempt of its commit, the key it
//! is built under and the label the engine is told.

use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use notko::Outcome;
use renki_config::Commit;

use crate::hash::Fnv;
use crate::lock::Locked;
pub(crate) use crate::manifest::{Pin, Reference};
use crate::remote::{self, Answer, Unanswered};
use crate::revision::Revision;
use crate::tool::{Tool, VersionSource};

/// A pin resolved to one commit and the build of it.
///
/// Produced by resolution, never by a consumer, so it is closed for the same
/// reason [`crate::Reference`] and [`crate::Header`] are: a field added later
/// would otherwise be a breaking change.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    /// The pin this came from, kept so a tool's hooks can derive whatever they
    /// need to hand the engine without re-reading the config. A dependency that
    /// must match the exact revision the engine was built from is the case.
    pub pin:             Pin,
    /// The revision part of the key of a git build: the commit for a rev or a
    /// branch pin, `tag:<t>@<commit>` for a tag or a version pin. A moved tag
    /// is then a new key, and a tag build and a rev build of one commit stay two.
    pub key_rev:         String,
    /// The `cargo install` argument lists, source selectors and package name
    /// included. `--root` and `--force` are added by the cache. One attempt, by
    /// `--rev`, for every git build of a resolved pin.
    ///
    /// Not public. It is the build plan rather than anything a hook needs, and
    /// leaving it reachable would mean a caller could rewrite the plan out from
    /// under the rest of the struct.
    pub(crate) attempts: Vec<Vec<String>>,
    /// The commit the pin resolved to, or a short rev as written, and none
    /// for the engine an earlier launcher kept. A hook reads it through
    /// [`Resolved::git_ref`].
    pub(crate) commit:   Option<Revision>,
    /// What the engine is told it is. Read it through [`Resolved::label`].
    pub(crate) label:    String,
    /// The version a registry build is tried for first, under
    /// [`VersionSource::RegistryThenGitTag`]; `None` for every other build.
    pub(crate) registry: Option<String>,
}

impl Resolved {
    /// What the engine is told it is, as `RENKI_REVISION`: the tag for a tag or
    /// a version pin built from git, `v1.2.3` where the tool's `version_tags`
    /// hook spells tags so; the version for one the registry built, `1.2.3`;
    /// the commit for a rev or a branch pin.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// The ref the engine was built from, for a hook building a dependency
    /// pinned to the same source: `("rev", <commit>)` for every pin resolved to
    /// a full commit, and `("rev", <rev>)` for a short rev as written. The
    /// engine an earlier launcher kept, which no commit names, has none, so no
    /// caller is handed an empty rev to build at.
    pub fn git_ref(&self) -> Option<(&'static str, &str)> {
        self.commit.as_ref().map(|c| ("rev", c.as_str()))
    }

    /// The commit or the short rev as a line writes it, empty where there is
    /// none.
    pub(crate) fn commit_text(&self) -> &str {
        self.commit.as_ref().map_or("", Revision::as_str)
    }

    /// Resolve a pin without touching the network, so a tool can build one of
    /// these and run its own hooks against it.
    ///
    /// A rev is its own commit. A tag, a version, a range and a branch resolve
    /// only from `lock` where it is the lock of this pin, since each of them is
    /// whatever the remote says it resolves to now, and a test that reaches the
    /// network is not a test. It goes through the same derivation a run does,
    /// so the fields cannot be made to disagree here either.
    ///
    /// # Errors
    ///
    /// A pin that is no rev and that `lock` does not hold.
    pub fn without_network(tool: &Tool, pin: &Pin, lock: Option<&Locked>) -> Result<Self, String> {
        if let Reference::Rev(r) = &pin.reference {
            return Ok(of_answer(tool, pin, &Answer {
                commit:  Revision::as_written(r),
                tag:     None,
                version: None,
            }));
        }
        match lock {
            Some(l) if l.is_of(&pin.reference, &pin.url) => Ok(of_lock(tool, pin, l)),
            _ => {
                let (form, value) = (pin.reference.form(), pin.reference.value());
                Err(format!(
                    "the {form} pin {value} cannot be resolved without the network: a {form} is \
                     whatever the remote says it resolves to right now, and no lock of this pin \
                     was handed in. Pin a rev, or hand in the repository's lock."
                ))
            },
        }
    }

    /// The resolution of `pin` an engine was had for before, from what was
    /// recorded of it. It is run and never built, so it holds no attempt.
    pub(crate) fn had(pin: Pin, key_rev: &str, commit: Revision, label: &str) -> Resolved {
        Resolved {
            pin,
            key_rev: key_rev.to_string(),
            attempts: Vec::new(),
            commit: Some(commit),
            label: label.to_string(),
            registry: None,
        }
    }

    /// The registry's build of this resolution where the tool takes one first:
    /// the revision part of its key, `v:<v>`, and the build, `--version =<v>`
    /// labelled with the version.
    pub(crate) fn registry_build(&self, tool: &Tool) -> Option<(String, Resolved)> {
        let v = self.registry.as_ref()?;
        Some((format!("v:{v}"), Resolved {
            pin:      self.pin.clone(),
            key_rev:  self.key_rev.clone(),
            attempts: vec![vec![
                tool.engine_crate.to_string(),
                "--version".into(),
                format!("={v}"),
            ]],
            commit:   self.commit.clone(),
            label:    v.clone(),
            registry: None,
        }))
    }
}

/// The resolution of `pin` to what the remote, or a lock, answered.
pub(crate) fn of_answer(tool: &Tool, pin: &Pin, answer: &Answer) -> Resolved {
    let commit = answer.commit.clone();
    let attempts = vec![vec![
        "--git".to_string(),
        pin.url.clone(),
        "--rev".to_string(),
        commit.to_string(),
        tool.engine_crate.to_string(),
    ]];
    let (key_rev, label) = match &answer.tag {
        Some(t) => (format!("tag:{t}@{commit}"), t.clone()),
        None => (commit.to_string(), commit.to_string()),
    };
    // The registry is tried first only where the tool has said its engine
    // crate name is one it owns. `cargo install` resolves by name, and nothing
    // here ties that name to `pin.url`, so for a tool that has not said so the
    // registry is a different artifact wearing the same name. See `VersionSource`.
    let registry = match tool.version_source {
        VersionSource::RegistryThenGitTag => answer.version.clone(),
        VersionSource::GitTag => None,
    };
    Resolved {
        pin: pin.clone(),
        key_rev,
        attempts,
        commit: Some(commit),
        label,
        registry,
    }
}

/// The resolution `lock` holds for `pin`.
pub(crate) fn of_lock(tool: &Tool, pin: &Pin, lock: &Locked) -> Resolved {
    of_answer(tool, pin, &Answer {
        commit:  lock.commit().clone(),
        tag:     lock.tag().map(str::to_string),
        version: lock.version().map(str::to_string),
    })
}

/// The key an earlier launcher gave `pin` before locks, `tag:<t>` or `v:<v>`,
/// and the resolution that runs what is kept under it: no commit, nothing to
/// build, the tag or the version as its label.
pub(crate) fn kept_from_before(pin: &Pin) -> Option<Resolved> {
    let (key_rev, label) = match &pin.reference {
        Reference::Tag(t) => (format!("tag:{t}"), t.clone()),
        Reference::Version(v) => (format!("v:{v}"), v.clone()),
        _ => return None,
    };
    Some(Resolved {
        pin: pin.clone(),
        key_rev,
        attempts: Vec::new(),
        commit: None,
        label,
        registry: None,
    })
}

/// Ask the remote of `pin` what it resolves to now, inside `deadline`. A rev
/// is its own commit and asks nothing. What a remote answers is read as a full
/// [`Commit`] before anything is built or written for it, and an answer that is
/// none is refused by its line.
pub(crate) fn ask(
    tool: &Tool,
    pin: &Pin,
    sources: &impl crate::ask::SshSources,
    deadline: Duration,
) -> Result<Answer, Unanswered> {
    let (url, short) = (pin.url.as_str(), tool.short);
    let said = match &pin.reference {
        Reference::Rev(r) => {
            return Ok(Answer {
                commit:  Revision::as_written(r),
                tag:     None,
                version: None,
            });
        },
        Reference::Tag(t) => remote::tag(sources, url, t, short, deadline)?,
        Reference::Branch(b) => remote::branch(sources, url, b, short, deadline)?,
        Reference::Version(v) => {
            remote::version_pin(v, short).map_err(Unanswered::NotThere)?;
            let mut tags = Vec::new();
            remote::tags_of(tool.hooks.version_tags, v, &mut tags);
            // A hook naming no tag leaves nothing to ask for, and the remote's
            // answer would then blame the pin. Refuse here, where the hook can
            // be named.
            if tags.is_empty() {
                return Err(Unanswered::NotThere(format!(
                    "the {short} version pin {v} has no tag to build from: this tool's \
                     `version_tags` hook returned an empty list. A version pin resolves \
                     through the tags on {url}, so the hook has to name at least one.",
                )));
            }
            remote::version(sources, url, v, &tags, short, deadline)?
        },
        Reference::Range(text) => {
            match remote::version_pin(text, short).map_err(Unanswered::NotThere)? {
                renki_config::VersionPin::Within(req) => {
                    remote::range(sources, url, &req, tool.hooks.version_tags, short, deadline)?
                },
                renki_config::VersionPin::Exact(_) => {
                    let mut tags = Vec::new();
                    remote::tags_of(tool.hooks.version_tags, text, &mut tags);
                    remote::version(sources, url, text, &tags, short, deadline)?
                },
            }
        },
    };
    match Commit::parse(&said.commit) {
        Outcome::Ok(commit) => {
            Ok(Answer {
                commit:  commit.into(),
                tag:     said.tag,
                version: said.version,
            })
        },
        Outcome::Err(bad) => {
            Err(Unanswered::NotThere(no_commit(
                tool,
                pin,
                &said.commit,
                &bad,
            )))
        },
    }
}

/// The line an answer `text` of the remote of `pin` that is no commit is refused by, `bad` the
/// refusal of it as a [`Commit`].
pub(crate) fn no_commit(
    tool: &Tool,
    pin: &Pin,
    text: &str,
    bad: &impl std::fmt::Display,
) -> String {
    format!(
        "{}: {} answered {text} for {} {}, which is no commit: {bad}",
        tool.short,
        pin.url,
        pin.reference.form(),
        pin.reference.value()
    )
}

/// Record `head` as the last resolution of `branch` on `url`, the offline
/// fallback of a branch that is resolved again on every run.
pub(crate) fn record_resolution(cache_root: &Path, url: &str, branch: &str, head: &Commit) {
    let cache = branch_resolution_path(cache_root, url, branch);
    if let Some(parent) = cache.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(&cache, format!("{}\n{head}\n", unix_now()));
}

/// The last resolution of `branch` on `url`, whatever its age. A record that
/// holds no full commit is none.
pub(crate) fn last_resolution(cache_root: &Path, url: &str, branch: &str) -> Option<Commit> {
    any_resolution(&branch_resolution_path(cache_root, url, branch))
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Forget the recorded resolution of a branch pin, so the next run asks the remote
/// for the branch's tip again. A pin that names no branch has none to forget, and no
/// other branch of the remote loses its own.
///
/// Called when the build of the resolved revision was refused: a refused build says
/// nothing about the tip now, and keeping the resolution held every offline run to a
/// revision that did not build. With the remote out of reach there is no last known
/// revision to fall back to either, which is right, since that revision is the one that
/// did not build and the cache holds nothing for it.
///
/// Only while the record still names `refused`, the revision that was refused: another
/// launcher that resolved the branch again while this one built has recorded a tip of its
/// own, and that one stays.
pub(crate) fn forget_resolution(pin: &Pin, cache_root: &Path, refused: &str) {
    if let Reference::Branch(b) = &pin.reference {
        let path = branch_resolution_path(cache_root, &pin.url, b);
        if any_resolution(&path).is_some_and(|head| head.as_str() == refused) {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// The recorded resolution whatever its age, for the case where asking the
/// remote is not possible.
fn any_resolution(path: &Path) -> Option<Commit> {
    read_resolution(path).map(|(_, head)| head)
}

fn read_resolution(path: &Path) -> Option<(u64, Commit)> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut lines = text.lines();
    let ts: u64 = lines.next()?.trim().parse().ok()?;
    match Commit::parse(lines.next()?.trim()) {
        Outcome::Ok(head) => Some((ts, head)),
        Outcome::Err(_) => None,
    }
}

pub(crate) fn ls_remote_head(url: &str, branch: &str) -> Result<String, String> {
    ls_remote_head_from(
        &crate::ask::ThisProcess,
        url,
        branch,
        crate::ask::ASK_DEADLINE,
    )
}

/// The head of `branch` on `url`, with one `deadline` over reading how ssh is
/// configured and the listing both, so the listing gets what the read left.
pub(crate) fn ls_remote_head_from(
    sources: &impl crate::ask::SshSources,
    url: &str,
    branch: &str,
    deadline: std::time::Duration,
) -> Result<String, String> {
    let started = std::time::Instant::now();
    // The full ref, because a bare name also matches `refs/tags/<name>` and
    // which one wins is then down to the order the remote lists them. Built
    // once and used for both the argument and the message, so the message
    // cannot describe a different question than the one that was asked.
    let refspec = format!("refs/heads/{branch}");
    let what = format!("git ls-remote {url} {refspec}");
    let mut git = crate::ask::quiet_git(sources, deadline);
    git.args(["ls-remote", url, &refspec]);
    let out = crate::ask::run_within(git, deadline.saturating_sub(started.elapsed()), &what)?;
    if !out.status.success() {
        return Err(format!(
            "{what} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let sha = text
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or("")
        .to_string();
    if sha.len() < 7 {
        return Err(format!(
            "branch '{branch}' not found on {url} (ls-remote returned no rev)"
        ));
    }
    Ok(sha)
}

/// Delete branch resolutions no build could still want.
///
/// One file per url and branch, seventy bytes each, and nothing removed them:
/// a repo that once tracked a branch left one behind for good.
///
/// The window is the build cache's. A resolution is never taken as the branch's
/// current tip, since the remote is asked on every run of a branch that follows
/// its head, and the offline fallback reads it at any age on purpose: a revision
/// that was the tip yesterday is very probably still built and sitting in the
/// cache, and running from it beats refusing to run. `retention` is the honest
/// bound: past it the collector has taken the build the resolution names, so
/// falling back to it would name a revision that has to be fetched and rebuilt
/// anyway, which is what asking the remote already does, and does better.
///
/// Best-effort, like every other sweep here: failing to remove one costs a
/// seventy-byte file and must never fail a run.
pub(crate) fn sweep_branch_resolutions(cache_root: &Path, retention: Duration) {
    let Ok(entries) = std::fs::read_dir(cache_root.join("branch-resolutions")) else {
        return;
    };
    let now = std::time::SystemTime::now();
    for entry in entries.flatten() {
        let stale = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| now.duration_since(t).ok())
            .is_some_and(|age| age > retention);
        if stale {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

pub(crate) fn branch_resolution_path(
    cache_root: &Path,
    url: &str,
    branch: &str,
) -> std::path::PathBuf {
    let mut h = Fnv::new();
    h.write_field(url);
    h.write_field(branch);
    cache_root.join("branch-resolutions").join(h.hex())
}

#[cfg(test)]
#[path = "pin_tests.rs"]
mod tests;
