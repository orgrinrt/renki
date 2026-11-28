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
