//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! An entry of a TOML document with what reading it needs of its document,
//! for a reader that walks the entries itself.

use core::fmt;

use notko::{Maybe, Outcome};
use renki_config::{Walk, dotted};
use tomlfuse_parse::{Children, Entry, Holds, Scalar};

use crate::toml::{line_of, write_chars};
use crate::{Toml, TomlDocument, TomlList};

/// The bytes a decoded name of a segment may take where a key is walked.
const NAME_BYTES: usize = 256;

/// A sink that takes only the text it is compared to, in order.
struct Same<'a>(&'a str);

impl fmt::Write for Same<'_> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        match self.0.strip_prefix(s) {
            Some(rest) => {
                self.0 = rest;
                Ok(())
            },
            None => Err(fmt::Error),
        }
    }
}

/// The child of `at` a segment as the store spells it names: by the name
/// `dotted::name` gives it, decoded into bytes of this walk's own. Where an
/// escaped name is longer than they hold, by the spelling the store gives each
/// child's name, so a name of any length is reached by the spelling it has in
/// the document.
pub(crate) fn child_named<'s, 'n>(at: Entry<'s, 'n>, spelt: &str) -> Maybe<Entry<'s, 'n>> {
    let mut spelling = [0u8; NAME_BYTES];
    let found = match dotted::name(spelt, &mut spelling) {
        Outcome::Ok(name) => at.child(name.text()),
        Outcome::Err(dotted::BadName::Short) => {
            at.children().find(|child| {
                child.key().is_some_and(|key| {
                    let mut same = Same(spelt);
                    write_chars(key.name().chars(), &mut same).is_ok() && same.0.is_empty()
                })
            })
        },
        Outcome::Err(_) => None,
    };
    match found {
        Some(child) => Maybe::Is(child),
        None => Maybe::Isnt,
    }
}

/// The parser's entry, with the decoded strings of the document it is in.
#[derive(Debug, Clone, Copy)]
pub struct TomlEntry<'t> {
    entry:   Entry<'t, 't>,
    decoded: &'t [u8],
}

impl<'t> TomlEntry<'t> {
    /// The parser's entry.
    pub const fn parsed(&self) -> Entry<'t, 't> {
        self.entry
    }

    /// The entries directly under this one: a table's, or a list's elements.
    pub fn children(&self) -> TomlChildren<'t> {
        TomlChildren {
            children: self.entry.children(),
            decoded:  self.decoded,
        }
    }

    /// The entry named `name` directly under this table.
    pub fn child(&self, name: &str) -> Maybe<TomlEntry<'t>> {
        match self.entry.child(name) {
            Some(entry) => {
                Maybe::Is(TomlEntry {
                    entry,
                    decoded: self.decoded,
                })
            },
            None => Maybe::Isnt,
        }
    }

    /// The text of a string: decoded where it had an escape, lent from the
    /// text where it had none. `Isnt` for any other value.
    pub fn string(&self) -> Maybe<&'t str> {
        match (
            self.entry.holds(),
            self.entry.scalar(),
            self.entry.value_span(),
        ) {
            (Holds::Scalar, Some(Scalar::String(s)), Some(span)) => {
                Maybe::Is(Toml::string(s, span, self.decoded))
            },
            _ => Maybe::Isnt,
        }
    }

    /// The line its key stands on, from 1; an element of a list, having no
    /// key, stands where its value does.
    pub fn line(&self) -> usize {
        let text = self.entry.document().text().as_bytes();
        match self.entry.key_span().or_else(|| self.entry.value_span()) {
            Some(span) => line_of(text, span.start),
            None => 1,
        }
    }
}

/// The entries directly under one, each with its document's decoded strings.
#[derive(Debug, Clone)]
pub struct TomlChildren<'t> {
    children: Children<'t, 't>,
    decoded:  &'t [u8],
}

impl<'t> Walk for TomlChildren<'t> {
    type Item = TomlEntry<'t>;

    fn step(&mut self) -> Maybe<TomlEntry<'t>> {
        match self.children.next() {
            Some(entry) => {
                Maybe::Is(TomlEntry {
                    entry,
                    decoded: self.decoded,
                })
            },
            None => Maybe::Isnt,
        }
    }
}

impl Toml {
    /// The entry a dotted key names: each segment a name, or an index into
    /// an array of tables or an array.
    pub fn entry<'t>(doc: &TomlDocument<'t>, key: &str) -> Maybe<TomlEntry<'t>> {
        let mut at = Toml::document(doc).root();
        let mut rest = key;
        loop {
            let (spelt, after) = dotted::split(rest);
            let next = match at.holds() {
                Holds::ArrayOfTables | Holds::Array => {
                    match spelt.parse::<usize>().map(|i| at.children().nth(i)) {
                        Ok(Some(e)) => Maybe::Is(e),
                        _ => Maybe::Isnt,
                    }
                },
                _ => child_named(at, spelt),
            };
            match next {
                Maybe::Is(e) => at = e,
                Maybe::Isnt => return Maybe::Isnt,
            }
            // the segment is the whole rest where no dot follows it
            if spelt.len() == rest.len() {
                break;
            }
            rest = after;
        }
        Maybe::Is(TomlEntry {
            entry:   at,
            decoded: Toml::decoded(doc),
        })
    }
}

impl<'d> TomlList<'d> {
    /// The list's own entry, whose children are its elements.
    pub const fn entry(&self) -> TomlEntry<'d> {
        TomlEntry {
            entry:   self.entry,
            decoded: self.decoded,
        }
    }
}
