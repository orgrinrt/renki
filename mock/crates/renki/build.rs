//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! Hands the target this crate is compiled for to the crate as `RENKI_TARGET`.
//!
//! Cargo gives `TARGET` to a build script alone, so the crate cannot read it itself. The text is
//! the one the launcher binary was compiled for, known with no toolchain on the machine it runs on.

fn main() {
    let target = std::env::var("TARGET").expect("cargo sets TARGET for a build script");
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rustc-env=RENKI_TARGET={target}");
}
