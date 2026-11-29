//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! Why a read is refused, one line each, as the design's table writes it.

use core::ffi::{CStr, c_int};
use core::fmt::{self, Write};

use notko::Maybe;
use notko::lend::Exhausted;
use renki_config::{BadLayer, BadMerge, BadPredicate};
use tomlfuse_parse::ErrorKind;

use crate::Shelf;

/// Why a read is refused.
///
/// Every refusal names the file it is about, as the reader names it: the base
/// by its name, and every other file joined to the base's directory as the
/// include that reached it wrote it. A refusal about a key names the line the
/// key stands on, from 1. Its `Display` is the line the design's table of
/// refusals gives it, the same bytes the POSIX reader writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadRead<'p> {
    /// A shelf of the room falls short for `file`: which shelf, and what it
    /// gave, how much it held and how much the read wanted at the least.
    Room {
        /// The file the read was at.
        file:      &'p CStr,
        /// The shelf that fell short.
        shelf:     Shelf,
        /// What it held, and what the read wanted.
        exhausted: Exhausted,
    },
    /// The C library refused `call` on `file` with `errno`. Both are kept for
    /// a caller that asks, and the `Display` writes neither, as the POSIX
    /// reader cannot know them.
    Os {
        /// The file.
        file:  &'p CStr,
        /// The C function that refused.
        call:  &'static str,
        /// What it set `errno` to.
        errno: c_int,
    },
    /// `file` is no regular file: a directory, a FIFO, a device or a socket
    /// named where a file was to be read.
    NotAFile {
        /// What was named.
        file: &'p CStr,
    },
    /// A shell could not be started in `dir`, or not waited on: `call` is
    /// `posix_spawn` or `waitpid`, and `errno` what it answered.
    Shell {
        /// The directory the shell was to run in.
        dir:   &'p CStr,
        /// The C function that refused.
        call:  &'static str,
        /// What it answered.
        errno: c_int,
    },
    /// A rule of the layers refused, at a line of `file` where it is about a
    /// key, at `file` where it is about the file, and where the refusal names
    /// the file itself, at neither.
    Layer {
        /// The file, where the line names it.
        file: Maybe<&'p str>,
        /// The line of the key, where it is about one.
        line: Maybe<usize>,
        /// What the rule refused.
        bad:  BadLayer<'p>,
    },
    /// Two layers do not merge, at the higher one's key or its `meta.unset`.
    Merge {
        /// The file of the layer the refusal stands at.
        file: &'p str,
        /// The line of its key.
        line: usize,
        /// What does not merge.
        bad:  BadMerge<'p>,
    },
    /// A predicate does not answer, at its definition or the `meta.when`
    /// that asked for it.
    Predicate {
        /// The file.
        file: &'p str,
        /// The line.
        line: usize,
        /// Why it does not answer.
        bad:  BadPredicate<'p>,
    },
    /// The parser refused the file at a line, in its own words.
    Parser {
        /// The file.
        file: &'p str,
        /// The line holding the byte it stopped at.
        line: usize,
        /// What it said.
        kind: ErrorKind,
    },
    /// The base is named no `name.ext`.
    NotNameExt {
        /// The base.
        file: &'p str,
    },
    /// The base's directory cannot be listed.
    Unlisted {
        /// The base.
        file: &'p str,
    },
    /// An entry of `meta.overlays.include` ending in `/` names what is no
    /// directory.
    NoDirectory {
        /// The file naming it.
        file:  &'p str,
        /// The line of `meta.overlays.include`.
        line:  usize,
        /// The entry as written.
        entry: &'p str,
    },
    /// An entry of `meta.overlays.include` names a directory that cannot be
    /// listed.
    CannotList {
        /// The file naming it.
        file:  &'p str,
        /// The line of `meta.overlays.include`.
        line:  usize,
        /// The entry as written.
        entry: &'p str,
    },
    /// A glob of `meta.overlays.include` matches a file that is no layer of
    /// the manifest.
    NoLayer {
        /// The file naming the glob.
        file:    &'p str,
        /// The line of `meta.overlays.include`.
        line:    usize,
        /// The file it matched.
        matched: &'p str,
        /// The base.
        base:    &'p str,
    },
    /// Two files are each the base; the two in byte order.
    TwoBases {
        /// The first.
        one:   &'p str,
        /// The second.
        other: &'p str,
    },
    /// Two files carry one layer word; the two in byte order.
    OneWord {
        /// The first.
        one:   &'p str,
        /// The second.
        other: &'p str,
        /// The word.
        word:  &'p str,
    },
    /// A `defaults` layer reached through an include.
    DefaultsAway {
        /// The file.
        file: &'p str,
    },
    /// A layer that must not be tracked by git is.
    Tracked {
        /// The file.
        file: &'p str,
        /// Its word.
        word: &'p str,
    },
    /// A path that holds a newline, which no line can name.
    Newline {
        /// Where it was met.
        at: Newline<'p>,
    },
    /// A shell predicate in a build that runs no process.
    NoShell {
        /// The file defining it.
        file: &'p str,
        /// The line of its definition.
        line: usize,
        /// Its name.
        name: &'p str,
    },
}

/// Where a path holding a newline was met.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Newline<'p> {
    /// The base's own path, named by its name where that holds none.
    Base(Maybe<&'p str>),
    /// The path of `file`, once its links are followed.
    Path(&'p str),
    /// A name of the base's directory of the shape of a layer.
    Name(&'p str),
    /// An entry of `meta.overlays.include` of `file`, at `line`.
    Entry(&'p str, usize),
    /// A name a glob of `meta.overlays.include` of `file` matched, at `line`.
    Matched(&'p str, usize),
}

/// `file` as a refusal names it: its bytes, each that is no UTF-8 as U+FFFD.
fn named(file: &CStr, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    for chunk in file.to_bytes().utf8_chunks() {
        f.write_str(chunk.valid())?;
        if !chunk.invalid().is_empty() {
            f.write_char(char::REPLACEMENT_CHARACTER)?;
        }
    }
    Ok(())
}

/// `<file>:<line>: `.
fn at(file: &str, line: usize, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(file)?;
    write!(f, ":{line}: ")
}

/// Two files in byte order, `<a> and <b>`.
fn two(one: &str, other: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let (a, b) = if one.as_bytes() <= other.as_bytes() { (one, other) } else { (other, one) };
    f.write_str(a)?;
    f.write_str(" and ")?;
    f.write_str(b)
}

impl fmt::Display for BadRead<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            BadRead::Room {
                file,
                shelf,
                exhausted,
            } => {
                named(file, f)?;
                write!(
                    f,
                    ": the room's {shelf} shelf holds {}, and the read wants at least {}",
                    exhausted.had, exhausted.wanted
                )
            },
            BadRead::Os {
                file,
                ..
            } => {
                named(file, f)?;
                f.write_str(" cannot be read")
            },
            BadRead::NotAFile {
                file,
            } => {
                named(file, f)?;
                f.write_str(" is not a regular file")
            },
            BadRead::Shell {
                dir,
                ..
            } => {
                named(dir, f)?;
                f.write_str(": no shell could be run there")
            },
            BadRead::Layer {
                file,
                line,
                bad,
            } => {
                match (file, line) {
                    (Maybe::Is(file), Maybe::Is(line)) => at(file, line, f)?,
                    (Maybe::Is(file), Maybe::Isnt) => {
                        f.write_str(file)?;
                        f.write_str(": ")?;
                    },
                    _ => {},
                }
                write!(f, "{bad}")
            },
            BadRead::Merge {
                file,
                line,
                bad,
            } => {
                at(file, line, f)?;
                write!(f, "{bad}")
            },
            BadRead::Predicate {
                file,
                line,
                bad,
            } => {
                at(file, line, f)?;
                write!(f, "{bad}")
            },
            BadRead::Parser {
                file,
                line,
                kind,
            } => {
                at(file, line, f)?;
                write!(f, "{kind}")
            },
            BadRead::NotNameExt {
                file,
            } => {
                f.write_str(file)?;
                f.write_str(": a manifest is name.ext")
            },
            BadRead::Unlisted {
                file,
            } => {
                f.write_str(file)?;
                f.write_str(": its directory cannot be listed")
            },
            BadRead::NoDirectory {
                file,
                line,
                entry,
            } => {
                at(file, line, f)?;
                write!(
                    f,
                    "meta.overlays.include names {entry}, which is no directory"
                )
            },
            BadRead::CannotList {
                file,
                line,
                entry,
            } => {
                at(file, line, f)?;
                write!(
                    f,
                    "meta.overlays.include names {entry}, which cannot be listed"
                )
            },
            BadRead::NoLayer {
                file,
                line,
                matched,
                base,
            } => {
                at(file, line, f)?;
                f.write_str("meta.overlays.include matches ")?;
                f.write_str(matched)?;
                f.write_str(", which is no layer of ")?;
                f.write_str(base)
            },
            BadRead::TwoBases {
                one,
                other,
            } => {
                two(one, other, f)?;
                f.write_str(" are both the base")
            },
            BadRead::OneWord {
                one,
                other,
                word,
            } => {
                two(one, other, f)?;
                write!(f, " carry the same layer word {word}")
            },
            BadRead::DefaultsAway {
                file,
            } => {
                f.write_str(file)?;
                f.write_str(": the defaults layer is read from beside the base only")
            },
            BadRead::Tracked {
                file,
                word,
            } => {
                f.write_str(file)?;
                write!(
                    f,
                    ": the layer {word} is tracked by git and must not be; git rm --cached "
                )?;
                f.write_str(file)
            },
            BadRead::Newline {
                at: Newline::Base(Maybe::Is(file)),
            }
            | BadRead::Newline {
                at: Newline::Path(file),
            } => {
                f.write_str(file)?;
                write!(f, ": its path holds a newline, which no line can name")
            },
            BadRead::Newline {
                at: Newline::Base(Maybe::Isnt),
            } => {
                write!(
                    f,
                    "the base: its path holds a newline, which no line can name"
                )
            },
            BadRead::Newline {
                at: Newline::Name(file),
            } => {
                f.write_str(file)?;
                write!(
                    f,
                    ": its directory holds a layer whose name holds a newline, which no line can name"
                )
            },
            BadRead::Newline {
                at: Newline::Entry(file, line),
            } => {
                at(file, line, f)?;
                write!(
                    f,
                    "meta.overlays.include names a path holding a newline, which no line can name"
                )
            },
            BadRead::Newline {
                at: Newline::Matched(file, line),
            } => {
                at(file, line, f)?;
                write!(
                    f,
                    "meta.overlays.include matches a path holding a newline, which no line can name"
                )
            },
            BadRead::NoShell {
                file,
                line,
                name,
            } => {
                at(file, line, f)?;
                write!(
                    f,
                    "the predicate {name} runs a shell, which this build cannot"
                )
            },
        }
    }
}
