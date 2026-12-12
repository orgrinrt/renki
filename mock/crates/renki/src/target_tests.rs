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
