use renki_config::{Stack, Store, Walk};

use super::*;

/// A manifest of `keys` keys, long enough that the first room of the read
/// falls short of it on its text and its spelling.
fn big(dir: &Path, keys: usize) -> std::path::PathBuf {
    let path = dir.join("big.toml");
    let mut text = String::new();
    for n in 0 .. keys {
        text.push_str(&format!("key_{n:06} = \"{}\"\n", "x".repeat(40)));
    }
    std::fs::write(&path, text).expect("fixture written");
    path
}

/// How many keys the layers of `stack` hold in all.
fn count_keys(stack: Stack<'_, Toml>) -> Result<usize, String> {
    let mut seen = 0;
    for slot in stack.layers() {
        if let Maybe::Is(layer) = slot {
            let mut keys = <Toml as Store>::keys(layer.doc());
            while let Maybe::Is(_) = keys.step() {
                seen += 1;
            }
        }
    }
    Ok(seen)
}

// Fails when the two files are not read at once with each its own room, so
// that one growing starves the other.
#[test]
fn two_manifests_are_read_together_each_in_a_room_of_its_own() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let large = big(dir.path(), 4000);
    let small = dir.path().join("small.toml");
    std::fs::write(&small, "a = 1\nb = 2\n").expect("fixture written");
    let both = with_manifests(
        &(),
        Some(Base::callers(&large)),
        Some(Base::callers(&small)),
        |(), a, b| Ok((count_keys(a)?, count_keys(b)?)),
    );
    assert_eq!(both, Ok((4000, 2)));
}

// Fails when a base that is not there, or none named, is handed on as a stack
// holding a layer, or is refused.
#[test]
fn a_base_that_is_not_there_or_not_named_is_the_empty_stack_of_its_side() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let small = dir.path().join("small.toml");
    std::fs::write(&small, "a = 1\n").expect("fixture written");
    let sides = with_manifests(
        &(),
        Some(Base::callers(&dir.path().join("none.toml"))),
        None,
        |(), a, b| {
            Ok((
                count_keys(a)?,
                a.layers().len(),
                count_keys(b)?,
                b.layers().len(),
            ))
        },
    );
    assert_eq!(sides, Ok((0, 0, 0, 0)));
    let one = with_manifests(&(), Some(Base::callers(&small)), None, |(), a, b| {
        Ok((count_keys(a)?, count_keys(b)?))
    });
    assert_eq!(one, Ok((1, 0)));
}

// Fails when a read whose room stays short is refused with no file, or with the file whose room was
// large enough.
#[test]
fn a_room_that_stays_short_is_refused_with_the_file_that_fell_short() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let large = big(dir.path(), 4000);
    let small = dir.path().join("small.toml");
    std::fs::write(&small, "a = 1\n").expect("fixture written");
    let read = |persons: &Path, repositorys: &Path| {
        with_manifests_in(
            1,
            &(),
            Some(Base::persons(persons)),
            Some(Base::repositorys(repositorys)),
            |(), _, _| Ok(()),
        )
        .expect_err("one read is not enough for the large one")
    };
    let line = |whose: &str| format!("{whose} {} does not read: {NO_ROOM}", large.display());
    assert_eq!(read(&large, &small), line("your file"));
    assert_eq!(read(&small, &large), line("the repository's"));
}
