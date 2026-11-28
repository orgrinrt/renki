//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A manifest read into a tool's own type.
//!
//! `renki-manifest` reads the layers and answers every key of the merged
//! view; this crate hands that view to `serde`, allocating nothing, every
//! string borrowed from the room the manifest was read into.

#![no_std]

mod access;
mod node;
mod refusal;

use notko::{Maybe, Outcome};
use renki_config::Part;
use renki_manifest::{Manifest, Room};
use serde::Deserialize;

use crate::node::Node;
use crate::refusal::At;
pub use crate::refusal::{BadManifest, BadSchema, SAID};

/// The manifest whose base is `path` read into `T`: found with every layer
/// in `room`, then deserialised from its merged view.
pub fn read<'r, T: Deserialize<'r>>(
    path: &str,
    room: &mut Room<'r>,
) -> Outcome<T, BadManifest<'r>> {
    match Manifest::find(path, room) {
        Outcome::Ok(manifest) => {
            match from_manifest::<T>(&manifest) {
                Outcome::Ok(t) => Outcome::Ok(t),
                Outcome::Err(e) => Outcome::Err(BadManifest::Schema(e)),
            }
        },
        Outcome::Err(e) => Outcome::Err(BadManifest::Read(e)),
    }
}

/// A manifest already found read into `T` from its merged view.
pub fn from_manifest<'r, T: Deserialize<'r>>(manifest: &Manifest<'r>) -> Outcome<T, BadSchema<'r>> {
    let view = manifest.view();
    let mut base = "";
    for slot in view.layers() {
        if let Maybe::Is(layer) = slot
            && matches!(layer.part(), Part::Base)
        {
            base = layer.label();
        }
    }
    let at = At {
        file:    base,
        line:    Maybe::Isnt,
        key:     Maybe::Isnt,
        element: Maybe::Isnt,
    };
    let root = Node::Table {
        view,
        key: Maybe::Isnt,
        at,
    };
    match T::deserialize(root) {
        Ok(t) => Outcome::Ok(t),
        Err(e) => {
            let at = match e.at {
                Maybe::Is(at) => at,
                Maybe::Isnt => at,
            };
            Outcome::Err(BadSchema::new(at, e.said))
        },
    }
}
