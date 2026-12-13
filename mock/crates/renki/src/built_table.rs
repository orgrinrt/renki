//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The table of built files a repository's file names beside its pin.
//!
//! Every layer of the file is walked, the lowest first, and each row checked
//! whole: the first malformed key or row refuses the read, and a `file:` row
//! held by a layer git is to track is refused with it. The row of the target
//! this launcher was built for is the highest layer's that holds the target's
//! key, taken whole and never merged with a lower layer's.

use std::path::Path;

use notko::{Maybe, Outcome};
use renki_config::{BadBuilt, Built as BuiltRow, BuiltTable, Sha256, Stack, Walk};
use renki_manifest::Toml;

use crate::read::Slot;
use crate::tool::Tool;

/// The row of a built file, as the launcher keeps it: the full commit the file
/// was built from, where it is, and the digest its bytes must have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Row {
    pub(crate) rev:    String,
    pub(crate) url:    String,
    pub(crate) sha256: Sha256,
}

/// What a repository's file says of built files, for the target the launcher
/// was built for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Table {
    /// Whether any layer holds a row of any target.
    pub(crate) present: bool,
    /// The row of the launcher's target, where a layer holds one.
    pub(crate) row:     Option<Row>,
    /// Whether the run is told to take no row.
    pub(crate) off:     bool,
    /// The file the table was read from, for the lines that name it.
    pub(crate) file:    String,
}

impl Table {
    /// The table of a pin that names none, `off` read from the environment.
    pub(crate) fn none(tool: &Tool) -> Table {
        Table {
            present: false,
            row:     None,
            off:     is_off(tool),
            file:    String::new(),
        }
    }

    /// The table of the repository's file at `path`, for the target this
    /// launcher was built for, or why it is refused.
    #[cfg(test)]
    pub(crate) fn read(tool: &Tool, path: &Path) -> Result<Table, String> {
        Self::read_for(tool, path, crate::target::TARGET)
    }

    /// [`Table::read`] for `target`, so a test names the target it holds a row
    /// of.
    #[cfg(test)]
    pub(crate) fn read_for(tool: &Tool, path: &Path, target: &str) -> Result<Table, String> {
        crate::read::with_manifest(path, |layers| Self::of_layers(tool, path, layers, target))
    }

    /// The table of the layers of the repository's file at `path`, already
    /// read, for `target`: none where the file is not there.
    pub(crate) fn of_layers<'a>(
        tool: &Tool,
        path: &Path,
        layers: &'a [Slot<'a>],
        target: &str,
    ) -> Result<Table, String> {
        let key = tool.pin_keys.built;
        let mut table = Table::none(tool);
        table.file = path.display().to_string();
        if layers.is_empty() {
            return Ok(table);
        }
        let stack = match Stack::new(layers) {
            Outcome::Ok(stack) => stack,
            Outcome::Err(refused) => return Err(format!("{} {refused}", path.display())),
        };
        let untracked = crate::manifest::untracked_words(&stack);
        for slot in layers {
            let Maybe::Is(layer) = slot else {
                continue;
            };
            let mut rows = BuiltTable::<Toml>::new(*layer.doc(), key);
            while let Maybe::Is(step) = rows.step() {
                let (named, row) = match step {
                    Outcome::Ok(found) => found,
                    Outcome::Err(bad @ BadBuilt::Table(_)) => {
                        return Err(format!("{}: {key} {bad}", path.display()));
                    },
                    Outcome::Err(bad) => {
                        return Err(format!("{}: {key}.{bad}", path.display()));
                    },
                };
                if !row.may_sit_in::<Toml>(layer.part(), untracked) {
                    let bad = BadBuilt::tracked(named, layer.part());
                    return Err(format!("{}: {key}.{bad}", path.display()));
                }
                table.present = true;
                if named.as_str() == target {
                    table.row = Some(owned(&row));
                }
            }
        }
        Ok(table)
    }
}

/// The row, held by the launcher past the read that found it.
fn owned(row: &BuiltRow<'_>) -> Row {
    Row {
        rev:    row.rev().as_str().to_owned(),
        url:    row.url().as_str().to_owned(),
        sha256: row.sha256(),
    }
}

/// Whether `<SHORT>_NO_BUILT_ENGINE` is set to anything but the empty string.
pub(crate) fn is_off(tool: &Tool) -> bool {
    is_off_in(tool, crate::nested::process_var)
}

/// [`is_off`] with `var` the environment it reads, so a test hands in its own.
fn is_off_in(tool: &Tool, var: impl Fn(&str) -> Option<std::ffi::OsString>) -> bool {
    var(&crate::start::no_built_engine_env(tool)).is_some_and(|v| !v.is_empty())
}

#[cfg(test)]
#[path = "built_table_tests.rs"]
mod tests;
