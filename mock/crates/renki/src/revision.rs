//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! What a pin is built at: a full commit, or a rev as the pin wrote it.

use std::fmt;

use notko::Outcome;
use renki_config::Commit;

/// What a pin is built at: a full [`Commit`], or a rev as the pin wrote it
/// where that is no full commit.
///
/// Made from a `Commit`, or by the launcher from a rev pin's own text, so a
/// reader of one never asks whether its text is a commit: [`Revision::commit`]
/// says so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Revision {
    kind: Kind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Kind {
    /// A full commit.
    Full(Commit),
    /// A rev pin's text that is no full commit.
    AsWritten(String),
}

impl Revision {
    /// The revision a rev pin of `rev` is built at: the commit where the text
    /// is a full one, else the text as written.
    pub(crate) fn as_written(rev: &str) -> Revision {
        let kind = match Commit::parse(rev) {
            Outcome::Ok(commit) => Kind::Full(commit),
            Outcome::Err(_) => Kind::AsWritten(rev.to_string()),
        };
        Revision {
            kind,
        }
    }

    /// The full commit, where this is one.
    #[must_use]
    pub const fn commit(&self) -> Option<&Commit> {
        match &self.kind {
            Kind::Full(commit) => Some(commit),
            Kind::AsWritten(_) => None,
        }
    }

    /// The commit's digits, or the rev as the pin wrote it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match &self.kind {
            Kind::Full(commit) => commit.as_str(),
            Kind::AsWritten(rev) => rev,
        }
    }
}

impl From<Commit> for Revision {
    fn from(commit: Commit) -> Revision {
        Revision {
            kind: Kind::Full(commit),
        }
    }
}

impl fmt::Display for Revision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
#[path = "revision_tests.rs"]
mod tests;
