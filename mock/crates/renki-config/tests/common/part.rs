//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The part a file is of the manifest `app`, for the binaries that name a
//! layer by its file.

use notko::{Maybe, Outcome};
use renki_config::{Part, layer_of};

use crate::common::Toy;

/// The part a file is of the manifest `app`, which every test names.
pub fn part(file: &str) -> Part<'_> {
    match layer_of::<Toy>("app", file) {
        Outcome::Ok(Maybe::Is(p)) => p,
        other => panic!("{file} is no layer of app: {other:?}"),
    }
}
