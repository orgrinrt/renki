//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A version requirement as a Rust manifest writes it, and what a pin's
//! version key holds.
//!
//! Every `&str` and `u64` here is marked for the port to arvo's types and
//! `hilavitkutin_str::Str`, which is a later unit; the markers sit above the
//! item they cover, which is where rustfmt leaves them alone.

use core::cmp::Ordering;
use core::fmt;

use notko::{Maybe, Outcome};

use crate::pin::text_kind;
use crate::version::{number, pre_cmp};
use crate::{BadPin, BadValue, Got, Kind, Literal, Store, Version};

// lint:allow(no-bare-static-str) reason: a static sentence of a refusal. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
const EMPTY: &str = "holds nothing";
// lint:allow(no-bare-static-str) reason: a static sentence of a refusal. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
const NO_VERSION: &str = "names no version";
// lint:allow(no-bare-static-str) reason: a static sentence of a refusal. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
const TOO_MANY: &str = "names more than three components";
// lint:allow(no-bare-static-str) reason: a static sentence of a refusal. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
const BAD_COMPONENT: &str = "holds a component that is not a number without a leading zero";
// lint:allow(no-bare-static-str) reason: a static sentence of a refusal. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
const AFTER_WILDCARD: &str = "names a number after a wildcard";
// lint:allow(no-bare-static-str) reason: a static sentence of a refusal. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
const PRE_PARTIAL: &str = "names a pre-release on a version of fewer than three components";
// lint:allow(no-bare-static-str) reason: a static sentence of a refusal. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
const BAD_PRE: &str = "holds a pre-release that is no dot-separated list of identifiers";

/// The version requirement of a Rust manifest: comparators joined by `,`, each
/// an operator, `=`, `^`, `~`, `>`, `>=`, `<` or `<=`, or none, and a version
/// of one to three components where a missing component, `*` or `x` is a
/// wildcard. No operator means `^`, except that a version with a wildcard
/// means `=`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Requirement<'a> {
    // lint:allow(no-bare-string) reason: borrowed from the caller's text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    text: &'a str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Op {
    Exact,
    Greater,
    GreaterEq,
    Less,
    LessEq,
    Tilde,
    Caret,
}

struct Comparator<'a> {
    op:    Op,
    // lint:allow(no-bare-numeric, arvo-types-only) reason: the grammar's own numbers. FIXME(renki_config_s_numbers_port_to_arvo_s_numeric_types): port to arvo.
    major: Maybe<u64>,
    // lint:allow(no-bare-numeric, arvo-types-only) reason: the grammar's own numbers. FIXME(renki_config_s_numbers_port_to_arvo_s_numeric_types): port to arvo.
    minor: Maybe<u64>,
    // lint:allow(no-bare-numeric, arvo-types-only) reason: the grammar's own numbers. FIXME(renki_config_s_numbers_port_to_arvo_s_numeric_types): port to arvo.
    patch: Maybe<u64>,
    // lint:allow(no-bare-string) reason: borrowed from the caller's text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    pre:   &'a str,
}

// lint:allow(no-bare-string, no-bare-static-str, no-bare-result) reason: the private reader of one comparator, which answers its reason as a plain `Result`. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
fn comparator(text: &str) -> Result<Comparator<'_>, &'static str> {
    let text = text.trim();
    if text.is_empty() {
        return Err(EMPTY);
    }
    let (op, rest) = ["<=", ">=", "=", "^", "~", ">", "<"]
        .iter()
        .find_map(|p| text.strip_prefix(p).map(|rest| (*p, rest)))
        .map_or((Maybe::Isnt, text), |(p, rest)| (Maybe::Is(p), rest));
    let rest = rest.trim_start();
    if rest.is_empty() {
        return Err(NO_VERSION);
    }
    let rest = rest.split_once('+').map_or(rest, |(rest, _)| rest);
    let (core, pre) = rest.split_once('-').unwrap_or((rest, ""));
    let parts = core.split('.');
    if parts.clone().count() > 3 {
        return Err(TOO_MANY);
    }
    let mut numbers = [Maybe::Isnt; 3];
    let mut wildcard = false;
    for (slot, part) in numbers.iter_mut().zip(parts) {
        if matches!(part, "*" | "x" | "X") {
            wildcard = true;
        } else {
            let Maybe::Is(n) = number(part) else {
                return Err(BAD_COMPONENT);
            };
            if wildcard {
                return Err(AFTER_WILDCARD);
            }
            *slot = Maybe::Is(n);
        }
    }
    if rest.contains('-') {
        if wildcard || numbers.iter().any(|n| matches!(n, Maybe::Isnt)) {
            return Err(PRE_PARTIAL);
        }
        if !pre
            .split('.')
            .all(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
        {
            return Err(BAD_PRE);
        }
    }
    let op = match op {
        Maybe::Is("=") => Op::Exact,
        Maybe::Is(">") => Op::Greater,
        Maybe::Is(">=") => Op::GreaterEq,
        Maybe::Is("<") => Op::Less,
        Maybe::Is("<=") => Op::LessEq,
        Maybe::Is("~") => Op::Tilde,
        Maybe::Is(_) => Op::Caret,
        Maybe::Isnt if wildcard => Op::Exact,
        Maybe::Isnt => Op::Caret,
    };
    let [major, minor, patch] = numbers;
    Ok(Comparator {
        op,
        major,
        minor,
        patch,
        pre,
    })
}

impl Comparator<'_> {
    /// The order of `v` against this comparator's version with each missing
    /// component read as zero, pre-release included.
    fn against(&self, v: &Version<'_>) -> Ordering {
        let at = |n: Maybe<u64>| n.unwrap_or(0);
        v.major()
            .cmp(&at(self.major))
            .then(v.minor().cmp(&at(self.minor)))
            .then(v.patch().cmp(&at(self.patch)))
            .then_with(|| pre_cmp(v.pre(), self.pre))
    }

    /// The order of `v`'s major and minor against this comparator's, with a
    /// missing minor read as zero.
    fn minor_line(&self, v: &Version<'_>) -> Ordering {
        v.major()
            .cmp(&self.major.unwrap_or(0))
            .then(v.minor().cmp(&self.minor.unwrap_or(0)))
    }

    fn holds(&self, v: &Version<'_>) -> bool {
        let Maybe::Is(major) = self.major else {
            return true;
        };
        let (minor, patch) = (self.minor, self.patch);
        let has_patch = matches!(patch, Maybe::Is(_));
        let has_minor = matches!(minor, Maybe::Is(_));
        match self.op {
            Op::Exact => {
                v.major() == major
                    && minor.map_or(true, |m| v.minor() == m)
                    && patch.map_or(true, |p| v.patch() == p)
                    && (!has_patch || pre_cmp(v.pre(), self.pre) == Ordering::Equal)
            },
            Op::Greater => {
                if has_patch {
                    self.against(v) == Ordering::Greater
                } else if has_minor {
                    self.minor_line(v) == Ordering::Greater
                } else {
                    v.major() > major
                }
            },
            Op::GreaterEq => {
                if has_patch {
                    self.against(v) != Ordering::Less
                } else if has_minor {
                    self.minor_line(v) != Ordering::Less
                } else {
                    v.major() >= major
                }
            },
            Op::Less => {
                if has_patch {
                    self.against(v) == Ordering::Less
                } else if has_minor {
                    self.minor_line(v) == Ordering::Less
                } else {
                    v.major() < major
                }
            },
            Op::LessEq => {
                if has_patch {
                    self.against(v) != Ordering::Greater
                } else if has_minor {
                    self.minor_line(v) != Ordering::Greater
                } else {
                    v.major() <= major
                }
            },
            Op::Tilde => {
                v.major() == major
                    && minor.map_or(true, |m| v.minor() == m)
                    && (!has_patch || self.against(v) != Ordering::Less)
            },
            Op::Caret => {
                if v.major() != major || self.against(v) == Ordering::Less {
                    return false;
                }
                match (major, minor, patch) {
                    (0, Maybe::Is(0), Maybe::Is(p)) => v.minor() == 0 && v.patch() == p,
                    (0, Maybe::Is(0), Maybe::Isnt) => v.minor() == 0,
                    (0, Maybe::Is(m), _) => v.minor() == m,
                    _ => true,
                }
            },
        }
    }

    /// Whether this comparator names a pre-release of `v`'s own major, minor
    /// and patch.
    fn names_pre_of(&self, v: &Version<'_>) -> bool {
        !self.pre.is_empty()
            && matches!(self.major, Maybe::Is(m) if m == v.major())
            && matches!(self.minor, Maybe::Is(m) if m == v.minor())
            && matches!(self.patch, Maybe::Is(p) if p == v.patch())
    }
}

impl<'a> Requirement<'a> {
    /// The requirement `text` spells, or the refusal naming the first
    /// comparator refused and what is wrong with it.
    // lint:allow(no-bare-string) reason: the caller's text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    pub fn parse(text: &'a str) -> Outcome<Self, BadPin<'a>> {
        for c in text.split(',') {
            // lint:allow(no-bare-result) reason: the private reader's own `Result`, read here. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
            if let Err(why) = comparator(c) {
                return Outcome::Err(BadPin::Requirement(text, c.trim(), why));
            }
        }
        Outcome::Ok(Requirement {
            text,
        })
    }

    /// Whether `v` satisfies every comparator, by the rules of that syntax: a
    /// version with a pre-release is matched only where a comparator names a
    /// pre-release of the same major, minor and patch.
    // lint:allow(no-bare-numeric, arvo-types-only) reason: the answer of a test. FIXME(renki_config_s_booleans_port_to_arvo_s_bool): port to arvo's Bool.
    pub fn matches(&self, v: &Version<'_>) -> bool {
        let mut named = v.pre().is_empty();
        for c in self.text.split(',') {
            let Ok(c) = comparator(c) else {
                return false;
            };
            if !c.holds(v) {
                return false;
            }
            named = named || c.names_pre_of(v);
        }
        named
    }

    /// The requirement as written.
    // lint:allow(no-bare-string) reason: borrowed from the caller's text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    pub const fn as_str(&self) -> &'a str {
        self.text
    }
}

impl fmt::Display for Requirement<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.text)
    }
}

text_kind!(Requirement, "requirement");

/// What a pin's version key holds: `Exact` where the text is a bare full
/// version and nothing else, `Within` a requirement otherwise. So `0.4.1` is
/// that version alone, and `^0.4`, `0.4.*` and `>=0.4, <0.6` are ranges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionPin<'a> {
    /// That version alone.
    Exact(Version<'a>),
    /// Any version the requirement matches.
    Within(Requirement<'a>),
}

impl<'a> VersionPin<'a> {
    /// The pin `text` spells, or the refusal of it as a requirement.
    // lint:allow(no-bare-string) reason: the caller's text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    pub fn parse(text: &'a str) -> Outcome<Self, BadPin<'a>> {
        match Version::parse(text) {
            Outcome::Ok(v) => Outcome::Ok(VersionPin::Exact(v)),
            Outcome::Err(_) => Requirement::parse(text).map(VersionPin::Within),
        }
    }
}
