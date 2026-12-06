//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! What a read of one TOML text takes, answered with no memory of its own.
//!
//! A caller with an allocator allocates what these two say; a caller with none
//! lends arrays. Neither holds a heap here.

use notko::Outcome;
use tomlfuse_parse::Node;

use crate::{Toml, Unread};

impl Toml {
    /// The nodes of the index a text of `len` bytes can need at most: the
    /// parser's bound, so a caller of the store names none of the parser's.
    pub const fn nodes_for(len: usize) -> usize {
        tomlfuse_parse::nodes_for(len)
    }

    /// The bytes of spelling shelf a read of `text` takes, found by reading it
    /// into `nodes`, which hold at least [`Toml::nodes_for`] of its length: the
    /// number a read refused for want of a spelling shelf is told. A node shelf
    /// that falls short is refused as [`Unread::Short`] on the index, and a text
    /// the parser refuses as [`Unread::Refused`] with its line, so a caller that
    /// reads the text next may take 0 and let that read say why it was not read.
    pub fn spelling_for(text: &str, nodes: &mut [Node]) -> Outcome<usize, Unread> {
        match Self::parsed(text.as_bytes(), nodes) {
            Outcome::Ok(doc) => Outcome::Ok(Self::spelling_of(&doc).1),
            Outcome::Err(refused) => Outcome::Err(refused),
        }
    }
}
