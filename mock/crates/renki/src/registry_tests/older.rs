//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A registry the previous release wrote, through the `toml` crate's serializer, read by this one.

use super::*;

#[test]
fn a_registry_the_toml_crate_wrote_is_read_with_every_row() {
    // The file is what the trunk's `Registry::save` wrote before the launcher
    // read through the store, one consumer and one build, byte for byte.
    // Mutation: a reader that refuses its layout, which `load` takes for an
    // empty registry, so the upgrade drops every row in silence.
    let dir = std::env::temp_dir().join(format!("renki-older-registry-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("registry.toml");
    std::fs::write(&path, include_str!("written_by_the_toml_crate.toml")).unwrap();
    let r = Registry::load(&path);
    assert_eq!(r.last_gc, 1764300000);
    assert_eq!(r.consumers.len(), 1, "{r:?}");
    let c = &r.consumers[0];
    assert_eq!(
        (
            c.root.as_str(),
            c.name.as_str(),
            c.workdir.as_str(),
            c.engine_url.as_str()
        ),
        (
            "/home/u/proj",
            "gadget",
            "/home/u/proj",
            "https://github.com/o/engine.git"
        )
    );
    assert_eq!(
        (c.pin_form.as_str(), c.pin_value.as_str(), c.key.as_str()),
        ("branch", "dev", "0123abcd")
    );
    assert_eq!((c.root_exact, c.last_seen), (true, 1764300100));
    assert_eq!(r.builds.len(), 1, "{r:?}");
    let b = &r.builds[0];
    assert_eq!(
        (
            b.key.as_str(),
            b.engine_url.as_str(),
            b.key_rev.as_str(),
            b.toolchain.as_str()
        ),
        (
            "0123abcd",
            "https://github.com/o/engine.git",
            "89ef4567",
            "nightly-2026-05-28"
        )
    );
    assert_eq!((b.built_at, b.last_used), (1764200000, 1764300100));
    std::fs::remove_dir_all(&dir).unwrap();
}
