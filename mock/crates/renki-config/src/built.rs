//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The row of a built file, and the table of rows a pin carries.
//!
//! Every `&str` and `usize` here is marked for the port to arvo's types and
//! `hilavitkutin_str::Str`, which is a later unit; the markers sit above the
//! item they cover, which is where rustfmt leaves them alone.

use core::fmt;

use notko::{Maybe, Outcome};

use crate::{
    Address,
    BadPin,
    Commit,
    Got,
    Literal,
    Meta,
    Part,
    Sha256,
    Shape,
    Stack,
    Store,
    Target,
    Walk,
    dotted,
};

/// One row of a built file: a table of `rev`, a [`Commit`]; `url`, an
/// [`Address`]; and `sha256`, a [`Sha256`]; exactly those three.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Built<'a> {
    rev:    Commit<'a>,
    url:    Address<'a>,
    sha256: Sha256,
}

impl<'a> Built<'a> {
    /// The row of these three fields.
    pub const fn new(rev: Commit<'a>, url: Address<'a>, sha256: Sha256) -> Self {
        Built {
            rev,
            url,
            sha256,
        }
    }

    /// The full commit the file was built from.
    pub const fn rev(&self) -> Commit<'a> {
        self.rev
    }

    /// Where the file is.
    pub const fn url(&self) -> Address<'a> {
        self.url
    }

    /// The digest the file's bytes must have.
    pub const fn sha256(&self) -> Sha256 {
        self.sha256
    }

    /// Whether this row may be held by `layer`, given the words of
    /// `meta.overlays.untracked` that hold for that layer's manifest, as
    /// [`Meta::untracked_of`] and [`Stack::untracked`] answer them. A row whose address is `file:` names
    /// a path on one machine, so it may sit only in a layer git is not to
    /// track: the base, `defaults` and every layer the words do not name
    /// refuse it. Any other row may sit anywhere.
    // lint:allow(no-bare-numeric, arvo-types-only) reason: the answer of a test. FIXME(renki_config_s_booleans_port_to_arvo_s_bool): port to arvo's Bool.
    pub fn may_sit_in<St: Store>(
        &self,
        layer: Part<'_>,
        untracked: Maybe<Literal<'_, St>>,
    ) -> bool {
        !self.url.is_local() || Meta::<'_, St>::names_untracked(layer, untracked)
    }
}

/// Why a table of built files, or a row of it, is refused, naming the target
/// and the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadBuilt<'a> {
    /// The `<prefix>_built` key holds something that is no table of rows.
    Table(Got<'a>),
    /// The target holds something that is no table.
    // lint:allow(no-bare-string) reason: the caller's text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    Shape(&'a str, Got<'a>),
    /// The row has no such field.
    // lint:allow(no-bare-string, no-bare-static-str) reason: the caller's text and a static field name. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    Missing(&'a str, &'static str),
    /// The row has a field that is none of the three.
    // lint:allow(no-bare-string) reason: the caller's text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    Unknown(&'a str, &'a str),
    /// A field, or the key naming the target, is the wrong kind: the target,
    /// the field, which is empty for the key, and the line of the kind.
    // lint:allow(no-bare-string) reason: the caller's text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    Field(&'a str, &'a str, BadPin<'a>),
    /// A `file:` row in a layer that git is to track: the target and the
    /// layer's word, or `base` or `defaults`.
    // lint:allow(no-bare-string) reason: the caller's text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    Tracked(&'a str, &'a str),
}

impl<'a> BadBuilt<'a> {
    /// The refusal of a `file:` row of `target` held by `layer`.
    // lint:allow(no-bare-string) reason: the caller's text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    pub const fn tracked(target: Target<'a>, layer: Part<'a>) -> Self {
        let word = match layer {
            Part::Base => "base",
            Part::Layer(name) => name.word(),
        };
        BadBuilt::Tracked(target.as_str(), word)
    }
}

impl fmt::Display for BadBuilt<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BadBuilt::Table(got) => {
                write!(
                    f,
                    "holds {got}, where the built files are a table keyed by target"
                )
            },
            BadBuilt::Shape(t, got) => {
                write!(f, "{t} holds {got}, where a row of a built file is a table")
            },
            BadBuilt::Missing(t, field) => write!(f, "{t} has no {field}"),
            BadBuilt::Unknown(t, field) => {
                write!(f, "{t} has {field}, which is none of rev, url and sha256")
            },
            BadBuilt::Field(t, "", bad) => write!(f, "{t}: {bad}"),
            BadBuilt::Field(t, field, bad) => write!(f, "{t}.{field}: {bad}"),
            BadBuilt::Tracked(t, layer) => {
                write!(
                    f,
                    "{t} names a file: address in {layer}, which meta.overlays.untracked does not name"
                )
            },
        }
    }
}

/// A pin's `<prefix>_built` table walked through the store: one [`Target`] and
/// its [`Built`] per key, in the document's order, each the next step. The
/// first malformed key or row is a step of its own, a [`BadBuilt`], and ends
/// the walk. A row is checked whole where its target is first met: its shape,
/// then its fields in the document's order, then the fields it lacks in the
/// order `rev`, `url`, `sha256`.
pub struct BuiltTable<'d, St: Store> {
    doc:   St::Document<'d>,
    // lint:allow(no-bare-string) reason: a dotted key. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    key:   &'d str,
    // lint:allow(no-bare-numeric, arvo-types-only) reason: a position in the document's keys. FIXME(renki_config_s_numbers_port_to_arvo_s_numeric_types): port to arvo.
    next:  usize,
    // lint:allow(no-bare-numeric, arvo-types-only) reason: a flag. FIXME(renki_config_s_booleans_port_to_arvo_s_bool): port to arvo's Bool.
    ended: bool,
}

impl<'d, St: Store> BuiltTable<'d, St> {
    /// The table under the dotted key `key`, `<prefix>_built`, of `doc`.
    // lint:allow(no-bare-string) reason: a dotted key. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    pub const fn new(doc: St::Document<'d>, key: &'d str) -> Self {
        BuiltTable {
            doc,
            key,
            next: 0,
            ended: false,
        }
    }

    /// The key of the target `key` sits under: the table's key and the one
    /// segment after it, whole, a quoted segment with its dots and quotes.
    // lint:allow(no-bare-string, no-bare-numeric, arvo-types-only) reason: a dotted key and the length of its head. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    fn target_key(&self, key: &'d str) -> Maybe<&'d str> {
        let Maybe::Is(rest) = dotted::below(key, self.key) else {
            return Maybe::Isnt;
        };
        let (segment, _) = dotted::split(rest);
        let head = key.len() - rest.len() + segment.len();
        Maybe::Is(key.split_at(head).0)
    }

    /// What the document holds at `key`, as a refusal names it.
    // lint:allow(no-bare-string) reason: a dotted key. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    fn held(&self, key: &str) -> Got<'d> {
        match St::get(&self.doc, key) {
            Maybe::Is(lit) => lit.got(),
            Maybe::Isnt => Got::List,
        }
    }

    // lint:allow(no-bare-string, no-bare-numeric, arvo-types-only) reason: a dotted key and a count of keys. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    fn first_met(&self, target_key: &str, before: usize) -> bool {
        let mut keys = St::keys(&self.doc);
        let mut at = 0;
        while at < before {
            let Maybe::Is(k) = keys.step() else {
                break;
            };
            if matches!(self.target_key(k), Maybe::Is(t) if t == target_key) {
                return false;
            }
            at += 1;
        }
        true
    }

    // lint:allow(no-bare-string) reason: a dotted key. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    fn row(&self, target_key: &'d str) -> Outcome<(Target<'d>, Built<'d>), BadBuilt<'d>> {
        let segment = dotted::under(target_key, self.key).unwrap_or(target_key);
        // A name that holds an escape is decoded into bytes that are not the
        // document's, and no target borrows them: it is refused as spelled.
        let name = match dotted::name(segment, &mut []) {
            Outcome::Ok(dotted::Name::Borrowed(name)) => name,
            _ => segment,
        };
        let target = match Target::parse(name) {
            Outcome::Ok(t) => t,
            Outcome::Err(bad) => return Outcome::Err(BadBuilt::Field(name, "", bad)),
        };
        if let Maybe::Is(shape) = St::shape(&self.doc, target_key)
            && shape != Shape::Table
        {
            return Outcome::Err(BadBuilt::Shape(name, self.held(target_key)));
        }
        let (mut rev, mut url, mut sha256) = (Maybe::Isnt, Maybe::Isnt, Maybe::Isnt);
        let mut keys = St::keys(&self.doc);
        while let Maybe::Is(k) = keys.step() {
            let Maybe::Is(rest) = dotted::under(k, target_key) else {
                continue;
            };
            if rest.is_empty() {
                continue;
            }
            let (spelled, deeper) = dotted::split(rest);
            // A field is named as every reader names a segment; one that holds
            // an escape is no field of a row and is named as spelled.
            let field = match dotted::name(spelled, &mut []) {
                Outcome::Ok(dotted::Name::Borrowed(name)) => name,
                _ => spelled,
            };
            let text = match (deeper.is_empty(), St::get(&self.doc, k)) {
                (true, Maybe::Is(Literal::Str(s))) => s,
                (true, Maybe::Is(lit)) => word_of(lit.got()),
                _ => "a table",
            };
            // A value that is no text is named by a word that no kind takes,
            // so it is refused by the kind's own line like any other text.
            match field {
                "rev" => {
                    match Commit::parse(text) {
                        Outcome::Ok(v) => rev = Maybe::Is(v),
                        Outcome::Err(bad) => {
                            return Outcome::Err(BadBuilt::Field(name, "rev", bad));
                        },
                    }
                },
                "url" => {
                    match Address::parse(text) {
                        Outcome::Ok(v) => url = Maybe::Is(v),
                        Outcome::Err(bad) => {
                            return Outcome::Err(BadBuilt::Field(name, "url", bad));
                        },
                    }
                },
                "sha256" => {
                    match Sha256::parse(text) {
                        Outcome::Ok(v) => sha256 = Maybe::Is(v),
                        Outcome::Err(bad) => {
                            return Outcome::Err(BadBuilt::Field(name, "sha256", bad));
                        },
                    }
                },
                other => return Outcome::Err(BadBuilt::Unknown(name, other)),
            }
        }
        let Maybe::Is(rev) = rev else {
            return Outcome::Err(BadBuilt::Missing(name, "rev"));
        };
        let Maybe::Is(url) = url else {
            return Outcome::Err(BadBuilt::Missing(name, "url"));
        };
        let Maybe::Is(sha256) = sha256 else {
            return Outcome::Err(BadBuilt::Missing(name, "sha256"));
        };
        Outcome::Ok((target, Built::new(rev, url, sha256)))
    }
}

/// The word a refusal names a literal that is no text by.
// lint:allow(no-bare-string, no-bare-static-str) reason: a static word of a refusal. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
const fn word_of(got: Got<'_>) -> &'static str {
    match got {
        Got::Bool => "a boolean",
        Got::Int => "an integer",
        Got::List | Got::Text(_) => "a list",
    }
}

impl<'d, St: Store> Walk for BuiltTable<'d, St> {
    type Item = Outcome<(Target<'d>, Built<'d>), BadBuilt<'d>>;

    fn step(&mut self) -> Maybe<Self::Item> {
        if self.ended {
            return Maybe::Isnt;
        }
        // The first step looks at the table's own key, so a key that holds no
        // table is refused and never passed over.
        if self.next == 0
            && let Maybe::Is(shape) = St::shape(&self.doc, self.key)
            && shape != Shape::Table
        {
            self.ended = true;
            return Maybe::Is(Outcome::Err(BadBuilt::Table(self.held(self.key))));
        }
        let mut keys = St::keys(&self.doc);
        let mut at = 0;
        while let Maybe::Is(k) = keys.step() {
            if at >= self.next
                && let Maybe::Is(target_key) = self.target_key(k)
                && self.first_met(target_key, at)
            {
                self.next = at + 1;
                let row = self.row(target_key);
                self.ended = row.is_err();
                return Maybe::Is(row);
            }
            at += 1;
        }
        self.ended = true;
        Maybe::Isnt
    }
}

/// The `<prefix>_built` table of every layer of a checked [`Stack`], walked
/// lowest layer first, `defaults` and the base among them: each layer's rows
/// by [`BuiltTable`] in its document's order, each step the [`Part`] of the
/// layer that holds the row, its [`Target`] and its [`Built`]. Each row is
/// asked [`Built::may_sit_in`] of its layer with the words
/// [`Stack::untracked`] gives, and a `file:` row of a layer those words do not
/// name is a step of its own, [`BadBuilt::tracked`], as is the first
/// malformed key or row; either ends the walk, so a malformed row of a lower
/// layer is met before any row of a higher one. A layer holding no table has
/// no step. The walk keeps no row: which row of a target a reader keeps, and
/// that the highest layer holding a target's key gives its row whole, are the
/// reader's. The row the launcher runs is the one it takes.
pub struct StackedBuilt<'a, St: Store> {
    stack:     Stack<'a, St>,
    // lint:allow(no-bare-string) reason: a dotted key. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    key:       &'a str,
    untracked: Maybe<Literal<'a, St>>,
    // lint:allow(no-bare-numeric, arvo-types-only) reason: a position in the stack's slots. FIXME(renki_config_s_numbers_port_to_arvo_s_numeric_types): port to arvo.
    next:      usize,
    /// The layer being walked, and its table.
    rows:      Maybe<(Part<'a>, BuiltTable<'a, St>)>,
    // lint:allow(no-bare-numeric, arvo-types-only) reason: a flag. FIXME(renki_config_s_booleans_port_to_arvo_s_bool): port to arvo's Bool.
    ended:     bool,
}

impl<'a, St: Store> StackedBuilt<'a, St> {
    /// The walk of the tables under the dotted key `key`, `<prefix>_built`, of
    /// every layer of `stack`.
    // lint:allow(no-bare-string) reason: a dotted key. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    pub const fn new(stack: Stack<'a, St>, key: &'a str) -> Self {
        StackedBuilt {
            stack,
            key,
            untracked: stack.untracked(),
            next: 0,
            rows: Maybe::Isnt,
            ended: false,
        }
    }
}

impl<St: Store> fmt::Debug for StackedBuilt<'_, St> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StackedBuilt")
            .field("key", &self.key)
            .field("next", &self.next)
            .field("ended", &self.ended)
            .finish_non_exhaustive()
    }
}

impl<'a, St: Store> Walk for StackedBuilt<'a, St> {
    type Item = Outcome<(Part<'a>, Target<'a>, Built<'a>), BadBuilt<'a>>;

    fn step(&mut self) -> Maybe<Self::Item> {
        while !self.ended {
            let Maybe::Is((part, table)) = &mut self.rows else {
                // the next layer a slot holds, lowest first
                let slots = self.stack.layers();
                let Some(slot) = slots.get(self.next) else {
                    self.ended = true;
                    break;
                };
                self.next += 1;
                if let Maybe::Is(layer) = slot {
                    self.rows = Maybe::Is((layer.part(), BuiltTable::new(*layer.doc(), self.key)));
                }
                continue;
            };
            let part = *part;
            match table.step() {
                Maybe::Isnt => self.rows = Maybe::Isnt,
                Maybe::Is(Outcome::Err(bad)) => {
                    self.ended = true;
                    return Maybe::Is(Outcome::Err(bad));
                },
                Maybe::Is(Outcome::Ok((target, row))) => {
                    if !row.may_sit_in::<St>(part, self.untracked) {
                        self.ended = true;
                        return Maybe::Is(Outcome::Err(BadBuilt::tracked(target, part)));
                    }
                    return Maybe::Is(Outcome::Ok((part, target, row)));
                },
            }
        }
        Maybe::Isnt
    }
}
