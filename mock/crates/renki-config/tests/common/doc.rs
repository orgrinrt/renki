//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A document of the toy store the test knows to be one, for the binaries that
//! read a text through it.

use renki_config::Store;

use crate::common::{Toy, ToyDoc};

/// A document the test knows to be one, over an index of a cell a line,
/// which is never short for the toy. The cells hold nothing, so leaking them
/// takes no memory.
pub fn doc(text: &str) -> ToyDoc<'_> {
    let index: &mut [()] = Box::leak(vec![(); text.lines().count()].into_boxed_slice());
    let spelling: &mut [u8] = Box::leak(vec![0u8; text.len()].into_boxed_slice());
    let shelves = Box::leak(Box::new((index, spelling)));
    Toy::parse(text, shelves).unwrap().unwrap()
}
