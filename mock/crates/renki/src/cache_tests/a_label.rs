//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The label of a resolved pin handed to its build apart from the commit its attempt selects.
//! The fixtures and the install are `a_new_revision`'s.

use std::process::Command;

use super::a_new_revision::{commit_word, fixture_repo, key, name_toolchain, version_of};
use crate::extension::{Cargo, CargoPlan};

#[test]
fn a_resolved_pin_hands_its_label_apart_from_the_commit_its_attempt_selects() {
    // Mutation: an attempt by `--rev` labelled by the commit it names prints the commit.
    let tmp = tempfile::tempdir().unwrap();
    let repo = fixture_repo(tmp.path());
    let one = commit_word(&repo, "one");
    name_toolchain(tmp.path());
    let into = key(tmp.path(), &one);
    let plan = CargoPlan {
        attempts:   vec![vec![
            "--git".into(),
            format!("file://{}", repo.display()),
            "--rev".into(),
            one.clone(),
            "engine".into(),
        ]],
        bin:        "engine".into(),
        crate_name: "engine".into(),
        target_dir: into.join("target"),
        build_dir:  Some(tmp.path().join("shared")),
        dir:        Some(tmp.path().to_path_buf()),
    };
    let home = tmp.path().join("home");
    Cargo::build_as(
        &plan,
        &into,
        Some("v0.1.0"),
        || {
            let mut cmd = Command::new("cargo");
            cmd.env("CARGO_HOME", &home);
            cmd
        },
        |_| None,
    )
    .unwrap();
    assert_eq!(version_of(&into), "v0.1.0");
}
