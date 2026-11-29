//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A manifest found and read with its layers.

use notko::{Maybe, Outcome};
use renki_config::{Layer, Stack};

use crate::layers::Found;
use crate::reader::Reader;
use crate::{BadRead, Room, Toml, Unix};

/// A manifest read with its layers: the base, `defaults` and every layer
/// beside it or reached through `meta.overlays.include` whose `meta.when`
/// holds, in the stack's order and checked whole.
#[derive(Debug, Clone, Copy)]
pub struct Manifest<'r> {
    layers:    &'r [Maybe<Layer<'r, Toml>>],
    stack:     Stack<'r, Toml>,
    untracked: bool,
}

impl<'r> Manifest<'r> {
    /// The manifest whose base is `path`, read into `room`, which the read
    /// spends.
    pub fn find(path: &str, room: &mut Room<'r>) -> Outcome<Self, BadRead<'r>> {
        match Reader::<'r, Unix>::find(path, room) {
            Outcome::Ok(Found {
                layers,
                stack,
                untracked,
            }) => {
                Outcome::Ok(Manifest {
                    layers,
                    stack,
                    untracked,
                })
            },
            Outcome::Err(e) => Outcome::Err(e),
        }
    }

    /// The read layers as a checked `renki_config::Stack`, every key of which
    /// `renki_config::stacked` answers.
    pub const fn view(&self) -> Stack<'r, Toml> {
        self.stack
    }

    /// The read layers' slots, lowest first, for `renki_config::resolve`.
    pub const fn stack(&self) -> &'r [Maybe<Layer<'r, Toml>>] {
        self.layers
    }

    /// Whether the untracked check ran, which it does only where processes
    /// may run.
    pub(crate) const fn untracked_checked(&self) -> bool {
        self.untracked
    }
}
