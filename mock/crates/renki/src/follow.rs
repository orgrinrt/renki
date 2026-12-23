//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! Following a line: the ask of newer engines a run makes once a day, the record
//! of each ask, and the one line a run says of it.
//!
//! The clock and the remote's sources are handed in, so a test takes the day and
//! the answer through the seam and never waits or sets the machine's clock.

use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use notko::Outcome;
use renki_config::{Commit, Version, VersionPin};

use crate::ask::SshSources;
use crate::hash::Fnv;
use crate::lock::Locked;
use crate::manifest::{Pin, Reference};
use crate::remote;
use crate::resolution::PinAt;
use crate::revision::Revision;
use crate::tool::Tool;

/// The seconds in a day, the time between two asks of one pin.
pub(crate) const DAY: u64 = 24 * 60 * 60;

/// Whether `reference` follows a line: a version, a range or a branch. A tag and a rev name
/// one commit, and nothing newer is theirs.
pub(crate) fn follows(reference: &Reference) -> bool {
    matches!(
        reference,
        Reference::Version(_) | Reference::Range(_) | Reference::Branch(_)
    )
}

/// The pin and the locked commit an ask was made for, no commit for the engine
/// an earlier launcher kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Asked {
    form:   String,
    value:  String,
    url:    String,
    commit: Option<Revision>,
}

impl Asked {
    /// What an ask of `pin` against the lock holding `commit` is made for.
    pub(crate) fn new(pin: &Pin, commit: Option<&Revision>) -> Asked {
        Asked {
            form:   pin.reference.form().to_string(),
            value:  pin.reference.value().to_string(),
            url:    pin.url.clone(),
            commit: commit.cloned(),
        }
    }
}

/// What an ask of the remote found, and when it ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Record {
    /// The pin and the locked commit the ask was made for.
    pub(crate) of:            Asked,
    /// When the ask ran, in unix seconds.
    pub(crate) asked:         u64,
    /// Whether the remote answered.
    pub(crate) answered:      bool,
    /// When the last ask that was answered ran, in unix seconds: this one, or
    /// one before it whose findings this one keeps. None where none ever was.
    pub(crate) known:         Option<u64>,
    /// The highest newer version the pin's requirement matches, or empty.
    pub(crate) newer_inside:  String,
    /// The highest newer version it does not match, or empty.
    pub(crate) newer_outside: String,
    /// A branch's head where it is past the lock.
    pub(crate) newer_head:    Option<Commit>,
}

impl Record {
    /// The record as the text [`Record::parse`] reads back, one `key=value` line each.
    pub(crate) fn render(&self) -> String {
        format!(
            "form={}\nvalue={}\nurl={}\ncommit={}\nasked={}\nanswered={}\nnewer_inside={}\n\
             newer_outside={}\nnewer_head={}\nknown={}\n",
            self.of.form,
            self.of.value,
            self.of.url,
            self.of.commit.as_ref().map_or("", Revision::as_str),
            self.asked,
            if self.answered { "yes" } else { "no" },
            self.newer_inside,
            self.newer_outside,
            self.newer_head.as_ref().map_or("", Commit::as_str),
            self.known_text()
        )
    }

    /// When the last answered ask ran, as a line writes it.
    pub(crate) fn known_text(&self) -> String {
        self.known
            .map_or_else(|| "never".to_string(), |then| then.to_string())
    }

    /// The record `text` holds, or `None` where it is not one this writes.
    pub(crate) fn parse(text: &str) -> Option<Record> {
        let mut lines = text.lines();
        let mut value = |key: &str| lines.next()?.strip_prefix(key)?.strip_prefix('=');
        let of = Asked {
            form:   value("form")?.to_string(),
            value:  value("value")?.to_string(),
            url:    value("url")?.to_string(),
            commit: match value("commit")? {
                "" => None,
                text => Some(Revision::as_written(text)),
            },
        };
        let asked = value("asked")?.parse().ok()?;
        let answered = match value("answered")? {
            "yes" => true,
            "no" => false,
            _ => return None,
        };
        let newer_inside = value("newer_inside")?.to_string();
        let newer_outside = value("newer_outside")?.to_string();
        let newer_head = match value("newer_head")? {
            "" => None,
            text => {
                match Commit::parse(text) {
                    Outcome::Ok(head) => Some(head),
                    Outcome::Err(_) => return None,
                }
            },
        };
        // An earlier launcher writes no such line, and knew what it found when it asked.
        let known = match value("known") {
            Some("never") => None,
            Some(then) => Some(then.parse().ok()?),
            None => answered.then_some(asked),
        };
        Some(Record {
            of,
            asked,
            answered,
            known,
            newer_inside,
            newer_outside,
            newer_head,
        })
    }

    /// Whether an ask is due at `now`: none was made, a day has gone by, or the clock stands
    /// before the ask, which a record cannot be trusted past.
    pub(crate) fn due(held: Option<&Record>, now: u64) -> bool {
        held.is_none_or(|r| r.asked > now || now - r.asked >= DAY)
    }
}

/// `lock` made canonical by the file system. A lock not yet written is its directory made
/// canonical with its own name, so the path a record is named by is the one the lock will have.
fn canonical(lock: &Path) -> Option<PathBuf> {
    std::fs::canonicalize(lock).ok().or_else(|| {
        let directory = lock.parent().filter(|p| !p.as_os_str().is_empty());
        let directory = std::fs::canonicalize(directory.unwrap_or(Path::new("."))).ok()?;
        Some(directory.join(lock.file_name()?))
    })
}

/// Where the record of the lock at `lock` is kept under `state_root`: one per lock, named by the
/// lock's path made canonical, so a lock reached by two paths keeps one. `None` where no
/// directory of the lock can be made canonical.
pub(crate) fn record_path(state_root: &Path, lock: &Path) -> Option<PathBuf> {
    let mut h = Fnv::new();
    h.write_bytes(canonical(lock)?.as_os_str().as_bytes());
    Some(state_root.join("follows").join(h.hex()))
}

/// The record of the lock at `lock` where it was made for `pin` and the locked `commit`, `None`
/// where there is none, it does not read, or it is of another pin or another locked commit.
pub(crate) fn held(
    state_root: &Path,
    lock: &Path,
    pin: &Pin,
    commit: Option<&Revision>,
) -> Option<Record> {
    let record = Record::parse(&std::fs::read_to_string(record_path(state_root, lock)?).ok()?)?;
    (record.of == Asked::new(pin, commit)).then_some(record)
}

/// Write `record` to `path`, to a scratch file beside it renamed over it.
pub(crate) fn write(path: &Path, record: &Record) -> Result<(), String> {
    let parent = path.parent().ok_or("the record has no directory")?;
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let scratch = path.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&scratch, record.render()).map_err(|e| e.to_string())?;
    std::fs::rename(&scratch, path).map_err(|e| {
        let _ = std::fs::remove_file(&scratch);
        e.to_string()
    })
}

/// What a pin stands at: the commit it resolved to, and its version where it has one.
pub(crate) struct Standing<'a> {
    pub(crate) commit:  Option<&'a Revision>,
    pub(crate) version: Option<&'a str>,
}

/// Ask the remote now what is newer than `standing` for `pin`, inside `deadline`. `None` for a
/// pin that follows nothing. A remote that cannot be asked, or a lock holding no version to
/// compare, is a record that was not answered, and it keeps what `before`, the record held of
/// the same pin and commit, knew. A branch head is read as a [`Commit`] before it
/// is kept: one that is none is the line a run refuses such an answer by, and no record.
pub(crate) fn ask(
    tool: &Tool,
    pin: &Pin,
    standing: &Standing<'_>,
    before: Option<Record>,
    sources: &impl SshSources,
    now: u64,
    deadline: Duration,
) -> Result<Option<Record>, String> {
    let of = Asked::new(pin, standing.commit);
    let mut record = Record {
        of:            of.clone(),
        asked:         now,
        answered:      false,
        known:         None,
        newer_inside:  String::new(),
        newer_outside: String::new(),
        newer_head:    None,
    };
    let (url, short) = (pin.url.as_str(), tool.short);
    match &pin.reference {
        Reference::Branch(b) => {
            if let Ok(answer) = remote::branch(sources, url, b, short, deadline) {
                let head = match Commit::parse(&answer.commit) {
                    Outcome::Ok(head) => head,
                    Outcome::Err(bad) => {
                        return Err(crate::pin::no_commit(tool, pin, &answer.commit, &bad));
                    },
                };
                record.answered = true;
                if standing.commit.and_then(Revision::commit) != Some(&head) {
                    record.newer_head = Some(head);
                }
            }
        },
        Reference::Version(text) | Reference::Range(text) => {
            let requirement = match VersionPin::parse(text) {
                Outcome::Ok(VersionPin::Within(r)) => Some(r),
                _ => None,
            };
            let held = standing.version.unwrap_or(text);
            if let Outcome::Ok(locked) = Version::parse(held)
                && let Ok(newer) = remote::newer(
                    sources,
                    url,
                    requirement.as_ref(),
                    &locked,
                    tool.hooks.version_tags,
                    deadline,
                )
            {
                record.answered = true;
                record.newer_inside = newer.inside.unwrap_or_default();
                record.newer_outside = newer.outside.unwrap_or_default();
            }
        },
        Reference::Tag(_) | Reference::Rev(_) => return Ok(None),
    }
    if record.answered {
        record.known = Some(now);
        return Ok(Some(record));
    }
    Ok(Some(match before.filter(|b| b.of == of) {
        Some(before) => {
            Record {
                asked: now,
                answered: false,
                ..before
            }
        },
        None => record,
    }))
}

/// The one line a run says of `record`, or `None` where nothing newer was found. A version
/// inside the requirement is said before one outside it.
pub(crate) fn notice(tool: &Tool, pin: &Pin, lock: &Path, record: &Record) -> Option<String> {
    let (short, value, lock) = (tool.short, pin.reference.value(), lock.display());
    if !record.newer_inside.is_empty() {
        return Some(format!(
            "{short}: {} is out, inside {value}; `{short} pin update` moves {lock} to it",
            record.newer_inside
        ));
    }
    if !record.newer_outside.is_empty() {
        return Some(format!(
            "{short}: {} is out, outside {value}; the pin itself has to change for it",
            record.newer_outside
        ));
    }
    if let Some(head) = &record.newer_head {
        return Some(format!(
            "{short}: {value} on {} is at {head}, past what {lock} holds; `{short} pin update` moves \
             {lock} to it",
            pin.url
        ));
    }
    None
}

/// What a run says of newer engines, the ask made where it is due: the pin follows a line, comes
/// from a layer git tracks, the run is no build script's, the lock holds the pin and the day's
/// ask was not made. The ask is recorded whether or not the remote answered, and a failed ask
/// says nothing.
pub(crate) fn daily(
    tool: &Tool,
    at: &PinAt,
    state_root: &Path,
    in_a_build_script: bool,
    sources: &impl SshSources,
    now: u64,
    deadline: Duration,
) -> Option<String> {
    let pin = &at.pin;
    if at.untracked.is_some() || in_a_build_script || !follows(&pin.reference) {
        return None;
    }
    let locked = Locked::read(&at.lock)
        .ok()
        .flatten()
        .filter(|l| l.is_of(&pin.reference, &pin.url))?;
    let path = record_path(state_root, &at.lock)?;
    let before = held(state_root, &at.lock, pin, Some(locked.commit()));
    if !Record::due(before.as_ref(), now) {
        return None;
    }
    let standing = Standing {
        commit:  Some(locked.commit()),
        version: locked.version(),
    };
    // An answer that is no commit is said and leaves no record.
    let record = match ask(tool, pin, &standing, before, sources, now, deadline) {
        Ok(Some(record)) => record,
        Ok(None) => return None,
        Err(line) => return Some(line),
    };
    // A record that cannot be written costs the ask again on the next run, and says nothing.
    let _ = write(&path, &record);
    // What a failed ask keeps was said the day it was found.
    if !record.answered {
        return None;
    }
    notice(tool, pin, &at.lock, &record)
}

#[cfg(test)]
#[path = "follow_tests.rs"]
mod tests;
