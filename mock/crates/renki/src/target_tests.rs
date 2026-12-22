//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

use notko::Outcome;

use super::TARGET;

// Fails if the build script hands over text that is no `Target`, or none at all.
#[test]
fn the_target_is_one_a_row_can_be_keyed_by() {
    assert!(matches!(
        renki_config::Target::parse(TARGET),
        Outcome::Ok(_)
    ));
}

// Fails if the build script hands over anything but the target the test binary was compiled for,
// which is the host `rustc -vV` names on a native build, the only kind a test run is.
#[test]
fn on_a_native_build_the_target_is_the_host_rustc_names() {
    let out = std::process::Command::new("rustc")
        .arg("-vV")
        .output()
        .expect("rustc is needed to name the host");
    assert!(out.status.success(), "rustc -vV failed");
    let text = String::from_utf8_lossy(&out.stdout);
    let host = text
        .lines()
        .find_map(|l| l.strip_prefix("host: "))
        .expect("rustc -vV names a host");
    assert_eq!(TARGET, host);
}

// Fails if the build script hands over any variable but `TARGET`: it is compiled and run with a
// host and a target that differ, which no native build has.
#[test]
fn the_build_script_hands_over_the_target_and_not_the_host() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let script = dir.path().join("script");
    let compiled = std::process::Command::new("rustc")
        .args(["--edition", "2024", "-o"])
        .arg(&script)
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/build.rs"))
        .output()
        .expect("rustc is needed to compile the build script");
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let said = std::process::Command::new(&script)
        .env("TARGET", "wasm32-unknown-unknown")
        .env("HOST", "x86_64-unknown-linux-gnu")
        .output()
        .expect("the build script runs");
    assert!(said.status.success());
    let lines = String::from_utf8_lossy(&said.stdout);
    assert!(
        lines
            .lines()
            .any(|l| l == "cargo::rustc-env=RENKI_TARGET=wasm32-unknown-unknown"),
        "{lines}"
    );
    assert!(!lines.contains("x86_64-unknown-linux-gnu"), "{lines}");
}
