//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! Which root a setting names, and how each that names none is refused.

use renki_config::{Declared, Setting, Text, User};

use super::*;
use crate::config::Toml;
use crate::tool::Anchor;

const KEY: &str = "outside.repo";

const SETTINGS: &[Declared<'static, Toml>] =
    &[Setting::<Text, User>::new(KEY, "", "Whose engine runs outside.").row()];

const T: Tool = Tool {
    short: "t",
    config_file: "t.toml",
    pin_keys: crate::pin_keys!("t"),
    engine_crate: "engine",
    cache_namespace: "tns",
    default_url: "u",
    launcher_crate: "t-launcher",
    settings: SETTINGS,
    outside: Some(Outside {
        setting: KEY,
        verbs:   &["search", "read"],
    }),
    ..Tool::CONVENTIONS
};

/// What a run of `search` comes to with the person's file holding `value`, their home at `home`.
fn of(tool: &Tool, value: &str, home: Option<&Path>) -> Result<PathBuf, String> {
    let dir = tempfile::tempdir().expect("temporary directory");
    let user = dir.path().join("t.toml");
    std::fs::write(&user, format!("[outside]\nrepo = {value:?}\n")).expect("fixture written");
    let (cli, _) = Cli::take_with(Vec::new(), Vec::new()).expect("no flags");
    let settings = resolve_files(tool, &cli, &user, None).expect("the settings are sound");
    named(tool, &settings[0], "search", home)
}

/// A home with a repository `repo`, whose config is in its root, and an empty directory `bare`.
fn home() -> tempfile::TempDir {
    let home = tempfile::tempdir().expect("temporary directory");
    for made in ["repo", "bare"] {
        std::fs::create_dir(home.path().join(made)).expect("fixture made");
    }
    std::fs::write(home.path().join("repo/t.toml"), "").expect("fixture written");
    home
}

// Fails if a whole path or one from the home names another root than it says, or is spelled as it was
// written, with its slash or through its link, so one checkout is two, or if the config one directory
// down, where a marker anchor finds it, is not found.
#[test]
fn a_whole_path_and_one_from_the_home_name_the_root() {
    let home = home();
    let at = &home.path().canonicalize().unwrap();
    let repo = at.join("repo");
    assert_eq!(of(&T, repo.to_str().unwrap(), None).as_deref(), Ok(&*repo));
    // As text, since two paths that differ by a slash are equal as paths.
    let text = |value: &str| {
        of(&T, value, Some(at)).map(|root| root.into_os_string().into_string().unwrap())
    };
    let plain = repo.to_str().unwrap();
    std::os::unix::fs::symlink(&repo, at.join("link")).unwrap();
    let slashed = format!("{plain}/");
    for value in [plain, &slashed, "~/repo", "~/repo/", "~//repo", "~/link", "~/bare/../repo"] {
        assert_eq!(text(value).as_deref(), Ok(plain), "{value}");
    }
    std::fs::remove_file(at.join("link")).unwrap();
    assert_eq!(text("~").as_deref(), Ok(at.to_str().unwrap()));
    // `repo` is an immediate directory of the home, so the home holds its config as a root does.
    const CONFIG: Tool = Tool {
        anchor: Anchor::ConfigFile,
        ..T
    };
    assert_eq!(of(&CONFIG, "~/repo", Some(at)).as_deref(), Ok(&*repo));
    assert!(of(&CONFIG, "~", Some(at)).is_err());
}

// Fails if a value that names no repository is taken, or refused without the setting's name, its value,
// where it came from or what to do.
#[test]
fn a_value_that_names_no_repository_is_refused_by_the_settings_name() {
    let home = home();
    let at = home.path();
    let bare = at.join("bare");
    let bare = bare.to_str().unwrap();
    let whole = "which is relative; it has to be a whole path or begin with ~/";
    for (value, home, said) in [
        (
            "",
            Some(at),
            "no .git found in this directory or any above it, and outside.repo names no \
             repository to run `search` with; `t config set outside.repo <path>` names one"
                .to_owned(),
        ),
        (
            "repo",
            Some(at),
            format!("outside.repo is \"repo\" from user, {whole}"),
        ),
        // A home of another person's is not looked up, so its name is only a name.
        (
            "~else/repo",
            Some(at),
            format!("outside.repo is \"~else/repo\" from user, {whole}"),
        ),
        (
            "~/repo",
            None,
            "outside.repo is \"~/repo\" from user, and HOME names no whole path, so there is no home \
             for ~ to be"
                .to_owned(),
        ),
        (
            bare,
            None,
            format!("outside.repo is {bare:?} from user, and there is no t.toml in it"),
        ),
        (
            "/nope/xyzzy",
            None,
            "outside.repo is \"/nope/xyzzy\" from user, and there is no t.toml in it".to_owned(),
        ),
    ] {
        assert_eq!(of(&T, value, home), Err(said));
    }
}

// Fails if two configs in the root the setting names are refused with nothing of the setting, which is
// all that says where that root came from.
#[test]
fn a_root_of_two_configs_is_refused_with_the_setting() {
    let home = home();
    let at = home.path();
    std::fs::write(at.join("bare/t.toml"), "").expect("fixture written");
    let refused = of(&T, "~", Some(at)).unwrap_err();
    let with = "outside.repo is \"~\" from user: found more than one t.toml in this repo";
    assert!(refused.starts_with(with), "{refused}");
}

// Fails if a verb is looked for past the first argument, or by a part of its name.
#[test]
fn the_first_argument_alone_is_the_verb() {
    let outside = T.outside.unwrap();
    let verb = |words: &[&str]| {
        let words: Vec<OsString> = words.iter().map(OsString::from).collect();
        outside.verb(&words)
    };
    assert_eq!(verb(&["read", "search"]), Some("read"));
    for none in [&["--loud", "search"][..], &["sea"], &["searches"], &[]] {
        assert_eq!(verb(none), None, "{none:?}");
    }
}
