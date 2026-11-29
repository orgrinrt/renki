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
// The readme's `rust` blocks are compiled as doctests, so the usage a stranger
// copies is one the crate still accepts. On the crate root rather than on a
// carrier type, since a type would be one more name the design has to account
// for.
#![cfg_attr(doctest, doc = include_str!("../README.md"))]

mod access;
mod node;
mod refusal;

use renki_config::{Part, Stack};
use renki_manifest::{Manifest, Room, Toml};
use serde::Deserialize;

use crate::node::Node;
use crate::refusal::At;
pub use crate::refusal::{BadManifest, BadSchema, SAID};

/// The manifest whose base is `path` read into `T`: found with every layer
/// in `room`, then deserialised from its merged view.
pub fn read<'r, T: Deserialize<'r>>(path: &str, room: &mut Room<'r>) -> Result<T, BadManifest<'r>> {
    let manifest = Result::from(Manifest::find(path, room)).map_err(BadManifest::Read)?;
    from_manifest::<T>(&manifest).map_err(BadManifest::Schema)
}

/// A manifest already found read into `T` from its merged view.
pub fn from_manifest<'r, T: Deserialize<'r>>(manifest: &Manifest<'r>) -> Result<T, BadSchema<'r>> {
    from_view::<T>(manifest.view())
}

/// A checked stack the caller built read into `T`, its refusals naming the
/// file by the base layer's label.
pub fn from_view<'r, T: Deserialize<'r>>(view: Stack<'r, Toml>) -> Result<T, BadSchema<'r>> {
    let mut base = "";
    for slot in view.layers() {
        if let Some(layer) = slot.as_ref().map_or(None, Some)
            && matches!(layer.part(), Part::Base)
        {
            base = layer.label();
        }
    }
    let at = At {
        file:    base,
        line:    None,
        key:     None,
        element: None,
    };
    let root = Node::Table {
        view,
        key: None,
        at,
    };
    T::deserialize(root).map_err(|e| BadSchema::new(e.at.unwrap_or(at), e.said))
}
