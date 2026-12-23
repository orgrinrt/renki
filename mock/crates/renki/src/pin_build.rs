//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! `pin build`: have the pin's own engine and wait for it, never one standing in.
//!
//! The build a run starts apart is the same with a [`Want`] in place of the pin
//! resolved anew: that resolution is built and no other, and no lock is written.

use std::path::Path;

use crate::apart::{Apart, Want};
use crate::ask::SshSources;
use crate::lock::Locked;
use crate::pin;
use crate::pin_source::PinSource;
use crate::registry::{Ran, had_apart};
use crate::resolution::{Asking, Build, Built, Had, PinAt, Run, refused, resolved_and_built};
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
        let wanted = crate::now_millis();
        let built = resolved_and_built(
            self.tool,
            self.at,
            self.cache_root,
            self.root,
            asking,
            self.say,
            build,
        )?;
        self.recorded(&built, wanted);
        Ok(format!(
            "{}: the pin {} {} has its engine, {} at {}",
            self.tool.short,
            self.at.pin.reference.form(),
            self.at.pin.reference.value(),
            built.resolved.label(),
            built.resolved.commit_text()
        ))
    }

    /// The engine `want` names had, for a run that is gone, or why not. A want
    /// that is not of the pin the checkout holds now is one it has moved on from,
    /// and is no failure. What a refused build left is removed. `apart` is where the
    /// checkout says what it wants, asked again when the engine is had.
    pub(crate) fn wanted(
        &self,
        want: &Want,
        apart: &Apart,
        asking: &Asking<'_, impl SshSources>,
        mut build: impl Build,
    ) -> Result<(), String> {
        let (tool, pin) = (self.tool, &self.at.pin);
        let locked = Locked::parse(&want.text)
            .map_err(|bad| format!("{}: the resolution asked for: {bad}", tool.short))?;
        if !locked.is_of(&pin.reference, &pin.url) {
            self.say.say(&format!(
                "{}: the resolution asked for is of {} {}, and the pin is {} {} now, so nothing is \
                 built",
                tool.short,
                locked.reference().form(),
                locked.reference().value(),
                pin.reference.form(),
                pin.reference.value()
            ));
            return Ok(());
        }
        let run = Run {
            tool,
            pin,
            cache_root: self.cache_root,
            root: self.root,
            built: &self.at.built,
            say: self.say,
        };
        match run.have(&locked, &mut build, &Wait).map(Had::pinned) {
            Ok(built) => {
                self.recorded(&built, apart.asked_last(want));
                Ok(())
            },
            Err(e) => {
                if e.is_refused() {
                    let resolved = pin::of_lock(tool, pin, &locked);
                    for key in run.source().keys(&resolved) {
                        crate::cache::drop_unbuilt(tool, &run.cache(), &key);
                    }
                }
                let of_the_lock = self.at.untracked.is_none()
                    && Locked::read(&self.at.lock).is_ok_and(|held| {
                        held.is_some_and(|held| {
                            held.is_of(&pin.reference, &pin.url) && held.commit() == locked.commit()
                        })
                    });
                Err(if of_the_lock {
                    refused(tool, self.at, &locked, self.cache_root, asking, e)
                } else {
                    e.into_message()
                })
            },
        }
    }

    /// Tell the registry of an engine had and not run, wanted at `wanted`.
    fn recorded(&self, built: &Built, wanted: u64) {
        let ran = Ran {
            root: self.root,
            workdir: self.workdir,
            pin: &self.at.pin,
            source: self.source,
            untracked: self.at.untracked.is_some(),
            wanted,
            built,
        };
        had_apart(self.state_root, &ran);
    }
}

#[cfg(test)]
#[path = "pin_build_tests.rs"]
mod tests;
