//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A manifest written under a directory of its own, and read into a type in
//! a room lent for as long as the test runs.

#![allow(dead_code)]

use std::fs;
use std::path::PathBuf;

use renki_manifest::{Room, Rooms};
use renki_manifest_serde::{BadManifest, read as read_manifest};
use serde::Deserialize;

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

/// What reading a manifest into `T` answered, with every part of a refusal.
#[derive(Debug)]
pub enum Read<T> {
    Ok(T),
    Schema {
        file:    String,
        line:    Option<usize>,
        key:     Option<String>,
        element: Option<usize>,
        said:    String,
        text:    String,
    },
    Reader(String),
}

/// A room of plenty, lent for the rest of the test.
pub fn room() -> Room<'static> {
    let rooms: &'static mut Rooms<'static, { 16 * 1024 }, 1024, { 16 * 1024 }, 16> =
        Box::leak(Box::new(Rooms::new()));
    rooms.room()
}

/// The manifest at `base` read into `T`.
pub fn read<T: Deserialize<'static>>(base: &str) -> Read<T> {
    let room: &'static mut Room<'static> = Box::leak(Box::new(room()));
    match read_manifest::<T>(base, room) {
        Ok(t) => Read::Ok(t),
        Err(BadManifest::Schema(e)) => {
            Read::Schema {
                file:    e.file().to_owned(),
                line:    e.line(),
                key:     e.key().map(str::to_owned),
                element: e.element(),
                said:    e.said().to_owned(),
                text:    e.to_string(),
            }
        },
        Err(BadManifest::Read(e)) => Read::Reader(e.to_string()),
    }
}
