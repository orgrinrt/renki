//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The target the launcher was built for.

/// The target this launcher was compiled for, as cargo spells it: `x86_64-unknown-linux-gnu`.
///
/// Handed over by the crate's build script, so it names the target of the binary that is running
/// and needs no toolchain on the machine. Unlike `std::env::consts`, it names the vendor and the
/// environment, so a gnu and a musl build differ. It is what a row of a built file is keyed by,
/// and it is always a `renki_config::Target`.
pub const TARGET: &str = env!("RENKI_TARGET");

#[cfg(test)]
#[path = "target_tests.rs"]
mod tests;
