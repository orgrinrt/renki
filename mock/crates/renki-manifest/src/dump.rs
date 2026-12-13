//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The dump: the merged view as one line a leaf, `<dotted path> = <value>`,
//! in byte order of the path, the text both readers answer in.

use core::fmt::{self, Write};

use notko::{Maybe, Outcome};
use renki_config::{Layer, ListRun, Store, Value, Walk, dotted, stacked};
use tomlfuse_parse::{Entry, Holds, Offset, Scalar};

use crate::entry::child_named;
use crate::reader::PATH;
use crate::toml::write_chars;
use crate::{Manifest, Toml};

/// What a key of a layer stands for in the dump.
enum Leaf<'r> {
    /// A value the merge leaves to one layer's entry.
    One(Entry<'r, 'r>),
    /// A list of values appended across the layers holding it.
    List(ListRun<'r, Toml>),
    /// A list that holds nothing in any layer.
    Empty,
    /// A key inside an element of an array of tables, whose index is the
    /// element's place in the appended array: where its layer's elements
    /// start, and its own entry.
    Element(usize, Entry<'r, 'r>),
}

/// A path written into a buffer of the dump's own, to be compared with the
/// others.
struct Path {
    bytes: [u8; PATH],
    len:   usize,
    full:  bool,
}

impl Path {
    const fn new() -> Self {
        Path {
            bytes: [0; PATH],
            len:   0,
            full:  false,
        }
    }

    fn as_bytes(&self) -> &[u8] {
        &self.bytes[.. self.len]
    }
}

impl fmt::Write for Path {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        match self.bytes.get_mut(self.len .. self.len + s.len()) {
            Some(to) => {
                to.copy_from_slice(s.as_bytes());
                self.len += s.len();
                Ok(())
            },
            None => {
                self.full = true;
                Err(fmt::Error)
            },
        }
    }
}

/// How many elements a list a layer holds has.
fn count(list: crate::TomlList<'_>) -> usize {
    let mut items = list.entry().children();
    let mut n = 0;
    while items.step().is() {
        n += 1;
    }
    n
}

/// Whether every item of a list is a table.
fn only_tables(list: crate::TomlList<'_>) -> bool {
    let mut items = list.entry().children();
    while let Maybe::Is(e) = items.step() {
        if !matches!(e.parsed().holds(), Holds::Table | Holds::InlineTable) {
            return false;
        }
    }
    true
}

impl<'r> Manifest<'r> {
    /// The merged view written as the dump, into `into`: one line a leaf,
    /// `<dotted path> = <value>`, an array of tables indexed as `name[0]`,
    /// the value in one canonical TOML form, the lines in byte order of the
    /// path. Where the untracked check did not run, the dump opens with the
    /// line `# the untracked check was not run`.
    pub fn dump(&self, into: &mut impl fmt::Write) -> fmt::Result {
        if !self.untracked_checked() {
            into.write_str("# the untracked check was not run\n")?;
        }
        let mut last = Path::new();
        let mut started = false;
        loop {
            let mut best = Path::new();
            let mut chosen: Maybe<(&Layer<'r, Toml>, &'r str)> = Maybe::Isnt;
            for slot in self.stack() {
                let Maybe::Is(layer) = slot else {
                    continue;
                };
                let mut keys = Toml::keys(layer.doc());
                while let Maybe::Is(key) = keys.step() {
                    if dotted::under(key, "meta").is() {
                        continue;
                    }
                    let Maybe::Is(leaf) = self.leaf(layer, key) else {
                        continue;
                    };
                    let mut path = Path::new();
                    if Self::path(layer, key, &leaf, &mut path).is_err() {
                        continue;
                    }
                    let p = path.as_bytes();
                    if (started && p <= last.as_bytes()) || (chosen.is() && p >= best.as_bytes()) {
                        continue;
                    }
                    best = path;
                    chosen = Maybe::Is((layer, key));
                }
            }
            let Maybe::Is((layer, key)) = chosen else {
                return Ok(());
            };
            let Maybe::Is(leaf) = self.leaf(layer, key) else {
                return Ok(());
            };
            into.write_str(core::str::from_utf8(best.as_bytes()).unwrap_or_default())?;
            into.write_str(" = ")?;
            match leaf {
                Leaf::One(e) | Leaf::Element(_, e) => value(e, into)?,
                Leaf::Empty => into.write_str("[]")?,
                Leaf::List(run) => {
                    into.write_char('[')?;
                    let mut first = true;
                    for list in run {
                        let mut items = list.entry().children();
                        while let Maybe::Is(item) = items.step() {
                            if !first {
                                into.write_str(", ")?;
                            }
                            first = false;
                            value(item.parsed(), into)?;
                        }
                    }
                    into.write_char(']')?;
                },
            }
            into.write_char('\n')?;
            last = best;
            started = true;
        }
    }

    /// What `key` of `layer` stands for in the dump, or `Isnt` where it
    /// gives no line of its own.
    fn leaf(&self, layer: &Layer<'r, Toml>, key: &'r str) -> Maybe<Leaf<'r>> {
        let stack = self.view();
        // the key's first index into an array, where it has one
        let mut at = Toml::document(layer.doc()).root();
        let mut end = 0;
        let mut segments = Segments(key);
        while let Maybe::Is(seg) = segments.step() {
            if matches!(at.holds(), Holds::ArrayOfTables | Holds::Array)
                && let Ok(i) = seg.parse::<usize>()
                && end > 0
            {
                let array = &key[.. end - 1];
                let Outcome::Ok(Maybe::Is((_, Value::Run(run)))) = stacked(&stack, array) else {
                    return Maybe::Isnt;
                };
                let Maybe::Is(renki_config::Literal::List(mine)) = Toml::get(layer.doc(), array)
                else {
                    return Maybe::Isnt;
                };
                let mut offset = 0;
                for list in run {
                    if list == mine {
                        let _ = i;
                        return match Toml::entry(layer.doc(), key) {
                            Maybe::Is(e) => Maybe::Is(Leaf::Element(offset, e.parsed())),
                            Maybe::Isnt => Maybe::Isnt,
                        };
                    }
                    offset += count(list);
                }
                return Maybe::Isnt;
            }
            let next = if matches!(at.holds(), Holds::ArrayOfTables | Holds::Array) {
                match seg.parse::<usize>().ok().and_then(|i| at.children().nth(i)) {
                    Some(e) => Maybe::Is(e),
                    None => Maybe::Isnt,
                }
            } else {
                child_named(at, seg)
            };
            match next {
                Maybe::Is(e) => at = e,
                Maybe::Isnt => return Maybe::Isnt,
            }
            end += seg.len() + 1;
        }
        match stacked(&stack, key) {
            Outcome::Ok(Maybe::Is((winner, Value::Stored(_)))) => {
                match Toml::entry(winner.doc(), key) {
                    Maybe::Is(e) => Maybe::Is(Leaf::One(e.parsed())),
                    Maybe::Isnt => Maybe::Isnt,
                }
            },
            Outcome::Ok(Maybe::Is((_, Value::Run(run)))) => {
                let total: usize = run.map(count).sum();
                if total == 0 {
                    Maybe::Is(Leaf::Empty)
                } else if run.into_iter().all(only_tables) {
                    Maybe::Isnt
                } else {
                    Maybe::Is(Leaf::List(run))
                }
            },
            _ => Maybe::Isnt,
        }
    }

    /// The dump's path of `key` of `layer`: its tables dotted, each index into
    /// an array bracketed, the first one of an element moved by where its
    /// layer's elements start.
    fn path(layer: &Layer<'r, Toml>, key: &str, leaf: &Leaf<'r>, into: &mut Path) -> fmt::Result {
        let mut offset = match leaf {
            Leaf::Element(offset, _) => Maybe::Is(*offset),
            _ => Maybe::Isnt,
        };
        let mut at = Toml::document(layer.doc()).root();
        let mut segments = Segments(key);
        let mut n = 0;
        while let Maybe::Is(seg) = segments.step() {
            n += 1;
            let indexed = matches!(at.holds(), Holds::ArrayOfTables | Holds::Array);
            match (indexed, seg.parse::<usize>()) {
                (true, Ok(i)) => {
                    let moved = match offset {
                        Maybe::Is(o) => {
                            offset = Maybe::Isnt;
                            i + o
                        },
                        Maybe::Isnt => i,
                    };
                    write!(into, "[{moved}]")?;
                    at = at.children().nth(i).ok_or(fmt::Error)?;
                },
                _ => {
                    if n > 1 {
                        into.write_char('.')?;
                    }
                    into.write_str(seg)?;
                    at = match child_named(at, seg) {
                        Maybe::Is(e) => e,
                        Maybe::Isnt => return Err(fmt::Error),
                    };
                },
            }
        }
        Ok(())
    }
}

/// The segments of a key as the store spells it, a quoted one whole, walked by
/// `renki_config::dotted`.
struct Segments<'k>(&'k str);

impl<'k> Segments<'k> {
    /// The next segment as the store spells it, `Isnt` once the key is spent.
    fn step(&mut self) -> Maybe<&'k str> {
        let rest = self.0;
        if rest.is_empty() {
            return Maybe::Isnt;
        }
        let (segment, after) = dotted::split(rest);
        self.0 = if segment.len() == rest.len() { "" } else { after };
        Maybe::Is(segment)
    }
}

/// `e`'s value in the dump's one canonical TOML form.
fn value(e: Entry<'_, '_>, into: &mut impl fmt::Write) -> fmt::Result {
    match e.holds() {
        Holds::Array => {
            into.write_char('[')?;
            for (n, item) in e.children().enumerate() {
                if n > 0 {
                    into.write_str(", ")?;
                }
                value(item, into)?;
            }
            into.write_char(']')
        },
        Holds::InlineTable | Holds::Table => {
            into.write_char('{')?;
            for (n, item) in e.children().enumerate() {
                into.write_str(if n > 0 { ", " } else { " " })?;
                if let Some(k) = item.key() {
                    for c in k.name().chars() {
                        into.write_char(c)?;
                    }
                }
                into.write_str(" = ")?;
                value(item, into)?;
            }
            into.write_str(" }")
        },
        Holds::ArrayOfTables => into.write_str("[]"),
        Holds::Scalar => {
            match e.scalar() {
                Some(Scalar::String(s)) => write_chars(s.chars(), into),
                Some(Scalar::Integer(i)) => write!(into, "{i}"),
                Some(Scalar::Boolean(b)) => into.write_str(if b { "true" } else { "false" }),
                Some(Scalar::Float(f)) => float(f, into),
                Some(Scalar::Datetime(d)) => datetime(&d, e.value_text().unwrap_or_default(), into),
                None => Ok(()),
            }
        },
    }
}

/// A float in the shortest form that reads back to it, `.0` where that form
/// has no point or exponent, and `inf`, `-inf` or `nan` as TOML spells them.
fn float(f: f64, into: &mut impl fmt::Write) -> fmt::Result {
    if f.is_nan() {
        return into.write_str("nan");
    }
    if f.is_infinite() {
        return into.write_str(if f < 0.0 { "-inf" } else { "inf" });
    }
    write!(into, "{f:?}")
}

/// A date, a time or a date-time in its RFC 3339 text, `T` between date and
/// time, the fraction of a second as `text` wrote it.
fn datetime(d: &tomlfuse_parse::Datetime, text: &str, into: &mut impl fmt::Write) -> fmt::Result {
    if let Some(date) = d.date {
        write!(into, "{:04}-{:02}-{:02}", date.year, date.month, date.day)?;
    }
    if let Some(time) = d.time {
        if d.date.is_some() {
            into.write_char('T')?;
        }
        write!(
            into,
            "{:02}:{:02}:{:02}",
            time.hour, time.minute, time.second
        )?;
        let clock = text;
        if let Some(dot) = clock.find('.') {
            let digits = clock[dot + 1 ..]
                .find(|c: char| !c.is_ascii_digit())
                .map_or(&clock[dot ..], |end| &clock[dot ..= dot + end]);
            into.write_str(digits)?;
        }
    }
    match d.offset {
        Some(Offset::Utc) => into.write_char('Z'),
        Some(Offset::Minutes(m)) => {
            let sign = if m < 0 { '-' } else { '+' };
            let m = m.unsigned_abs();
            write!(into, "{sign}{:02}:{:02}", m / 60, m % 60)
        },
        None => Ok(()),
    }
}
