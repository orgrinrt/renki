//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! What a remote is asked of a pin: the refs it lists for a tag, a version, a
//! range or a branch, and whether it has one commit. Every question is quiet
//! git inside one deadline, through [`crate::ask`].

use std::path::Path;
use std::time::{Duration, Instant};

use notko::Outcome;
use renki_config::{Requirement, Version, VersionPin};

use crate::ask::{SshSources, quiet_git, run_within};

/// What a remote answered a pin with: the commit, and the tag and version it
/// was found by where the pin names them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Answer {
    pub(crate) commit:  String,
    pub(crate) tag:     Option<String>,
    pub(crate) version: Option<String>,
}

/// Why a pin has no answer: the remote could not be asked, or it was asked and
/// holds nothing the pin names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Unanswered {
    /// The ask failed or passed its deadline, and why.
    Unasked(String),
    /// The remote answered and holds nothing the pin names: the line to say.
    NotThere(String),
}

/// One listing of a remote: each ref with the object it names.
pub(crate) struct Listing {
    rows: Vec<(String, String)>,
}

impl Listing {
    /// The object `name` names, where the remote lists it.
    fn object(&self, name: &str) -> Option<&str> {
        self.rows
            .iter()
            .find(|(_, r)| r == name)
            .map(|(sha, _)| sha.as_str())
    }

    /// The commit of the tag `tag`: the peeled one where the tag is annotated,
    /// else the tag's own.
    pub(crate) fn tag(&self, tag: &str) -> Option<&str> {
        self.object(&format!("refs/tags/{tag}^{{}}"))
            .or_else(|| self.object(&format!("refs/tags/{tag}")))
    }

    /// The head of the branch `branch`.
    pub(crate) fn head(&self, branch: &str) -> Option<&str> {
        self.object(&format!("refs/heads/{branch}"))
    }

    /// The names of the tags listed, each once.
    fn tags(&self) -> Vec<&str> {
        let mut names: Vec<&str> = Vec::new();
        for (_, r) in &self.rows {
            if let Some(name) = r.strip_prefix("refs/tags/") {
                let name = name.strip_suffix("^{}").unwrap_or(name);
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        names
    }
}

/// `git ls-remote <url> <args>`, within `deadline` over reading how ssh is
/// configured and the listing both.
pub(crate) fn ls_remote(
    sources: &impl SshSources,
    url: &str,
    args: &[&str],
    deadline: Duration,
) -> Result<Listing, String> {
    let started = Instant::now();
    let what = format!("git ls-remote {url} {}", args.join(" "));
    let mut git = quiet_git(sources, deadline);
    git.arg("ls-remote");
    if let Some(flags) = args.iter().position(|a| !a.starts_with("--")) {
        git.args(&args[.. flags]).arg(url).args(&args[flags ..]);
    } else {
        git.args(args).arg(url);
    }
    let out = run_within(git, deadline.saturating_sub(started.elapsed()), &what)?;
    if !out.status.success() {
        return Err(format!(
            "{what} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let rows = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| {
            let (sha, name) = l.split_once('\t')?;
            Some((sha.trim().to_string(), name.trim().to_string()))
        })
        .collect();
    Ok(Listing {
        rows,
    })
}

/// The tags `version` is spelled as, into `tags`: what the tool's `version_tags`
/// hook names, or the bare version where it has none.
pub(crate) fn tags_of(
    hook: Option<fn(&str) -> Vec<String>>,
    version: &str,
    tags: &mut Vec<String>,
) {
    match hook {
        Some(f) => tags.extend(f(version)),
        None => tags.push(version.to_string()),
    }
}

/// The commit of the tag `tag` on `url`, asked once of the tag and its peel.
pub(crate) fn tag(
    sources: &impl SshSources,
    url: &str,
    tag: &str,
    short: &str,
    deadline: Duration,
) -> Result<Answer, Unanswered> {
    let (plain, peeled) = (format!("refs/tags/{tag}"), format!("refs/tags/{tag}^{{}}"));
    let listing =
        ls_remote(sources, url, &[&plain, &peeled], deadline).map_err(Unanswered::Unasked)?;
    match listing.tag(tag) {
        Some(commit) => {
            Ok(Answer {
                commit:  commit.to_string(),
                tag:     Some(tag.to_string()),
                version: None,
            })
        },
        None => {
            Err(Unanswered::NotThere(format!(
                "{short}: the tag {tag} is not on {url}"
            )))
        },
    }
}

/// The commit of the exact version `version` on `url`: of `tags`, its
/// spellings in the hook's order, the first the remote has, asked in one listing.
pub(crate) fn version(
    sources: &impl SshSources,
    url: &str,
    version: &str,
    tags: &[String],
    short: &str,
    deadline: Duration,
) -> Result<Answer, Unanswered> {
    let mut refs = Vec::new();
    for t in tags {
        refs.push(format!("refs/tags/{t}"));
        refs.push(format!("refs/tags/{t}^{{}}"));
    }
    let args: Vec<&str> = refs.iter().map(String::as_str).collect();
    let listing = ls_remote(sources, url, &args, deadline).map_err(Unanswered::Unasked)?;
    tags.iter()
        .find_map(|t| {
            listing.tag(t).map(|commit| {
                Answer {
                    commit:  commit.to_string(),
                    tag:     Some(t.clone()),
                    version: Some(version.to_string()),
                }
            })
        })
        .ok_or_else(|| {
            Unanswered::NotThere(format!(
                "{short}: none of the tags {} of version {version} is on {url}",
                tags.join(", ")
            ))
        })
}

/// The highest version on `url` the requirement matches, from one listing of
/// its tags: a tag is a version where, with one leading `v` taken off, it is a
/// `Version` whose own tags include it, and of that version's tags the first in
/// the hook's order the remote has is the one taken.
pub(crate) fn range(
    sources: &impl SshSources,
    url: &str,
    requirement: &Requirement<'_>,
    hook: Option<fn(&str) -> Vec<String>>,
    short: &str,
    deadline: Duration,
) -> Result<Answer, Unanswered> {
    let listing = ls_remote(sources, url, &["--tags"], deadline).map_err(Unanswered::Unasked)?;
    let mut best: Option<(Version<'_>, &str, Vec<String>)> = None;
    for name in listing.tags() {
        let bare = name.strip_prefix('v').unwrap_or(name);
        let Outcome::Ok(v) = Version::parse(bare) else {
            continue;
        };
        let mut spellings = Vec::new();
        tags_of(hook, bare, &mut spellings);
        if !spellings.iter().any(|t| t == name) || !requirement.matches(&v) {
            continue;
        }
        if best.as_ref().is_none_or(|(b, ..)| v > *b) {
            best = Some((v, bare, spellings));
        }
    }
    let none = || {
        Unanswered::NotThere(format!(
            "{short}: no tag on {url} is a version inside {}",
            requirement.as_str()
        ))
    };
    let (_, bare, spellings) = best.ok_or_else(none)?;
    spellings
        .iter()
        .find_map(|t| {
            listing.tag(t).map(|commit| {
                Answer {
                    commit:  commit.to_string(),
                    tag:     Some(t.clone()),
                    version: Some(bare.to_string()),
                }
            })
        })
        .ok_or_else(none)
}

/// The head of `branch` on `url`.
pub(crate) fn branch(
    sources: &impl SshSources,
    url: &str,
    branch: &str,
    short: &str,
    deadline: Duration,
) -> Result<Answer, Unanswered> {
    let refspec = format!("refs/heads/{branch}");
    let listing = ls_remote(sources, url, &[&refspec], deadline).map_err(Unanswered::Unasked)?;
    match listing.head(branch) {
        Some(commit) => {
            Ok(Answer {
                commit:  commit.to_string(),
                tag:     None,
                version: None,
            })
        },
        None => {
            Err(Unanswered::NotThere(format!(
                "{short}: the branch {branch} is not on {url}"
            )))
        },
    }
}

/// The version key's text read as a version pin, or the refusal of it.
pub(crate) fn version_pin<'a>(text: &'a str, short: &str) -> Result<VersionPin<'a>, String> {
    match VersionPin::parse(text) {
        Outcome::Ok(p) => Ok(p),
        Outcome::Err(bad) => Err(format!("{short}: {bad}")),
    }
}

/// Whether `url` answered a fetch of `commit` alone, under protocol version 2,
/// with `not our ref`: the one answer that says the remote never had it.
///
/// The fetch goes into an empty scratch repository under `scratch_in`, inside
/// `deadline`, and the repository is removed after. Every other answer, the
/// commit fetched, any other refusal, the deadline passed, is `false`.
pub(crate) fn lacks_commit(
    sources: &impl SshSources,
    url: &str,
    commit: &str,
    scratch_in: &Path,
    deadline: Duration,
) -> bool {
    let started = Instant::now();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    let scratch = scratch_in.join(format!("lost-commit-{}-{nanos}", std::process::id()));
    if std::fs::create_dir_all(&scratch).is_err() {
        return false;
    }
    let lacks = (|| {
        let mut init = std::process::Command::new("git");
        init.args(["init", "-q", "--bare"]).arg(&scratch);
        let what = format!("git init {}", scratch.display());
        let made = run_within(init, deadline.saturating_sub(started.elapsed()), &what).ok()?;
        if !made.status.success() {
            return None;
        }
        let what = format!("git fetch {url} {commit}");
        let mut git = quiet_git(sources, deadline.saturating_sub(started.elapsed()));
        git.current_dir(&scratch).args([
            "-c",
            "protocol.version=2",
            "fetch",
            "--depth=1",
            "--no-tags",
            url,
            commit,
        ]);
        let out = run_within(git, deadline.saturating_sub(started.elapsed()), &what).ok()?;
        Some(!out.status.success() && String::from_utf8_lossy(&out.stderr).contains("not our ref"))
    })()
    .unwrap_or(false);
    let _ = std::fs::remove_dir_all(&scratch);
    lacks
}

#[cfg(test)]
#[path = "remote_tests.rs"]
mod tests;
