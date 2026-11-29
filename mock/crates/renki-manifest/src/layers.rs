//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! Finding the layers: the base, `defaults` and every layer beside it, the
//! includes followed to a fixed point, the predicates that decide which are
//! read, the untracked check, the order, and the stack checked whole.

use notko::{Maybe, Outcome};
use renki_config::{BadLayer, Layer, Order, Part, Predicates, Stack, holds, layer_of};

use crate::ambient::Ambient;
use crate::paths::{base_of, dir_of};
use crate::reader::{Reader, about, key_line};
use crate::room::Slot;
use crate::{BadRead, Host, Newline, Room, Toml};

/// What a read found: the read layers in the stack's order, checked, and
/// whether the untracked check ran.
pub(crate) struct Found<'r> {
    pub(crate) layers:    &'r [Slot<'r>],
    pub(crate) stack:     Stack<'r, Toml>,
    pub(crate) untracked: bool,
}

/// Where `layer` sorts in the stack: `defaults`, the base, then each overlay
/// by its place in the order and its word.
fn place<'r>(layer: &Layer<'r, Toml>, order: &Order<'r, Toml>) -> (u32, u32, &'r str) {
    match layer.part() {
        Part::Layer(n) if n.is_defaults() => (0, 0, ""),
        Part::Base => (1, 0, ""),
        Part::Layer(n) => {
            match order.rank(n) {
                Outcome::Ok((rank, word)) => (2, rank, word),
                Outcome::Err(_) => (2, u32::MAX, n.word()),
            }
        },
    }
}

impl<'r, H: Host> Reader<'r, H> {
    /// Every layer of the base `given` found, read and stacked.
    pub(crate) fn find(given: &str, room: &mut Room<'r>) -> Outcome<Found<'r>, BadRead<'r>> {
        let mut r = Self::new(room);
        match r.walk(given.as_bytes()) {
            Outcome::Ok(found) => Outcome::Ok(found),
            Outcome::Err(e) => Outcome::Err(e),
        }
    }

    /// The base named by `given` checked and read, its name taken.
    fn start(&mut self, given: &[u8]) -> Outcome<(), BadRead<'r>> {
        let label = base_of(given);
        if given.contains(&b'\n') {
            if label.contains(&b'\n') {
                return Outcome::Err(BadRead::Newline {
                    at: Newline::Base(Maybe::Isnt),
                });
            }
            let file = match self.file(&[label], c"the base") {
                Outcome::Ok(f) => f,
                Outcome::Err(e) => return Outcome::Err(e),
            };
            return Outcome::Err(BadRead::Newline {
                at: Newline::Base(Maybe::Is(file.text())),
            });
        }
        let bdir = match self.keep_path(&[dir_of(given)], c"the base") {
            Outcome::Ok(c) => c.to_bytes(),
            Outcome::Err(e) => return Outcome::Err(e),
        };
        self.bdir = bdir;
        let base = match self.file(&[label], c"the base") {
            Outcome::Ok(f) => f,
            Outcome::Err(e) => return Outcome::Err(e),
        };
        self.base = base;
        let text = base.text();
        match text.rfind('.') {
            Some(dot) if dot > 0 && dot + 1 < text.len() => self.name = &text[.. dot],
            _ => {
                return Outcome::Err(BadRead::NotNameExt {
                    file: text,
                });
            },
        }
        match self.found(base, Part::Base, true) {
            Outcome::Ok(_) => Outcome::Ok(()),
            Outcome::Err(e) => Outcome::Err(e),
        }
    }

    /// The part a name of the base's directory, or an include's match, is of
    /// this manifest, the label it is refused under being `label`.
    pub(crate) fn part_of(
        &self,
        name: &'r str,
        label: &'r str,
    ) -> Outcome<Maybe<Part<'r>>, BadRead<'r>> {
        match layer_of::<Toml>(self.name, name) {
            Outcome::Ok(p) => Outcome::Ok(p),
            Outcome::Err(bad) => {
                let bad = match bad {
                    BadLayer::TwoWords(_) => BadLayer::TwoWords(label),
                    BadLayer::NamedBase(_) => BadLayer::NamedBase(label),
                    BadLayer::BadWord(_) => BadLayer::BadWord(label),
                    other => other,
                };
                Outcome::Err(BadRead::Layer {
                    file: Maybe::Isnt,
                    line: Maybe::Isnt,
                    bad,
                })
            },
        }
    }

    /// The whole read of the base `given`.
    fn walk(&mut self, given: &[u8]) -> Outcome<Found<'r>, BadRead<'r>> {
        macro_rules! try_ {
            ($e:expr) => {
                match $e {
                    Outcome::Ok(v) => v,
                    Outcome::Err(e) => return Outcome::Err(e),
                }
            };
        }
        try_!(self.start(given));
        try_!(self.beside(true));
        let base = match self.slots[0] {
            Maybe::Is(l) => l,
            Maybe::Isnt => {
                return Outcome::Err(BadRead::NotNameExt {
                    file: self.base.text(),
                });
            },
        };
        let defaults = if self.front > 1 { self.slots[1] } else { Maybe::Isnt };
        let table = match Predicates::<Toml>::read(base, defaults) {
            Outcome::Ok(t) => t,
            Outcome::Err((name, bad)) => {
                return Outcome::Err(Self::definition_refused(&base, defaults, name, bad));
            },
        };
        let vars = try_!(self.variables(&base, defaults));
        // the directory a shell runs in, kept only where a shell can run
        #[cfg(feature = "processes")]
        let bdir = self.bdir;
        #[cfg(feature = "processes")]
        let ambient = Ambient::<H>::new(
            vars,
            try_!(self.keep_path(&crate::paths::listed_of(bdir, b""), self.base.label)),
        );
        #[cfg(not(feature = "processes"))]
        let ambient = Ambient::<H>::new(vars);
        try_!(self.beside(false));
        let defaults_meta = defaults.map(|d| *d.meta());
        let order = match Order::read(base.meta(), defaults_meta.as_ref()) {
            Outcome::Ok(o) => o,
            Outcome::Err(bad) => {
                let at = match defaults {
                    Maybe::Is(d) if base.meta().order().isnt() => d,
                    _ => base,
                };
                return Outcome::Err(about(&at, bad));
            },
        };
        let mut i = 0;
        while i < self.front {
            let Maybe::Is(layer) = self.slots[i] else {
                i += 1;
                continue;
            };
            if let Maybe::Is(when) = layer.meta().when() {
                match holds(when, &table, &ambient) {
                    Outcome::Ok(true) => {},
                    Outcome::Ok(false) => {
                        if let Maybe::Is(e) = ambient.failed() {
                            return Outcome::Err(e);
                        }
                        self.unread(i);
                        continue;
                    },
                    Outcome::Err(bad) => {
                        if let Maybe::Is(e) = ambient.failed() {
                            return Outcome::Err(e);
                        }
                        return Outcome::Err(BadRead::Predicate {
                            file: layer.label(),
                            line: key_line(layer.doc(), "meta.when"),
                            bad,
                        });
                    },
                }
            }
            try_!(self.includes(i));
            i += 1;
        }
        let untracked = try_!(self.untracked(&base, defaults));
        for i in (0 .. self.front).chain(self.back .. self.slots.len()) {
            if let Maybe::Is(layer) = self.slots[i]
                && let Part::Layer(n) = layer.part()
                && !n.is_defaults()
                && let Outcome::Err(bad) = order.rank(n)
            {
                return Outcome::Err(BadRead::Layer {
                    file: Maybe::Is(layer.label()),
                    line: Maybe::Isnt,
                    bad,
                });
            }
        }
        // the read layers into the stack's order, by insertion
        for i in 1 .. self.front {
            let mut j = i;
            while j > 0 {
                let (Maybe::Is(a), Maybe::Is(b)) = (self.slots[j - 1], self.slots[j]) else {
                    break;
                };
                if place(&a, &order) <= place(&b, &order) {
                    break;
                }
                self.slots.swap(j - 1, j);
                j -= 1;
            }
        }
        let front = self.front;
        let slots: &'r mut [Slot<'r>] = core::mem::take(&mut self.slots);
        let slots: &'r [Slot<'r>] = slots;
        let layers = &slots[.. front];
        let stack = match Stack::new(layers) {
            Outcome::Ok(s) => s,
            Outcome::Err(e) => {
                return Outcome::Err(BadRead::Merge {
                    file: e.layer().label(),
                    line: key_line(e.layer().doc(), e.key()),
                    bad:  e.merge(),
                });
            },
        };
        Outcome::Ok(Found {
            layers,
            stack,
            untracked,
        })
    }
}
