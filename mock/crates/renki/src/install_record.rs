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
use renki_config::Walk;
use renki_manifest::Toml;

use crate::toml::{Shelved, parse};

/// The file cargo records an install root's packages in.
const RECORD: &str = ".crates.toml";

/// Every file cargo keeps such a record in, the one read here and its newer form.
pub(crate) const RECORDS: [&str; 2] = [RECORD, ".crates2.json"];

/// Whether cargo's record in the install root `root` names `engine_crate` from
/// a source beginning `registry+` or `sparse+`. No record, a record that does
/// not read, and any other source are each `false`.
pub(crate) fn from_a_registry(root: &Path, engine_crate: &str) -> bool {
    let Ok(text) = std::fs::read_to_string(root.join(RECORD)) else {
        return false;
    };
    first_package(&text, |name, _version, source| {
        (name == engine_crate && (source.starts_with("registry+") || source.starts_with("sparse+")))
            .then_some(())
    })
    .is_some()
}

/// The first answer `pick` gives over the packages of the record `text`, each
/// handed as its name, its version and its source. The record is walked by the
/// entries of `[v1]`, each named by its key as the file wrote it, so a name or
/// a source holding dots, spaces or an escape reaches `pick` as it is. A text
/// that does not read, or holds no `[v1]`, has no package.
pub(crate) fn first_package<R>(
    text: &str,
    mut pick: impl FnMut(&str, &str, &str) -> Option<R>,
) -> Option<R> {
    let mut shelves = Shelved::for_text(text);
    let doc = parse(RECORD, text, &mut shelves).ok()?;
    let Maybe::Is(v1) = Toml::entry(&doc, "v1") else {
        return None;
    };
    let mut decoded = vec![0u8; text.len()];
    let mut children = v1.children();
    while let Maybe::Is(child) = children.step() {
        let Some(key) = child.parsed().key() else {
            continue;
        };
        let name = key.name();
        let id = match name.as_borrowed() {
            Some(borrowed) => borrowed,
            None => {
                let Ok(spelled) = name.decode_into(&mut decoded) else {
                    continue;
                };
                spelled
            },
        };
        let mut words = id.splitn(3, ' ');
        let (Some(name), Some(version), Some(source)) = (words.next(), words.next(), words.next())
        else {
            continue;
        };
        let source = source.trim_start_matches('(').trim_end_matches(')');
        if let Some(answer) = pick(name, version, source) {
            return Some(answer);
        }
    }
    None
}

#[cfg(test)]
#[path = "install_record_tests.rs"]
mod tests;
