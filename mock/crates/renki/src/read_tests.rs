use renki_config::{Store, Walk};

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

/// How many keys the layers hold in all.
fn count_keys(layers: &[Slot<'_>]) -> Result<usize, String> {
    let mut seen = 0;
    for slot in layers {
        if let Maybe::Is(layer) = slot {
            let mut keys = <Toml as Store>::keys(layer.doc());
            while let Maybe::Is(_) = keys.step() {
                seen += 1;
            }
        }
    }
    Ok(seen)
}

// Fails when a shelf that falls short is refused instead of allocated larger
// and read again: the file is far past the first room's text and spelling.
#[test]
fn a_manifest_past_the_first_room_is_read_in_a_larger_one() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let path = big(dir.path(), 4000);
    assert_eq!(with_manifest(&path, count_keys), Ok(4000));
}

// Fails when a base that is not there is an error rather than no layers.
#[test]
fn a_base_that_is_not_there_is_no_layers() {
    let dir = tempfile::tempdir().expect("temporary directory");
    assert_eq!(
        with_manifest(&dir.path().join("none.toml"), count_keys),
        Ok(0)
    );
}

// Fails when a file that is no document is read as an empty one, so that a
// pin in it would be taken for no pin.
#[test]
fn a_file_that_is_no_document_is_refused_naming_it() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let path = dir.path().join("bad.toml");
    std::fs::write(&path, "key = \n").expect("fixture written");
    let refused = with_manifest(&path, count_keys).expect_err("refused");
    assert!(refused.contains("bad.toml"), "{refused}");
}

// Fails when the two files are not read at once with each its own room, so
// that one growing starves the other.
#[test]
fn two_manifests_are_read_together_each_in_a_room_of_its_own() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let large = big(dir.path(), 4000);
    let small = dir.path().join("small.toml");
    std::fs::write(&small, "a = 1\nb = 2\n").expect("fixture written");
    let both = with_manifests(&(), Some(&large), Some(&small), |(), a, b| {
        Ok((count_keys(a)?, count_keys(b)?))
    });
    assert_eq!(both, Ok((4000, 2)));
}
