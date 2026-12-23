//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A tool's configuration, resolved once per run.
//!
//! The contracts are `renki-config`'s: the schema on the [`Tool`], the store,
//! the precedence and the provenance. What is this crate's is the reading
//! nothing `no_std` can do: the two files off the disk, the flag off the
//! command line, the variable off the environment, and the `String`
//! diagnostics the operator reads. The engine receives the result as
//! `<SHORT>_CFG_<KEY>` per setting plus `<SHORT>_CONFIG_FILE` naming the
//! person's file, the way it receives `--dir`, and never has two answers to
//! choose from. `<SHORT>_CONFIG` is a different variable, the config
//! directory's override, which is why the file's carries the suffix.

mod base;
pub mod query;

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use notko::{Maybe, Outcome};
use renki_config::{Declared, EnvKey, Layer, Lookup, Origin, Part, Stack, Walk, dotted};
pub use renki_manifest::Toml;

pub(crate) use self::base::Base;
use crate::toml::Shelved;
use crate::tool::{RepoFile, Tool};

/// The person's file: `<config root>/<config_file>`, so `~/.config/widget/widget.toml`
/// on linux. The name reuses [`Tool::config_file`], which names the file a
/// repository carries, on purpose: the same tool's configuration at two
/// scopes, and a reader who knows one knows where to look for the other.
pub(crate) fn user_file(tool: &Tool) -> Result<PathBuf, String> {
    let root = crate::cache::config_root(tool)?;
    Ok(root.join(tool.config_file))
}

/// The two documents' texts, read once. A file that is not there is `Isnt`;
/// one that is there and cannot be read is an error, since a settings file
/// the operator wrote and cannot be read is not the same as none.
pub(crate) struct Texts {
    pub user: Maybe<String>,
    pub repo: Maybe<String>,
}

pub(crate) fn read_texts(user: &Path, repo: Option<&Path>) -> Result<Texts, String> {
    let read = |path: &Path| -> Result<Maybe<String>, String> {
        if !path.is_file() {
            return Ok(Maybe::Isnt);
        }
        std::fs::read_to_string(path)
            .map(Maybe::Is)
            .map_err(|e| format!("could not read {}: {e}", path.display()))
    };
    Ok(Texts {
        user: read(user)?,
        repo: match repo {
            Some(p) => read(p)?,
            None => Maybe::Isnt,
        },
    })
}

/// What the command line and the environment answer for a key: the `--cfg
/// key=value` flags taken off the arguments, and the process environment.
#[derive(Debug)]
pub(crate) struct Cli {
    flags: Vec<(String, String)>,
    /// The tool's `<SHORT>_CFG_<KEY>` variables that are set to text, read
    /// once here so the lookup lends them. A non-text value reads as unset,
    /// since every kind wants text.
    env:   Vec<(String, String)>,
}

impl Cli {
    /// Take every `--cfg key=value` off `args`, in either spelling, and read
    /// the tool's own variables for every setting it declares.
    // lint:allow(trait-first-signatures) reason: the arguments with the flag taken off, an argument list at the launcher's std boundary. FIXME: an iterator once the callers take one.
    pub(crate) fn take(tool: &Tool, args: Vec<OsString>) -> Result<(Cli, Vec<OsString>), String> {
        if tool.settings.is_empty() {
            // Nothing to resolve, so `--cfg` is the engine's flag if it is
            // anybody's, and the arguments go through untouched.
            return Ok((
                Cli {
                    flags: Vec::new(),
                    env:   Vec::new(),
                },
                args,
            ));
        }
        let env = tool
            .settings
            .iter()
            .map(|r| EnvKey::of(tool.short, r.key()).to_string())
            .filter_map(|name| std::env::var(&name).ok().map(|v| (name, v)))
            .collect();
        Self::take_with(env, args)
    }

    /// [`Cli::take`] over a given environment, for the tests.
    // lint:allow(trait-first-signatures) reason: the arguments with the flag taken off, an argument list at the launcher's std boundary. FIXME: an iterator once the callers take one.
    pub(crate) fn take_with(
        env: Vec<(String, String)>,
        args: Vec<OsString>,
    ) -> Result<(Cli, Vec<OsString>), String> {
        let mut flags = Vec::new();
        let mut rest = Vec::with_capacity(args.len());
        let mut want_value = false;
        let mut users_from_here = false;
        for arg in args {
            if users_from_here {
                rest.push(arg);
                continue;
            }
            let text = arg.to_str();
            if want_value {
                want_value = false;
                let Some(text) = text else {
                    return Err("--cfg takes key=value, and what followed it is not text".into());
                };
                flags.push(split_flag(text)?);
                continue;
            }
            match text {
                Some("--") => {
                    users_from_here = true;
                    rest.push(arg);
                },
                Some(t) if t == crate::tool::Cli::CFG_FLAG => want_value = true,
                Some(t)
                    if t.starts_with(crate::tool::Cli::CFG_FLAG)
                        && t.as_bytes().get(crate::tool::Cli::CFG_FLAG.len()) == Some(&b'=') =>
                {
                    flags.push(split_flag(&t[crate::tool::Cli::CFG_FLAG.len() + 1 ..])?)
                },
                _ => rest.push(arg),
            }
        }
        if want_value {
            return Err("--cfg takes key=value, and nothing followed it".into());
        }
        Ok((
            Cli {
                flags,
                env,
            },
            rest,
        ))
    }
}

fn split_flag(text: &str) -> Result<(String, String), String> {
    match text.split_once('=') {
        Some((k, v)) if !k.is_empty() => Ok((k.to_string(), v.to_string())),
        _ => Err(format!("--cfg takes key=value, not {text:?}")),
    }
}

impl Lookup for Cli {
    fn flag<'s>(&'s self, key: &str) -> Maybe<&'s str> {
        match self.flags.iter().rev().find(|(k, _)| k == key) {
            Some((_, v)) => Maybe::Is(v),
            None => Maybe::Isnt,
        }
    }

    fn env<'s>(&'s self, name: EnvKey<'_>) -> Maybe<&'s str> {
        let name = name.to_string();
        match self.env.iter().find(|(k, _)| *k == name) {
            Some((_, v)) => Maybe::Is(v),
            None => Maybe::Isnt,
        }
    }
}

/// One resolved setting as the launcher carries it: the key, the canonical
/// text, and where it came from.
///
/// Public because a tool's own [`Command`](crate::Command) reads the table
/// the engine environment is built from. The text is the kind's canonical
/// form, the same bytes `<SHORT>_CFG_<KEY>` would hold, so a command parses
/// it through the kind the way an engine does: a list is `["a", "b"]` and
/// `renki_config::TextItems` walks it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedSetting {
    key:    &'static str,
    text:   String,
    source: Origin,
    layer:  Option<String>,
}

impl ResolvedSetting {
    /// The dotted key.
    #[must_use]
    pub const fn key(&self) -> &'static str {
        self.key
    }

    /// The value in the kind's canonical text form.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Which of the five places it came from.
    #[must_use]
    pub const fn source(&self) -> Origin {
        self.source
    }
}

/// Every setting the tool declares, resolved from the two texts and the
/// command line, or the first refusal, by name and place. `user_file` is where
/// the person's text is, or is about to be written.
// lint:allow(trait-first-signatures) reason: the resolved table, owned once per run at the launcher's std boundary. FIXME: an iterator once the callers take one.
pub(crate) fn resolve_all(
    tool: &Tool,
    cli: &Cli,
    texts: &Texts,
    user_file: &Path,
) -> Result<Vec<ResolvedSetting>, String> {
    // The repository's text is handed over with no path, so its file's name stands for one.
    let (persons, repositorys) = (
        Base::persons(user_file),
        Base::repositorys(Path::new(tool.config_file)),
    );
    let shelved = |t: &Maybe<String>| {
        match t {
            Maybe::Is(t) => Maybe::Is(Shelved::for_text(t)),
            Maybe::Isnt => Maybe::Isnt,
        }
    };
    let mut user_shelves = shelved(&texts.user);
    let mut repo_shelves = shelved(&texts.repo);
    let user = match (&texts.user, &mut user_shelves) {
        (Maybe::Is(t), Maybe::Is(s)) => Maybe::Is(persons.parsed(t, s)?),
        _ => Maybe::Isnt,
    };
    let repo = match (&texts.repo, &mut repo_shelves) {
        (Maybe::Is(t), Maybe::Is(s)) => Maybe::Is(repositorys.parsed(t, s)?),
        _ => Maybe::Isnt,
    };
    // A text is one layer, the base, named by its file: the layers a file has
    // are found only by reading it from where it is, which `resolve_files` does.
    let user_name = user_file
        .file_name()
        .map(|name| name.to_string_lossy())
        .unwrap_or_default();
    let user: Vec<Maybe<Layer<'_, Toml>>> = match &user {
        Maybe::Is(doc) => vec![Maybe::Is(Layer::new(Part::Base, &user_name, *doc))],
        Maybe::Isnt => Vec::new(),
    };
    let repo: Vec<Maybe<Layer<'_, Toml>>> = match &repo {
        Maybe::Is(doc) => {
            vec![Maybe::Is(Layer::new(Part::Base, tool.config_file, *doc))]
        },
        Maybe::Isnt => Vec::new(),
    };
    let (repo, user) = (repositorys.checked(&repo)?, persons.checked(&user)?);
    resolve_stacks(tool, cli, (Some(repositorys), repo), (persons, user))
}

/// Every setting the tool declares, resolved from the two files read from
/// where they are, each with the layers beside it, and the command line, or
/// the first refusal, by name and place. A file that is not there is no
/// layers.
// lint:allow(trait-first-signatures) reason: the resolved table, owned once per run at the launcher's std boundary. FIXME: an iterator once the callers take one.
pub(crate) fn resolve_files(
    tool: &Tool,
    cli: &Cli,
    user: &Path,
    repo: Option<&Path>,
) -> Result<Vec<ResolvedSetting>, String> {
    let (persons, repositorys) = (Base::persons(user), repo.map(Base::repositorys));
    crate::read::with_manifests(cli, Some(persons), repositorys, |cli, of_user, of_repo| {
        resolve_stacks(tool, cli, (repositorys, of_repo), (persons, of_user))
    })
}

/// The keys the launcher reads apart from the settings: the pin keys, the
/// table of built files and the working directory's key where the tool has one.
/// `meta`, the manifest's own, is never shown to a check.
fn own_keys(tool: &Tool) -> impl Iterator<Item = &'static str> {
    let k = &tool.pin_keys;
    [k.version, k.rev, k.tag, k.branch, k.git, k.built]
        .into_iter()
        .chain(tool.workdir.as_ref().map(|w| w.key))
}

/// Whether the schema check passes over `key`: it is one of the launcher's own
/// or stands under one.
fn passed_over(tool: &Tool, key: &str) -> bool {
    own_keys(tool).any(|own| dotted::under(key, own).is())
}

/// Whether `key`, held at or under the person's setting `setting`, is no part
/// of it: it is of a key of the launcher's own that is named under the setting.
fn is_the_launchers_under(tool: &Tool, setting: &str, key: &str) -> bool {
    own_keys(tool).any(|own| dotted::below(own, setting).is() && dotted::under(key, own).is())
}

/// The two checked stacks' keys against the schema, and the settings resolved
/// over them.
///
/// The two files have one name, so a refused key or value is said with whose
/// file it is in and the path of the layer holding it. A run with no
/// repository's file has none to name and the empty stack for it.
// lint:allow(trait-first-signatures) reason: the resolved table, owned once per run at the launcher's std boundary. FIXME: an iterator once the callers take one.
pub(crate) fn resolve_stacks<'a>(
    tool: &Tool,
    cli: &'a Cli,
    (repo_base, repo): (Option<Base<'_>>, Stack<'a, Toml>),
    (user_base, user): (Base<'_>, Stack<'a, Toml>),
) -> Result<Vec<ResolvedSetting>, String> {
    let repo_base = repo_base.unwrap_or(Base::repositorys(Path::new(tool.config_file)));
    // A tool with no settings resolves none and refuses no key: every key of
    // its files is the engine's to read.
    if tool.settings.is_empty() {
        return Ok(Vec::new());
    }
    // The person's file holds settings and nothing else: a pin key there is an
    // unknown key.
    if let Maybe::Is((key, layer)) = renki_config::unknown_keys(tool.settings, user.layers()).step()
    {
        return Err(format!(
            "{} names {key:?}, which {} has no setting called; `{} config schema` lists \
             them",
            user_base.layer(layer.label()),
            tool.short,
            tool.short
        ));
    }
    // A person's setting is refused as itself before its keys are asked for as
    // unknown ones, so it reads the same whoever else reads the file.
    let mut misplaced = renki_config::misplaced_keys(tool.settings, repo.layers());
    while let Maybe::Is((setting, key, layer)) = misplaced.step() {
        if is_the_launchers_under(tool, setting, key) {
            continue;
        }
        return Err(format!(
            "{} sets {setting:?}, which is a user setting and does not belong in a \
             repository file",
            repo_base.layer(layer.label())
        ));
    }
    // The repository's files hold settings and the keys the launcher reads
    // itself, which the check names and passes over. Where the engine reads
    // them too, every other key is the engine's, and none is asked of them.
    let mut unknown = renki_config::unknown_keys(tool.settings, repo.layers());
    while tool.repo_file == RepoFile::LauncherOnly
        && let Maybe::Is((key, layer)) = unknown.step()
    {
        if !passed_over(tool, key) {
            return Err(format!(
                "{} names {key:?}, which {} has no setting called and reads for no \
                 pin; `{} config schema` lists the settings",
                repo_base.layer(layer.label()),
                tool.short,
                tool.short
            ));
        }
    }
    let mut out = Vec::with_capacity(tool.settings.len());
    // The key is taken from the static row, so the answer outlives the stacks.
    for (row, r) in tool.settings.iter().zip(renki_config::resolve(
        tool.settings,
        tool.short,
        cli,
        repo,
        user,
    )) {
        match r {
            Outcome::Ok(r) => {
                out.push(ResolvedSetting {
                    key:    row.key(),
                    text:   r.to_string(),
                    source: r.source(),
                    layer:  match r.layer() {
                        Maybe::Is(part) => query::word_of(part).map(str::to_owned),
                        Maybe::Isnt => None,
                    },
                })
            },
            Outcome::Err(e) => {
                let held = match e.source() {
                    Origin::Repo => Some(repo_base.holder(repo, e.layer())),
                    Origin::User => Some(user_base.holder(user, e.layer())),
                    Origin::Flag | Origin::Env | Origin::Default => None,
                };
                return Err(match held {
                    Some(file) => format!("{file}: setting {e}"),
                    None => format!("setting {e}"),
                });
            },
        }
    }
    Ok(out)
}

/// The variables the engine receives: one per setting, plus the person's file.
// lint:allow(trait-first-signatures) reason: the variables handed to `Command::envs`, at the launcher's std boundary. FIXME: an iterator once the callers take one.
pub(crate) fn engine_env(
    tool: &Tool,
    user_file: &Path,
    settings: &[ResolvedSetting],
) -> Vec<(String, OsString)> {
    let mut out: Vec<(String, OsString)> = settings
        .iter()
        .map(|s| {
            (
                EnvKey::of(tool.short, s.key).to_string(),
                OsString::from(&s.text),
            )
        })
        .collect();
    out.push((
        EnvKey::file(tool.short).to_string(),
        user_file.as_os_str().to_os_string(),
    ));
    out
}

/// The row for a key, or why there is none.
pub(crate) fn row_of<'t>(tool: &'t Tool, key: &str) -> Result<&'t Declared<'static, Toml>, String> {
    tool.settings
        .iter()
        .find(|r| r.key() == key)
        .ok_or_else(|| {
            format!(
                "{} has no setting called {key:?}; `{} config schema` lists them",
                tool.short, tool.short
            )
        })
}

#[cfg(test)]
#[path = "config_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "files_tests.rs"]
mod files_tests;

#[cfg(test)]
#[path = "shared_file_tests.rs"]
mod shared_file_tests;

#[cfg(test)]
#[path = "refused_file_tests.rs"]
mod refused_file_tests;
