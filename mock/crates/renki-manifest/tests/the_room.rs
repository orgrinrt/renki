//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The room a read is lent: a layer shelf that falls short is refused with
//! the count of layers found, and slots that held layers before are read as
//! empty ones.

use std::fs;
use std::path::PathBuf;

use notko::lend::Exhausted;
use notko::{Maybe, Outcome};
use renki_manifest::{BadRead, Manifest, Room, Shelf};
use tomlfuse_parse::Node;

/// A manifest of a base and two layers, written under a directory of its own.
fn manifest(tag: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("renki-manifest-room-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("a directory for the manifest");
    fs::write(dir.join("app.toml"), "port = 1\n").expect("the base");
    fs::write(dir.join("app.local.toml"), "port = 2\n").expect("a layer");
    fs::write(dir.join("app.zz.toml"), "name = \"z\"\n").expect("a layer");
    dir.join("app.toml")
}

/// The dump of the manifest at `base` read into a room of `slots` layer
/// slots, or its refusal's line.
fn read_with<'r>(
    base: &str,
    slots: &'r mut [Maybe<renki_config::Layer<'r, renki_manifest::Toml>>],
    text: &'r mut [u8],
    spelling: &'r mut [u8],
    nodes: &'r mut [Node],
    path: &'r mut [u8],
) -> Result<String, String> {
    let mut room = Room::new(text, spelling, nodes, path, slots);
    match Manifest::find(base, &mut room) {
        Outcome::Ok(m) => {
            let mut out = String::new();
            m.dump(&mut out).expect("a dump into a string");
            Ok(out)
        },
        Outcome::Err(e) => Err(e.to_string()),
    }
}

#[test]
fn a_short_layer_shelf_is_refused_with_the_count_found() {
    // Mutation: the slots overrun, or the shelf named is another.
    let base = manifest("short");
    let base = base.to_str().unwrap();
    let (mut text, mut spelling, mut nodes, mut path) = (
        vec![0u8; 4096],
        vec![0u8; 4096],
        vec![Node::EMPTY; 256],
        vec![0u8; 16384],
    );
    let mut slots = vec![Maybe::Isnt; 2];
    let mut room = Room::new(
        &mut text[..],
        &mut spelling[..],
        &mut nodes[..],
        &mut path[..],
        &mut slots[..],
    );
    let Outcome::Err(e) = Manifest::find(base, &mut room) else {
        panic!("two slots hold three layers");
    };
    let BadRead::Room {
        shelf,
        exhausted,
        ..
    } = e
    else {
        panic!("{e:?}");
    };
    assert_eq!(shelf, Shelf::Layer);
    assert_eq!(exhausted, Exhausted {
        wanted: 3,
        had:    2,
    });
    assert!(
        e.to_string()
            .ends_with(": the room's layer shelf holds 2, and the read wants at least 3")
    );
    // the control: three slots read it
    let (mut text, mut spelling, mut nodes, mut path) = (
        vec![0u8; 4096],
        vec![0u8; 4096],
        vec![Node::EMPTY; 256],
        vec![0u8; 16384],
    );
    let mut slots = vec![Maybe::Isnt; 3];
    let got = read_with(
        base,
        &mut slots,
        &mut text,
        &mut spelling,
        &mut nodes,
        &mut path,
    );
    assert_eq!(got, read_with_fresh(base));
    assert!(got.is_ok(), "{got:?}");
}

/// The same manifest's dump read into a fresh room of plenty.
fn read_with_fresh(base: &str) -> Result<String, String> {
    let (mut text, mut spelling, mut nodes, mut path) = (
        vec![0u8; 4096],
        vec![0u8; 4096],
        vec![Node::EMPTY; 256],
        vec![0u8; 16384],
    );
    let mut slots = vec![Maybe::Isnt; 16];
    read_with(
        base,
        &mut slots,
        &mut text,
        &mut spelling,
        &mut nodes,
        &mut path,
    )
}

#[test]
fn slots_that_held_layers_before_are_read_as_empty_ones() {
    // Mutation: the room leaves what its slots held, so a stale layer stacks.
    let base = manifest("reused");
    let base = base.to_str().unwrap();
    let want = read_with_fresh(base).expect("the manifest reads");
    assert!(want.contains("port = 2"), "{want}");
    // a stale layer from another read is left in every slot
    let other =
        std::env::temp_dir().join(format!("renki-manifest-room-other-{}", std::process::id()));
    let _ = fs::remove_dir_all(&other);
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join("app.toml"), "stale = true\n").unwrap();
    let text: &'static mut [u8] = Box::leak(vec![0u8; 4096].into_boxed_slice());
    let nodes: &'static mut [Node] = Box::leak(vec![Node::EMPTY; 256].into_boxed_slice());
    let spelling: &'static mut [u8] = Box::leak(vec![0u8; 4096].into_boxed_slice());
    let path: &'static mut [u8] = Box::leak(vec![0u8; 16384].into_boxed_slice());
    let mut seed = vec![Maybe::Isnt; 1];
    let mut room = Room::new(text, spelling, nodes, path, &mut seed[..]);
    let Outcome::Ok(m) = Manifest::find(other.join("app.toml").to_str().unwrap(), &mut room) else {
        panic!("the other manifest reads");
    };
    let stale = m.stack()[0];
    let mut slots = vec![stale; 16];
    let (mut text, mut spelling, mut nodes, mut path) = (
        vec![0u8; 4096],
        vec![0u8; 4096],
        vec![Node::EMPTY; 256],
        vec![0u8; 16384],
    );
    let got = read_with(
        base,
        &mut slots,
        &mut text,
        &mut spelling,
        &mut nodes,
        &mut path,
    );
    assert_eq!(got, Ok(want));
}
