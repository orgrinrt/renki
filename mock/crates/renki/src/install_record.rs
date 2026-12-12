//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! Cargo's record of what it installed into a root, `.crates.toml`, read for
//! the one thing a kept build under a version key needs: whether the registry
//! built it.
//!
//! Cargo writes one key per installed package under `[v1]`, spelled
//! `<name> <version> (<source>)`, the source as cargo names it: `registry+` and
//! `sparse+` for a registry, whichever protocol its index is read by,
//! `git+` for a git source and `path+` for a local one.

use std::path::Path;

use notko::Maybe;
use renki_config::{Store, Walk};
use renki_manifest::Toml;

use crate::toml::{Shelved, parse};

/// The file cargo records an install root's packages in.
const RECORD: &str = ".crates.toml";

/// Whether cargo's record in the install root `root` names `engine_crate` from
/// a source beginning `registry+` or `sparse+`. No record, a record that does
/// not read, and any other source are each `false`.
pub(crate) fn from_a_registry(root: &Path, engine_crate: &str) -> bool {
    let Ok(text) = std::fs::read_to_string(root.join(RECORD)) else {
        return false;
    };
    let mut shelves = Shelved::for_text(&text);
    let Ok(doc) = parse(RECORD, &text, &mut shelves) else {
        return false;
    };
    let mut keys = Toml::keys(&doc);
    while let Maybe::Is(key) = keys.step() {
        let Some(id) = key.strip_prefix("v1.") else {
            continue;
        };
        let id = id.trim_matches('"');
        let mut words = id.splitn(3, ' ');
        let (Some(name), Some(_version), Some(source)) = (words.next(), words.next(), words.next())
        else {
            continue;
        };
        let source = source.trim_start_matches('(').trim_end_matches(')');
        if name == engine_crate
            && (source.starts_with("registry+") || source.starts_with("sparse+"))
        {
            return true;
        }
    }
    false
}

#[cfg(test)]
#[path = "install_record_tests.rs"]
mod tests;
