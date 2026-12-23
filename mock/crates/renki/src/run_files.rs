//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! What a run reads of the repository's file and the person's, in one read.
//!
//! The header, the pin, the table of built files and the settings all come from
//! the layers one `with_manifests` hands over, so a shell predicate a layer is
//! switched by is asked once a run and every key of a layer answers to the same
//! state of the files.

use std::path::{Path, PathBuf};

use renki_config::Stack;
use renki_manifest::Toml;

use crate::built_table::Table;
use crate::config::{Base, Cli, ResolvedSetting};
use crate::discover::Located;
use crate::manifest::Header;
use crate::tool::Tool;

/// What a run takes of the repository's file for the pin: its header, its table of
/// built files, and that its version is one, each read or the reason it is not.
#[derive(Debug)]
pub(crate) struct PinFiles {
    pub(crate) header:  Result<Header, String>,
    pub(crate) built:   Result<Table, String>,
    /// Whether the pin's text is a version or a requirement, where it is of the version key.
    pub(crate) version: Result<(), String>,
}

impl PinFiles {
    /// The files of the stack the repository's file `base` was read into, already
    /// checked.
    pub(crate) fn of_stack(tool: &Tool, base: Base<'_>, stack: Stack<'_, Toml>) -> PinFiles {
        let header = Header::parse(tool, &stack);
        let version = match crate::manifest::no_version(&tool.pin_keys, &header, &stack) {
            None => Ok(()),
            Some((layer, bad)) => {
                Err(format!(
                    "{} holds no version under {:?}: {bad}",
                    base.layer(&layer),
                    tool.pin_keys.version
                ))
            },
        };
        PinFiles {
            header: Ok(header),
            built: Table::of_stack(tool, base.path(), stack, crate::target::TARGET),
            version,
        }
    }

    /// The files of the repository's file at `path`, read here; a file that
    /// cannot be read is each of them refused by the reason.
    pub(crate) fn read(tool: &Tool, path: &Path) -> PinFiles {
        let base = Base::repositorys(path);
        crate::read::with_base(base, |stack| Ok(Self::of_stack(tool, base, stack))).unwrap_or_else(
            |why| {
                PinFiles {
                    header:  Err(why.clone()),
                    built:   Err(why.clone()),
                    version: Err(why),
                }
            },
        )
    }

    /// The config [`crate::discover::locate_config`] found, if any, as the
    /// located config with the working directory this read of it gives, and
    /// the working directory the engine runs against.
    pub(crate) fn located(
        &self,
        tool: &Tool,
        root: &Path,
        found: Option<(PathBuf, PathBuf)>,
    ) -> (Option<Located>, PathBuf) {
        let located = found.map(|(config_path, dir)| {
            let declared = self
                .header
                .as_ref()
                .ok()
                .and_then(|header| header.workdir.clone());
            crate::discover::located(tool, root, &dir, config_path, declared)
        });
        let workdir = located
            .as_ref()
            .map(|l| l.workdir.clone())
            .unwrap_or_else(|| tool.workdir_default(root));
        (located, workdir)
    }

    /// The files of a repository that has no file: no pin, no table.
    pub(crate) fn none(tool: &Tool) -> PinFiles {
        PinFiles {
            header:  Ok(Header::default()),
            built:   Ok(Table::none(tool)),
            version: Ok(()),
        }
    }
}

/// Everything a run reads of the two files: what the pin needs of the
/// repository's, and the settings resolved over both.
#[derive(Debug)]
pub(crate) struct RunFiles {
    pub(crate) pin:      PinFiles,
    pub(crate) settings: Vec<ResolvedSetting>,
}

impl RunFiles {
    /// The repository's file at `repo` where there is one and the person's at
    /// `user`, each read once with the layers beside it, or the first refusal
    /// of the settings, or why a file cannot be read.
    pub(crate) fn read(
        tool: &Tool,
        cli: &Cli,
        user: &Path,
        repo: Option<&Path>,
    ) -> Result<RunFiles, String> {
        let (persons, repositorys) = (Base::persons(user), repo.map(Base::repositorys));
        crate::read::with_manifests(cli, Some(persons), repositorys, |cli, of_user, of_repo| {
            let settings = crate::config::resolve_stacks(
                tool,
                cli,
                (repositorys, of_repo),
                (persons, of_user),
            )?;
            let pin = match repositorys {
                Some(base) => PinFiles::of_stack(tool, base, of_repo),
                None => PinFiles::none(tool),
            };
            Ok(RunFiles {
                pin,
                settings,
            })
        })
    }
}
