//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A shelf taken front to back: each piece kept is the read's for as long as
//! the room is lent, and what is past the last piece is spare to work in.

use notko::lend::Exhausted;

/// A shelf and how much of it the read has kept.
pub(crate) struct Bump<'r, T> {
    rest:  &'r mut [T],
    given: usize,
}

impl<'r, T> Bump<'r, T> {
    /// The whole of `shelf`, nothing kept.
    pub(crate) fn new(shelf: &'r mut [T]) -> Self {
        let given = shelf.len();
        Bump {
            rest: shelf,
            given,
        }
    }

    /// How much is kept.
    pub(crate) fn kept(&self) -> usize {
        self.given - self.rest.len()
    }

    /// What is past the last piece kept, to work in until the next is kept.
    pub(crate) fn spare(&mut self) -> &mut [T] {
        &mut *self.rest
    }

    /// The first `n` of the spare, kept for the read. `n` is at most what
    /// [`Bump::spare`] holds.
    pub(crate) fn keep(&mut self, n: usize) -> &'r mut [T] {
        let rest = core::mem::take(&mut self.rest);
        let (kept, rest) = rest.split_at_mut(n.min(rest.len()));
        self.rest = rest;
        kept
    }

    /// A shortage of the spare, `Exhausted` over the spare alone, said of the
    /// whole shelf: what was kept before it counted in both.
    pub(crate) fn whole(&self, of_spare: Exhausted) -> Exhausted {
        Exhausted {
            wanted: of_spare.wanted + self.kept(),
            had:    self.given,
        }
    }
}
