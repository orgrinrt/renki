//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A manifest written under a directory of its own, and a room lent for as
//! long as the test runs, which every binary reads it in.

use std::fs;
use std::path::PathBuf;

use renki_manifest::{Room, Rooms};

/// The files of a manifest written under a directory named for `tag`; the
/// base's path, `app.toml` in it.
pub fn manifest(tag: &str, files: &[(&str, &str)]) -> String {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("renki-manifest-serde-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("a directory for the manifest");
    for (name, text) in files {
        fs::write(dir.join(name), text).expect("a file of the manifest");
    }
    dir.join("app.toml")
        .to_str()
        .expect("a path in UTF-8")
        .to_owned()
}

/// A room of plenty, lent for the rest of the test.
pub fn room() -> &'static mut Room<'static> {
    let rooms: &'static mut Rooms<'static, { 16 * 1024 }, 1024, { 16 * 1024 }, 16> =
        Box::leak(Box::new(Rooms::new()));
    Box::leak(Box::new(rooms.room()))
}
