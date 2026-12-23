//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! What a resolution does where the pin's engine is not kept: wait for a build
//! of it, or run an engine had before in its place while it is built apart.
//!
//! An engine had before is read from the registry's rows, the checkout's own
//! first and then those of the repository's other checkouts. Which of them may
//! stand in is decided here and nowhere else.

use std::convert::Infallible;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::apart::Apart;
use crate::cache::BuildLock;
use crate::checkouts::{Checkouts, whole};
use crate::lock::Locked;
use crate::manifest::{Pin, Reference};
use crate::pin::Resolved;
use crate::registry::{Consumer, Registry, is_build_key, registry_path};
use crate::resolution::{Built, Run};
use crate::revision::Revision;
use crate::say::Say;
use crate::start::EngineFrom;
use crate::tool::Tool;

/// What is done where the pin's engine is not kept.
pub(crate) trait Unkept {
    /// What may be had in the engine's place, a type with no value where
    /// nothing may.
    type Engine;

    /// What stands in for the engine `wanted`, or none, and it is built here.
    fn unkept(&self, run: &Run<'_, impl Say>, wanted: &Wanted<'_>) -> Option<Self::Engine>;

    /// What stands in where the remote could not be asked, `why` the reason, and
    /// nothing else resolves the pin.
    fn unasked(&self, run: &Run<'_, impl Say>, why: &str) -> Option<Self::Engine>;
}

/// The engine a run wants and has not: its resolution, as a lock holds it, the
/// key of its build from git, and the toolchain in that key.
pub(crate) struct Wanted<'w> {
    pub(crate) locked:    &'w Locked,
    pub(crate) key:       &'w str,
    pub(crate) toolchain: &'w str,
}

/// Wait for the pin's own engine: nothing ever stands in for it.
pub(crate) struct Wait;

impl Unkept for Wait {
    type Engine = Infallible;

    fn unkept(&self, _: &Run<'_, impl Say>, _: &Wanted<'_>) -> Option<Infallible> {
        None
    }

    fn unasked(&self, _: &Run<'_, impl Say>, _: &str) -> Option<Infallible> {
        None
    }
}

/// An engine had before that stands in for the pin's, with the resolution it was
/// had for and not the pin's.
#[derive(Debug)]
pub(crate) struct StandIn(pub(crate) Built);

/// How a build apart is started: by [`Apart::start`] in a run, by a test's own in
/// a test.
pub(crate) trait Start: Fn(&Apart, &Tool, &Path, BuildLock) -> Result<(), String> {}

impl<F: Fn(&Apart, &Tool, &Path, BuildLock) -> Result<(), String>> Start for F {}

/// Let an engine had before stand in, and build the pin's apart.
pub(crate) struct StandsIn<'s, F> {
    /// Where the registry is.
    pub(crate) state_root: &'s Path,
    /// Whether a layer git does not track holds the pin.
    pub(crate) untracked:  bool,
    /// Whether anything stands in on this run: not inside a build script, and not
    /// for a tool that has no verb to start.
    pub(crate) able:       bool,
    /// The time now.
    pub(crate) now:        SystemTime,
    /// How the build is started.
    pub(crate) start:      F,
}

/// Which pins an engine may have been had for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum For {
    /// The very pin of now.
    ThePin,
    /// Any pin a layer git tracks holds, where this one is held by such a layer too.
    AnyTracked,
}

impl<F: Start> Unkept for StandsIn<'_, F> {
    type Engine = StandIn;

    fn unkept(&self, run: &Run<'_, impl Say>, wanted: &Wanted<'_>) -> Option<StandIn> {
        let had = self.had_before(run, wanted.toolchain, For::AnyTracked)?;
        let (short, verb) = (run.tool.short, run.tool.pin_query.unwrap_or_default());
        let at = had.0.resolved.commit_text();
        let (ask, running) = (
            format!("`{short} {verb} {}`", crate::pin_build::VERB),
            format!("running the engine at {at}"),
        );
        let doing = match self.set_building(run, wanted) {
            Building::UnderWay => {
                format!("which is being built; {running} until it is; {ask} waits for it")
            },
            Building::Failed(log) => {
                format!(
                    "which did not build ({} says why); {running}; {ask} tries again",
                    log.display()
                )
            },
            Building::NotStarted(why) => {
                format!("which could not be set building ({why}); {running}; {ask} builds it")
            },
        };
        run.say.say(&format!(
            "{short}: the pin {} {} is at {}, {doing}",
            run.pin.reference.form(),
            run.pin.reference.value(),
            wanted.locked.commit()
        ));
        Some(had)
    }

    fn unasked(&self, run: &Run<'_, impl Say>, why: &str) -> Option<StandIn> {
        if !self.able {
            return None;
        }
        let source = run.source();
        let had = self.had_before(run, source.toolchain(), For::ThePin)?;
        run.say.say(&format!(
            "{}: {} could not be asked for {} {} ({why}), so the engine this repository had last \
             for it runs, at {}",
            run.tool.short,
            run.pin.url,
            run.pin.reference.form(),
            run.pin.reference.value(),
            had.0.resolved.commit_text()
        ));
        Some(had)
    }
}

/// What became of the build of the engine a run wants.
enum Building {
    /// It is under way, started by this run or another.
    UnderWay,
    /// It failed lately, and this is its log.
    Failed(PathBuf),
    /// It could not be started.
    NotStarted(String),
}

impl<F: Start> StandsIn<'_, F> {
    /// Have `wanted` built apart, unless it failed lately: written down as what the
    /// checkout wants, for the build under way to go on with or for one started here.
    fn set_building(&self, run: &Run<'_, impl Say>, wanted: &Wanted<'_>) -> Building {
        let apart = Apart::of(&run.cache(), run.root);
        let failure = apart.failure(wanted.key);
        if failure.is_recent(self.now) {
            return Building::Failed(failure.log().to_path_buf());
        }
        let started = apart
            .want(wanted.key, &wanted.locked.render(run.tool.short))
            .and_then(|()| apart.take())
            .and_then(|held| {
                held.map_or(Ok(()), |held| {
                    (self.start)(&apart, run.tool, run.root, held)
                })
            });
        match started {
            Ok(()) => Building::UnderWay,
            Err(why) => Building::NotStarted(why),
        }
    }

    /// The engine this checkout had last, where it may stand in under
    /// `toolchain`, else the one another checkout of the repository had last for
    /// the very pin.
    fn had_before(&self, run: &Run<'_, impl Say>, toolchain: &str, for_: For) -> Option<StandIn> {
        if !self.able {
            return None;
        }
        let registry = Registry::load(&registry_path(self.state_root));
        let may = |row: &Consumer, for_| self.stands_in(run, &registry, row, toolchain, for_);
        let own = run.root.display().to_string();
        let consumers = || registry.consumers.iter().filter(|row| row.root_exact);
        if let Some(had) = consumers()
            .find(|row| row.root == own)
            .and_then(|row| may(row, for_))
        {
            return Some(had);
        }
        let others: Vec<PathBuf> = Checkouts::of(run.root)?.others().collect();
        let mut rows: Vec<&Consumer> = consumers()
            .filter(|row| others.contains(&whole(Path::new(&row.root))))
            .collect();
        rows.sort_by_key(|row| std::cmp::Reverse(row.last_seen));
        rows.into_iter().find_map(|row| may(row, For::ThePin))
    }

    /// The engine `row` names, where every rule of what may stand in holds.
    fn stands_in(
        &self,
        run: &Run<'_, impl Say>,
        registry: &Registry,
        row: &Consumer,
        toolchain: &str,
        for_: For,
    ) -> Option<StandIn> {
        let reference = row.reference()?;
        let any = for_ == For::AnyTracked && !self.untracked;
        if row.engine_url != run.pin.url
            || row.untracked != self.untracked
            || !(any || reference == run.pin.reference)
        {
            return None;
        }
        let from = EngineFrom::of(&row.from)?;
        let build = registry.builds.iter().find(|build| build.key == row.key)?;
        let kept_out = if from == EngineFrom::Built {
            run.built.keeps_out(&row.commit, &row.key)
        } else {
            build.toolchain != toolchain
        };
        if kept_out {
            return None;
        }
        if row.commit.is_empty() || !is_build_key(&row.key) {
            return None;
        }
        let bin = run
            .builds()
            .join(&row.key)
            .join("bin")
            .join(run.tool.engine_bin_name());
        bin.is_file().then(|| {
            StandIn(Built {
                resolved: Resolved::had(
                    Pin {
                        url: row.engine_url.clone(),
                        reference,
                    },
                    &build.key_rev,
                    Revision::as_written(&row.commit),
                    &row.label,
                ),
                toolchain: build.toolchain.clone(),
                key: row.key.clone(),
                bin,
                from,
            })
        })
    }
}

impl Consumer {
    /// The pin's reference the row holds, a legacy pin's being the rev it is, or
    /// none where it holds no form this launcher writes.
    fn reference(&self) -> Option<Reference> {
        match self.pin_form.as_str() {
            "legacy" => Some(Reference::Rev(self.pin_value.clone())),
            form => Reference::of_form(form, &self.pin_value),
        }
    }
}

#[cfg(test)]
#[path = "stand_in_tests.rs"]
mod tests;
