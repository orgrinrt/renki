//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A slot of a stack, for the binaries that build one by hand.

use notko::Maybe;
use renki_config::Layer;

use crate::common::{Toy, ToyDoc};
use crate::part::part;

/// A slot holding one read layer of the manifest `app`, from its file name and document.
pub fn layer<'a>(file: &'a str, doc: &ToyDoc<'a>) -> Maybe<Layer<'a, Toy>> {
    Maybe::Is(Layer::new(part(file), file, *doc))
}
