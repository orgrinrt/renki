//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A checked stack, for the binaries that resolve or merge over one.

use notko::Maybe;
use renki_config::{Layer, Stack};

use crate::common::Toy;

/// A stack the test knows to be sound, checked.
pub fn sound<'a>(layers: &'a [Maybe<Layer<'a, Toy>>]) -> Stack<'a, Toy> {
    Stack::new(layers).unwrap()
}
