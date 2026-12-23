//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A run's engine from a built file where the pin's row takes one, else from
//! source: the order of the cases, and the lines a run says of them.
//!
//! A row is taken where its `rev` is the full commit the pin resolved to. In
//! order: an engine kept under the built key of that row runs; else one kept
//! under the source build's key runs; else, with no table, or with the table
//! switched off, the engine is built from source; else the run says why no row
//! is taken and builds from source, or reads the row's file, checks it against
//! its digest and places it, and builds from source where that fails.

use std::path::PathBuf;

use notko::Outcome;
use renki_config::Address;

use crate::built_table::{Row, Table};
use crate::cache::BuildLock;
use crate::extension::{BuiltPlan, Refusal, place_built};
use crate::lock::Locked;
use crate::pin::Resolved;
use crate::resolution::{Build, Built, Had, Run};
use crate::retry::BuildError;
use crate::revision::Revision;
use crate::say::Say;
use crate::stand_in::{Unkept, Wanted};
use crate::start::EngineFrom;
use crate::target::TARGET;

/// Where the pin stands against the repository's built files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Standing<'t> {
    /// The run is told to take no row.
    Off,
    /// The repository's file names no built file of any target.
    NoTable,
    /// The table has no row for this launcher's target.
    NoRow,
    /// The pin's commit is not a full commit, so no row can be of it.
    NotFull,
    /// The row is of another commit than the pin's.
    OtherCommit(&'t Row),
    /// The row is of the pin's commit and is taken.
    Taken(&'t Row),
}

/// Where the pin, resolved to `revision`, stands against `table`. An engine
/// kept from before a lock has none, and no row is of it.
pub(crate) fn standing<'t>(table: &'t Table, revision: Option<&Revision>) -> Standing<'t> {
    if table.off {
        return Standing::Off;
    }
    if !table.present {
        return Standing::NoTable;
    }
    let Some(row) = &table.row else {
        return Standing::NoRow;
    };
    match revision.and_then(Revision::commit) {
        None => Standing::NotFull,
        Some(commit) if *commit == row.rev => Standing::Taken(row),
        Some(_) => Standing::OtherCommit(row),
    }
}

impl Standing<'_> {
    /// The word the `pin` query prints.
    pub(crate) const fn word(&self) -> &'static str {
        match self {
            Standing::Off => "off",
            Standing::NoTable => "no-table",
            Standing::NoRow | Standing::NotFull | Standing::OtherCommit(_) => "none",
            Standing::Taken(_) => "taken",
        }
    }

    /// The line a run says before it builds `commit` from source because no row
    /// is taken, of the table in `file`; none where there is no table or the
    /// row is taken.
    pub(crate) fn why_not(&self, short: &str, file: &str, commit: &str) -> Option<String> {
        match self {
            Standing::Off | Standing::NoTable | Standing::Taken(_) => None,
            Standing::NoRow => {
                Some(format!(
                    "{short}: {file} has no built engine for {TARGET}; building {commit} from source"
                ))
            },
            Standing::NotFull => {
                Some(format!(
                    "{short}: the pin's commit {commit} is not a full commit, so no built engine \
                     is taken; building it from source"
                ))
            },
            Standing::OtherCommit(row) => {
                Some(format!(
                    "{short}: the built engine for {TARGET} is of {}, and the pin is at {commit}; \
                     building {commit} from source",
                    row.rev
                ))
            },
        }
    }
}

/// The line a run says of a file that could not be placed.
pub(crate) fn refused_line(short: &str, url: &str, refusal: &Refusal, commit: &str) -> String {
    match refusal {
        Refusal::Unread(why) => {
            format!("{short}: {url} could not be read ({why}); building {commit} from source")
        },
        Refusal::NotTheFile => {
            format!(
                "{short}: {url} is not the file its sha256 names; building {commit} from source"
            )
        },
        Refusal::NotRunnable(why) => {
            format!(
                "{short}: {url} is no executable {TARGET} runs ({}); building {commit} from \
                 source",
                why.reason()
            )
        },
    }
}

impl<S: Say> Run<'_, S> {
    /// The key a row's file is kept under, its directory and its engine.
    fn built_at(&self, row: &Row) -> (String, PathBuf, PathBuf) {
        let key = row.sha256.to_string();
        let root = self.builds().join(&key);
        let bin = root.join("bin").join(self.tool.engine_bin_name());
        (key, root, bin)
    }

    /// The engine kept for `resolved`: the built file's where the pin takes a
    /// row and its file is kept, else the source build's.
    pub(crate) fn kept_engine(&self, resolved: &Resolved) -> Option<PathBuf> {
        if let Standing::Taken(row) = standing(self.built, resolved.commit.as_ref()) {
            let (_, _, bin) = self.built_at(row);
            if bin.is_file() {
                return Some(bin);
            }
        }
        self.source().kept_engine(resolved)
    }

    /// The engine for the resolution `locked` holds, in the order of the cases
    /// above. Where none is kept, what `unkept` lets stand in for it, and else,
    /// where a row is not taken or its file is not placed, the build of the commit
    /// from source, which is refused as it always was.
    pub(crate) fn have<U: Unkept>(
        &self,
        locked: &Locked,
        build: &mut impl Build,
        unkept: &U,
    ) -> Result<Had<U::Engine>, BuildError> {
        let resolved = crate::pin::of_lock(self.tool, self.pin, locked);
        let (short, commit) = (self.tool.short, resolved.commit_text().to_string());
        let standing = standing(self.built, resolved.commit.as_ref());
        if let Standing::Taken(row) = standing {
            let (key, _, bin) = self.built_at(row);
            if bin.is_file() {
                return Ok(Had::Pinned(Box::new(built(resolved, key, bin))));
            }
        }
        let source = self.source();
        if source.kept_engine(&resolved).is_some() {
            return source
                .have(resolved, build)
                .map(|built| Had::Pinned(Box::new(built)));
        }
        let wanted = Wanted {
            locked,
            key: &source.key(&resolved),
            toolchain: source.toolchain(),
        };
        if let Some(engine) = unkept.unkept(self, &wanted) {
            return Ok(Had::StandIn(engine));
        }
        if let Some(line) = standing.why_not(short, &self.built.file, &commit) {
            self.say.say(&line);
        } else if let Standing::Taken(row) = standing {
            match self.placed(row, &commit) {
                Ok((key, bin)) => return Ok(Had::Pinned(Box::new(built(resolved, key, bin)))),
                Err(refusal) => {
                    self.say
                        .say(&refused_line(short, &row.url, &refusal, &commit));
                },
            }
        }
        source
            .have(resolved, build)
            .map(|built| Had::Pinned(Box::new(built)))
    }

    /// The file of `row` read, checked and placed under its key, held under the
    /// key's build lock, and the key and engine it is kept as.
    fn placed(&self, row: &Row, commit: &str) -> Result<(String, PathBuf), Refusal> {
        let tool = self.tool;
        let (key, root, bin) = self.built_at(row);
        let address = match Address::parse(&row.url) {
            Outcome::Ok(address) => address,
            Outcome::Err(bad) => return Err(Refusal::Unread(bad.to_string())),
        };
        let _held = BuildLock::take(&self.builds(), &key, tool.short)?;
        // Whoever held the key may have placed it while this waited.
        if !bin.is_file() {
            let plan = BuiltPlan::new(
                address,
                row.sha256,
                tool.built_limit,
                tool.built_deadline,
                tool.engine_bin_name(),
            );
            place_built(&plan, &root)?;
            if !bin.is_file() {
                return Err(Refusal::Unread(format!(
                    "{} is not there after it was placed",
                    bin.display()
                )));
            }
            self.say.say(&format!(
                "{}: running the built engine for {TARGET} at {commit}, checked against its sha256",
                tool.short
            ));
        }
        Ok((key, bin))
    }
}

/// The engine had from a built file kept as `key`: no toolchain went into it.
fn built(resolved: Resolved, key: String, bin: PathBuf) -> Built {
    Built {
        resolved,
        toolchain: String::new(),
        key,
        bin,
        from: EngineFrom::Built,
    }
}

#[cfg(test)]
#[path = "built_route_tests.rs"]
mod tests;
