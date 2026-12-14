//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The lock: the commit a pin from a tracked layer resolved to, kept in a file
//! the repository commits beside its config file, read and written through the
//! TOML store.

use std::fmt;
use std::path::{Path, PathBuf};

use notko::{Maybe, Outcome};
use renki_config::{Commit, Literal, Store, Walk};
use renki_manifest::Toml;

use crate::manifest::Reference;
use crate::toml::{Shelved, parse};

/// The keys a lock may hold, in the order it is written.
const KEYS: [&str; 6] = ["form", "value", "url", "commit", "tag", "version"];

/// What a lock holds: the pin it was resolved from, and what it resolved to.
///
/// Read from a lock, never built field by field outside this crate, so it is
/// closed for the reason [`Reference`] is.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Locked {
    /// The pin's form and its text as the file wrote it.
    pub reference: Reference,
    /// Where the engine's source is.
    pub url:       String,
    /// The rev as written for a rev pin, a full commit for every other form.
    pub commit:    String,
    /// The tag of a tag, a version or a range pin.
    pub tag:       Option<String>,
    /// The version of a version or a range pin.
    pub version:   Option<String>,
}

/// Why a lock does not read, one line each, written after the lock's path.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BadLock {
    /// A key the lock does not know.
    Unknown(String),
    /// A key the lock's form needs and it has not.
    Missing(&'static str),
    /// A form it does not know, as written.
    Form(String),
    /// A key its form has not, and the form.
    Field(&'static str, &'static str),
    /// A commit the form's grammar refuses: the form and the refusal's line.
    Commit(&'static str, String),
    /// A rev pin's commit that is not the rev as written: the commit and the rev.
    Rev(String, String),
    /// A text that is no TOML, as the store's refusal says it, with its line.
    Document(String),
}

impl fmt::Display for BadLock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BadLock::Document(refusal) => f.write_str(refusal),
            BadLock::Unknown(key) => {
                write!(
                    f,
                    "the lock holds {key}, which is none of form, value, url, commit, tag and version"
                )
            },
            BadLock::Missing(key) => write!(f, "the lock has no {key}"),
            BadLock::Form(text) => {
                write!(
                    f,
                    "the lock's form is {text}, which is none of version, range, rev, tag and branch"
                )
            },
            BadLock::Field(key, form) => {
                write!(f, "the lock holds {key}, which a {form} pin has not")
            },
            BadLock::Commit(form, line) => write!(f, "the lock's commit for a {form} pin: {line}"),
            BadLock::Rev(text, value) => {
                write!(
                    f,
                    "the lock's commit is {text}, and a rev pin's lock holds the rev as written, {value}"
                )
            },
        }
    }
}

/// The keys a lock of `form` holds beyond `form`, `value`, `url` and `commit`.
const fn extra_keys(form: &str) -> &'static [&'static str] {
    match form.as_bytes() {
        b"tag" => &["tag"],
        b"version" | b"range" => &["tag", "version"],
        _ => &[],
    }
}

impl Locked {
    /// The lock of `reference` on `url`, resolved to `commit` by `tag` and `version`.
    pub(crate) fn new(
        reference: Reference,
        url: &str,
        commit: &str,
        tag: Option<String>,
        version: Option<String>,
    ) -> Locked {
        Locked {
            reference,
            url: url.to_string(),
            commit: commit.to_string(),
            tag,
            version,
        }
    }

    /// The lock `text` holds, or the line of why it does not read.
    ///
    /// # Errors
    ///
    /// Text that is not TOML, as [`BadLock::Document`] holding the store's
    /// refusal; otherwise the first [`BadLock`] it meets.
    pub fn parse(text: &str) -> Result<Locked, BadLock> {
        let mut shelves = Shelved::for_text(text);
        let doc = parse("the lock", text, &mut shelves).map_err(BadLock::Document)?;
        let mut held: Vec<(&'static str, String)> = Vec::new();
        let mut keys = Toml::keys(&doc);
        while let Maybe::Is(key) = keys.step() {
            let Some(known) = KEYS.iter().find(|k| **k == key) else {
                return Err(BadLock::Unknown(key.to_string()));
            };
            if let Maybe::Is(Literal::Str(s)) = Toml::get(&doc, key) {
                held.push((known, s.to_owned()));
            }
        }
        Self::from_held(&held)
    }

    /// The lock of the keys held, each with its text; a key holding no text is
    /// not held.
    fn from_held(held: &[(&'static str, String)]) -> Result<Locked, BadLock> {
        let get = |key: &'static str| held.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone());
        let need = |key: &'static str| get(key).ok_or(BadLock::Missing(key));
        let form = need("form")?;
        let value = need("value")?;
        let reference = match form.as_str() {
            "version" => Reference::Version(value.clone()),
            "range" => Reference::Range(value.clone()),
            "rev" => Reference::Rev(value.clone()),
            "tag" => Reference::Tag(value.clone()),
            "branch" => Reference::Branch(value.clone()),
            _ => return Err(BadLock::Form(form)),
        };
        let form = reference.form();
        let url = need("url")?;
        let commit = need("commit")?;
        let extra = extra_keys(form);
        for key in extra {
            need(key)?;
        }
        if let Some((key, _)) = held
            .iter()
            .find(|(k, _)| !["form", "value", "url", "commit"].contains(k) && !extra.contains(k))
        {
            return Err(BadLock::Field(key, form));
        }
        if form == "rev" {
            if commit != value {
                return Err(BadLock::Rev(commit, value));
            }
        } else if let Outcome::Err(bad) = Commit::parse(&commit) {
            return Err(BadLock::Commit(form, bad.to_string()));
        }
        Ok(Locked {
            reference,
            url,
            commit,
            tag: get("tag"),
            version: get("version"),
        })
    }

    /// The lock read from `path`: `None` where there is no file, the line of
    /// why where it does not read.
    pub(crate) fn read(path: &Path) -> Result<Option<Locked>, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => {
                Locked::parse(&text)
                    .map(Some)
                    .map_err(|bad| bad.to_string())
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    /// The lock as the text [`Locked::parse`] reads back, opening with one
    /// comment line naming the tool `short` and its `pin update`.
    pub(crate) fn render(&self, short: &str) -> String {
        let mut out = format!("# written by {short}; `{short} pin update` moves it\n");
        let row = crate::registry::Row::new(&mut out)
            .text("form", self.reference.form())
            .text("value", self.reference.value())
            .text("url", &self.url)
            .text("commit", &self.commit);
        let row = match &self.tag {
            Some(t) => row.text("tag", t),
            None => row,
        };
        if let Some(v) = &self.version {
            row.text("version", v);
        }
        out
    }

    /// Write the lock to `path`: to a scratch file beside it, renamed over it,
    /// so two runs never leave half of one.
    pub(crate) fn write(&self, path: &Path, short: &str) -> Result<(), String> {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let scratch = path.with_file_name(format!(".{name}.{}", std::process::id()));
        std::fs::write(&scratch, self.render(short)).map_err(|e| e.to_string())?;
        std::fs::rename(&scratch, path).map_err(|e| {
            let _ = std::fs::remove_file(&scratch);
            e.to_string()
        })
    }

    /// Whether this is the lock of `reference` on `url`: its form, value and url
    /// are the pin's.
    pub(crate) fn is_of(&self, reference: &Reference, url: &str) -> bool {
        self.reference == *reference && self.url == url
    }
}

/// The lock beside the config file `config`: its name with the last extension
/// replaced by `lock`, or `.lock` added where it has none.
pub(crate) fn lock_path(config: &Path) -> PathBuf {
    config.with_extension("lock")
}

#[cfg(test)]
#[path = "lock_tests.rs"]
mod tests;
