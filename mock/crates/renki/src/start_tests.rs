//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! What the engine is told, and which errors of a failed start are the file's.

use std::ffi::OsStr;
use std::path::PathBuf;

use super::*;
use crate::manifest::{Pin, Reference};
use crate::retry::BuildError;

const T: Tool = Tool {
    short: "widget",
    config_file: "widget.toml",
    pin_keys: crate::pin_keys!("widget"),
    engine_crate: "engine",
    cache_namespace: "widget",
    default_url: "u",
    launcher_crate: "widget",
    ..Tool::CONVENTIONS
};

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
const URL: &str = "ssh://pin.example/engine";

fn resolved() -> Resolved {
    let pin = Pin {
        url:       URL.into(),
        reference: Reference::Rev(COMMIT.into()),
    };
    Resolved::without_network(&T, &pin, None).unwrap()
}

/// What `cmd` sets or removes of `name`: `Some(Some(v))` set, `Some(None)` removed.
fn env_of<'c>(cmd: &'c Command, name: &str) -> Option<Option<&'c OsStr>> {
    cmd.get_envs()
        .find(|(k, _)| k.to_str() == Some(name))
        .map(|(_, v)| v)
}

#[test]
fn the_variables_are_the_short_name_upper_cased() {
    // Mutation: any other spelling fails the names an engine reads.
    assert_eq!(no_built_engine_env(&T), "WIDGET_NO_BUILT_ENGINE");
    assert_eq!(engine_from_env(&T), "WIDGET_ENGINE_FROM");
    assert_eq!(engine_commit_env(&T), "WIDGET_ENGINE_COMMIT");
    assert_eq!(engine_url_env(&T), "WIDGET_ENGINE_URL");
}

#[test]
fn an_engine_is_told_where_it_came_from_and_its_commit() {
    // Mutation: telling a built engine the registry's word, or leaving the commit out, fails.
    for (from, word) in [
        (EngineFrom::Built, "built"),
        (EngineFrom::Source, "source"),
        (EngineFrom::Registry, "registry"),
    ] {
        let mut cmd = Command::new("true");
        Told::of(from, &resolved()).hand(&T, &mut cmd);
        assert_eq!(
            env_of(&cmd, "WIDGET_ENGINE_FROM"),
            Some(Some(OsStr::new(word)))
        );
    }
    let mut cmd = Command::new("true");
    Told::of(EngineFrom::Built, &resolved()).hand(&T, &mut cmd);
    assert_eq!(
        env_of(&cmd, "WIDGET_ENGINE_COMMIT"),
        Some(Some(OsStr::new(COMMIT)))
    );
}

#[test]
fn a_built_and_a_source_engine_are_told_the_pins_url_beside_the_commit() {
    // Mutation: leaving the url out, telling the tool's default in its place, or telling it of
    // one of the two kinds alone, fails.
    for from in [EngineFrom::Built, EngineFrom::Source] {
        let mut cmd = Command::new("true");
        Told::of(from, &resolved()).hand(&T, &mut cmd);
        assert_eq!(
            env_of(&cmd, "WIDGET_ENGINE_URL"),
            Some(Some(OsStr::new(URL))),
            "{from:?}"
        );
        assert_ne!(URL, T.default_url);
    }
}

#[test]
fn an_engine_the_registry_built_is_told_no_commit_and_an_inherited_one_is_removed() {
    // Mutation: handing the registry's engine the commit it was resolved to, or leaving the
    // variable alone where there is none, fails: the first sets it, the second does not remove it.
    // The url goes the way of the commit, so the two always name one source and one commit of it.
    let mut cmd = Command::new("true");
    Told::of(EngineFrom::Registry, &resolved()).hand(&T, &mut cmd);
    assert_eq!(env_of(&cmd, "WIDGET_ENGINE_COMMIT"), Some(None));
    assert_eq!(env_of(&cmd, "WIDGET_ENGINE_URL"), Some(None));
}

#[test]
fn an_engine_kept_from_before_a_lock_has_no_commit_to_be_told() {
    // Mutation: telling an empty commit as the engine's, instead of removing the variable.
    let kept = crate::pin::kept_from_before(&Pin {
        url:       "u".into(),
        reference: Reference::Tag("v1".into()),
    })
    .unwrap();
    let told = Told::of(EngineFrom::Source, &kept);
    assert_eq!(told.commit, None);
    assert_eq!(told.url, None);
}

/// What the engine a run keeps from before a lock is told, with the remote gone so that the pin
/// is never resolved: the engine is kept under `key_rev` of the url, with cargo's record of
/// `source` where one is given.
fn told_of_the_engine_kept_from_before(
    reference: Reference,
    key_rev: &str,
    source: Option<&str>,
) -> Told {
    use crate::ask::{ASK_DEADLINE, ThisProcess};
    use crate::built_table::Table;
    use crate::resolution::{Asking, PinAt, resolved_and_built};
    let dir = tempfile::tempdir().unwrap();
    let (cache, root) = (dir.path().join("cache"), dir.path().join("repo"));
    std::fs::create_dir_all(&root).unwrap();
    let gone = dir
        .path()
        .join("gone")
        .join("remote.git")
        .display()
        .to_string();
    let toolchain = crate::cache::rustc_fingerprint(Some(&root));
    let key = crate::cache::compute_key(&gone, key_rev, &toolchain);
    let kept = crate::cache::builds_dir(&cache).join(key);
    std::fs::create_dir_all(kept.join("bin")).unwrap();
    std::fs::write(kept.join("bin").join(T.engine_bin_name()), "kept").unwrap();
    if let Some(source) = source {
        let record = format!("[v1]\n\"engine 1.2.3 ({source})\" = [\"engine\"]\n");
        std::fs::write(kept.join(".crates.toml"), record).unwrap();
    }
    let at = PinAt {
        pin:       Pin {
            url: gone,
            reference,
        },
        lock:      crate::lock::lock_path(&root.join("widget.toml")),
        untracked: None,
        built:     Table::default(),
    };
    let built = resolved_and_built(
        &T,
        &at,
        &cache,
        &root,
        &Asking::new(&ThisProcess, ASK_DEADLINE),
        &crate::say::stderr(),
        |_: &Tool, _: &Path, _: &str, _: &Resolved, _: &Path| -> Result<PathBuf, BuildError> {
            panic!("a build was asked for")
        },
    )
    .unwrap();
    Told::of(built.from, &built.resolved)
}

// Fails if the engine of the upgrade, kept from before a lock, is told a word other than the one
// its record gives, or a commit: `source` for a tag and for a version whose record names no
// registry, `registry` for a version whose record names one, and never a commit.
#[test]
fn an_engine_kept_from_before_a_lock_is_told_registry_or_source_and_no_commit() {
    let registry = "registry+https://github.com/rust-lang/crates.io-index";
    let cases = [
        (
            Reference::Tag("v1".into()),
            "tag:v1",
            None,
            EngineFrom::Source,
        ),
        (
            Reference::Version("1.2.3".into()),
            "v:1.2.3",
            Some(registry),
            EngineFrom::Registry,
        ),
        (
            Reference::Version("1.2.3".into()),
            "v:1.2.3",
            Some("sparse+https://index.example.org/"),
            EngineFrom::Registry,
        ),
    ];
    for (reference, key_rev, source, from) in cases {
        let told = told_of_the_engine_kept_from_before(reference, key_rev, source);
        assert_eq!(
            told,
            Told {
                from,
                commit: None,
                url: None
            },
            "{key_rev} {source:?}"
        );
        let mut cmd = Command::new("true");
        told.hand(&T, &mut cmd);
        assert_eq!(
            env_of(&cmd, "WIDGET_ENGINE_FROM"),
            Some(Some(OsStr::new(from.as_str())))
        );
        assert_eq!(env_of(&cmd, "WIDGET_ENGINE_COMMIT"), Some(None));
        assert_eq!(env_of(&cmd, "WIDGET_ENGINE_URL"), Some(None));
    }
}

// Fails if an engine run by `--engine`, resolved from no pin, is handed any of the three variables,
// or one it inherited from an engine that called the launcher is left in its environment: the
// command removes all three, whatever the tool's own environment holds of them.
#[test]
fn an_engine_run_by_the_override_is_handed_none_of_the_three_variables() {
    let inherited = [
        ("WIDGET_ENGINE_FROM".to_string(), "built".into()),
        ("WIDGET_ENGINE_COMMIT".to_string(), COMMIT.into()),
        ("WIDGET_ENGINE_URL".to_string(), URL.into()),
        ("WIDGET_OTHER".to_string(), "kept".into()),
    ];
    let cmd = engine_command(
        &T,
        Path::new("/engine"),
        Path::new("/work"),
        &[],
        &[],
        &inherited,
        None,
    );
    assert_eq!(env_of(&cmd, "WIDGET_ENGINE_FROM"), Some(None));
    assert_eq!(env_of(&cmd, "WIDGET_ENGINE_COMMIT"), Some(None));
    assert_eq!(env_of(&cmd, "WIDGET_ENGINE_URL"), Some(None));
    assert_eq!(env_of(&cmd, "WIDGET_OTHER"), Some(Some(OsStr::new("kept"))));
}

// Fails if an engine had for a pin is handed its variables by anything but the command's own path:
// the told engine is handed its word and its commit, and the removal belongs to the override alone.
#[test]
fn an_engine_had_for_a_pin_is_handed_what_it_is_told_by_the_command() {
    let told = Told::of(EngineFrom::Built, &resolved());
    let cmd = engine_command(
        &T,
        Path::new("/engine"),
        Path::new("/work"),
        &[],
        &[],
        &[],
        Some(&told),
    );
    assert_eq!(
        env_of(&cmd, "WIDGET_ENGINE_FROM"),
        Some(Some(OsStr::new("built")))
    );
    assert_eq!(
        env_of(&cmd, "WIDGET_ENGINE_COMMIT"),
        Some(Some(OsStr::new(COMMIT)))
    );
    assert_eq!(
        env_of(&cmd, "WIDGET_ENGINE_URL"),
        Some(Some(OsStr::new(URL)))
    );
}

#[test]
fn enoexec_is_the_files_on_every_family_and_the_machines_errors_are_not() {
    // Mutation: leaving ENOEXEC out fails the first; counting `E2BIG`, `ENOMEM`, `ETXTBSY`,
    // `EACCES` or `EPERM` as the file's fails the second.
    for family in [Family::Linux, Family::Solaris, Family::Apple, Family::Other] {
        assert!(is_the_files(8, false, family), "{family:?}");
        assert!(is_the_files(8, true, family), "{family:?}");
        for machines in [7, 12, 26, 13, 1] {
            assert!(
                !is_the_files(machines, true, family),
                "{machines} on {family:?}"
            );
        }
    }
}

#[test]
fn enoent_is_the_files_only_while_the_file_is_in_place() {
    // Mutation: counting ENOENT whether or not the file is there, which would remove a file
    // nobody started because a collection pass took it, fails the first assertion.
    assert!(!is_the_files(2, false, Family::Linux));
    assert!(is_the_files(2, true, Family::Linux));
    assert!(is_the_files(2, true, Family::Other));
}

#[test]
fn elibbad_is_named_only_on_the_families_that_have_it() {
    // Mutation: naming ELIBBAD on every family fails the apple and other lines; dropping it
    // fails the linux and solaris ones.
    assert!(is_the_files(80, true, Family::Linux));
    assert!(!is_the_files(80, false, Family::Linux));
    assert!(is_the_files(84, true, Family::Solaris));
    assert!(!is_the_files(80, true, Family::Apple));
    assert!(!is_the_files(80, true, Family::Other));
    assert!(!is_the_files(84, true, Family::Other));
}

#[test]
fn the_apple_errors_of_a_bad_format_evict_as_enoexec_does_and_nowhere_else() {
    // Mutation: not naming one of `EBADEXEC`, `EBADARCH` and `EBADMACHO` on apple
    // fails the first two for it; naming them elsewhere fails the rest. They are the file's whether or not it is in place, as ENOEXEC is.
    for errno in [85, 86, 88] {
        assert!(is_the_files(errno, true, Family::Apple), "{errno}");
        assert!(is_the_files(errno, false, Family::Apple), "{errno}");
        for family in [Family::Linux, Family::Solaris, Family::Other] {
            assert!(!is_the_files(errno, true, family), "{errno} on {family:?}");
        }
    }
    // `ESHLIBVERS`, which no `execve` is read to answer, is no reason to remove a file.
    assert!(!is_the_files(87, true, Family::Apple));
}

#[cfg(all(
    target_os = "linux",
    not(any(
        target_arch = "mips",
        target_arch = "mips64",
        target_arch = "sparc",
        target_arch = "sparc64"
    ))
))]
#[test]
fn this_launcher_is_of_the_linux_family_on_linux() {
    // Mutation: a cfg that picks another family fails this on the machine it names.
    assert_eq!(THIS, Family::Linux);
}

#[cfg(target_vendor = "apple")]
#[test]
fn this_launcher_is_of_the_apple_family_on_apple() {
    assert_eq!(THIS, Family::Apple);
}
