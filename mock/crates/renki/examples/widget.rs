//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A whole launcher, for a tool called `widget`: the descriptor and a `main`.
//!
//! A repository pins the engine it wants in `widget.toml`, by `widget_version`
//! or one of its siblings, and `widget_git` where the source is not the default.

use renki::{Tool, pin_keys};

const TOOL: Tool = Tool {
    short: "widget",
    config_file: "widget.toml",
    pin_keys: pin_keys!("widget"),
    engine_crate: "widget-engine",
    cache_namespace: "widget",
    default_url: "https://example.invalid/widget.git",
    launcher_crate: "widget",
    ..Tool::CONVENTIONS
};

const _: () = assert!(TOOL.defect().is_none());

fn main() -> std::process::ExitCode {
    // SAFETY: the first statement of main, before any thread exists.
    unsafe { renki::run(&TOOL) }
}
