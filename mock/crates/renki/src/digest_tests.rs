use renki_config::Sha256;

use super::*;

/// The digest of `text` through one `update`, spelled as `Sha256` spells it.
fn digest_of(text: &[u8]) -> String {
    let mut digest = EngineDigest::new();
    digest.update(text);
    digest.finish().to_string()
}

// The vectors of FIPS 180-4 and its examples. Each fails if `finish` is not
// SHA-256 of what `update` was handed: another algorithm, a digest of the
// wrong length, or a block boundary handled wrongly.
#[test]
fn the_empty_text_has_the_standards_digest() {
    assert_eq!(
        digest_of(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}

#[test]
fn abc_has_the_standards_digest() {
    assert_eq!(
        digest_of(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn the_448_bit_text_has_the_standards_digest() {
    assert_eq!(
        digest_of(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
}

#[test]
fn the_896_bit_text_has_the_standards_digest() {
    assert_eq!(
        digest_of(
            b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu"
        ),
        "cf5b16a778af8380036ce59e7b0492370b249b11e8f07a51afac45037afee9d1"
    );
}

#[test]
fn a_million_a_has_the_standards_digest() {
    // Handed in chunks of the size the fetch hands them, so the vector is also
    // the long text read the way a file is.
    let mut digest = EngineDigest::new();
    let a = [b'a'; 64 * 1024];
    let mut left = 1_000_000_usize;
    while left > 0 {
        let take = left.min(a.len());
        digest.update(&a[.. take]);
        left -= take;
    }
    assert_eq!(
        digest.finish().to_string(),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );
}

// Fails if an `update` drops the bytes held back from the one before, or a
// split moves a block boundary into the result: the text is split at every
// offset, across two blocks of 64 bytes and a bit, and each split must give the
// digest of the whole.
#[test]
fn one_text_split_at_every_offset_gives_one_digest() {
    let text: Vec<u8> = (0 .. 150_u32).map(|i| (i * 7 + 3) as u8).collect();
    let whole = digest_of(&text);
    for at in 0 ..= text.len() {
        let mut digest = EngineDigest::new();
        digest.update(&text[.. at]);
        digest.update(&text[at ..]);
        assert_eq!(digest.finish().to_string(), whole, "split at {at}");
    }
}

// Fails if `finish` hands the bytes back in another order than the spelling
// reads them: the value is the same type the row's `sha256` parses to, so a
// reader compares the bytes it computed with that value.
#[test]
fn the_digest_is_the_value_a_row_spells() {
    let mut digest = EngineDigest::new();
    digest.update(b"abc");
    let computed = digest.finish();
    let spelled =
        match Sha256::parse("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad") {
            notko::Outcome::Ok(spelled) => spelled,
            notko::Outcome::Err(why) => panic!("the vector does not parse: {why}"),
        };
    assert_eq!(computed.bytes(), spelled.bytes());
}
