//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The registry written and read back: every field as it was written, whatever its text holds.

use super::*;

#[test]
fn every_field_written_reads_back_as_written_whatever_its_text_holds() {
    // Mutation: the renderer leaves a field out, writes one under the wrong
    // key, or spells a string without escaping its quote, backslash or newline;
    // the load then drops the row or the whole file, and a field reads back as
    // something else.
    let mut r = Registry {
        last_gc: 7,
        ..Registry::default()
    };
    r.record(&Recording {
        root:       "/home/ö/.work trees/a \"b\"\\c",
        root_exact: false,
        name:       "a.b",
        workdir:    "/w\nx",
        engine_url: "git+https://x?branch=dev#abc",
        form:       PinForm::Branch,
        pin_value:  "dev",
        key:        "k1",
        key_rev:    "abc",
        toolchain:  "nightly-2026-05-28",
        engine:     Engine::default(),
        wanted:     5,
        now:        100,
    });
    let dir = tempfile::tempdir().unwrap();
    let path = registry_path(dir.path());
    r.save(&path);
    let back = Registry::load(&path);
    let text = std::fs::read_to_string(&path).unwrap();
    assert_eq!(back.last_gc, 7, "{text}");
    let (c, b) = (&back.consumers[0], &back.builds[0]);
    let (rc, rb) = (&r.consumers[0], &r.builds[0]);
    assert_eq!(
        (
            &c.root,
            &c.name,
            &c.workdir,
            &c.engine_url,
            &c.pin_form,
            &c.pin_value,
            &c.key
        ),
        (
            &rc.root,
            &rc.name,
            &rc.workdir,
            &rc.engine_url,
            &rc.pin_form,
            &rc.pin_value,
            &rc.key
        ),
        "{text}"
    );
    assert_eq!(
        (c.root_exact, c.last_seen, c.wanted),
        (rc.root_exact, rc.last_seen, 5),
        "{text}"
    );
    assert_eq!(
        (
            &b.key,
            &b.engine_url,
            &b.key_rev,
            &b.toolchain,
            b.built_at,
            b.last_used
        ),
        (
            &rb.key,
            &rb.engine_url,
            &rb.key_rev,
            &rb.toolchain,
            rb.built_at,
            rb.last_used
        ),
        "{text}"
    );
    // the control: the file is what was read, not an empty registry
    assert!(!back.consumers.is_empty() && !back.builds.is_empty());
}
