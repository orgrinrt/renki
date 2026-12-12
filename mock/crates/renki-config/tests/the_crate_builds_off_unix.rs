//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The crate builds for a target that is not unix, so a reader on another
//! platform takes the same kinds.
//!
//! It checks the crate for real, for a target with an operating system layer
//! and one with none. A target that is not installed fails the test loudly,
//! as the launcher's unix guard does: a check that did not run is not a check
//! that passed, and rebuilding the standard library is not a test's work.

use std::process::Command;

const TARGETS: [&str; 2] = ["wasm32-unknown-unknown", "thumbv7em-none-eabihf"];

fn installed(target: &str) -> bool {
    Command::new("rustup")
        .args(["target", "list", "--installed"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .any(|l| l.trim() == target)
        })
        .unwrap_or(false)
}

fn check(target: &str, features: &[&str]) {
    assert!(
        installed(target),
        "the off-unix build was not checked, because {target} is not installed.\n`rustup target \
         add {target}` and run this again."
    );
    let out = Command::new(env!("CARGO"))
        .args(["check", "--target", target])
        .args(features)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo did not run");
    assert!(
        out.status.success(),
        "renki-config does not build for {target}:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

// Fails when the crate names `std`, a unix item or an operating system call
// anywhere a target without them reaches, or the check is taken from a target
// that is not installed.
#[test]
fn the_crate_checks_for_a_target_with_no_unix() {
    for target in TARGETS {
        check(target, &[]);
    }
}

// Fails when the feature `serde` brings `std`, a unix item or a dependency
// that does not build where those are not, into the crate.
#[test]
fn the_crate_checks_for_a_target_with_no_unix_with_serde_on() {
    for target in TARGETS {
        check(target, &["--features", "serde"]);
    }
}
