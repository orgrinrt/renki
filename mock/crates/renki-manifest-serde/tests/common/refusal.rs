//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A manifest read into a type with every part of a refusal kept, for the
//! binaries that ask where a refusal stands.

use renki_manifest_serde::{BadManifest, read as read_manifest};
use serde::Deserialize;

use crate::common::room;

/// What reading a manifest into `T` answered, with every part of a refusal.
#[derive(Debug)]
pub enum Read<T> {
    Ok(T),
    Schema {
        file:    String,
        line:    Option<usize>,
        key:     Option<String>,
        element: Option<usize>,
        said:    String,
        text:    String,
    },
    Reader(String),
}

/// The manifest at `base` read into `T`.
pub fn read<T: Deserialize<'static>>(base: &str) -> Read<T> {
    match read_manifest::<T>(base, room()) {
        Ok(t) => Read::Ok(t),
        Err(BadManifest::Schema(e)) => {
            Read::Schema {
                file:    e.file().to_owned(),
                line:    e.line(),
                key:     e.key().map(str::to_owned),
                element: e.element(),
                said:    e.said().to_owned(),
                text:    e.to_string(),
            }
        },
        Err(BadManifest::Read(e)) => Read::Reader(e.to_string()),
    }
}
