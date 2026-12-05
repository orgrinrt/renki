//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A dotted key read by its segments.
//!
//! A store spells every key whole, its tables joined by dots,
//! `git.pre-commit.0.run`, and a reader of a stack asks the same few things of
//! each key it walks. Each answer here is a `const fn` over the key's bytes
//! that borrows the key and composes nothing. Every dot is a separator: a
//! segment the store spells holding a dot reads as two, as it does in the
//! dotted spelling itself.
//!
//! Every `&str` and `usize` here is marked for the port to
//! `hilavitkutin_str::Str` and arvo's numeric types, which is a later unit.

use notko::Maybe;

/// The rest of `key` after the dotted prefix `head`: empty where `key` is
/// `head`, what follows the dot where `key` sits under it, and `Isnt` where it
/// does neither, so `gitx.a` is not under `git`. An empty `head` is the root,
/// which every key sits under, the rest being the whole key.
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
    if k.len() == h.len() {
        return Maybe::Is(key.split_at(k.len()).1);
    }
    if k[h.len()] != b'.' {
        return Maybe::Isnt;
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
/// where `key` holds no dot.
// lint:allow(no-bare-string) reason: dotted keys. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
pub const fn split(key: &str) -> (&str, &str) {
    let b = key.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'.' {
            let (segment, rest) = key.split_at(i);
            return (segment, rest.split_at(1).1);
        }
        i += 1;
    }
    (key, key.split_at(b.len()).1)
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
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'.' {
            seen += 1;
            if seen == segments {
                return key.split_at(i).0;
            }
        }
        i += 1;
    }
    key
}
