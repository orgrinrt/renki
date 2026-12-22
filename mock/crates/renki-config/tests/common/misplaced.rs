//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The walk of misplaced keys, taken whole.

use notko::Maybe;
use renki_config::{Declared, Layer, Walk, dotted, misplaced_keys};

use crate::common::Toy;

/// Each person's setting the walk of misplaced keys hands out, with the label
/// of the layer that holds it, each step's key checked to stand at or under
/// its setting.
pub fn misplaced<'d>(
    rows: &'d [Declared<'_, Toy>],
    repo: &'d [Maybe<Layer<'d, Toy>>],
) -> Vec<(&'d str, &'d str)> {
    let mut walk = misplaced_keys(rows, repo);
    let mut out = Vec::new();
    while let Maybe::Is((setting, held, layer)) = walk.step() {
        assert!(
            dotted::under(held, setting).is(),
            "{held} is not under {setting}"
        );
        out.push((setting, layer.label()));
    }
    out
}
