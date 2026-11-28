//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A manifest read into a type, for the binaries that expect it to read.

use renki_manifest_serde::read;
use serde::Deserialize;

use crate::common::room;

/// The manifest at `base` read into `T`; a refusal fails the test with its line.
pub fn whole<T: Deserialize<'static>>(base: &str) -> T {
    match read::<T>(base, room()) {
        Ok(t) => t,
        Err(e) => panic!("the manifest reads: {e}"),
    }
}
