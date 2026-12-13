//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A dotted key read by its segments.
//!
//! A store spells every key whole, its tables joined by dots,
//! `git.pre-commit.0.run`, and a reader of a stack asks the same few things of
//! each key it walks. Each answer here is a `const fn` over the key's bytes
//! that borrows the key and composes nothing. A segment that holds anything but
//! a bare key's characters is spelled quoted, as TOML writes it, and a quoted
//! segment is one name, dots and all: every dot outside a quoted segment is a
//! separator. The empty head is the root, which every key sits under.

use notko::{Maybe, Outcome};

/// Where the segment of `b` that starts at `from` ends: the index of the dot
/// that closes it, or the length of `b` where none does. A segment that opens
/// with a quote ends at the first dot after its closing quote, with `\"` and
/// `\\` read as escapes; one that never closes runs to the end.
const fn segment_end(b: &[u8], from: usize) -> usize {
    let mut i = from;
    if i < b.len() && b[i] == b'"' {
        i += 1;
        while i < b.len() {
            if b[i] == b'\\' {
                i += 2;
                continue;
            }
            i += 1;
            if b[i - 1] == b'"' {
                break;
            }
        }
    }
    while i < b.len() && b[i] != b'.' {
        i += 1;
    }
    if i > b.len() { b.len() } else { i }
}

/// The rest of `key` after the dotted prefix `head`: empty where `key` is
/// `head`, what follows the dot where `key` sits under it, and `Isnt` where it
/// does neither, so `gitx.a` is not under `git`. An empty `head` is the root,
/// which every key sits under, the rest being the whole key. A head ends where
/// a segment of `key` ends, so one that stops inside a quoted segment is not a
/// prefix.
// lint:allow(no-bare-string) reason: dotted keys. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
pub const fn under<'k>(key: &'k str, head: &str) -> Maybe<&'k str> {
    let k = key.as_bytes();
    let h = head.as_bytes();
    if h.is_empty() {
        return Maybe::Is(key);
    }
    if k.len() < h.len() {
        return Maybe::Isnt;
    }
    let mut i = 0;
    while i < h.len() {
        if k[i] != h[i] {
            return Maybe::Isnt;
        }
        i += 1;
    }
    let mut end = segment_end(k, 0);
    while end < h.len() {
        end = segment_end(k, end + 1);
    }
    if end != h.len() {
        return Maybe::Isnt;
    }
    if k.len() == h.len() {
        return Maybe::Is(key.split_at(k.len()).1);
    }
    Maybe::Is(key.split_at(h.len() + 1).1)
}

/// The rest of `key` under `head` where it is not empty, so `key` sits
/// strictly under `head`; `Isnt` where `key` is `head` or is not under it.
// lint:allow(no-bare-string) reason: dotted keys. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
pub const fn below<'k>(key: &'k str, head: &str) -> Maybe<&'k str> {
    match under(key, head) {
        Maybe::Is(rest) if !rest.is_empty() => Maybe::Is(rest),
        _ => Maybe::Isnt,
    }
}

/// The first segment of `key` and the rest after its dot, the rest empty
/// where `key` holds no dot outside a quoted segment.
pub const fn split(key: &str) -> (&str, &str) {
    let b = key.as_bytes();
    let end = segment_end(b, 0);
    if end == b.len() {
        return (key, key.split_at(b.len()).1);
    }
    let (segment, rest) = key.split_at(end);
    (segment, rest.split_at(1).1)
}

/// The prefix of `key` that is its first `segments` segments: empty for none,
/// the whole key where it has no more than `segments`.
// lint:allow(no-bare-string, no-bare-numeric, arvo-types-only) reason: a dotted key and a count of its segments. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str. FIXME(renki_config_s_numbers_port_to_arvo_s_numeric_types): port to arvo.
pub const fn first(key: &str, segments: usize) -> &str {
    if segments == 0 {
        return key.split_at(0).0;
    }
    let b = key.as_bytes();
    let mut seen = 0;
    let mut from = 0;
    loop {
        let end = segment_end(b, from);
        seen += 1;
        if end >= b.len() {
            return key;
        }
        if seen == segments {
            return key.split_at(end).0;
        }
        from = end + 1;
    }
}

/// The name of one segment of a dotted key, as the file wrote it.
// lint:allow(no-bare-string) reason: the name of a segment of a dotted key. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Name<'s, 'b> {
    /// The segment's own text: it was bare, or quoted with no escape in it.
    Borrowed(&'s str),
    /// The text a quoted segment with an escape decodes to, in the bytes the
    /// caller lent.
    Decoded(&'b str),
}

impl<'s, 'b> Name<'s, 'b> {
    /// The name's text.
    // lint:allow(no-bare-string) reason: the name of a segment of a dotted key. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    pub const fn text<'a>(self) -> &'a str
    where
        's: 'a,
        'b: 'a,
    {
        match self {
            Name::Borrowed(text) => text,
            Name::Decoded(text) => text,
        }
    }
}

/// What a segment's spelling refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadName {
    /// A quote that never closes, or one that closes before the segment ends.
    Quote,
    /// An escape that is no escape of a basic string, or names no character.
    Escape,
    /// The decoded name does not fit the bytes lent.
    Short,
}

/// The name a segment spells: the segment where it is bare, the text between
/// its quotes where it holds no escape, and where it holds one, the text
/// decoded by a basic string's escapes into `spelling`. A decoded name is never
/// longer than its segment, so a `spelling` as long as the segment always
/// holds it; one that falls short is refused as `BadName::Short`.
pub const fn name<'s, 'b>(
    segment: &'s str,
    spelling: &'b mut [u8],
) -> Outcome<Name<'s, 'b>, BadName> {
    let b = segment.as_bytes();
    if b.is_empty() || b[0] != b'"' {
        return Outcome::Ok(Name::Borrowed(segment));
    }
    if b.len() < 2 || b[b.len() - 1] != b'"' || segment_end(b, 0) != b.len() {
        return Outcome::Err(BadName::Quote);
    }
    let inner = segment.split_at(b.len() - 1).0.split_at(1).1;
    let bytes = inner.as_bytes();
    let mut escaped = false;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            escaped = true;
            i += 2;
        } else if bytes[i] == b'"' {
            return Outcome::Err(BadName::Quote);
        } else {
            i += 1;
        }
    }
    if !escaped {
        return Outcome::Ok(Name::Borrowed(inner));
    }
    match decode(bytes, spelling) {
        Outcome::Ok(len) => {
            let (done, _) = spelling.split_at(len);
            match core::str::from_utf8(done) {
                Ok(text) => Outcome::Ok(Name::Decoded(text)),
                Err(_) => Outcome::Err(BadName::Escape),
            }
        },
        Outcome::Err(why) => Outcome::Err(why),
    }
}

/// Decode the escapes of a basic string's inside into `out`, answering the
/// bytes written.
const fn decode(inner: &[u8], out: &mut [u8]) -> Outcome<usize, BadName> {
    let mut at = 0;
    let mut i = 0;
    while i < inner.len() {
        let c = inner[i];
        i += 1;
        let scalar = if c != b'\\' {
            if at >= out.len() {
                return Outcome::Err(BadName::Short);
            }
            out[at] = c;
            at += 1;
            continue;
        } else if i >= inner.len() {
            return Outcome::Err(BadName::Escape);
        } else {
            let e = inner[i];
            i += 1;
            match e {
                b'b' => 0x08,
                b't' => 0x09,
                b'n' => 0x0A,
                b'f' => 0x0C,
                b'r' => 0x0D,
                b'e' => 0x1B,
                b'"' => 0x22,
                b'\\' => 0x5C,
                b'x' | b'u' | b'U' => {
                    let digits = if e == b'x' {
                        2
                    } else if e == b'u' {
                        4
                    } else {
                        8
                    };
                    let mut value = 0u32;
                    let mut d = 0;
                    while d < digits {
                        if i >= inner.len() {
                            return Outcome::Err(BadName::Escape);
                        }
                        let h = inner[i];
                        let v = if h.is_ascii_digit() {
                            h - b'0'
                        } else if h >= b'a' && h <= b'f' {
                            h - b'a' + 10
                        } else if h >= b'A' && h <= b'F' {
                            h - b'A' + 10
                        } else {
                            return Outcome::Err(BadName::Escape);
                        };
                        value = value.wrapping_mul(16).wrapping_add(v as u32);
                        i += 1;
                        d += 1;
                    }
                    value
                },
                _ => return Outcome::Err(BadName::Escape),
            }
        };
        let Some(ch) = char::from_u32(scalar) else {
            return Outcome::Err(BadName::Escape);
        };
        let len = ch.len_utf8();
        if at + len > out.len() {
            return Outcome::Err(BadName::Short);
        }
        let (_, rest) = out.split_at_mut(at);
        ch.encode_utf8(rest);
        at += len;
    }
    Outcome::Ok(at)
}
