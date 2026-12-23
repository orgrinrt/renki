//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The collision checks of a descriptor's names: the `pin` query against the crate's other
//! queries, the launcher's flags and the tool's own commands.

use super::*;
use crate::command::{Command, Invocation};

const BASE: Tool = Tool {
    short: "widget",
    config_file: "w.toml",
    pin_keys: crate::pin_keys!("w"),
    engine_crate: "engine",
    cache_namespace: "w",
    default_url: "u",
    launcher_crate: "w",
    ..Tool::CONVENTIONS
};

fn nothing(_: &Invocation<'_>) -> Result<(), String> {
    Ok(())
}

const SETTINGS: &[renki_config::Declared<'static, crate::config::Toml>] =
    &[renki_config::Setting::<renki_config::Bool, renki_config::User>::new(
        "strict", "false", "A flag.",
    )
    .row()];

// Fails if the conventions leave the pin query unnamed, or name it anything but `pin`.
#[test]
fn the_conventions_answer_the_pin_query_under_pin() {
    assert_eq!(Tool::CONVENTIONS.pin_query, Some("pin"));
    assert_eq!(BASE.defect(), None);
}

// Fails if `Tool::defect` stops refusing any one of the names the pin query would be shadowed
// or swallowed under: each arm is a descriptor that would run and answer the wrong thing quietly.
#[test]
fn a_pin_query_name_that_never_runs_is_refused() {
    const CASES: [(Tool, &str); 6] = [
        (
            Tool {
                pin_query: Some(""),
                ..BASE
            },
            "pin_query is empty",
        ),
        (
            Tool {
                pin_query: Some("locate"),
                ..BASE
            },
            "locate's subcommand",
        ),
        (
            Tool {
                settings: SETTINGS,
                pin_query: Some("config"),
                ..BASE
            },
            "pin_query is `config`",
        ),
        (
            Tool {
                pin_query: Some("--dir"),
                ..BASE
            },
            "same as dir_flag",
        ),
        (
            Tool {
                pin_query: Some("--engine"),
                ..BASE
            },
            "same as engine_flag",
        ),
        (
            Tool {
                settings: SETTINGS,
                pin_query: Some("--cfg"),
                ..BASE
            },
            "pin_query is `--cfg`",
        ),
    ];
    for (bad, expect) in &CASES {
        let why = bad.defect().expect("a broken pin query was not refused");
        assert!(why.contains(expect), "wrong refusal for {expect:?}: {why}");
    }
    // Settled at build time, as the rest of `defect` is.
    const _: () = assert!(CASES[0].0.defect().is_some());
    const _: () = assert!(CASES[3].0.defect().is_some());
}

// Fails if a tool command named after the pin query is let through, since the query is tried
// first and the command would never run.
#[test]
fn a_command_named_pin_is_refused_while_the_query_is_named_so() {
    const WITH_COMMAND: Tool = Tool {
        commands: &[Command {
            name: "pin",
            doc:  "d",
            run:  nothing,
        }],
        ..BASE
    };
    let why = WITH_COMMAND
        .defect()
        .expect("a command named pin was not refused");
    assert!(why.contains("same as pin_query"), "{why}");
    const _: () = assert!(WITH_COMMAND.defect().is_some());
}

// Fails if a tool that gives the query up is still refused a command of the name, or if a tool
// keeping it is refused a command of another name.
#[test]
fn a_tool_without_the_query_may_have_a_command_of_its_name() {
    const NO_QUERY: Tool = Tool {
        pin_query: None,
        commands: &[Command {
            name: "pin",
            doc:  "d",
            run:  nothing,
        }],
        ..BASE
    };
    assert_eq!(NO_QUERY.defect(), None);
    const OTHER: Tool = Tool {
        commands: &[Command {
            name: "pins",
            doc:  "d",
            run:  nothing,
        }],
        ..BASE
    };
    assert_eq!(OTHER.defect(), None);
}

// Fails if a declaration of a root to fall back on is let through that could never do anything, or that
// a repository could set, or if a sound one is refused.
#[test]
fn a_root_outside_that_names_nothing_usable_is_refused() {
    use renki_config::{Bool, Declared, Either, List, PathText, Repo, Setting, Text, User};

    use crate::config::Toml;
    use crate::outside::Outside;

    const ROWS: &[Declared<'static, Toml>] = &[
        Setting::<PathText, User>::new("path", "", "A path of the person's.").row(),
        Setting::<Text, User>::new("text", "", "A text of the person's.").row(),
        Setting::<PathText, Either>::new("either", "", "Anybody's.").row(),
        Setting::<PathText, Repo>::new("repo", "", "The repository's.").row(),
        Setting::<Bool, User>::new("flag", "false", "No path.").row(),
        Setting::<List<PathText>, User>::new("list", "[]", "Many.").row(),
    ];
    const fn with(setting: &'static str, verbs: &'static [&'static str]) -> Tool {
        Tool {
            settings: ROWS,
            commands: &[Command {
                name: "spawn",
                doc:  "d",
                run:  nothing,
            }],
            outside: Some(Outside {
                setting,
                verbs,
            }),
            ..BASE
        }
    }
    const SOUND: Tool = with("path", &["search", "read"]);
    const _: () = assert!(SOUND.defect().is_none());
    assert_eq!(with("text", &["search"]).defect(), None);

    for (setting, why) in [
        ("missing", "not declared"),
        ("", "not declared"),
        ("either", "may be set by a repository"),
        ("repo", "may be set by a repository"),
        ("flag", "neither text nor a path"),
        ("list", "neither text nor a path"),
    ] {
        let said = with(setting, &["search"]).defect().expect(setting);
        assert!(said.contains(why), "{setting}: {said}");
    }
    let verbs: [(&'static [&'static str], &str); 9] = [
        (&[], "outside.verbs is empty"),
        (&["search", ""], "a verb of outside is empty"),
        (&["search", "locate"], "never reaches the engine"),
        (&["config"], "never reaches the engine"),
        (&["pin"], "never reaches the engine"),
        (&["spawn"], "never reaches the engine"),
        (&["--dir"], "never reaches the engine"),
        (&["--engine"], "never reaches the engine"),
        (&["--cfg"], "never reaches the engine"),
    ];
    for (verbs, why) in verbs {
        let said = with("path", verbs).defect().expect(why);
        assert!(said.contains(why), "{verbs:?}: {said}");
    }
}
