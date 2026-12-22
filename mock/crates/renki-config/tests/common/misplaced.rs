//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The walk of misplaced keys, taken whole.

use notko::Maybe;
use renki_config::{Declared, Layer, Walk, misplaced_keys};

use crate::common::Toy;

/// Each step of the walk of misplaced keys: the person's setting, the key held
/// and the label of the layer that holds it.
pub fn misplaced<'d>(
    rows: &'d [Declared<'_, Toy>],
    repo: &'d [Maybe<Layer<'d, Toy>>],
) -> Vec<(&'d str, &'d str, &'d str)> {
    let mut walk = misplaced_keys(rows, repo);
    let mut out = Vec::new();
    while let Maybe::Is((setting, held, layer)) = walk.step() {
        out.push((setting, held, layer.label()));
    }
    out
}
