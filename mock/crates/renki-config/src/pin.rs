//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The kinds a pin is written in that are one short word of text: a commit, a
//! target and a digest, and the refusal every kind of a pin shares.
//!
//! Every `&str` here is marked for the port to `hilavitkutin_str::Str`, which
//! is a later unit; the markers sit above the item they cover, which is where
//! rustfmt leaves them alone.

use core::fmt;

use notko::Outcome;

use crate::{BadValue, Got, Kind, Literal, Store};

/// Why text is not a kind of a pin, as one line: what it holds, then what was
/// wanted. Both readers of a pin, a launcher and an engine's own strict parse,
/// write these bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadPin<'a> {
    /// No full commit.
    // lint:allow(no-bare-string) reason: the caller's text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    Commit(&'a str),
    /// No target triple.
    // lint:allow(no-bare-string) reason: the caller's text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    Target(&'a str),
    /// Neither an https address nor a local one, and the reason.
    // lint:allow(no-bare-string, no-bare-static-str) reason: the caller's text and a static sentence. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    Address(&'a str, &'static str),
    /// No sha256.
    // lint:allow(no-bare-string) reason: the caller's text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    Sha256(&'a str),
    /// No version.
    // lint:allow(no-bare-string) reason: the caller's text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    Version(&'a str),
    /// No version requirement: the text, the first comparator refused and what
    /// is wrong with it.
    // lint:allow(no-bare-string, no-bare-static-str) reason: the caller's text and a static sentence. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    Requirement(&'a str, &'a str, &'static str),
}

impl fmt::Display for BadPin<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BadPin::Commit(t) => {
                write!(f, "{t:?} is no full commit: 40 or 64 lowercase hex digits")
            },
            BadPin::Target(t) => {
                write!(
                    f,
                    "{t:?} is no target triple: two to four segments of a-z, 0-9, _ and . joined by -"
                )
            },
            BadPin::Address(t, why) => {
                write!(
                    f,
                    "{t:?} is neither an https address nor a file:/// one: {why}"
                )
            },
            BadPin::Sha256(t) => write!(f, "{t:?} is no sha256: 64 lowercase hex digits"),
            BadPin::Version(t) => {
                write!(
                    f,
                    "{t:?} is no version: major.minor.patch, with an optional -pre and +build"
                )
            },
            BadPin::Requirement(t, comparator, why) => {
                write!(
                    f,
                    "{t:?} is no version requirement: the comparator {comparator:?} {why}"
                )
            },
        }
    }
}

/// Make a text kind of a pin a [`Kind`]: the kind is the type at `'static`, and
/// the value it reads is the same type over the text it borrows.
macro_rules! text_kind {
    ($ty:ident, $name:literal) => {
        impl Kind for $ty<'static> {
            // lint:allow(no-bare-string) reason: borrowed from the caller's text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
            type Value<'a, S: Store> = $ty<'a>;

            // lint:allow(no-bare-static-str) reason: a kind's static name. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
            const NAME: &'static str = $name;
            // lint:allow(no-bare-numeric, arvo-types-only) reason: a compile-time table entry. FIXME(renki_config_s_booleans_port_to_arvo_s_bool): port to arvo's Bool.
            const QUOTED: bool = true;

            // lint:allow(no-bare-string) reason: borrowed from the caller's text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
            fn from_text<'a, S: Store>(text: &'a str) -> Outcome<$ty<'a>, BadValue<'a>> {
                match $ty::parse(text) {
                    Outcome::Ok(v) => Outcome::Ok(v),
                    Outcome::Err(_) => Outcome::Err(BadValue::new($name, Got::Text(text))),
                }
            }

            // lint:allow(no-bare-string) reason: borrowed from the document. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
            fn from_literal<'a, S: Store>(lit: Literal<'a, S>) -> Outcome<$ty<'a>, BadValue<'a>> {
                match lit {
                    Literal::Str(s) => Self::from_text::<S>(s),
                    other => Outcome::Err(BadValue::new($name, other.got())),
                }
            }

            fn write<S: Store>(value: $ty<'_>, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&value, f)
            }
        }
    };
}
pub(crate) use text_kind;

/// Make a kind of a pin that is a value a [`Kind`]: the value it reads borrows
/// nothing of the text it was read from.
macro_rules! value_kind {
    ($ty:ident, $name:literal) => {
        impl Kind for $ty {
            type Value<'a, S: Store> = $ty;

            // lint:allow(no-bare-static-str) reason: a kind's static name. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
            const NAME: &'static str = $name;
            // lint:allow(no-bare-numeric, arvo-types-only) reason: a compile-time table entry. FIXME(renki_config_s_booleans_port_to_arvo_s_bool): port to arvo's Bool.
            const QUOTED: bool = true;

            // lint:allow(no-bare-string) reason: the caller's text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
            fn from_text<'a, S: Store>(text: &'a str) -> Outcome<$ty, BadValue<'a>> {
                match $ty::parse(text) {
                    Outcome::Ok(v) => Outcome::Ok(v),
                    Outcome::Err(_) => Outcome::Err(BadValue::new($name, Got::Text(text))),
                }
            }

            // lint:allow(no-bare-string) reason: borrowed from the document. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
            fn from_literal<'a, S: Store>(lit: Literal<'a, S>) -> Outcome<$ty, BadValue<'a>> {
                match lit {
                    Literal::Str(s) => Self::from_text::<S>(s),
                    other => Outcome::Err(BadValue::new($name, other.got())),
                }
            }

            fn write<S: Store>(value: $ty, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&value, f)
            }
        }
    };
}

// lint:allow(no-bare-numeric, arvo-types-only) reason: a byte of text. FIXME(renki_config_s_numbers_port_to_arvo_s_numeric_types): port to arvo.
const fn is_lower_hex(b: u8) -> bool {
    b.is_ascii_digit() || (b'a' <= b && b <= b'f')
}

/// The digits of the longest commit, that of a SHA-256 repository.
// lint:allow(no-bare-numeric, arvo-types-only) reason: a count of digits. FIXME(renki_config_s_numbers_port_to_arvo_s_numeric_types): port to arvo.
const LONGEST: usize = 64;

/// A full commit: 40 lowercase hex digits for a SHA-1 repository or 64 for a
/// SHA-256 one. Fewer digits is no `Commit`. It holds its digits by value, as
/// written, so a commit read once goes wherever its reader takes it and is not
/// parsed again.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Commit {
    /// The digits, and zeros after the 40 of a SHA-1 commit.
    // lint:allow(no-bare-numeric, arvo-types-only) reason: the commit's own digits. FIXME(renki_config_s_numbers_port_to_arvo_s_numeric_types): port to arvo.
    digits: [u8; LONGEST],
    // lint:allow(no-bare-numeric, arvo-types-only) reason: a count of digits. FIXME(renki_config_s_numbers_port_to_arvo_s_numeric_types): port to arvo.
    len:    usize,
}

impl Commit {
    /// The commit `text` spells, or the refusal.
    // lint:allow(no-bare-string) reason: the caller's text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    pub const fn parse(text: &str) -> Outcome<Self, BadPin<'_>> {
        let bytes = text.as_bytes();
        if bytes.len() != 40 && bytes.len() != LONGEST {
            return Outcome::Err(BadPin::Commit(text));
        }
        let mut digits = [0; LONGEST];
        let mut i = 0;
        while i < bytes.len() {
            if !is_lower_hex(bytes[i]) {
                return Outcome::Err(BadPin::Commit(text));
            }
            digits[i] = bytes[i];
            i += 1;
        }
        Outcome::Ok(Commit {
            digits,
            len: bytes.len(),
        })
    }

    /// The commit as written, lent by the commit.
    // lint:allow(no-bare-string) reason: the commit's own digits as text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    pub const fn as_str(&self) -> &str {
        // Every digit was read as lowercase hex, which is text.
        match core::str::from_utf8(self.digits.split_at(self.len).0) {
            Ok(text) => text,
            Err(_) => "",
        }
    }
}

impl fmt::Debug for Commit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Commit").field(&self.as_str()).finish()
    }
}

impl fmt::Display for Commit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

value_kind!(Commit, "commit");

/// A target triple: two to four segments joined by `-`, each non-empty and
/// made of `a-z`, `0-9`, `_` and `.`. The grammar is checked and not a list,
/// so a target a toolchain adds later is taken with no release of this crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Target<'a> {
    // lint:allow(no-bare-string) reason: borrowed from the caller's text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    text: &'a str,
}

impl<'a> Target<'a> {
    /// The target `text` spells, or the refusal.
    // lint:allow(no-bare-string) reason: the caller's text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    pub const fn parse(text: &'a str) -> Outcome<Self, BadPin<'a>> {
        let bytes = text.as_bytes();
        let mut segments = 1;
        let mut segment_len = 0;
        let mut i = 0;
        while i < bytes.len() {
            let b = bytes[i];
            if b == b'-' {
                if segment_len == 0 {
                    return Outcome::Err(BadPin::Target(text));
                }
                segments += 1;
                segment_len = 0;
            } else if b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'.' {
                segment_len += 1;
            } else {
                return Outcome::Err(BadPin::Target(text));
            }
            i += 1;
        }
        if segment_len == 0 || segments < 2 || segments > 4 {
            return Outcome::Err(BadPin::Target(text));
        }
        Outcome::Ok(Target {
            text,
        })
    }

    /// The target as written.
    // lint:allow(no-bare-string) reason: borrowed from the caller's text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    pub const fn as_str(&self) -> &'a str {
        self.text
    }
}

impl fmt::Display for Target<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.text)
    }
}

text_kind!(Target, "target");

/// A SHA-256 digest as a value: 32 bytes, spelled as 64 lowercase hex digits.
/// Nothing here computes a digest: whoever writes a row computes it with the
/// implementation it chooses and spells it through this type, and a reader
/// compares what it computed with the row's value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sha256 {
    // lint:allow(no-bare-numeric, arvo-types-only) reason: the digest's own bytes. FIXME(renki_config_s_numbers_port_to_arvo_s_numeric_types): port to arvo.
    bytes: [u8; 32],
}

impl Sha256 {
    /// The digest `text` spells, or the refusal.
    // lint:allow(no-bare-string) reason: the caller's text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    pub const fn parse(text: &str) -> Outcome<Sha256, BadPin<'_>> {
        let hex = text.as_bytes();
        if hex.len() != 64 {
            return Outcome::Err(BadPin::Sha256(text));
        }
        let mut bytes = [0; 32];
        let mut i = 0;
        while i < 32 {
            let (hi, lo) = (hex[2 * i], hex[2 * i + 1]);
            if !is_lower_hex(hi) || !is_lower_hex(lo) {
                return Outcome::Err(BadPin::Sha256(text));
            }
            bytes[i] = (nibble(hi) << 4) | nibble(lo);
            i += 1;
        }
        Outcome::Ok(Sha256 {
            bytes,
        })
    }

    /// The digest of these 32 bytes.
    // lint:allow(no-bare-numeric, arvo-types-only) reason: the digest's own bytes. FIXME(renki_config_s_numbers_port_to_arvo_s_numeric_types): port to arvo.
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Sha256 {
            bytes,
        }
    }

    /// The 32 bytes.
    // lint:allow(no-bare-numeric, arvo-types-only) reason: the digest's own bytes. FIXME(renki_config_s_numbers_port_to_arvo_s_numeric_types): port to arvo.
    pub const fn bytes(&self) -> &[u8; 32] {
        &self.bytes
    }
}

// lint:allow(no-bare-numeric, arvo-types-only) reason: a hex digit's value. FIXME(renki_config_s_numbers_port_to_arvo_s_numeric_types): port to arvo.
const fn nibble(digit: u8) -> u8 {
    if digit.is_ascii_digit() { digit - b'0' } else { digit - b'a' + 10 }
}

impl fmt::Display for Sha256 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for b in self.bytes {
            write!(f, "{b:02x}")?;
        }
        Ok(())
    }
}

value_kind!(Sha256, "sha256");
