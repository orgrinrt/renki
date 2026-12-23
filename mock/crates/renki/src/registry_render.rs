//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The registry written as TOML, every key and string spelled by the store's
//! writer, so what is written the store reads back.

use renki_manifest::{write_key, write_string};

use super::Registry;

impl Registry {
    /// The registry as the TOML text [`Registry::load`] reads back: `last_gc`,
    /// then a `[[consumer]]` table per consumer and a `[[build]]` table per
    /// build, each of its fields in a fixed order, every key and string spelled
    /// by the store's writer.
    pub(crate) fn render(&self) -> String {
        let mut out = String::new();
        Row::new(&mut out).int("last_gc", self.last_gc);
        for c in &self.consumers {
            out.push_str("\n[[consumer]]\n");
            Row::new(&mut out)
                .text("root", &c.root)
                .text("name", &c.name)
                .text("workdir", &c.workdir)
                .text("engine_url", &c.engine_url)
                .text("pin_form", &c.pin_form)
                .text("pin_value", &c.pin_value)
                .text("key", &c.key)
                .text("commit", &c.commit)
                .text("label", &c.label)
                .text("from", &c.from)
                .flag("untracked", c.untracked)
                .int("wanted", c.wanted)
                .flag("root_exact", c.root_exact)
                .int("last_seen", c.last_seen);
        }
        for b in &self.builds {
            out.push_str("\n[[build]]\n");
            Row::new(&mut out)
                .text("key", &b.key)
                .text("engine_url", &b.engine_url)
                .text("key_rev", &b.key_rev)
                .text("toolchain", &b.toolchain)
                .int("built_at", b.built_at)
                .int("last_used", b.last_used);
        }
        out
    }
}

/// The lines of one table, each `key = value`: of the registry, and of a lock.
pub(crate) struct Row<'o> {
    out: &'o mut String,
}

impl<'o> Row<'o> {
    pub(crate) fn new(out: &'o mut String) -> Self {
        Row {
            out,
        }
    }

    fn key(self, key: &str) -> Self {
        // writing into a `String` does not fail
        let _ = write_key(key, self.out);
        self.out.push_str(" = ");
        self
    }

    pub(crate) fn text(self, key: &str, value: &str) -> Self {
        let row = self.key(key);
        let _ = write_string(value, row.out);
        row.out.push('\n');
        row
    }

    fn int(self, key: &str, value: u64) -> Self {
        let row = self.key(key);
        row.out.push_str(&value.to_string());
        row.out.push('\n');
        row
    }

    fn flag(self, key: &str, value: bool) -> Self {
        let row = self.key(key);
        row.out.push_str(if value { "true" } else { "false" });
        row.out.push('\n');
        row
    }
}
