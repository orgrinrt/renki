//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A launcher two of whose engine's verbs run outside every repository, with the
//! engine of the one the person names in `outside.repo`.

use renki::config::Toml;
use renki::{Outside, Tool, pin_keys};
use renki_config::{Declared, Setting, Text, User};

const REPO: &str = "outside.repo";

const SETTINGS: &[Declared<'static, Toml>] = &[Setting::<Text, User>::new(
    REPO,
    "",
    "The repository whose engine runs `search` and `read` outside every one.",
)
.row()];

const TOOL: Tool = Tool {
    short: "widget",
    config_file: "widget.toml",
    pin_keys: pin_keys!("widget"),
    engine_crate: "widget-engine",
    cache_namespace: "widget",
    default_url: "https://example.invalid/widget.git",
    launcher_crate: "widget",
    settings: SETTINGS,
    outside: Some(Outside {
        setting: REPO,
        verbs:   &["search", "read"],
    }),
    ..Tool::CONVENTIONS
};

const _: () = assert!(TOOL.defect().is_none());

fn main() -> std::process::ExitCode {
    // SAFETY: the first statement of main, before any thread exists.
    unsafe { renki::run(&TOOL) }
}
