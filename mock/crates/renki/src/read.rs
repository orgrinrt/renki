//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A manifest read with its layers, into memory the launcher owns.
//!
//! `renki-manifest` reads into a room the caller lends and refuses a shelf
//! that falls short, naming how much the read wants. The launcher is `std`, so
//! it lends a room of a first size and, where a shelf falls short, allocates
//! the larger one and reads once more. That retry is written here once, and
//! every reading of a manifest the launcher does goes through it.

use std::path::Path;

use notko::{Maybe, Outcome};
use renki_config::{Layer, Stack};
use renki_manifest::{BadRead, Manifest, Room, Shelf, Toml};
use tomlfuse_parse::Node;

use crate::config::Base;

/// A layer slot of a room, as the manifest hands the stack out.
pub(crate) type Slot<'a> = Maybe<Layer<'a, Toml>>;

/// How many times a read is made with a larger room before it is refused: the
/// first, and a few after it, since a layer found only on a later read can ask
/// once more.
const ATTEMPTS: usize = 8;

/// The size of each shelf of a room.
#[derive(Debug, Clone, Copy)]
struct Sizes {
    text:     usize,
    spelling: usize,
    nodes:    usize,
    path:     usize,
    layers:   usize,
}

impl Sizes {
    /// The first room: enough for a configuration file with a few layers.
    const FIRST: Sizes = Sizes {
        text:     64 * 1024,
        spelling: 16 * 1024,
        nodes:    4096,
        path:     16 * 1024,
        layers:   16,
    };

    /// The room after `shelf` fell short with `wanted`: that shelf as large as
    /// the read said, and the nodes as many as a text of that length can need.
    fn grown(self, shelf: Shelf, wanted: usize) -> Sizes {
        let mut next = self;
        match shelf {
            Shelf::Text => {
                next.text = wanted.max(self.text);
                next.nodes = Toml::nodes_for(next.text).max(self.nodes);
            },
            Shelf::Spelling => next.spelling = wanted.max(self.spelling),
            Shelf::Nodes => next.nodes = wanted.max(Toml::nodes_for(self.text)).max(self.nodes + 1),
            Shelf::Path => next.path = wanted.max(self.path),
            Shelf::Layer => next.layers = wanted.max(self.layers),
        }
        next
    }
}

/// The memory of one room, at `sizes`: the five shelves a read lends.
type Shelves<'a> = (Vec<u8>, Vec<u8>, Vec<Node>, Vec<u8>, Vec<Slot<'a>>);

fn shelves<'a>(sizes: Sizes) -> Shelves<'a> {
    (
        vec![0; sizes.text],
        vec![0; sizes.spelling],
        vec![Node::EMPTY; sizes.nodes],
        vec![0; sizes.path],
        (0 .. sizes.layers).map(|_| Maybe::Isnt).collect(),
    )
}

/// What one file's read came to: the stack it found, checked, the empty one
/// where the file is not there, or the room that fell short and by how much.
enum Found<'a> {
    Stack(Stack<'a, Toml>),
    Short(Shelf, usize),
}

/// The stack of the manifest whose base is `base` in `room`, the empty one
/// where that is not a file, or the shelf that fell short.
fn find<'a>(base: Option<Base<'_>>, room: &mut Room<'a>) -> Result<Found<'a>, String> {
    let Some(base) = base.filter(|b| b.path().is_file()) else {
        return match Stack::new(&[]) {
            Outcome::Ok(empty) => Ok(Found::Stack(empty)),
            Outcome::Err(refused) => Err(refused.to_string()),
        };
    };
    let Some(text) = base.path().to_str() else {
        return Err(base.unread(&format!("{} is not a path of text", base.path().display())));
    };
    match Manifest::find(text, room) {
        Outcome::Ok(manifest) => Ok(Found::Stack(manifest.view())),
        Outcome::Err(BadRead::Room {
            shelf,
            exhausted,
            ..
        }) => Ok(Found::Short(shelf, exhausted.wanted)),
        Outcome::Err(refused) => Err(base.unread(&refused.to_string())),
    }
}

/// The refusal of a read whose room is short after [`ATTEMPTS`] of them.
const NO_ROOM: &str = "the room a manifest is read into could not be made large enough";

/// The stacks of the manifests whose bases are `first` and `second`, each
/// read with every layer beside it and checked by that read, handed to `with`
/// together while the rooms holding them live. A base that is not there, or
/// none named, is the empty stack, since a file nobody wrote is not an error;
/// one that is there and cannot be read is, with the refusal saying the base as
/// [`Base::unread`] does and naming the file and line within it.
///
/// `with` is handed `context` beside the stacks, borrowed for as long as they
/// are, since a reader that resolves over them wants both for one lifetime.
pub(crate) fn with_manifests<C, R>(
    context: &C,
    first: Option<Base<'_>>,
    second: Option<Base<'_>>,
    with: impl for<'x> FnOnce(&'x C, Stack<'x, Toml>, Stack<'x, Toml>) -> Result<R, String>,
) -> Result<R, String> {
    with_manifests_in(ATTEMPTS, context, first, second, with)
}

/// [`with_manifests`] in at most `attempts` reads, so a test has a room stay
/// short.
fn with_manifests_in<C, R>(
    attempts: usize,
    context: &C,
    first: Option<Base<'_>>,
    second: Option<Base<'_>>,
    with: impl for<'x> FnOnce(&'x C, Stack<'x, Toml>, Stack<'x, Toml>) -> Result<R, String>,
) -> Result<R, String> {
    let (mut first_size, mut second_size) = (Sizes::FIRST, Sizes::FIRST);
    for attempt in 1 ..= attempts {
        let (mut t1, mut s1, mut n1, mut p1, mut l1) = shelves(first_size);
        let (mut t2, mut s2, mut n2, mut p2, mut l2) = shelves(second_size);
        let mut room1 = Room::new(
            &mut t1[..],
            &mut s1[..],
            &mut n1[..],
            &mut p1[..],
            &mut l1[..],
        );
        let mut room2 = Room::new(
            &mut t2[..],
            &mut s2[..],
            &mut n2[..],
            &mut p2[..],
            &mut l2[..],
        );
        let (found1, found2) = (find(first, &mut room1)?, find(second, &mut room2)?);
        match (found1, found2) {
            (Found::Stack(a), Found::Stack(b)) => return with(context, a, b),
            (one, other) => {
                if attempt == attempts {
                    let short = if matches!(one, Found::Short(..)) { first } else { second };
                    return Err(short.map_or(NO_ROOM.to_owned(), |base| base.unread(NO_ROOM)));
                }
                if let Found::Short(shelf, wanted) = one {
                    first_size = first_size.grown(shelf, wanted);
                }
                if let Found::Short(shelf, wanted) = other {
                    second_size = second_size.grown(shelf, wanted);
                }
            },
        }
    }
    Err(NO_ROOM.to_owned())
}

/// The manifest whose base is `path`, read with every layer through
/// `Manifest::find` as the launcher reads it, handed to `with` as the stack
/// that read checked, for as long as the room it was read into lives.
///
/// The room is grown as `BadRead::Room` names, for at most eight reads, so a
/// manifest of any size is read. A base that is not there is no file anybody
/// wrote and no error: `with` is handed the empty stack. A file that is there
/// and cannot be read is refused with the read's own line, which names the
/// file, and a room still short after the eight reads is refused with `the
/// room a manifest is read into could not be made large enough`.
///
/// # Errors
///
/// The refusal of the read as above, or whatever `with` answers.
pub fn with_manifest<R>(
    path: &Path,
    with: impl for<'x> FnOnce(Stack<'x, Toml>) -> Result<R, String>,
) -> Result<R, String> {
    with_base(Base::callers(path), with)
}

/// [`with_manifest`] of `base`, whose refusal says whose file it is as
/// [`Base::unread`] does.
pub(crate) fn with_base<R>(
    base: Base<'_>,
    with: impl for<'x> FnOnce(Stack<'x, Toml>) -> Result<R, String>,
) -> Result<R, String> {
    with_manifests(&(), Some(base), None, |(), stack, _| with(stack))
}

#[cfg(test)]
#[path = "read_tests.rs"]
mod tests;
