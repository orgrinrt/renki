//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The reader's own steps over the room: a file named and kept on the path
//! shelf, read onto the text shelf and parsed into the store's shelves, and
//! taken as a layer into a slot.

use core::ffi::CStr;
use core::marker::PhantomData;

use notko::lend::Exhausted;
use notko::{Maybe, Outcome};
use renki_config::{BadLayer, Layer, MetaList, Part, StoreShelf};
use tomlfuse_parse::Node;

use crate::bump::Bump;
use crate::paths::{self, open_of};
use crate::room::Slot;
use crate::toml::line_of;
use crate::{BadRead, Host, Room, Shelf, Toml, TomlDocument, Unread};

/// The longest path the host resolves, and so the buffer a canonical path is
/// written into.
pub(crate) const PATH: usize = libc::PATH_MAX as usize;

/// The longest name a directory entry has, with its NUL.
pub(crate) const NAME: usize = 1024;

/// What the base is named by where its path cannot be kept.
const THE_BASE: &CStr = c"the base";

/// A file of the manifest: where it is opened from, and its label, the tail of
/// that path, which is how a refusal names it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct File<'r> {
    pub(crate) open:  &'r CStr,
    pub(crate) label: &'r CStr,
}

impl<'r> File<'r> {
    /// The label as text, empty where it is no UTF-8.
    pub(crate) fn text(&self) -> &'r str {
        core::str::from_utf8(self.label.to_bytes()).unwrap_or_default()
    }
}

/// A read in progress over the room's shelves, on the host `H`.
pub(crate) struct Reader<'r, H: Host> {
    pub(crate) text:     Bump<'r, u8>,
    pub(crate) spelling: Bump<'r, u8>,
    pub(crate) nodes:    Bump<'r, Node>,
    pub(crate) path:     Bump<'r, u8>,
    /// Read layers at the front in the order found, those not read at the
    /// back.
    pub(crate) slots:    &'r mut [Slot<'r>],
    pub(crate) front:    usize,
    pub(crate) back:     usize,
    /// How many layers are found so far, read or not.
    pub(crate) found:    usize,
    /// The base's directory as given, empty for none.
    pub(crate) bdir:     &'r [u8],
    /// The base, and the manifest's name, `name` of `name.ext`.
    pub(crate) base:     File<'r>,
    pub(crate) name:     &'r str,
    host:                PhantomData<H>,
}

/// The line of `doc` that `key` stands on, from 1.
pub(crate) fn key_line(doc: &TomlDocument<'_>, key: &str) -> usize {
    let text = Toml::document(doc).text().as_bytes();
    match Toml::entry(doc, key) {
        Maybe::Is(e) => {
            match e.key_span().or_else(|| e.value_span()) {
                Some(span) => line_of(text, span.start),
                None => 1,
            }
        },
        Maybe::Isnt => 1,
    }
}

/// The dotted key a refusal of the `meta` table stands at, where it is about
/// one.
fn meta_key(bad: BadLayer<'_>) -> Maybe<&str> {
    Maybe::Is(match bad {
        BadLayer::TwoWords(_) | BadLayer::NamedBase(_) | BadLayer::BadWord(_) => {
            return Maybe::Isnt;
        },
        BadLayer::Unordered(_) => return Maybe::Isnt,
        BadLayer::OrderNames(_) | BadLayer::OrderTwice(_) => "meta.overlays.order",
        BadLayer::NotAWord(list, _) | BadLayer::NotAString(list, _) => {
            match list {
                MetaList::Include => "meta.overlays.include",
                MetaList::Order => "meta.overlays.order",
                MetaList::Untracked => "meta.overlays.untracked",
                MetaList::Replace => "meta.replace",
                MetaList::Unset => "meta.unset",
            }
        },
        BadLayer::UnknownMeta(k)
        | BadLayer::MetaShape(k)
        | BadLayer::AboveBase(k)
        | BadLayer::AlwaysRead(k) => k,
        BadLayer::ReplaceNotHeld(_) => "meta.replace",
    })
}

/// A refusal of the layers' rules about `layer`, at the line it stands on.
pub(crate) fn about<'r>(layer: &Layer<'r, Toml>, bad: BadLayer<'r>) -> BadRead<'r> {
    match bad {
        BadLayer::TwoWords(_) | BadLayer::NamedBase(_) | BadLayer::BadWord(_) => {
            BadRead::Layer {
                file: Maybe::Isnt,
                line: Maybe::Isnt,
                bad,
            }
        },
        _ => {
            BadRead::Layer {
                file: Maybe::Is(layer.label()),
                line: meta_key(bad).map(|k| key_line(layer.doc(), k)),
                bad,
            }
        },
    }
}

/// A refusal of the host about the file it was given, said of `f`'s label.
pub(crate) fn relabel<'r>(e: BadRead<'r>, f: File<'r>) -> BadRead<'r> {
    match e {
        BadRead::Os {
            call,
            errno,
            ..
        } => {
            BadRead::Os {
                file: f.label,
                call,
                errno,
            }
        },
        BadRead::NotAFile {
            ..
        } => {
            BadRead::NotAFile {
                file: f.label,
            }
        },
        BadRead::Room {
            shelf,
            exhausted,
            ..
        } => {
            BadRead::Room {
                file: f.label,
                shelf,
                exhausted,
            }
        },
        other => other,
    }
}

impl<'r, H: Host> Reader<'r, H> {
    /// A read over every shelf of `room`, which is spent by it.
    pub(crate) fn new(room: &mut Room<'r>) -> Self {
        let slots = core::mem::take(&mut room.layers);
        let back = slots.len();
        Reader {
            text: Bump::new(core::mem::take(&mut room.text)),
            spelling: Bump::new(core::mem::take(&mut room.spelling)),
            nodes: Bump::new(core::mem::take(&mut room.nodes)),
            path: Bump::new(core::mem::take(&mut room.path)),
            slots,
            front: 0,
            back,
            found: 0,
            bdir: b"",
            base: File {
                open:  THE_BASE,
                label: THE_BASE,
            },
            name: "",
            host: PhantomData,
        }
    }

    /// `parts` joined and ended with a NUL, kept on the path shelf, `about`
    /// named where the shelf falls short.
    pub(crate) fn keep_path(
        &mut self,
        parts: &[&[u8]],
        about: &'r CStr,
    ) -> Outcome<&'r CStr, BadRead<'r>> {
        let n = paths::len(parts) + 1;
        let had = self.path.spare().len();
        if had < n || parts.iter().any(|p| p.contains(&0)) {
            return Outcome::Err(BadRead::Room {
                file:      about,
                shelf:     Shelf::Path,
                exhausted: self.path.whole(Exhausted {
                    wanted: n,
                    had,
                }),
            });
        }
        let spare = self.path.spare();
        let _ = paths::write(spare, parts);
        spare[n - 1] = 0;
        let kept: &'r [u8] = self.path.keep(n);
        match CStr::from_bytes_with_nul(kept) {
            Ok(c) => Outcome::Ok(c),
            Err(_) => Outcome::Ok(THE_BASE),
        }
    }

    /// The file labelled by `label`'s parts, its path kept on the path shelf.
    pub(crate) fn file(
        &mut self,
        label: &[&[u8]],
        about: &'r CStr,
    ) -> Outcome<File<'r>, BadRead<'r>> {
        let mut joined = [0u8; PATH];
        let Maybe::Is(n) = paths::write(&mut joined, label) else {
            return Outcome::Err(BadRead::Os {
                file:  about,
                call:  "open",
                errno: libc::ENAMETOOLONG,
            });
        };
        let label = &joined[.. n];
        let bdir = self.bdir;
        let open = match self.keep_path(&open_of(bdir, label), about) {
            Outcome::Ok(c) => c,
            Outcome::Err(e) => return Outcome::Err(e),
        };
        let all = open.to_bytes_with_nul();
        let tail = &all[all.len() - n - 1 ..];
        Outcome::Ok(File {
            open,
            label: CStr::from_bytes_with_nul(tail).unwrap_or(open),
        })
    }

    /// `f` checked for reading, as the POSIX reader checks it when the file is
    /// found: there to resolve, its path holding no newline, and a regular
    /// file.
    pub(crate) fn probe(&mut self, f: File<'r>) -> Outcome<(), BadRead<'r>> {
        let mut canonical = [0u8; PATH];
        match H::canonical(f.open, &mut canonical) {
            Outcome::Ok(c) if c.to_bytes().contains(&b'\n') => {
                return Outcome::Err(BadRead::Newline {
                    at: crate::Newline::Path(f.text()),
                });
            },
            Outcome::Ok(_) => {},
            Outcome::Err(e) => return Outcome::Err(relabel(e, f)),
        }
        match H::read(f.open, &mut []) {
            Outcome::Ok(_)
            | Outcome::Err(BadRead::Room {
                ..
            }) => Outcome::Ok(()),
            Outcome::Err(e) => Outcome::Err(relabel(e, f)),
        }
    }

    /// Whether `f` is, by its canonical path, a file a slot holds already.
    pub(crate) fn seen(&mut self, f: File<'r>) -> Outcome<bool, BadRead<'r>> {
        let (mut mine, mut theirs, mut open) = ([0u8; PATH], [0u8; PATH], [0u8; PATH]);
        let me = match H::canonical(f.open, &mut mine) {
            Outcome::Ok(c) => c.to_bytes().len(),
            Outcome::Err(e) => return Outcome::Err(relabel(e, f)),
        };
        let bdir = self.bdir;
        let (front, back) = (self.front, self.back);
        for i in (0 .. front).chain(back .. self.slots.len()) {
            let Maybe::Is(layer) = self.slots[i] else {
                continue;
            };
            let Maybe::Is(n) = paths::write(&mut open, &open_of(bdir, layer.label().as_bytes()))
            else {
                continue;
            };
            if n >= PATH {
                continue;
            }
            open[n] = 0;
            let Ok(path) = CStr::from_bytes_with_nul(&open[..= n]) else {
                continue;
            };
            if let Outcome::Ok(c) = H::canonical(path, &mut theirs)
                && c.to_bytes() == &mine[.. me]
            {
                return Outcome::Ok(true);
            }
        }
        Outcome::Ok(false)
    }

    /// The label of the found layer carrying `word`, where one does.
    pub(crate) fn holder(&self, word: &str) -> Maybe<&'r str> {
        for i in (0 .. self.front).chain(self.back .. self.slots.len()) {
            if let Maybe::Is(layer) = self.slots[i]
                && let Part::Layer(n) = layer.part()
                && n.word() == word
            {
                return Maybe::Is(layer.label());
            }
        }
        Maybe::Isnt
    }

    /// `f` read onto the text shelf and parsed into the store's shelves, each
    /// taking exactly what the document needs.
    pub(crate) fn parse(&mut self, f: File<'r>) -> Outcome<TomlDocument<'r>, BadRead<'r>> {
        let n = match H::read(f.open, self.text.spare()) {
            Outcome::Ok(n) => n,
            Outcome::Err(BadRead::Room {
                exhausted,
                ..
            }) => {
                return Outcome::Err(BadRead::Room {
                    file:      f.label,
                    shelf:     Shelf::Text,
                    exhausted: self.text.whole(exhausted),
                });
            },
            Outcome::Err(e) => return Outcome::Err(relabel(e, f)),
        };
        let text: &'r [u8] = self.text.keep(n);
        let unread = |reader: &Self, e: Unread| {
            match e {
                Unread::Short(s) => {
                    let (shelf, exhausted) = match s.shelf() {
                        StoreShelf::Index => (Shelf::Nodes, reader.nodes.whole(s.exhausted())),
                        StoreShelf::Spelling => {
                            (Shelf::Spelling, reader.spelling.whole(s.exhausted()))
                        },
                    };
                    BadRead::Room {
                        file: f.label,
                        shelf,
                        exhausted,
                    }
                },
                Unread::Refused(kind, line) => {
                    BadRead::Parser {
                        file: f.text(),
                        line,
                        kind,
                    }
                },
            }
        };
        let spelling = self.spelling.spare().len();
        let (nodes, spelled) = match Toml::measure(text, self.nodes.spare(), spelling) {
            Outcome::Ok(m) => m,
            Outcome::Err(e) => return Outcome::Err(unread(self, e)),
        };
        let nodes = self.nodes.keep(nodes);
        let spelling = self.spelling.keep(spelled);
        match Toml::read_in(text, nodes, spelling) {
            Outcome::Ok(doc) => Outcome::Ok(doc),
            Outcome::Err(e) => Outcome::Err(unread(self, e)),
        }
    }

    /// `f`, found as `part`, read and checked and taken into the next slot;
    /// `Isnt` where it was found before. A second base, a word carried twice
    /// and a `defaults` reached from anywhere but beside the base are refused.
    pub(crate) fn found(
        &mut self,
        f: File<'r>,
        part: Part<'r>,
        beside: bool,
    ) -> Outcome<Maybe<usize>, BadRead<'r>> {
        if let Outcome::Err(e) = self.probe(f) {
            return Outcome::Err(e);
        }
        match self.seen(f) {
            Outcome::Ok(true) => return Outcome::Ok(Maybe::Isnt),
            Outcome::Ok(false) => {},
            Outcome::Err(e) => return Outcome::Err(e),
        }
        match part {
            Part::Base if self.found > 0 => {
                return Outcome::Err(BadRead::TwoBases {
                    one:   self.base.text(),
                    other: f.text(),
                });
            },
            Part::Base => {},
            Part::Layer(n) => {
                if let Maybe::Is(one) = self.holder(n.word()) {
                    return Outcome::Err(BadRead::OneWord {
                        one,
                        other: f.text(),
                        word: n.word(),
                    });
                }
                if n.is_defaults() && !beside {
                    return Outcome::Err(BadRead::DefaultsAway {
                        file: f.text(),
                    });
                }
            },
        }
        self.found += 1;
        if self.front >= self.back {
            return Outcome::Err(BadRead::Room {
                file:      f.label,
                shelf:     Shelf::Layer,
                exhausted: Exhausted {
                    wanted: self.found,
                    had:    self.slots.len(),
                },
            });
        }
        let doc = match self.parse(f) {
            Outcome::Ok(d) => d,
            Outcome::Err(e) => return Outcome::Err(e),
        };
        let layer = Layer::new(part, f.text(), doc);
        if let Maybe::Is(bad) = layer.meta().defect(part) {
            return Outcome::Err(about(&layer, bad));
        }
        self.slots[self.front] = Maybe::Is(layer);
        self.front += 1;
        Outcome::Ok(Maybe::Is(self.front - 1))
    }

    /// The read layer at `i` moved to the back, as one whose `meta.when` does
    /// not hold: the layers after it close up.
    pub(crate) fn unread(&mut self, i: usize) {
        let layer = self.slots[i];
        self.slots.copy_within(i + 1 .. self.front, i);
        self.front -= 1;
        self.back -= 1;
        self.slots[self.back] = layer;
        if self.back != self.front {
            self.slots[self.front] = Maybe::Isnt;
        }
    }
}
