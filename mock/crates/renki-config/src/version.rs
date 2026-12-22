//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A version by the semantic versioning grammar, ordered by its precedence.

use core::cmp::Ordering;
use core::fmt;

use notko::{Maybe, Outcome};

use crate::pin::text_kind;
use crate::{BadPin, BadValue, Got, Kind, Literal, Store};

/// `major.minor.patch` with an optional `-pre` and `+build`, by the semantic
/// versioning grammar, ordered by its precedence: the build is ignored, so two
/// versions that differ only in it are equal and compare so.
#[derive(Debug, Clone, Copy)]
pub struct Version<'a> {
    text:  &'a str,
    major: u64,
    minor: u64,
    patch: u64,
    pre:   &'a str,
    build: &'a str,
}

/// The number a text spells, with no sign, no leading zero and no overflow.
pub(crate) fn number(text: &str) -> Maybe<u64> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return Maybe::Isnt;
    }
    if text.len() > 1 && text.starts_with('0') {
        return Maybe::Isnt;
    }
    match text.parse() {
        Ok(n) => Maybe::Is(n),
        Err(_) => Maybe::Isnt,
    }
}

fn identifier_ok(id: &str) -> bool {
    !id.is_empty()
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        && (!id.bytes().all(|b| b.is_ascii_digit()) || id == "0" || !id.starts_with('0'))
}

impl<'a> Version<'a> {
    /// The version `text` spells, or the refusal.
    pub fn parse(text: &'a str) -> Outcome<Self, BadPin<'a>> {
        let bad = BadPin::Version(text);
        let (rest, build) = match text.split_once('+') {
            Some((rest, build)) => (rest, build),
            None => (text, ""),
        };
        if text.contains('+')
            && !build
                .split('.')
                .all(|id| !id.is_empty() && identifier_ok_build(id))
        {
            return Outcome::Err(bad);
        }
        let (core, pre) = match rest.split_once('-') {
            Some((core, pre)) => (core, pre),
            None => (rest, ""),
        };
        if rest.contains('-') && !pre.split('.').all(identifier_ok) {
            return Outcome::Err(bad);
        }
        let mut parts = core.split('.');
        let (Maybe::Is(major), Maybe::Is(minor), Maybe::Is(patch)) = (
            number(parts.next().unwrap_or("")),
            number(parts.next().unwrap_or("")),
            number(parts.next().unwrap_or("")),
        ) else {
            return Outcome::Err(bad);
        };
        if parts.next().is_some() {
            return Outcome::Err(bad);
        }
        Outcome::Ok(Version {
            text,
            major,
            minor,
            patch,
            pre,
            build,
        })
    }

    /// The major number.
    pub const fn major(&self) -> u64 {
        self.major
    }

    /// The minor number.
    pub const fn minor(&self) -> u64 {
        self.minor
    }

    /// The patch number.
    pub const fn patch(&self) -> u64 {
        self.patch
    }

    /// The pre-release, without its `-`, empty where there is none.
    pub const fn pre(&self) -> &'a str {
        self.pre
    }

    /// The build, without its `+`, empty where there is none.
    pub const fn build(&self) -> &'a str {
        self.build
    }
}

fn identifier_ok_build(id: &str) -> bool {
    id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// The order of two pre-release texts by the precedence rules: no pre-release
/// is above any, identifiers compare one by one, a number below a word and by
/// value, and the shorter of two equal prefixes below.
pub(crate) fn pre_cmp(a: &str, b: &str) -> Ordering {
    match (a.is_empty(), b.is_empty()) {
        (true, true) => return Ordering::Equal,
        (true, false) => return Ordering::Greater,
        (false, true) => return Ordering::Less,
        (false, false) => {},
    }
    let (mut left, mut right) = (a.split('.'), b.split('.'));
    loop {
        match (left.next(), right.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) => {
                let (nx, ny) = (
                    x.bytes().all(|c| c.is_ascii_digit()),
                    y.bytes().all(|c| c.is_ascii_digit()),
                );
                let order = match (nx, ny) {
                    (true, true) => x.len().cmp(&y.len()).then_with(|| x.cmp(y)),
                    (true, false) => Ordering::Less,
                    (false, true) => Ordering::Greater,
                    (false, false) => x.cmp(y),
                };
                if order != Ordering::Equal {
                    return order;
                }
            },
        }
    }
}

impl Ord for Version<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.major
            .cmp(&other.major)
            .then(self.minor.cmp(&other.minor))
            .then(self.patch.cmp(&other.patch))
            .then_with(|| pre_cmp(self.pre, other.pre))
    }
}

impl PartialOrd for Version<'_> {
    // lint:allow(no-bare-option) reason: `PartialOrd::partial_cmp` is core's signature.
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Version<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Version<'_> {}

impl fmt::Display for Version<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.text)
    }
}

text_kind!(Version, "version");
