//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! `pin update`: the pin resolved again, and the lock moved to it once the engine for it is had.
//!
//! The engine is had as a run has it, kept, read or built, with the build handed in as a function
//! so a test builds nothing. It is never run. A refused build leaves the lock as it was.

use std::path::Path;

use crate::ask::SshSources;
use crate::lock::Locked;
use crate::pin;
use crate::remote::Unanswered;
use crate::resolution::{Asking, Build, PinAt, Run, asked, wrote};
use crate::say::Say;
use crate::tool::Tool;

/// The label a lock names its engine by: its tag where it has one, else its commit.
fn label(lock: &Locked) -> &str {
    lock.tag().unwrap_or(lock.commit().as_str())
}

/// Resolve the pin of `at` again and move its lock to the answer, the line to say on success.
///
/// Where the lock already holds the commit the pin resolves to, nothing is built and nothing is
/// written. Where it differs, the engine for the new commit is had first, and the lock is written
/// only after. A pin from a layer git does not track has no lock to move, and a lock that does not
/// read is written again.
///
/// # Errors
///
/// A pin from an untracked layer, a remote that cannot be asked or holds nothing the pin names,
/// a build that was refused, and a lock that could not be written, each as the line to say.
pub(crate) fn updated(
    tool: &Tool,
    at: &PinAt,
    cache_root: &Path,
    root: &Path,
    asking: &Asking<'_, impl SshSources>,
    say: &impl Say,
    mut build: impl Build,
) -> Result<String, String> {
    let (sources, deadline) = (asking.sources, asking.deadline);
    let (pin, short) = (&at.pin, tool.short);
    let (form, value) = (pin.reference.form(), pin.reference.value());
    let lock = at.lock.display().to_string();
    if let Some(file) = &at.untracked {
        return Err(format!(
            "{short}: the pin {form} {value} is from {file}, which git does not track, so there \
             is no lock of it to move"
        ));
    }
    let held = Locked::read(&at.lock).ok().flatten();
    let answer = match asked(tool, pin, cache_root, sources, deadline) {
        Ok(answer) => answer,
        Err(Unanswered::NotThere(line)) => return Err(line),
        Err(Unanswered::Unasked(why)) => {
            return Err(format!(
                "{short}: {} could not be asked for {form} {value} ({why}), so {lock} is left as \
                 it is",
                pin.url
            ));
        },
    };
    let resolved = pin::of_answer(tool, pin, &answer);
    let same = held.as_ref().filter(|l| l.is_of(&pin.reference, &pin.url));
    if let Some(l) = same
        && *l.commit() == answer.commit
    {
        return Ok(format!(
            "{short}: {lock} already holds the newest of {form} {value}, {} at {}",
            label(l),
            l.commit()
        ));
    }
    let toolchain = crate::cache::rustc_fingerprint(Some(root));
    let run = Run {
        tool,
        pin,
        cache_root,
        root,
        toolchain: &toolchain,
        built: &at.built,
        say,
    };
    let new_label = resolved.label().to_string();
    let built = run.have(resolved, &mut build).map_err(|e| {
        let still = match &held {
            Some(l) => format!("{lock} still holds {} at {}", label(l), l.commit()),
            None => "no lock was written".to_string(),
        };
        format!(
            "{}\n{short}: {new_label} at {} did not build, so {still}",
            e.into_message(),
            answer.commit
        )
    })?;
    let new_label = built.resolved.label();
    let locked = Locked::new(
        pin.reference.clone(),
        &pin.url,
        answer.commit.clone(),
        answer.tag,
        answer.version,
    );
    let written = locked.write(&at.lock, short);
    if written.is_ok()
        && let Some(l) = same
    {
        return Ok(format!(
            "{short}: {lock} moved from {} at {} to {new_label} at {}",
            label(l),
            l.commit(),
            answer.commit
        ));
    }
    let failed = written.is_err();
    let line = wrote(
        short,
        &lock,
        &locked,
        held.as_ref(),
        built.resolved.label(),
        written,
    );
    if failed { Err(line) } else { Ok(line) }
}

#[cfg(test)]
#[path = "pin_update_tests.rs"]
mod tests;
