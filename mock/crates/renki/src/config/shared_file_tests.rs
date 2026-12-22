//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A tool whose repository file is its engine's manifest too: the keys of the
//! engine there are no unknown keys, and every other refusal of the settings
//! stands.

use std::path::{Path, PathBuf};
use std::process::Command;

use renki_config::{Bool, Choice, Declared, Either, Repo, Setting, Text, User, choices};

use super::*;
use crate::tool::{RepoFile, Tool};

choices!(Theme = "dark" | "light");

const SETTINGS: &[Declared<'static, Toml>] = &[
    Setting::<Choice<Theme>, User>::new("theme", "dark", "Which look the pages use.").row(),
    Setting::<Bool, Repo>::new("strict", "false", "Whether the gate refuses on warnings.").row(),
    Setting::<Bool, Either>::new("loud", "false", "Whether it talks.").row(),
];

/// A tool whose engine reads the repository's file too.
const SHARED: Tool = Tool {
    short: "t",
    config_file: "t.toml",
    pin_keys: crate::pin_keys!("t"),
    engine_crate: "engine",
    cache_namespace: "tns",
    default_url: "u",
    launcher_crate: "t-launcher",
    settings: SETTINGS,
    repo_file: RepoFile::EngineReadsToo,
    ..Tool::CONVENTIONS
};

/// The same tool, its repository file the launcher's alone.
const OWN: Tool = Tool {
    repo_file: RepoFile::LauncherOnly,
    ..SHARED
};

/// A repository file as an engine that reads it writes it: its own keys and
/// tables first, the pin key and a setting among them.
const ENGINES_FILE: &str = "name = \"site\"\nt_version = \"1.0.0\"\nstrict = true\nsources = \
                            [\"a\", \"b\"]\n[engine]\njobs = 4\n[[rules]]\nmatch = \"*.md\"\n";

fn none() -> Cli {
    Cli::take_with(Vec::new(), Vec::new())
        .expect("no arguments")
        .0
}

fn texts(user: Option<&str>, repo: Option<&str>) -> Texts {
    let text = |t: Option<&str>| {
        match t {
            Some(t) => Maybe::Is(t.to_owned()),
            None => Maybe::Isnt,
        }
    };
    Texts {
        user: text(user),
        repo: text(repo),
    }
}

/// Each setting's key and text, or the refusal.
fn resolved(
    tool: &Tool,
    user: Option<&str>,
    repo: Option<&str>,
) -> Result<Vec<(String, String)>, String> {
    resolve_all(tool, &none(), &texts(user, repo), Path::new("user.toml")).map(|all| {
        all.into_iter()
            .map(|s| (s.key().to_owned(), s.text().to_owned()))
            .collect()
    })
}

fn has(all: &[(String, String)], key: &str, text: &str) -> bool {
    all.iter().any(|(k, t)| k == key && t == text)
}

/// A file in `dir`, and its path.
fn file(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).expect("fixture written");
    path
}

fn git_init(dir: &Path) {
    let status = Command::new("git")
        .args(["init", "--quiet"])
        .current_dir(dir)
        .status()
        .expect("git did not run");
    assert!(status.success(), "git init failed in {}", dir.display());
}

// Fails when the repository's stack of a tool whose engine reads it is asked
// for unknown keys, so the first key of the engine's is refused, or when the
// same file stops being refused for a tool whose file is the launcher's alone.
#[test]
fn a_tool_whose_engine_reads_its_repository_file_resolves_its_settings_over_the_engines_keys() {
    let all = resolved(&SHARED, Some("theme = \"light\"\n"), Some(ENGINES_FILE))
        .expect("the engine's keys are no unknown keys");
    assert!(has(&all, "strict", "true"), "{all:?}");
    assert!(has(&all, "theme", "light"), "{all:?}");
    assert!(has(&all, "loud", "false"), "{all:?}");
    // the control: the same files, the repository's the launcher's alone
    let refused = resolved(&OWN, Some("theme = \"light\"\n"), Some(ENGINES_FILE))
        .expect_err("the engine's key is unknown to a launcher that owns the file");
    assert!(refused.contains("\"name\""), "{refused}");
}

// Fails when a run of such a tool, which reads both files with the layers
// beside them, refuses a key of the engine's in the base or in a layer, or
// does not take the setting a layer overrides.
#[test]
fn a_run_of_a_tool_whose_engine_reads_its_repository_file_reads_every_layer_and_refuses_nothing() {
    let dir = tempfile::tempdir().expect("temporary directory");
    git_init(dir.path());
    let repo = file(dir.path(), "t.toml", ENGINES_FILE);
    file(
        dir.path(),
        "t.local.toml",
        "strict = false\n[engine]\njobs = 1\ncache = \"off\"\n",
    );
    let user = file(dir.path(), "user.toml", "loud = true\n");
    let files = crate::run_files::RunFiles::read(&SHARED, &none(), &user, Some(&repo))
        .expect("a run reads the engine's file and refuses no key of it");
    let get = |key: &str| {
        files
            .settings
            .iter()
            .find(|s| s.key() == key)
            .map(|s| s.text().to_owned())
    };
    assert_eq!(get("strict").as_deref(), Some("false"));
    assert_eq!(get("loud").as_deref(), Some("true"));
    let header = files.pin.header.as_ref().expect("the header");
    assert_eq!(
        header.pin,
        Some(crate::manifest::Reference::Version("1.0.0".into()))
    );
    // the control: the same files refused where the file is the launcher's
    assert!(
        crate::run_files::RunFiles::read(&OWN, &none(), &user, Some(&repo)).is_err(),
        "a launcher owning the file refuses the engine's keys"
    );
}

// Fails when the person's file of a tool whose engine reads the repository's
// is not asked for unknown keys, a pin key among them.
#[test]
fn an_unknown_key_of_the_persons_file_is_refused_when_the_engine_reads_the_repositorys() {
    for key in ["typo = 1", "name = \"site\"", "t_version = \"1.0\""] {
        let user = format!("theme = \"light\"\n{key}\n");
        let refused = resolved(&SHARED, Some(&user), Some(ENGINES_FILE)).expect_err(key);
        let name = key.split(' ').next().unwrap_or(key);
        assert!(
            refused.contains(&format!("\"{name}\"")) && refused.contains("has no setting called"),
            "{key}: {refused}"
        );
    }
    // the control: the person's file with the setting alone is taken
    assert!(resolved(&SHARED, Some("theme = \"light\"\n"), Some(ENGINES_FILE)).is_ok());
}

// Fails when a setting of the person's scope set in the repository's file is
// taken because the engine reads that file too.
#[test]
fn a_setting_of_the_persons_scope_in_the_engines_file_is_refused() {
    let repo = format!("theme = \"light\"\n{ENGINES_FILE}");
    let refused =
        resolved(&SHARED, None, Some(&repo)).expect_err("a user setting in the repository");
    assert!(
        refused.contains("\"theme\"") && refused.contains("user setting"),
        "{refused}"
    );
    // the control: a setting of either scope there is taken
    let repo = format!("loud = true\n{ENGINES_FILE}");
    let all = resolved(&SHARED, None, Some(&repo)).expect("a setting of either scope");
    assert!(has(&all, "loud", "true"), "{all:?}");
}

// Fails when a value a setting's kind refuses is taken from either file of a
// tool whose engine reads the repository's.
#[test]
fn a_value_its_kind_refuses_is_refused_from_either_file_when_the_engine_reads_the_repositorys() {
    let repo = format!("loud = \"very\"\n{ENGINES_FILE}");
    let refused = resolved(&SHARED, None, Some(&repo)).expect_err("a bad value in the repository");
    assert!(refused.contains("loud"), "{refused}");
    let refused = resolved(&SHARED, Some("theme = \"blue\"\n"), Some(ENGINES_FILE))
        .expect_err("a bad value in the person's file");
    assert!(refused.contains("theme"), "{refused}");
}

// Fails when a misspelt setting in the repository's file is refused for a tool
// whose engine reads that file, which cannot tell it from a key of the
// engine's, or is taken for a tool whose file is the launcher's alone.
#[test]
fn a_misspelt_setting_is_the_engines_key_where_the_engine_reads_the_file_and_refused_where_not() {
    let repo = format!("strcit = true\n{ENGINES_FILE}");
    let all = resolved(&SHARED, None, Some(&repo)).expect("the launcher cannot tell it apart");
    // what the misspelling meant to set is not set by it
    assert!(has(&all, "strict", "true"), "{all:?}");
    let refused = resolved(&OWN, None, Some("strcit = true\n")).expect_err("a misspelt setting");
    assert!(refused.contains("\"strcit\""), "{refused}");
}

/// A tool with a person's setting under a table, whose engine reads the
/// repository's file.
const NESTED: Tool = Tool {
    settings: &[
        Setting::<Text, User>::new("spawn.repos", "", "Where the repositories are.").row(),
        Setting::<Bool, Either>::new("loud", "false", "Whether it talks.").row(),
    ],
    ..SHARED
};

// Fails when a person's setting written as a table in the engine's file is
// taken for a key of the engine's, or is refused by the key under it and not
// the setting's, or as an unknown key where the file is the launcher's alone.
#[test]
fn a_persons_setting_written_as_a_table_is_refused_by_the_settings_key() {
    for repo in [
        "[spawn.repos]\nhome = \"/src\"\n",
        "[spawn.repos.deep]\nhome = 1\n",
        "[[spawn.repos]]\nhome = \"/src\"\n",
        "spawn.repos = \"/src\"\n",
    ] {
        for repo_file in [RepoFile::EngineReadsToo, RepoFile::LauncherOnly] {
            let tool = Tool {
                repo_file,
                ..NESTED
            };
            let refused = resolved(&tool, None, Some(repo)).expect_err(repo);
            assert!(
                refused.contains(" sets \"spawn.repos\", which is a user setting"),
                "{repo} of {repo_file:?}: {refused}"
            );
        }
    }
}

/// A person's setting named as the table a tool keeps its pin keys under.
const ENGINE: &[Declared<'static, Toml>] =
    &[Setting::<Text, User>::new("engine", "", "Which engine.").row()];

// Fails when a key the launcher reads apart from the settings is refused for
// standing under a person's setting, in a file of either kind, or lets another
// key under it through.
#[test]
fn a_pin_key_under_a_persons_setting_is_the_launchers() {
    for repo_file in [RepoFile::EngineReadsToo, RepoFile::LauncherOnly] {
        let tool = Tool {
            settings: ENGINE,
            pin_keys: crate::PinKeys {
                version: "engine.version",
                ..crate::pin_keys!("t")
            },
            repo_file,
            ..SHARED
        };
        let all = resolved(&tool, None, Some("[engine]\nversion = \"1.2.3\"\n"))
            .expect("the pin's own key");
        assert!(has(&all, "engine", ""), "{all:?}");
        let refused = resolved(
            &tool,
            None,
            Some("[engine]\nversion = \"1.2.3\"\nname = \"x\"\n"),
        )
        .expect_err("a key under the setting that is no pin key");
        assert!(refused.contains(" sets \"engine\""), "{refused}");
    }
}

// Fails when a person's setting that is named under a key of the launcher's
// own, or is one, is taken for the launcher's, written whole or as a table.
#[test]
fn a_persons_setting_under_a_key_of_the_launchers_is_still_the_persons() {
    const UNDER: &[Declared<'static, Toml>] = &[
        Setting::<Text, User>::new("t_built.theme", "", "Which look.").row(),
        Setting::<Text, User>::new("t_rev", "", "Which review.").row(),
    ];
    for repo_file in [RepoFile::EngineReadsToo, RepoFile::LauncherOnly] {
        let tool = Tool {
            settings: UNDER,
            repo_file,
            ..SHARED
        };
        for (repo, setting) in [
            ("[t_built]\ntheme = \"x\"\n", "t_built.theme"),
            ("[t_built.theme]\nx = \"x\"\n", "t_built.theme"),
            ("t_rev = \"x\"\n", "t_rev"),
            ("[t_rev]\nx = \"x\"\n", "t_rev"),
        ] {
            let refused = resolved(&tool, None, Some(repo)).expect_err(repo);
            assert!(
                refused.contains(&format!(" sets \"{setting}\"")),
                "{repo}: {refused}"
            );
        }
    }
}

// Fails when a key that names no setting of the person's is refused for being
// near one: a key above it, one beside it, or one that only begins with its
// name.
#[test]
fn a_key_above_or_beside_a_persons_setting_is_the_engines() {
    for repo in [
        "spawn = \"x\"\n",
        "[spawn]\nrepoz = \"/src\"\n",
        "[spawn]\nrepos-dir = \"/src\"\n",
        "[spawning]\nrepos = 1\n",
    ] {
        let all = resolved(&NESTED, None, Some(repo)).expect(repo);
        assert!(has(&all, "spawn.repos", ""), "{repo}: {all:?}");
    }
    // the control: a launcher that owns the file refuses the first as an
    // unknown key
    let own = Tool {
        repo_file: RepoFile::LauncherOnly,
        ..NESTED
    };
    let refused = resolved(&own, None, Some("spawn = \"x\"\n")).expect_err("an unknown key");
    assert!(
        refused.contains("\"spawn\"") && refused.contains("has no setting called"),
        "{refused}"
    );
}

// Fails when a tool with no settings refuses a key of either file, whatever it
// says of its repository's.
#[test]
fn a_tool_with_no_settings_refuses_no_key_whatever_its_repository_file_is() {
    for repo_file in [RepoFile::EngineReadsToo, RepoFile::LauncherOnly] {
        let tool = Tool {
            settings: &[],
            repo_file,
            ..SHARED
        };
        assert_eq!(
            resolved(&tool, Some("anything = 1\n"), Some(ENGINES_FILE)),
            Ok(Vec::new()),
            "{repo_file:?}"
        );
    }
}
