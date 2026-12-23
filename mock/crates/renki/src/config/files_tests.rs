//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The two files read from where they are, each with the layers beside it, for
//! the settings and the pins alike.

use std::path::{Path, PathBuf};
use std::process::Command;

use renki_config::{Bool, Choice, Declared, Either, Repo, Setting, User, choices};

use super::*;
use crate::manifest::{Reference, read_header};
use crate::tool::{Tool, Workdir};

choices!(Theme = "dark" | "light");

const SETTINGS: &[Declared<'static, Toml>] = &[
    Setting::<Choice<Theme>, User>::new("theme", "dark", "Which look the pages use.").row(),
    Setting::<Bool, Repo>::new("strict", "false", "Whether the gate refuses on warnings.").row(),
    Setting::<Bool, Either>::new("loud", "false", "Whether it talks.").row(),
];

const T: Tool = Tool {
    short: "t",
    config_file: "t.toml",
    pin_keys: crate::pin_keys!("t"),
    engine_crate: "engine",
    cache_namespace: "tns",
    default_url: "u",
    launcher_crate: "t-launcher",
    settings: SETTINGS,
    workdir: Some(Workdir {
        key:          "work_dir",
        root_default: "work",
    }),
    ..Tool::CONVENTIONS
};

/// A file in `dir`, and its path.
fn file(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).expect("fixture written");
    path
}

fn settings(user: &Path, repo: &Path) -> Result<Vec<(String, String)>, String> {
    let (cli, _) = Cli::take_with(Vec::new(), Vec::new()).expect("no arguments");
    resolve_files(&T, &cli, user, Some(repo)).map(|all| {
        all.into_iter()
            .map(|s| (s.key().to_owned(), s.text().to_owned()))
            .collect()
    })
}

const REV: &str = "0123456789abcdef0123456789abcdef01234567";
const SHA: &str = "89abcdef0123456789abcdef0123456789abcdef0123456789abcdef01234567";

/// Every key of the launcher's own that a repository's file may hold beside
/// its settings.
fn every_key_of_the_launcher() -> String {
    format!(
        "t_version = \"1.0\"\nt_rev = \"{REV}\"\nt_tag = \"v1\"\nt_branch = \"dev\"\nt_git = \
         \"https://example.com/engine\"\nwork_dir = \"w\"\nstrict = true\n[meta.overlays]\norder = [\"*\", \
         \"local\"]\n[t_built.x86_64-unknown-linux-gnu]\nrev = \"{REV}\"\nurl = \"https://example.com/engine\"\nsha256 \
         = \"{SHA}\"\n"
    )
}

// Fails when the schema check refuses a key the launcher reads apart from the
// settings, or lets an unknown key through the repository's file.
#[test]
fn a_file_with_every_key_the_launcher_reads_is_not_refused_and_an_unknown_key_is() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let user = dir.path().join("none-user.toml");
    let repo = file(dir.path(), "t.toml", &every_key_of_the_launcher());
    let all = settings(&user, &repo).expect("every key of the launcher is passed over");
    assert!(
        all.contains(&("strict".to_owned(), "true".to_owned())),
        "{all:?}"
    );

    let repo = file(
        dir.path(),
        "t.toml",
        &format!("typo_key = 1\n{}", every_key_of_the_launcher()),
    );
    let refused = settings(&user, &repo).expect_err("an unknown key");
    assert!(
        refused.contains("\"typo_key\"") && refused.contains("t.toml"),
        "{refused}"
    );
    // the control: a key under a table of built files is the launcher's too
    let repo = file(
        dir.path(),
        "t.toml",
        "t_built.aarch64-apple-darwin.rev = \"x\"\n",
    );
    assert!(settings(&user, &repo).is_ok());
}

// Fails when a pin key is passed over in the person's file, or the person's
// settings are refused with it.
#[test]
fn a_pin_key_in_the_persons_file_is_an_unknown_key_with_a_setting_beside_it_taken() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let repo = file(dir.path(), "t.toml", "strict = true\n");
    let user = file(dir.path(), "user.toml", "theme = \"light\"\n");
    let all = settings(&user, &repo).expect("a setting alone is taken");
    assert!(
        all.contains(&("theme".to_owned(), "light".to_owned())),
        "{all:?}"
    );
    for key in ["t_version = \"1.0\"", "t_built.x.rev = \"y\"", "work_dir = \"w\""] {
        let user = file(
            dir.path(),
            "user.toml",
            &format!("theme = \"light\"\n{key}\n"),
        );
        let refused = settings(&user, &repo).expect_err(key);
        let name = key.split(' ').next().unwrap_or(key);
        assert!(refused.contains(&format!("\"{name}\"")), "{key}: {refused}");
        assert!(refused.contains("has no setting called"), "{refused}");
    }
}

// Fails when the refusal of a key of the person's file names it by the name it
// shares with the repository's, or names the base for a key a layer holds.
#[test]
fn a_refused_key_of_the_persons_file_is_said_with_that_files_path() {
    let home = tempfile::tempdir().expect("temporary directory");
    let checkout = tempfile::tempdir().expect("temporary directory");
    let repo = file(checkout.path(), "t.toml", "strict = true\n");
    let line = |path: &Path| {
        format!(
            "your file {} names \"nope\", which t has no setting called; `t config schema` lists \
             them",
            path.display()
        )
    };
    let user = file(home.path(), "t.toml", "nope = 1\n");
    assert_eq!(settings(&user, &repo), Err(line(&user)));
    // A layer beside it is named by its own path.
    file(home.path(), "t.toml", "theme = \"light\"\n");
    let layer = file(home.path(), "t.work.toml", "nope = 1\n");
    assert_eq!(settings(&user, &repo), Err(line(&layer)));
}

// Fails when either refusal of a key in the repository's files names the base
// for a key a layer holds, or leaves out whose file it is or where.
#[test]
fn a_refused_key_of_the_repositorys_files_is_said_with_the_layer_that_holds_it() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let user = dir.path().join("none-user.toml");
    let unknown = |layer: &str| {
        let file = dir.path().join(layer).display().to_string();
        format!(
            "the repository's {file} names \"nope\", which t has no setting called and reads for \
             no pin; `t config schema` lists the settings"
        )
    };
    let misplaced = |layer: &str| {
        let file = dir.path().join(layer).display().to_string();
        format!(
            "the repository's {file} sets \"theme\", which is a user setting and does not belong \
             in a repository file"
        )
    };
    let repo = file(dir.path(), "t.toml", "nope = 1\n");
    assert_eq!(settings(&user, &repo), Err(unknown("t.toml")));
    file(dir.path(), "t.toml", "theme = \"light\"\n");
    assert_eq!(settings(&user, &repo), Err(misplaced("t.toml")));
    file(dir.path(), "t.toml", "strict = true\n");
    file(dir.path(), "t.work.toml", "nope = 1\n");
    assert_eq!(settings(&user, &repo), Err(unknown("t.work.toml")));
    file(dir.path(), "t.work.toml", "theme = \"light\"\n");
    assert_eq!(settings(&user, &repo), Err(misplaced("t.work.toml")));
}

// Fails when a layer beside the repository's file is not read, so that a
// setting in it does not override the base.
#[test]
fn a_layer_beside_the_repositorys_file_overrides_a_setting() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let user = dir.path().join("none-user.toml");
    file(dir.path(), "t.toml", "strict = false\n");
    let repo = file(dir.path(), "t.local.toml", "strict = true\n");
    let repo = repo.with_file_name("t.toml");
    let all = settings(&user, &repo).expect("both layers read");
    assert!(
        all.contains(&("strict".to_owned(), "true".to_owned())),
        "{all:?}"
    );
}

fn git_init(dir: &Path) {
    let status = Command::new("git")
        .args(["init", "--quiet"])
        .current_dir(dir)
        .status()
        .expect("git did not run");
    assert!(status.success(), "git init failed in {}", dir.display());
}

// Fails when the layers are not read for the pin, or the layer a pin came from
// is not asked whether git is to track it.
#[test]
fn a_pin_from_a_local_layer_is_said_to_be_untracked() {
    let dir = tempfile::tempdir().expect("temporary directory");
    git_init(dir.path());
    let repo = file(dir.path(), "t.toml", "t_version = \"1.0.0\"\n");
    // the control: the base's pin is the repository's and is tracked
    let header = read_header(&T, &repo).expect("read");
    assert_eq!(header.pin, Some(Reference::Version("1.0.0".into())));
    assert!(!header.untracked);
    // a pin from `t.local.toml` overrides it, and says so
    file(dir.path(), "t.local.toml", &format!("t_rev = \"{REV}\"\n"));
    let header = read_header(&T, &repo).expect("read");
    assert_eq!(header.pin, Some(Reference::Rev(REV.into())));
    assert!(header.untracked, "a pin from the local layer is untracked");
}

// Fails when a layer that overrides only the url, and not the pin, is not said
// to be untracked, or when a layer of another word is.
#[test]
fn a_layer_of_a_word_the_base_does_not_name_is_not_untracked() {
    let dir = tempfile::tempdir().expect("temporary directory");
    git_init(dir.path());
    let repo = file(dir.path(), "t.toml", "t_version = \"1.0\"\n");
    file(
        dir.path(),
        "t.team.toml",
        "t_git = \"https://example.com/other\"\n",
    );
    let header = read_header(&T, &repo).expect("read");
    assert_eq!(header.url.as_deref(), Some("https://example.com/other"));
    assert!(!header.untracked, "team is not among the untracked words");
    file(
        dir.path(),
        "t.local.toml",
        "t_git = \"https://example.com/mine\"\n",
    );
    let header = read_header(&T, &repo).expect("read");
    assert_eq!(header.url.as_deref(), Some("https://example.com/mine"));
    assert!(header.untracked, "the url came from the local layer");
}

// Fails when a run reads the repository's file more than once, so a shell predicate that counts its
// calls is asked twice, or when the pin, the table of built files or a setting is taken from
// another read than the layer a predicate switches gives them.
#[test]
fn a_run_reads_the_files_once_and_a_predicate_switched_layer_gives_pin_table_and_setting() {
    let dir = tempfile::tempdir().expect("temporary directory");
    git_init(dir.path());
    let count = dir.path().join("count");
    let repo = file(
        dir.path(),
        "t.toml",
        &format!(
            "t_version = \"1.0\"\n[meta.predicates.p]\nshell = \"echo x >> {}\"\n",
            count.display()
        ),
    );
    file(
        dir.path(),
        "t.local.toml",
        &format!(
            "meta.when = \"p\"\nt_rev = \"{REV}\"\nstrict = true\n[t_built.{}]\nrev = \"{REV}\"\nurl = \
             \"file:///opt/engine\"\nsha256 = \"{SHA}\"\n",
            crate::target::TARGET
        ),
    );
    let user = dir.path().join("absent.toml");
    let (cli, _) = Cli::take_with(Vec::new(), Vec::new()).expect("no arguments");
    let files = crate::run_files::RunFiles::read(&T, &cli, &user, Some(&repo)).expect("read");
    let asked = std::fs::read_to_string(&count).expect("the predicate ran");
    assert_eq!(asked.lines().count(), 1, "{asked:?}");
    let header = files.pin.header.expect("the header");
    assert_eq!(header.pin, Some(Reference::Rev(REV.into())));
    assert!(header.untracked);
    let table = files.pin.built.expect("the table");
    assert!(table.present);
    assert_eq!(table.row.expect("the row").url, "file:///opt/engine");
    let strict = files.settings.iter().find(|s| s.key() == "strict");
    assert_eq!(strict.map(|s| s.text()), Some("true"));
}

/// The same tool declaring no setting.
const NO_SETTINGS: Tool = Tool {
    settings: &[],
    ..T
};

// Fails when a tool with no settings resolves any, refuses a key of either file because no setting
// names it, or takes `--cfg` off its arguments, which the engine reads then.
#[test]
fn a_tool_with_no_settings_resolves_none_and_refuses_no_key() {
    let dir = tempfile::tempdir().expect("temporary directory");
    git_init(dir.path());
    let repo = file(
        dir.path(),
        "t.toml",
        "t_version = \"1.0\"\nunknown_key = 1\n",
    );
    let user = file(dir.path(), "user.toml", "anything = true\n");
    let args: Vec<OsString> = ["--cfg", "a=b", "run"].iter().map(OsString::from).collect();
    let (cli, rest) = Cli::take(&NO_SETTINGS, args.clone()).expect("no flag is taken");
    assert_eq!(rest, args);
    assert_eq!(
        resolve_files(&NO_SETTINGS, &cli, &user, Some(&repo)),
        Ok(Vec::new())
    );
    // the control: a tool that declares settings refuses the same files
    let (cli, _) = Cli::take_with(Vec::new(), Vec::new()).expect("no arguments");
    assert!(resolve_files(&T, &cli, &user, Some(&repo)).is_err());
}
