//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The digest of a built file.
//!
//! SHA-256, by the `sha2` crate with its default features off. [`EngineDigest`]
//! is the one place that crate is named, so a change of what computes the
//! digest is a change of this one type.

use renki_config::Sha256;
use sha2::Digest as _;

/// A SHA-256 being computed over a file as its chunks are read.
///
/// Not public: no tool and no other crate names it. Whoever writes a row
/// computes the digest by the same algorithm and spells it through
/// [`Sha256`], and a reader compares the bytes it computed with that value.
pub(crate) struct EngineDigest(sha2::Sha256);

impl EngineDigest {
    /// A digest of nothing yet.
    pub(crate) fn new() -> Self {
        Self(sha2::Sha256::new())
    }

    /// Take the next chunk of the file.
    pub(crate) fn update(&mut self, chunk: &[u8]) {
        self.0.update(chunk);
    }

    /// The digest of every chunk taken, in order.
    pub(crate) fn finish(self) -> Sha256 {
        Sha256::from_bytes(self.0.finalize().into())
    }
}

#[cfg(test)]
#[path = "digest_tests.rs"]
mod tests;
