//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The checkouts of repositories git made for the test, and what a path in one
//! is in another.

use super::*;

/// Run git in `at`, with no identity or configuration of the machine's.
fn git(at: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args(args)
        .current_dir(at)
        .output()
        .expect("git did not run");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A repository `main` with a commit holding `sub/kept`, and a linked worktree `tree` beside it.
fn with_a_worktree() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("temporary directory");
    let top = dir.path().canonicalize().expect("followed");
    let main = top.join("main");
    std::fs::create_dir_all(main.join("sub")).expect("fixture made");
    std::fs::write(main.join("sub/kept"), "").expect("fixture written");
    git(&main, &["init", "-q"]);
    git(&main, &["add", "sub"]);
    git(&main, &["commit", "-qm", "one"]);
    git(&main, &["worktree", "add", "-q", "../tree"]);
    (dir, top)
}

fn others(root: &Path) -> Vec<PathBuf> {
    Checkouts::of(root)
        .expect("a checkout git knows")
        .others()
        .collect()
}

// Fails if a build directory inside a linked worktree is left there, or one of the main checkout or
// outside every checkout is moved.
#[test]
fn a_path_inside_a_linked_worktree_is_the_same_place_in_the_main_checkout() {
    let (_dir, top) = with_a_worktree();
    let from = |root: &str, path: PathBuf| {
        Checkouts::of(&top.join(root))
            .expect("a checkout git knows")
            .in_the_main(path)
    };
    let inside = Some(top.join("main/target"));
    assert_eq!(from("tree", top.join("tree/target")), inside);
    assert_eq!(from("tree/sub", top.join("tree/target")), inside);
    // written through the directory above it
    assert_eq!(from("tree", top.join("tree/sub/../target")), inside);
    assert_eq!(from("main", top.join("main/target")), inside);
    let outside = top.join("shared/target");
    assert_eq!(from("tree", outside.clone()), Some(outside));
    // a name that only begins with the worktree's is not inside it
    let beside = top.join("tree-target");
    assert_eq!(from("tree", beside.clone()), Some(beside));
}

// Fails if the root is among the others, a checkout is left out, the main one is not first, or the
// root's place inside its checkout is dropped.
#[test]
fn the_others_are_the_roots_place_in_every_checkout_but_its_own() {
    let (_dir, top) = with_a_worktree();
    git(&top.join("main"), &["worktree", "add", "-q", "../second"]);
    assert_eq!(others(&top.join("tree")), [
        top.join("main"),
        top.join("second")
    ]);
    // git lists the linked ones in an order of its own.
    let mut linked = others(&top.join("main/sub"));
    linked.sort();
    assert_eq!(linked, [top.join("second/sub"), top.join("tree/sub")]);
}

// Fails if a worktree inside the main checkout is taken for the main one.
#[test]
fn a_worktree_inside_the_main_checkout_is_its_own() {
    let (_dir, top) = with_a_worktree();
    git(&top.join("main"), &["worktree", "add", "-q", "inner"]);
    let inner = top.join("main/inner");
    let checkouts = Checkouts::of(&inner).expect("a checkout git knows");
    assert_eq!(checkouts.others().next(), Some(top.join("main")));
    assert_eq!(
        checkouts.in_the_main(inner.join("target")),
        Some(top.join("main/target"))
    );
}

// Fails if a bare repository is taken for a checkout, so an engine compiles inside it.
#[test]
fn a_worktree_of_a_bare_repository_has_no_main_checkout() {
    let (_dir, top) = with_a_worktree();
    git(&top, &["clone", "-q", "--bare", "main", "bare.git"]);
    git(&top.join("bare.git"), &[
        "worktree",
        "add",
        "-q",
        "../of-bare",
    ]);
    let root = top.join("of-bare");
    let checkouts = Checkouts::of(&root).expect("a checkout git knows");
    assert_eq!(checkouts.in_the_main(root.join("target")), None);
    assert_eq!(checkouts.others().count(), 0);
    let outside = top.join("shared");
    assert_eq!(checkouts.in_the_main(outside.clone()), Some(outside));
}

// Fails if a directory that is in no repository is given checkouts.
#[test]
fn a_directory_in_no_repository_has_none() {
    let dir = tempfile::tempdir().expect("temporary directory");
    assert_eq!(Checkouts::of(dir.path()), None);
}

// Fails if the git directory of a submodule, or one kept elsewhere, is taken for the main checkout, so
// an engine of a linked worktree compiles inside it.
#[test]
fn a_git_directory_kept_elsewhere_is_no_checkout() {
    let (_dir, top) = with_a_worktree();
    git(&top, &[
        "clone",
        "-q",
        "--separate-git-dir",
        "elsewhere",
        "main",
        "apart",
    ]);
    let allowed = "protocol.file.allow=always";
    git(&top, &["init", "-q", "super"]);
    git(&top.join("super"), &[
        "-c",
        allowed,
        "submodule",
        "add",
        "-q",
        "../main",
        "sub",
    ]);
    for checkout in ["apart", "super/sub"] {
        let tree = format!("of-{}", checkout.replace('/', "-"));
        let root = top.join(&tree);
        git(&top.join(checkout), &[
            "worktree",
            "add",
            "-q",
            root.to_str().unwrap(),
        ]);
        let checkouts = Checkouts::of(&root).expect("a checkout git knows");
        assert_eq!(
            checkouts.in_the_main(root.join("target")),
            None,
            "{checkout}"
        );
        assert_eq!(checkouts.others().count(), 0, "{checkout}");
    }
}
