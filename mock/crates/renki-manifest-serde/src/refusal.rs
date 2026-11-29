//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The refusals: a manifest the reader refused or the type refused, each one
//! line, and the private error serde builds on the way to one.

use core::fmt::{self, Write};

use renki_manifest::BadRead;

/// How many bytes of serde's words a refusal keeps: at most 255, as `Said`
/// counts them in a byte, and few enough that a refusal stays under 128 bytes.
pub const SAID: usize = 64;

const _: () = assert!(
    SAID <= u8::MAX as usize,
    "`Said` counts its bytes in a `u8`"
);

/// What a refusal ends in where serde's words were cut.
const CUT: [u8; 3] = *b"...";

/// Serde's words, kept whole where they fit in `SAID` bytes and cut at a
/// character boundary, ending in `...`, where they do not.
#[derive(Clone, Copy)]
pub(crate) struct Said {
    bytes: [u8; SAID],
    len:   u8,
    /// Where the words would be cut, the end of the last character that
    /// leaves room for the cut's mark.
    mark:  u8,
    cut:   bool,
}

impl Said {
    pub(crate) const fn new() -> Self {
        Said {
            bytes: [0; SAID],
            len:   0,
            mark:  0,
            cut:   false,
        }
    }

    pub(crate) fn as_str(&self) -> &str {
        core::str::from_utf8(&self.bytes[.. usize::from(self.len)]).unwrap_or_default()
    }
}

impl fmt::Write for Said {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        // Counted in `usize` here and kept in a byte, which `SAID` fits by the
        // assertion beside it, so neither narrowing below can lose a bit.
        let mut len = usize::from(self.len);
        for c in s.chars() {
            if self.cut {
                break;
            }
            let n = c.len_utf8();
            if len + n > SAID {
                len = usize::from(self.mark);
                self.bytes[len .. len + CUT.len()].copy_from_slice(&CUT);
                len += CUT.len();
                self.cut = true;
                break;
            }
            c.encode_utf8(&mut self.bytes[len .. len + n]);
            len += n;
            if len + CUT.len() <= SAID {
                self.mark = len as u8;
            }
        }
        self.len = len as u8;
        Ok(())
    }
}

impl fmt::Debug for Said {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

/// Where a refusal stands: the file, the line, the key and, inside a list,
/// the element.
#[derive(Debug, Clone, Copy)]
pub(crate) struct At<'r> {
    pub(crate) file:    &'r str,
    pub(crate) line:    Option<u32>,
    pub(crate) key:     Option<&'r str>,
    pub(crate) element: Option<u32>,
}

/// A line or an element's place as `At` holds it, in 32 bits so a refusal
/// stays under 128 bytes. No room holds four billion lines; past that it
/// saturates.
pub(crate) const fn place(n: usize) -> u32 {
    if n > u32::MAX as usize { u32::MAX } else { n as u32 }
}

/// A manifest the type refused: where, and what serde said.
#[derive(Debug, Clone, Copy)]
pub struct BadSchema<'r> {
    at:   At<'r>,
    said: Said,
}

impl<'r> BadSchema<'r> {
    pub(crate) const fn new(at: At<'r>, said: Said) -> Self {
        BadSchema {
            at,
            said,
        }
    }

    /// The file that wrote what was refused, as the reader names it.
    pub const fn file(&self) -> &'r str {
        self.at.file
    }

    /// The line its key stands on, from 1; `None` for a refusal of the root.
    pub const fn line(&self) -> Option<usize> {
        match self.at.line {
            Some(n) => Some(n as usize),
            None => None,
        }
    }

    /// The dotted key the merge answered; `None` for a refusal of the root.
    pub const fn key(&self) -> Option<&'r str> {
        self.at.key
    }

    /// The element's place in the appended list, where the refusal is inside
    /// one.
    pub const fn element(&self) -> Option<usize> {
        match self.at.element {
            Some(n) => Some(n as usize),
            None => None,
        }
    }

    /// What serde said, the type's own words.
    pub fn said(&self) -> &str {
        self.said.as_str()
    }
}

impl fmt::Display for BadSchema<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.at.file)?;
        if let Some(line) = self.at.line {
            write!(f, ":{line}")?;
        }
        f.write_str(": ")?;
        if let Some(key) = self.at.key {
            f.write_str(key)?;
            if let Some(n) = self.at.element {
                write!(f, "[{n}]")?;
            }
            f.write_str(": ")?;
        }
        f.write_str(self.said.as_str())
    }
}

/// A manifest that could not be read into the type: refused by the reader,
/// or by the type.
#[derive(Debug, Clone, Copy)]
pub enum BadManifest<'r> {
    /// The reader refused the manifest.
    Read(BadRead<'r>),
    /// The type refused what the manifest holds.
    Schema(BadSchema<'r>),
}

impl fmt::Display for BadManifest<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BadManifest::Read(e) => fmt::Display::fmt(e, f),
            BadManifest::Schema(e) => fmt::Display::fmt(e, f),
        }
    }
}

/// The error serde builds: its words, and where it stands once a walk that
/// knows has said so.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Raised<'r> {
    pub(crate) said: Said,
    pub(crate) at:   Option<At<'r>>,
}

impl<'r> Raised<'r> {
    /// The same error standing at `at`, unless it already stands somewhere
    /// nearer.
    pub(crate) fn at(self, at: At<'r>) -> Self {
        match self.at {
            Some(_) => self,
            None => {
                Raised {
                    said: self.said,
                    at:   Some(at),
                }
            },
        }
    }
}

impl fmt::Display for Raised<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.said.as_str())
    }
}

impl serde::de::StdError for Raised<'_> {}

impl serde::de::Error for Raised<'_> {
    fn custom<T: fmt::Display>(msg: T) -> Self {
        let mut said = Said::new();
        let _ = write!(said, "{msg}");
        Raised {
            said,
            at: None,
        }
    }
}
