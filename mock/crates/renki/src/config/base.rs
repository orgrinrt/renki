//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! Whose a manifest is and where, as a refusal of it says.
//!
//! The person's file and the repository's have one name, and the reader names a
//! file from its base's directory, so neither says alone which file to mend.

use core::fmt;
use std::path::Path;

use notko::{Maybe, Outcome};
use renki_config::{Layer, Part, Stack};
use renki_manifest::Toml;

use crate::toml::{Document, Shelved, parse};

/// Whose a manifest is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Whose {
    /// The person's settings file.
    Person,
    /// The repository's file.
    Repository,
    /// One a caller named by its path, who knows whose it is.
    Caller,
}

/// The base of a manifest: whose it is and its path. Written, it is what a
/// refusal calls the file, `your file <path>` or `the repository's <path>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Base<'p> {
    whose: Whose,
    path:  &'p Path,
}

impl<'p> Base<'p> {
    /// The person's file at `path`.
    pub(crate) const fn persons(path: &'p Path) -> Self {
        Base {
            whose: Whose::Person,
            path,
        }
    }

    /// The repository's file at `path`.
    pub(crate) const fn repositorys(path: &'p Path) -> Self {
        Base {
            whose: Whose::Repository,
            path,
        }
    }

    /// A file a caller named by `path`.
    pub(crate) const fn callers(path: &'p Path) -> Self {
        Base {
            whose: Whose::Caller,
            path,
        }
    }

    /// Where the base is.
    pub(crate) const fn path(&self) -> &'p Path {
        self.path
    }

    /// The layer of it the reader calls `label`, as a refusal calls it: whose
    /// it is and that layer's own path.
    pub(crate) fn layer(&self, label: &str) -> String {
        Base {
            path: &self.path.with_file_name(label),
            ..*self
        }
        .to_string()
    }

    /// The line of a read of it that failed with `why`. A caller's own path is
    /// not said back to them, so theirs is the read's line alone.
    pub(crate) fn unread(&self, why: &str) -> String {
        match self.whose {
            Whose::Person | Whose::Repository => format!("{self} does not read: {why}"),
            Whose::Caller => why.to_owned(),
        }
    }

    /// The layer `part` of its `stack`, as a refusal calls it, the base where no
    /// layer is named.
    pub(crate) fn holder(&self, stack: Stack<'_, Toml>, part: Maybe<Part<'_>>) -> String {
        stack
            .layers()
            .iter()
            .find_map(|slot| {
                match slot {
                    Maybe::Is(layer) if Maybe::Is(layer.part()) == part => {
                        Some(self.layer(layer.label()))
                    },
                    _ => None,
                }
            })
            .unwrap_or_else(|| self.to_string())
    }

    /// The text of the base alone, none where it is not there. One that is there
    /// and cannot be read is an error, since a file somebody wrote and that
    /// cannot be read is not the same as none.
    pub(crate) fn text(&self) -> Result<Maybe<String>, String> {
        if !self.path.is_file() {
            return Ok(Maybe::Isnt);
        }
        std::fs::read_to_string(self.path)
            .map(Maybe::Is)
            .map_err(|why| self.unread(&why.to_string()))
    }

    /// Its text `text` parsed into `shelves`, or the line of a file that does
    /// not read.
    pub(crate) fn parsed<'t>(
        &self,
        text: &'t str,
        shelves: &'t mut Shelved,
    ) -> Result<Document<'t>, String> {
        let name = self.path.file_name().unwrap_or_default();
        parse(&name.to_string_lossy(), text, shelves).map_err(|why| self.unread(&why))
    }

    /// The stack of its `layers`, checked whole, or the line of a file that does
    /// not read, saying why they do not merge.
    pub(crate) fn checked<'a>(
        &self,
        layers: &'a [Maybe<Layer<'a, Toml>>],
    ) -> Result<Stack<'a, Toml>, String> {
        match Stack::new(layers) {
            Outcome::Ok(stack) => Ok(stack),
            Outcome::Err(why) => Err(self.unread(&why.to_string())),
        }
    }
}

impl fmt::Display for Base<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.whose {
            Whose::Person => "your file ",
            Whose::Repository => "the repository's ",
            Whose::Caller => "",
        })?;
        write!(f, "{}", self.path.display())
    }
}
