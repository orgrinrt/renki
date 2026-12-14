//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! One layer out of its slot, for the binaries that read a layer and no stack.

use renki_config::Layer;

use crate::common::{Toy, ToyDoc};
use crate::part::part;

/// One read layer of the manifest `app`, out of its slot, for a reader that
/// takes a layer and no stack.
pub fn one<'a>(file: &'a str, doc: &ToyDoc<'a>) -> Layer<'a, Toy> {
    Layer::new(part(file), file, *doc)
}
