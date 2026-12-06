//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! What a read of one TOML text takes, answered with no memory of its own.
//!
//! A caller with an allocator allocates what these two say; a caller with none
//! lends arrays. Neither holds a heap here.

use notko::Outcome;
use renki_config::{ShortShelf, StoreShelf};
use tomlfuse_parse::{Document, ErrorKind, Node, Options, Version};

use crate::toml::{dotted_len, each_escaped, each_key, line_of};
use crate::{Toml, Unread};

impl Toml {
    /// The nodes of the index a text of `len` bytes can need at most: the
    /// parser's bound, so a caller of the store names none of the parser's.
    /// It is usable where a concrete constant is, as the length of an array of
    /// a size given in the source, and no more: a length over a const generic
    /// is not promised.
    pub const fn nodes_for(len: usize) -> usize {
        tomlfuse_parse::nodes_for(len)
    }

    /// The bytes of spelling shelf a read of `text` takes, found by reading it
    /// into `nodes`, which hold at least [`Toml::nodes_for`] of its length: the
    /// number a read refused for want of a spelling shelf is told. A text that
    /// spells nothing answers `Ok(0)`, a text the parser refuses is refused as
    /// [`Unread::Refused`] with its line, and a node shelf that falls short is
    /// refused as [`Unread::Short`] on the index, so a caller that reads the
    /// text next may take 0 and let that read say why it was not read.
    pub fn spelling_for(text: &str, nodes: &mut [Node]) -> Outcome<usize, Unread> {
        match Self::parsed(text.as_bytes(), nodes) {
            Outcome::Ok(doc) => Outcome::Ok(Self::spelling_of(&doc).1),
            Outcome::Err(refused) => Outcome::Err(refused),
        }
    }

    /// The parser over `text`, its refusal as the store words it.
    pub(crate) fn parsed<'t, 'n>(
        text: &'t [u8],
        nodes: &'n mut [Node],
    ) -> Outcome<Document<'t, 'n>, Unread> {
        match tomlfuse_parse::parse(text, Options::new(Version::V1_1_0), nodes, &mut ()) {
            Ok(doc) => Outcome::Ok(doc),
            Err(e) => {
                Outcome::Err(match e.kind {
                    ErrorKind::Exhausted(x) => Unread::Short(ShortShelf::new(StoreShelf::Index, x)),
                    kind => Unread::Refused(kind, line_of(text, e.at)),
                })
            },
        }
    }

    /// The spelling a document needs: its decoded strings at their places,
    /// then its keys.
    pub(crate) fn spelling_of(doc: &Document<'_, '_>) -> (usize, usize) {
        let mut region = 0;
        each_escaped(doc.root(), &mut |_, span| region = region.max(span.end));
        let mut keys = 0;
        each_key(doc, &mut |path| keys += dotted_len(path) + 1);
        (region, region + keys)
    }
}
