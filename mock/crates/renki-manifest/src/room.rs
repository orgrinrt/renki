//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The memory a read uses: five shelves the caller lends.

use core::fmt;

use notko::Maybe;
use notko::lend::Lend;
use renki_config::Layer;
use tomlfuse_parse::Node;

use crate::Toml;

/// One of the room's five shelves, as a refusal names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shelf {
    /// The text of every layer read, back to back.
    Text,
    /// Where the store writes each string it decodes and each key it spells
    /// whole.
    Spelling,
    /// The nodes of the parser's index, which is each document as it was read.
    Nodes,
    /// The base's path and each joined include path, each ending in a NUL.
    Path,
    /// A slot for every layer the read finds.
    Layer,
}

impl fmt::Display for Shelf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Shelf::Text => "text",
            Shelf::Spelling => "spelling",
            Shelf::Nodes => "node",
            Shelf::Path => "path",
            Shelf::Layer => "layer",
        })
    }
}

/// One slot of the room's layer shelf: a layer the read found, or none.
pub(crate) type Slot<'r> = Maybe<Layer<'r, Toml>>;

/// The memory a read uses, five shelves the caller lends: the text, the
/// spelling shelf, the parser's nodes, the paths and the layer slots. Every
/// string a read hands out borrows from it.
#[derive(Debug)]
pub struct Room<'r> {
    pub(crate) text:     &'r mut [u8],
    pub(crate) spelling: &'r mut [u8],
    pub(crate) nodes:    &'r mut [Node],
    pub(crate) path:     &'r mut [u8],
    pub(crate) layers:   &'r mut [Slot<'r>],
}

impl<'r> Room<'r> {
    /// A room over what each lend gives: an array, a slice or storage of the
    /// caller's own. The nodes are set to [`Node::EMPTY`] and every layer
    /// slot emptied here, so a lend of any nodes and any slots will do.
    pub fn new<T, D, N, P, L>(
        text: &'r mut T,
        spelling: &'r mut D,
        nodes: &'r mut N,
        path: &'r mut P,
        layers: &'r mut L,
    ) -> Self
    where
        T: Lend<u8> + ?Sized,
        D: Lend<u8> + ?Sized,
        N: Lend<Node> + ?Sized,
        P: Lend<u8> + ?Sized,
        L: Lend<Slot<'r>> + ?Sized,
    {
        let nodes = nodes.lend();
        nodes.fill(Node::EMPTY);
        let layers = layers.lend();
        layers.fill(Maybe::Isnt);
        Room {
            text: text.lend(),
            spelling: spelling.lend(),
            nodes,
            path: path.lend(),
            layers,
        }
    }
}

/// How long the path shelf of a [`Rooms`] is: room for a base, its includes
/// and the longest path the C library resolves, which is 4096 bytes on linux.
const PATHS: usize = 16 * 1024;

/// The five shelves owned in fixed arrays, on the stack or in a static, for a
/// caller with no allocator: `TEXT` bytes of text, `NODES` nodes, `SPELLING`
/// bytes of spelling, 16 KiB of paths and `LAYERS` layer slots, the base and
/// `defaults` counted. Its slots hold the layers of the room it lends, so it
/// is borrowed for as long as that room's read is.
#[derive(Debug)]
pub struct Rooms<
    'r,
    const TEXT: usize,
    const NODES: usize,
    const SPELLING: usize,
    const LAYERS: usize,
> {
    text:     [u8; TEXT],
    spelling: [u8; SPELLING],
    nodes:    [Node; NODES],
    path:     [u8; PATHS],
    layers:   [Slot<'r>; LAYERS],
}

impl<'r, const TEXT: usize, const NODES: usize, const SPELLING: usize, const LAYERS: usize>
    Rooms<'r, TEXT, NODES, SPELLING, LAYERS>
{
    /// Every shelf empty.
    pub const fn new() -> Self {
        Rooms {
            text:     [0; TEXT],
            spelling: [0; SPELLING],
            nodes:    [Node::EMPTY; NODES],
            path:     [0; PATHS],
            layers:   [const { Maybe::Isnt }; LAYERS],
        }
    }

    /// The room over the five arrays.
    pub fn room(&'r mut self) -> Room<'r> {
        Room::new(
            &mut self.text,
            &mut self.spelling,
            &mut self.nodes,
            &mut self.path,
            &mut self.layers,
        )
    }
}

impl<const TEXT: usize, const NODES: usize, const SPELLING: usize, const LAYERS: usize> Default
    for Rooms<'_, TEXT, NODES, SPELLING, LAYERS>
{
    fn default() -> Self {
        Self::new()
    }
}
