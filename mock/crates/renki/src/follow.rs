//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! Following a line: the ask of newer engines a run makes once a day, the record
//! of each ask, and the one line a run says of it.
//!
//! The clock and the remote's sources are handed in, so a test takes the day and
//! the answer through the seam and never waits or sets the machine's clock.

use std::path::{Path, PathBuf};
use std::time::Duration;

use notko::Outcome;
use renki_config::{Version, VersionPin};

use crate::ask::SshSources;
use crate::hash::Fnv;
use crate::lock::Locked;
use crate::manifest::{Pin, Reference};
use crate::remote;
use crate::resolution::PinAt;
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

/// What an ask of the remote found, and when it ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Record {
    /// When the ask ran, in unix seconds.
    pub(crate) asked:         u64,
    /// Whether the remote answered.
    pub(crate) answered:      bool,
    /// The highest newer version the pin's requirement matches, or empty.
    pub(crate) newer_inside:  String,
    /// The highest newer version it does not match, or empty.
    pub(crate) newer_outside: String,
    /// A branch's head where it is past the lock, or empty.
    pub(crate) newer_head:    String,
}

impl Record {
    /// The record as the text [`Record::parse`] reads back, one `key=value` line each.
    pub(crate) fn render(&self) -> String {
        format!(
            "asked={}\nanswered={}\nnewer_inside={}\nnewer_outside={}\nnewer_head={}\n",
            self.asked,
            if self.answered { "yes" } else { "no" },
            self.newer_inside,
            self.newer_outside,
            self.newer_head
        )
    }

    /// The record `text` holds, or `None` where it is not one this writes.
    pub(crate) fn parse(text: &str) -> Option<Record> {
        let mut lines = text.lines();
        let mut value = |key: &str| lines.next()?.strip_prefix(key)?.strip_prefix('=');
        let asked = value("asked")?.parse().ok()?;
        let answered = match value("answered")? {
            "yes" => true,
            "no" => false,
            _ => return None,
        };
        let newer_inside = value("newer_inside")?.to_string();
        let newer_outside = value("newer_outside")?.to_string();
        let newer_head = value("newer_head")?.to_string();
        Some(Record {
            asked,
            answered,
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

/// Where the record of `pin` is kept under `state_root`: one per url and pin text.
pub(crate) fn record_path(state_root: &Path, pin: &Pin) -> PathBuf {
    let mut h = Fnv::new();
    h.write_field(&pin.url);
    h.write_field(pin.reference.form());
    h.write_field(pin.reference.value());
    state_root.join("follows").join(h.hex())
}

/// The record at `path`, `None` where there is none or it does not read.
pub(crate) fn read(path: &Path) -> Option<Record> {
    Record::parse(&std::fs::read_to_string(path).ok()?)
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
    pub(crate) commit:  &'a str,
    pub(crate) version: Option<&'a str>,
}

/// Ask the remote now what is newer than `standing` for `pin`, inside `deadline`. `None` for a
/// pin that follows nothing. A remote that cannot be asked, or a lock holding no version to
/// compare, is a record that was not answered.
pub(crate) fn ask(
    tool: &Tool,
    pin: &Pin,
    standing: &Standing<'_>,
    sources: &impl SshSources,
    now: u64,
    deadline: Duration,
) -> Option<Record> {
    let mut record = Record {
        asked:         now,
        answered:      false,
        newer_inside:  String::new(),
        newer_outside: String::new(),
        newer_head:    String::new(),
    };
    let (url, short) = (pin.url.as_str(), tool.short);
    match &pin.reference {
        Reference::Branch(b) => {
            if let Ok(answer) = remote::branch(sources, url, b, short, deadline) {
                record.answered = true;
                if answer.commit != standing.commit {
                    record.newer_head = answer.commit;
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
        Reference::Tag(_) | Reference::Rev(_) => return None,
    }
    Some(record)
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
    if !record.newer_head.is_empty() {
        return Some(format!(
            "{short}: {value} on {} is at {}, past what {lock} holds; `{short} pin update` moves \
             {lock} to it",
            pin.url, record.newer_head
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
    let path = record_path(state_root, pin);
    if !Record::due(read(&path).as_ref(), now) {
        return None;
    }
    let standing = Standing {
        commit:  &locked.commit,
        version: locked.version.as_deref(),
    };
    let record = ask(tool, pin, &standing, sources, now, deadline)?;
    // A record that cannot be written costs the ask again on the next run, and says nothing.
    let _ = write(&path, &record);
    notice(tool, pin, &at.lock, &record)
}

#[cfg(test)]
#[path = "follow_tests.rs"]
mod tests;
