//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! `pin build`: have the pin's own engine and wait for it, never one standing in.
//!
//! With the text of a lock after it, it is the build a run started apart: that
//! resolution is built and no other, no lock is written, and a failure is marked
//! for the runs after it.

use std::path::Path;

use crate::apart::Apart;
use crate::ask::SshSources;
use crate::lock::Locked;
use crate::pin;
use crate::pin_source::PinSource;
use crate::registry::{Ran, had_apart, key_of};
use crate::resolution::{Asking, Build, Built, Had, PinAt, Run, resolved_and_built};
use crate::say::Say;
use crate::stand_in::Wait;
use crate::tool::Tool;

/// The verb after the pin's query.
pub(crate) const VERB: &str = "build";

/// Where the pin's engine is had, and for which pin: what both ways of having it read.
pub(crate) struct Having<'h, S> {
    pub(crate) tool:       &'h Tool,
    pub(crate) at:         &'h PinAt,
    pub(crate) source:     PinSource,
    pub(crate) cache_root: &'h Path,
    pub(crate) state_root: &'h Path,
    pub(crate) root:       &'h Path,
    pub(crate) workdir:    &'h Path,
    pub(crate) say:        &'h S,
}

impl<S: Say> Having<'_, S> {
    /// The pin's engine had as a run with nothing to stand in has it, its lock
    /// written where such a run writes it, and the line to say.
    pub(crate) fn waited_for(
        &self,
        asking: &Asking<'_, impl SshSources>,
        build: impl Build,
    ) -> Result<String, String> {
        let before = key_of(self.state_root, self.root);
        let built = resolved_and_built(
            self.tool,
            self.at,
            self.cache_root,
            self.root,
            asking,
            self.say,
            build,
        )?;
        self.recorded(&built, before.as_deref());
        Ok(format!(
            "{}: the pin {} {} has its engine, {} at {}",
            self.tool.short,
            self.at.pin.reference.form(),
            self.at.pin.reference.value(),
            built.resolved.label(),
            built.resolved.commit_text()
        ))
    }

    /// The engine of the resolution `text` holds had, for a run that started this
    /// build apart and is gone. A failure at `now` is marked, and what a refused
    /// build left is removed.
    pub(crate) fn handed(&self, text: &str, now: u64, mut build: impl Build) -> Result<(), String> {
        let (tool, pin) = (self.tool, &self.at.pin);
        let locked =
            Locked::parse(text).map_err(|bad| format!("the resolution handed over: {bad}"))?;
        if !locked.is_of(&pin.reference, &pin.url) {
            return Err(format!(
                "{}: the resolution handed over is of {} {}, and the pin is {} {} now, so nothing \
                 is built",
                tool.short,
                locked.reference().form(),
                locked.reference().value(),
                pin.reference.form(),
                pin.reference.value()
            ));
        }
        let before = key_of(self.state_root, self.root);
        let run = Run {
            tool,
            pin,
            cache_root: self.cache_root,
            root: self.root,
            built: &self.at.built,
            say: self.say,
        };
        let resolved = pin::of_lock(tool, pin, &locked);
        let source = run.source();
        let apart = Apart::of(&run.cache(), &source.key(&resolved));
        match run.have(&locked, &mut build, &Wait).map(Had::pinned) {
            Ok(built) => {
                self.recorded(&built, before.as_deref());
                apart.forget();
                Ok(())
            },
            Err(e) => {
                if e.is_refused() {
                    for key in source.keys(&resolved) {
                        crate::cache::drop_unbuilt(tool, &run.cache(), &key);
                    }
                }
                apart.failed(now);
                Err(e.into_message())
            },
        }
    }

    /// Tell the registry of an engine had and not run.
    fn recorded(&self, built: &Built, before: Option<&str>) {
        let ran = Ran {
            root: self.root,
            workdir: self.workdir,
            pin: &self.at.pin,
            source: self.source,
            untracked: self.at.untracked.is_some(),
            built,
        };
        had_apart(self.state_root, &ran, before);
    }
}

#[cfg(test)]
#[path = "pin_build_tests.rs"]
mod tests;
