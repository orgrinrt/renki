//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! Where a run's pin is read from: the repository's file with its layers, then whatever legacy
//! fallback the tool honours.

use std::path::Path;

use crate::built_table::Table;
use crate::discover;
use crate::resolution::PinAt;
use crate::run_files::PinFiles;
use crate::tool::Tool;

/// Where a resolved pin came from, so the registry can tell a repo that has
/// adopted an explicit pin from one still on whatever legacy fallback the tool
/// honours. That difference is the migration-detection signal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PinSource {
    Config,
    Legacy,
}

/// The pin: the config's own key, then whatever legacy fallback the tool
/// honours, which keeps a repo mid-migration running until it adopts one. The
/// repository's file is read already, as `files`, so a run reads it once.
pub(crate) fn resolve_pin(
    tool: &Tool,
    located: Option<&discover::Located>,
    root: &Path,
    workdir: &Path,
    files: &PinFiles,
) -> Result<(PinAt, PinSource), String> {
    let where_to = located
        .map(|l| l.config_path.clone())
        .unwrap_or_else(|| root.join(tool.config_file));
    // The lock sits beside the config file, a legacy pin's beside where the
    // config file would be.
    let lock = crate::lock::lock_path(&where_to);
    // The repository's file is read with its layers, so a layer overrides a pin
    // as it overrides a setting. A file that cannot be read is told below, with
    // the repair its refusal wants.
    let read = located.map(|_| &files.header);
    if let Some(Ok(header)) = read
        && let Some(pin) = header.to_pin(tool)
    {
        let untracked = header.untracked_file.clone();
        // Checked whole before anything is read or built.
        let built = match located {
            Some(_) => files.built.clone()?,
            None => Table::none(tool),
        };
        return Ok((
            PinAt {
                pin,
                lock,
                untracked,
                built,
            },
            PinSource::Config,
        ));
    }
    if let Some(legacy) = tool.hooks.legacy_pin
        && let Some(pin) = legacy(workdir)
    {
        return Ok((
            PinAt {
                pin,
                lock,
                untracked: None,
                built: Table::none(tool),
            },
            PinSource::Legacy,
        ));
    }
    // A config that is not TOML parses to an empty header, which reaches here
    // looking exactly like a config that names no pin. The repair for the two
    // is not the same, and telling somebody to add a key that is sitting in
    // front of them sends them looking in the wrong place.
    if let Some(l) = located
        && let Ok(s) = std::fs::read_to_string(&l.config_path)
        && let Some(why) = crate::manifest::syntax_error(&s)
    {
        return Err(format!(
            "{} is not readable as TOML, so no pin could be read from it:\n\n{why}\n",
            l.config_path.display()
        ));
    }
    // A file the layers refuse is not a file with no pin either: say what the
    // read refused.
    if let Some(Err(why)) = read {
        return Err(why.clone());
    }
    // A key that was aimed at this tool and missed. Telling somebody to add a
    // pin to a file that, to them, already carries one sends them looking in
    // the wrong place, so name what is actually sitting there.
    let nearly = located
        .and_then(|l| std::fs::read_to_string(&l.config_path).ok())
        .and_then(|s| crate::manifest::near_miss(tool, &s))
        .map(|k| {
            format!(
                "\n{} carries `{k}`, which is not one of the keys read for a pin. If \
                 that was meant to be the pin, the spelling is below.\n",
                where_to.display(),
            )
        })
        .unwrap_or_default();
    Err(format!(
        "no {} pin found. add one to {}:\n{nearly}\n    {} = \"^0.1\"   # follows the \
         0.1 line of the engine\n",
        tool.engine_crate,
        where_to.display(),
        tool.pin_keys.version
    ))
}
