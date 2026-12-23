//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The table of built files read from a file with the layers beside it.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::*;
use crate::target::TARGET;

const T: Tool = Tool {
    short: "t",
    config_file: "t.toml",
    pin_keys: crate::pin_keys!("t"),
    engine_crate: "engine",
    cache_namespace: "tns",
    default_url: "u",
    launcher_crate: "t-launcher",
    ..Tool::CONVENTIONS
};

const REV: &str = "0123456789abcdef0123456789abcdef01234567";
const OTHER_REV: &str = "fedcba9876543210fedcba9876543210fedcba98";
const SHA: &str = "89abcdef0123456789abcdef0123456789abcdef0123456789abcdef01234567";
const OTHER_SHA: &str = "0000000000000000000000000000000000000000000000000000000000000001";

/// A file in `dir`, and its path.
fn file(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).expect("fixture written");
    path
}

/// A row of `target` in the table `t_built`, over https.
fn row(target: &str, rev: &str, url: &str, sha: &str) -> String {
    format!("[t_built.{target}]\nrev = \"{rev}\"\nurl = \"{url}\"\nsha256 = \"{sha}\"\n")
}

fn git_init(dir: &Path) {
    let status = Command::new("git")
        .args(["init", "--quiet"])
        .current_dir(dir)
        .status()
        .expect("git did not run");
    assert!(status.success(), "git init failed in {}", dir.display());
}

fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("temporary directory");
    git_init(dir.path());
    dir
}

#[test]
fn a_file_with_no_table_has_no_table() {
    // Mutation: marking the table present for any file fails this.
    let dir = repo();
    let path = file(dir.path(), "t.toml", "t_version = \"1.0.0\"\n");
    let table = Table::read(&T, &path).unwrap();
    assert!(!table.present);
    assert_eq!(table.row, None);
}

#[test]
fn a_row_of_this_target_is_read_and_another_targets_alone_leaves_no_row() {
    // Mutation: taking the first row of the table whatever its target fails the second half;
    // dropping the row of the launcher's target fails the first.
    let dir = repo();
    let text = format!(
        "{}{}",
        row(
            "aarch64-unknown-nowhere",
            OTHER_REV,
            "https://e.example/a",
            OTHER_SHA
        ),
        row(TARGET, REV, "https://e.example/b", SHA)
    );
    let path = file(dir.path(), "t.toml", &text);
    let table = Table::read(&T, &path).unwrap();
    assert!(table.present);
    let found = table.row.expect("the row of this target");
    assert_eq!(
        (
            found.rev.as_str(),
            found.url.as_str(),
            found.sha256.to_string()
        ),
        (REV, "https://e.example/b", SHA.to_string())
    );

    let only_other = file(
        dir.path(),
        "t.toml",
        &row(
            "aarch64-unknown-nowhere",
            OTHER_REV,
            "https://e.example/a",
            OTHER_SHA,
        ),
    );
    let table = Table::read(&T, &only_other).unwrap();
    assert!(table.present, "a table of another target's rows is a table");
    assert_eq!(table.row, None);
}

#[test]
fn the_highest_layer_holding_the_target_gives_its_row_whole() {
    // Mutation: the lowest layer winning, or a field taken from each, fails the assertion.
    let dir = repo();
    let path = file(
        dir.path(),
        "t.toml",
        &row(TARGET, REV, "https://e.example/base", SHA),
    );
    file(
        dir.path(),
        "t.local.toml",
        &row(TARGET, OTHER_REV, "https://e.example/local", OTHER_SHA),
    );
    let found = Table::read(&T, &path).unwrap().row.expect("a row");
    assert_eq!(
        (
            found.rev.as_str(),
            found.url.as_str(),
            found.sha256.to_string()
        ),
        (OTHER_REV, "https://e.example/local", OTHER_SHA.to_string())
    );
}

#[test]
fn a_file_row_is_refused_in_the_base_and_taken_in_an_untracked_layer() {
    // Mutation: not asking `Built::may_sit_in` of each row's layer fails the refusal; asking it of
    // the wrong layer fails the second half.
    let dir = repo();
    let path = file(
        dir.path(),
        "t.toml",
        &row(TARGET, REV, "file:///opt/engine", SHA),
    );
    let refused = Table::read(&T, &path).unwrap_err();
    assert_eq!(
        refused,
        format!(
            "{}: t_built.{TARGET} names a file: address in base, which meta.overlays.untracked \
             does not name",
            path.display()
        )
    );

    let path = file(dir.path(), "t.toml", "t_version = \"1.0.0\"\n");
    file(
        dir.path(),
        "t.local.toml",
        &row(TARGET, REV, "file:///opt/engine", SHA),
    );
    let found = Table::read(&T, &path).unwrap().row.expect("a row");
    assert_eq!(found.url, "file:///opt/engine");
}

#[test]
fn the_words_the_base_names_decide_which_layers_the_launcher_reads_as_untracked() {
    // Mutation: the launcher reading the three defaults where the base names a list fails every
    // line: `team` is then tracked, so its file row is refused and its pin is no untracked one,
    // and `local` is untracked, so its file row is taken and its pin is one.
    let names_team = "meta.overlays.untracked = [\"team\"]\n";
    let file_row = row(TARGET, REV, "file:///opt/engine", SHA);

    let dir = repo();
    let path = file(dir.path(), "t.toml", names_team);
    file(dir.path(), "t.team.toml", &file_row);
    let found = Table::read(&T, &path).unwrap().row.expect("a row");
    assert_eq!(found.url, "file:///opt/engine");

    let dir = repo();
    let path = file(dir.path(), "t.toml", names_team);
    file(dir.path(), "t.local.toml", &file_row);
    assert_eq!(
        Table::read(&T, &path).unwrap_err(),
        format!(
            "{}: t_built.{TARGET} names a file: address in local, which meta.overlays.untracked \
             does not name",
            path.display()
        )
    );

    let dir = repo();
    let path = file(dir.path(), "t.toml", names_team);
    file(dir.path(), "t.team.toml", "t_tag = \"v1\"\n");
    let header = crate::manifest::read_header(&T, &path).unwrap();
    assert!(header.untracked);
    assert_eq!(header.untracked_file.as_deref(), Some("t.team.toml"));

    let dir = repo();
    let path = file(dir.path(), "t.toml", names_team);
    file(dir.path(), "t.local.toml", "t_tag = \"v1\"\n");
    let header = crate::manifest::read_header(&T, &path).unwrap();
    assert!(!header.untracked);
    assert_eq!(header.untracked_file, None);
}

#[test]
fn a_reader_beside_the_launcher_keeps_the_row_the_launcher_takes() {
    // Mutation: the launcher keeping the first step that holds the target and not the last, or a
    // walk of its own that parts from `StackedBuilt`, fails the row of the second layer.
    let dir = repo();
    let text = format!(
        "{}{}",
        row(
            "aarch64-unknown-nowhere",
            OTHER_REV,
            "https://e.example/a",
            OTHER_SHA
        ),
        row(TARGET, REV, "https://e.example/base", SHA)
    );
    let path = file(dir.path(), "t.toml", &text);
    file(
        dir.path(),
        "t.local.toml",
        &row(TARGET, OTHER_REV, "file:///opt/engine", OTHER_SHA),
    );
    let launcher = Table::read(&T, &path).unwrap();
    let (present, rev, url, sha) = crate::with_manifest(&path, |stack| {
        let mut walk = StackedBuilt::new(stack, "t_built");
        let (mut present, mut row) = (false, None);
        while let Maybe::Is(step) = walk.step() {
            let (_, target, built) = match step {
                Outcome::Ok(found) => found,
                Outcome::Err(bad) => return Err(bad.to_string()),
            };
            present = true;
            if target.as_str() == TARGET {
                row = Some((
                    built.rev().as_str().to_owned(),
                    built.url().as_str().to_owned(),
                    built.sha256(),
                ));
            }
        }
        let (rev, url, sha) = row.expect("a row of this target");
        Ok((present, rev, url, sha))
    })
    .unwrap();
    let taken = launcher.row.expect("the launcher's row");
    assert!(launcher.present && present);
    assert_eq!(
        (taken.rev.to_string(), taken.url, taken.sha256),
        (rev, url, sha)
    );
}

#[test]
fn the_first_malformed_row_refuses_the_read_by_its_line() {
    // Mutation: passing over a refused row, as a walk that ignored its `BadBuilt`, fails this.
    let dir = repo();
    let text = format!("[t_built.{TARGET}]\nrev = \"{REV}\"\nurl = \"https://e.example/b\"\n");
    let path = file(dir.path(), "t.toml", &text);
    let refused = Table::read(&T, &path).unwrap_err();
    assert_eq!(
        refused,
        format!("{}: t_built.{TARGET} has no sha256", path.display())
    );
}

#[test]
fn a_row_of_another_target_is_checked_too() {
    // Mutation: checking only the row of the launcher's target fails this.
    let dir = repo();
    let text = format!(
        "{}[t_built.aarch64-unknown-nowhere]\nrev = \"nonsense\"\n",
        row(TARGET, REV, "https://e.example/b", SHA)
    );
    let path = file(dir.path(), "t.toml", &text);
    let refused = Table::read(&T, &path).unwrap_err();
    assert!(
        refused.contains("t_built.aarch64-unknown-nowhere"),
        "{refused}"
    );
}

#[test]
fn a_target_with_dots_is_taken_from_a_quoted_table_name() {
    // Mutation: splitting the table's key by its dots, so a target is cut at its first dot,
    // fails the row and the second half.
    let dir = repo();
    let name = "thumbv8m.main-none-eabi";
    let path = file(
        dir.path(),
        "t.toml",
        &format!(
            "[t_built.\"{name}\"]\nrev = \"{REV}\"\nurl = \"https://e.example/a\"\nsha256 = \"{SHA}\"\n"
        ),
    );
    let table = Table::read_for(&T, &path, name).unwrap();
    assert!(table.present);
    assert_eq!(
        table
            .row
            .expect("the row of the quoted target")
            .rev
            .as_str(),
        REV
    );
    // the target the launcher was not built for leaves a table with no row
    assert_eq!(Table::read_for(&T, &path, "thumbv8m").unwrap().row, None);
}

#[test]
fn a_key_that_is_no_target_refuses_the_read_by_the_name_it_spells() {
    // Mutation: naming the key by its spelling in the file, with its quotes, fails this.
    let dir = repo();
    let path = file(
        dir.path(),
        "t.toml",
        &format!(
            "[t_built.\"X 86\"]\nrev = \"{REV}\"\nurl = \"https://e.example/a\"\nsha256 = \"{SHA}\"\n"
        ),
    );
    assert_eq!(
        Table::read(&T, &path).unwrap_err(),
        format!(
            "{}: t_built.X 86: \"X 86\" is no target triple: two to four segments of a-z, 0-9, _ and . joined by -",
            path.display()
        )
    );
}

#[test]
fn a_key_that_spells_an_escape_refuses_the_read_by_its_spelled_segment() {
    // Mutation: naming such a key by anything but its spelled segment, its quotes trimmed off
    // among them, or taking it, fails this.
    let dir = repo();
    let path = file(
        dir.path(),
        "t.toml",
        &format!(
            "[t_built.\"a\\\"b\"]\nrev = \"{REV}\"\nurl = \"https://e.example/a\"\nsha256 = \"{SHA}\"\n"
        ),
    );
    let spelled = "\"a\\\"b\"";
    assert_eq!(
        Table::read(&T, &path).unwrap_err(),
        format!(
            "{}: t_built.{spelled}: {spelled:?} is no target triple: two to four segments of a-z, 0-9, _ and . joined by -",
            path.display()
        )
    );
}

#[test]
fn a_quoted_field_of_no_kind_refuses_the_read_by_its_name_unquoted() {
    // Mutation: taking a row's field out of its key by a split alone, so the field is named with
    // its quotes, fails this.
    let dir = repo();
    let text = format!(
        "{}\"a b\" = \"x\"\n",
        row(TARGET, REV, "https://e.example/a", SHA)
    );
    let path = file(dir.path(), "t.toml", &text);
    assert_eq!(
        Table::read(&T, &path).unwrap_err(),
        format!(
            "{}: t_built.{TARGET} has a b, which is none of rev, url and sha256",
            path.display()
        )
    );
}

#[test]
fn a_built_key_that_holds_no_table_is_refused_with_no_dot_after_the_key() {
    // Mutation: joining the key and the refusal by a dot, as every other line of the table is,
    // or passing over a key that holds no table, fails each.
    let dir = repo();
    for (text, held) in [
        ("t_built = \"x\"\n", "\"x\""),
        ("t_built = 3\n", "an integer"),
        ("t_built = [\"a\"]\n", "a list"),
    ] {
        let path = file(dir.path(), "t.toml", text);
        assert_eq!(
            Table::read(&T, &path).unwrap_err(),
            format!(
                "{}: t_built holds {held}, where the built files are a table keyed by target",
                path.display()
            ),
            "{text}"
        );
    }
}

#[test]
fn a_missing_file_has_no_table() {
    // The control for the file not being there: nobody wrote it, so there is nothing to refuse.
    let dir = repo();
    let table = Table::read(&T, &dir.path().join("t.toml")).unwrap();
    assert!(!table.present);
}

#[test]
fn the_variable_switches_the_table_off_only_when_set_to_something() {
    // Mutation: reading the variable as set when it is empty, or never, fails one half each.
    let var = |value: Option<&'static str>| {
        move |name: &str| {
            assert_eq!(name, "T_NO_BUILT_ENGINE");
            value.map(OsString::from)
        }
    };
    assert!(is_off_in(&T, var(Some("1"))));
    assert!(!is_off_in(&T, var(Some(""))));
    assert!(!is_off_in(&T, var(None)));
}

// Fails if a switched off table lets a kept file run, or a row lets another file of its commit run, or
// keeps out its own or one of another commit.
#[test]
fn a_table_keeps_out_a_file_it_says_is_not_to_run() {
    let commit = "1".repeat(40);
    let digest = "ab".repeat(32);
    let row = Row {
        rev:    crate::test_fixtures::full(&commit),
        url:    "https://example.invalid/engine".into(),
        sha256: match Sha256::parse(&digest) {
            Outcome::Ok(digest) => digest,
            Outcome::Err(bad) => panic!("{bad}"),
        },
    };
    let mut table = Table {
        present: true,
        row: Some(row),
        ..Table::default()
    };
    assert!(!table.keeps_out(&commit, &digest));
    assert!(table.keeps_out(&commit, &"cd".repeat(32)));
    assert!(!table.keeps_out(&"2".repeat(40), &"cd".repeat(32)));
    table.off = true;
    assert!(table.keeps_out(&commit, &digest));
    assert!(!Table::default().keeps_out(&commit, &digest));
}
