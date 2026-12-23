//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The engine's verbs that run where there is no repository, with the engine of
//! the one the person names.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::config::{Cli, ResolvedSetting, resolve_files, user_file};
use crate::discover;
use crate::tool::Tool;

/// The verbs of an engine that run outside every repository, and the setting
/// that says with whose engine.
///
/// A run that finds no root is refused. One of these verbs falls back on the
/// root the setting names and goes on as if [`Tool::root_env`] had named it,
/// started in the directory the person is in. The variable is not set, and one
/// that is set to something else keeps the refusal.
///
/// Outside every repository is where no root is found. Under [`Anchor::Marker`]
/// any repository is a root, another tool's too, so there these verbs are refused
/// for having no pin; [`Anchor::ConfigFile`] finds the tool's own alone.
///
/// [`Anchor::Marker`]: crate::Anchor::Marker
/// [`Anchor::ConfigFile`]: crate::Anchor::ConfigFile
///
/// For a verb asked about the directory it is run in, a search or a look at a
/// file. One about a repository would act on the one the person named from a
/// place that has nothing to do with it, so it is left out of `verbs`.
///
/// ```
/// # use renki::{pin_keys, Outside, Tool};
/// # use renki_config::{Declared, Setting, Text, User};
/// const HOME_REPO: &str = "outside.repo";
/// const SETTINGS: &[Declared<'static, renki::config::Toml>] = &[Setting::<Text, User>::new(
///     HOME_REPO,
///     "",
///     "The repository whose engine runs outside every one; empty refuses.",
/// )
/// .row()];
/// const TOOL: Tool = Tool {
///     settings: SETTINGS,
///     outside: Some(Outside {
///         setting: HOME_REPO,
///         verbs:   &["search", "read"],
///     }),
/// #     short: "widget", config_file: "w.toml", pin_keys: pin_keys!("w"),
/// #     engine_crate: "w-engine", cache_namespace: "w",
/// #     default_url: "u", launcher_crate: "w",
///     ..Tool::CONVENTIONS
/// };
/// const _: () = assert!(TOOL.defect().is_none());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outside {
    /// The dotted key of the setting naming the root: one of [`Tool::settings`],
    /// the person's alone, of the kind `text` or `path`. Empty is none, which is the
    /// default to give it, and which only `text` holds.
    pub setting: &'static str,
    /// The verbs, each compared with the first argument of the run.
    pub verbs:   &'static [&'static str],
}

impl Outside {
    /// The verb `args` begin with, where it is one of these.
    fn verb(&self, args: &[OsString]) -> Option<&'static str> {
        let first = args.first()?.to_str()?;
        self.verbs.iter().copied().find(|verb| *verb == first)
    }
}

/// The root a run of `args` falls back on, no other having been found, or why it
/// is refused.
pub(crate) fn root(tool: &Tool, cli: &Cli, args: &[OsString]) -> Result<PathBuf, String> {
    let refused = || discover::no_root(tool);
    let outside = tool.outside.as_ref().ok_or_else(refused)?;
    let verb = outside.verb(args).ok_or_else(refused)?;
    if discover::root_is_named(tool) {
        return Err(refused());
    }
    // No root is found from a directory that is gone, which may have been in a repository.
    std::env::current_dir().map_err(|e| format!("the working directory cannot be read: {e}"))?;
    let settings = resolve_files(tool, cli, &user_file(tool)?, None)?;
    let setting = settings
        .iter()
        .find(|setting| setting.key() == outside.setting)
        .ok_or_else(refused)?;
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let home = home.filter(|home| home.is_absolute());
    named(tool, setting, verb, home.as_deref())
}

/// The root `setting` names for a run of `verb`, the person's home being `home`: the
/// one spelling the walk gives that checkout, since the registry knows it by that.
fn named(
    tool: &Tool,
    setting: &ResolvedSetting,
    verb: &str,
    home: Option<&Path>,
) -> Result<PathBuf, String> {
    let (key, text, short) = (setting.key(), setting.text(), tool.short);
    if text.is_empty() {
        return Err(format!(
            "no {} found in this directory or any above it, and {key} names no repository to run \
             `{verb}` with; `{short} config set {key} <path>` names one",
            tool.anchor_name()
        ));
    }
    let is = format!("{key} is {text:?} from {}", setting.origin());
    let root = match text.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => {
            home.ok_or_else(|| {
                format!("{is}, and HOME names no whole path, so there is no home for ~ to be")
            })?
            .join(rest.trim_start_matches('/'))
        },
        _ => PathBuf::from(text),
    };
    if !root.is_absolute() {
        return Err(format!(
            "{is}, which is relative; it has to be a whole path or begin with ~/"
        ));
    }
    match discover::locate_config(tool, &root).map_err(|why| format!("{is}: {why}"))? {
        Some(_) => root.canonicalize().map_err(|why| format!("{is}: {why}")),
        None => Err(format!("{is}, and there is no {} in it", tool.config_file)),
    }
}

#[cfg(test)]
#[path = "outside_tests.rs"]
mod tests;
