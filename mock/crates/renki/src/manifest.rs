//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! Reading a repo's config header: the engine pin, and the working directory.
//!
//! Only top-level keys count. A `<prefix>_version` nested inside some later
//! table is not a pin, and reading the document as a table rather than
//! scanning lines is what makes that true without a rule about it.
//!
//! The key names come from the tool, so this is read as a table looked up by
//! name rather than deserialised into a struct: a derive would fix the
//! spelling at compile time, which is the one thing that has to vary.

use std::path::Path;

use notko::{Maybe, Outcome};
use renki_config::{Layer, Literal, Meta, Part, Stack, Store, Value, Walk, dotted, stacked};
use renki_manifest::Toml;

use crate::toml::{Document, Shelved, parse};
use crate::tool::Tool;

/// The package a `Cargo.toml` in `dir` declares itself to be.
///
/// For a tool's [`verify_engine_dir`](crate::Hooks::verify_engine_dir) hook,
/// which has to answer whether a directory somebody pointed `--engine` at is a
/// checkout of the right engine. Every tool that shipped that hook has written
/// its own reader for this and got it wrong in the same two ways: scanning the
/// text for the name anywhere accepts a package under another name declaring a
/// `[[bin]]` under the engine's, or merely mentioning it in a comment, and a
/// scan that knows one of TOML's spellings of an assignment refuses a manifest
/// that uses another.
///
/// Reading the document as a document is what makes both go away, and this
/// crate already parses TOML for the build registry.
///
/// # Errors
///
/// When the manifest cannot be read, cannot be parsed, or declares no
/// `[package] name`. A virtual manifest is the last of those, and it is the
/// ordinary case for a workspace root, which is exactly what somebody reaches
/// for first.
pub fn package_name(dir: &Path) -> Result<String, String> {
    let path = dir.join("Cargo.toml");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let what = path.display().to_string();
    let mut shelves = Shelved::for_text(&text);
    let doc = parse(&what, &text, &mut shelves)?;
    text_at(&doc, "package.name").ok_or_else(|| format!("{what} declares no [package] name"))
}

/// Which revision of an engine a repo pins.
///
/// The four forms are not interchangeable. A version is immutable and maps to
/// both a release and a tag; a rev and a tag are immutable and git-only; a
/// branch moves, and is the only one that has to be re-resolved.
///
/// Left open, for the same reason [`Anchor`](crate::Anchor) is. A fifth form is
/// plausible, a path pin for a tool whose engine sits beside it, and a consumer
/// that only builds one of these pays nothing for the marker. One that matches
/// gains a wildcard arm now instead of a broken build later.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reference {
    /// A released version.
    Version(String),
    /// A version requirement, the highest version on the remote it matches.
    Range(String),
    /// An exact commit.
    Rev(String),
    /// A tag.
    Tag(String),
    /// A moving branch head.
    Branch(String),
}

impl Reference {
    /// The word the lock and the run's lines name this form by.
    pub(crate) const fn form(&self) -> &'static str {
        match self {
            Reference::Version(_) => "version",
            Reference::Range(_) => "range",
            Reference::Rev(_) => "rev",
            Reference::Tag(_) => "tag",
            Reference::Branch(_) => "branch",
        }
    }

    /// The pin's text as the file wrote it.
    pub(crate) fn value(&self) -> &str {
        match self {
            Reference::Version(v)
            | Reference::Range(v)
            | Reference::Rev(v)
            | Reference::Tag(v)
            | Reference::Branch(v) => v,
        }
    }

    /// The version key's text read as a `VersionPin`: a bare full version is
    /// that version, a requirement a range. Text that is neither stays a
    /// version, which its resolution refuses by the requirement's line.
    pub(crate) fn of_version_key(text: String) -> Reference {
        match renki_config::VersionPin::parse(&text) {
            Outcome::Ok(renki_config::VersionPin::Within(_)) => Reference::Range(text),
            _ => Reference::Version(text),
        }
    }
}

/// A pinned engine source: where it lives, and which revision.
///
/// Produced by parsing, never by a consumer, so it is closed for the same
/// reason [`Reference`] and [`Header`] are: a field added later would otherwise
/// be a breaking change.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    /// Where the engine's source is. The tool's
    /// [`default_url`](crate::Tool::default_url) when the config names none.
    pub url:       String,
    /// Which revision of it, in whichever of the four forms the config used.
    pub reference: Reference,
}

/// The launcher-relevant top-level keys of a config.
///
/// Open for the same reason, and it costs less here: a `Header` is what
/// [`Header::parse`] hands back, so nothing outside this crate has cause to
/// build one field by field.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Header {
    /// The declared working directory, if the tool has one and the config
    /// names it.
    pub workdir:               Option<String>,
    /// The declared engine source, if any.
    pub url:                   Option<String>,
    /// The declared revision, in whichever form the config used.
    pub pin:                   Option<Reference>,
    /// Whether the pin, or the url beside it, is held by a layer git is not to
    /// track, one of the words of `meta.overlays.untracked`: the layer that
    /// holds the key the pin was read from, or the one the url was.
    pub untracked:             bool,
    /// The file of the layer git is not to track that held the pin or its
    /// url, where one did, for the line a run says of it.
    pub(crate) untracked_file: Option<String>,
}

impl Header {
    /// Read the header out of `stack`, the layers of the repository's file
    /// merged as the manifest rules say, under `tool`'s key names: each key is
    /// the highest layer's that holds it.
    ///
    /// A config with none of the keys is an empty header. A caller that would
    /// otherwise tell the user their config names no pin asks
    /// [`syntax_error`] of the text first, because the two want different
    /// repairs and a reader told to add a key they can see is already there
    /// has been sent the wrong way.
    pub fn parse(tool: &Tool, stack: &Stack<'_, Toml>) -> Header {
        let keys = &tool.pin_keys;
        let key = |name: &'static str| held_text(stack, name);
        // Ordered most specific first, so a config carrying more than one has
        // a defined answer rather than whichever the reader happened to see.
        let pin = key(keys.rev)
            .map(|(t, u)| (Reference::Rev(t), u))
            .or_else(|| key(keys.tag).map(|(t, u)| (Reference::Tag(t), u)))
            .or_else(|| key(keys.branch).map(|(t, u)| (Reference::Branch(t), u)))
            .or_else(|| key(keys.version).map(|(t, u)| (Reference::of_version_key(t), u)));
        let url = key(keys.git);
        let untracked_file = pin
            .as_ref()
            .and_then(|(_, u)| u.clone())
            .or_else(|| url.as_ref().and_then(|(_, u)| u.clone()));
        Header {
            workdir: tool
                .workdir
                .as_ref()
                .and_then(|w| key(w.key))
                .map(|(t, _)| t),
            untracked: untracked_file.is_some(),
            untracked_file,
            url: url.map(|(t, _)| t),
            pin: pin.map(|(r, _)| r),
        }
    }

    /// The pin this header declares, falling back to the tool's default source
    /// when it names no url of its own.
    pub fn to_pin(&self, tool: &Tool) -> Option<Pin> {
        Some(Pin {
            url:       self
                .url
                .clone()
                .unwrap_or_else(|| tool.default_url.to_string()),
            reference: self.pin.clone()?,
        })
    }
}

#[cfg(test)]
#[path = "manifest_tests.rs"]
mod tests;

/// Why a config parsed to nothing, when it did.
///
/// `None` when the text is TOML, whatever it holds. Separate from
/// [`Header::parse`] rather than folded into its return, because every caller
/// but one wants the header and does not care, and a `Result` there would put
/// the question in front of all of them.
pub(crate) fn syntax_error(text: &str) -> Option<String> {
    let mut shelves = Shelved::for_text(text);
    match Toml::parse(text, &mut shelves) {
        Outcome::Ok(Outcome::Ok(_)) => None,
        Outcome::Ok(Outcome::Err(e)) => Some(e.to_string()),
        Outcome::Err(short) => {
            Some(format!(
                "a text that needs a {} shelf of {}",
                short.shelf(),
                short.exhausted().wanted
            ))
        },
    }
}

/// The header of the repository's file at `path` read with its layers, the
/// empty one where the file is not there, or why it cannot be read.
pub(crate) fn read_header(tool: &Tool, path: &Path) -> Result<Header, String> {
    crate::read::with_manifest(path, |layers| {
        if layers.is_empty() {
            return Ok(Header::default());
        }
        match Stack::new(layers) {
            Outcome::Ok(stack) => Ok(Header::parse(tool, &stack)),
            Outcome::Err(refused) => Err(format!("{} {refused}", path.display())),
        }
    })
}

/// The text a key of the document holds, where it holds text.
fn text_at(doc: &Document<'_>, key: &str) -> Option<String> {
    match Toml::get(doc, key) {
        Maybe::Is(Literal::Str(s)) => Some(s.to_owned()),
        _ => None,
    }
}

/// The text a key stands as over `stack`, where it holds text, and the file of
/// the layer that holds it where that is a layer git is not to track.
fn held_text(stack: &Stack<'_, Toml>, key: &'static str) -> Option<(String, Option<String>)> {
    match stacked(stack, key) {
        Outcome::Ok(Maybe::Is((layer, Value::Stored(Literal::Str(s))))) => {
            let untracked = layer_is_untracked(stack, layer).then(|| layer.label().to_owned());
            Some((s.to_owned(), untracked))
        },
        _ => None,
    }
}

/// Whether `layer` is a layer whose word the stack's base names in
/// `meta.overlays.untracked`, which is `local`, `secret` and `private` where
/// the base names none.
fn layer_is_untracked(stack: &Stack<'_, Toml>, layer: &Layer<'_, Toml>) -> bool {
    let Part::Layer(name) = layer.part() else {
        return false;
    };
    let word = name.word();
    if word == "defaults" {
        return false;
    }
    match untracked_words(stack) {
        Maybe::Is(Literal::List(list)) => {
            let mut items = Toml::items(list);
            while let Maybe::Is(item) = items.step() {
                if matches!(item, Literal::Str(w) if w == word) {
                    return true;
                }
            }
            false
        },
        Maybe::Is(_) => false,
        Maybe::Isnt => Meta::<'_, Toml>::UNTRACKED.contains(&word),
    }
}

/// The words of `meta.overlays.untracked` the stack's base names, none where
/// the base names none, as [`renki_config::Built::may_sit_in`] is handed them.
pub(crate) fn untracked_words<'a>(stack: &Stack<'a, Toml>) -> Maybe<Literal<'a, Toml>> {
    stack
        .layers()
        .iter()
        .filter_map(|slot| {
            match slot {
                Maybe::Is(l) if matches!(l.part(), Part::Base) => Some(l),
                _ => None,
            }
        })
        .next()
        .map_or(Maybe::Isnt, |l| l.meta().untracked())
}

/// A top-level key that looks like it was meant to be a pin key and is not.
///
/// The config belongs to the tool and carries whatever keys it likes, so an
/// unknown one cannot be refused and is not refused. What this catches is the
/// narrower case where the reader is about to be told to add a pin to a file
/// that, to them, already has one: `widget_ref` sits there looking like a
/// pin, matches none of the five, and reads as no pin at all.
///
/// The test is the prefix the five share. A tool's keys are conventionally one
/// name plus a suffix, so `widget_` is what they have in common and a sixth key
/// starting with it was aimed at this tool. Where they share nothing, there is
/// no way to tell a near miss from any other key the config carries, and this
/// answers `None` rather than guessing.
pub(crate) fn near_miss(tool: &Tool, text: &str) -> Option<String> {
    let mut shelves = Shelved::for_text(text);
    let doc = parse("the config", text, &mut shelves).ok()?;
    // the top-level names, each once, from the dotted keys the document holds
    let mut names: Vec<String> = Vec::new();
    let mut keys = Toml::keys(&doc);
    while let Maybe::Is(k) = keys.step() {
        // the name the first segment spells, a quoted one with its quotes and
        // escapes off, in as many bytes as the segment has
        let segment = dotted::split(k).0;
        let mut spelling = vec![0u8; segment.len()];
        let Outcome::Ok(name) = dotted::name(segment, &mut spelling) else {
            continue;
        };
        let name = name.text();
        if !names.iter().any(|seen| seen == name) {
            names.push(name.to_owned());
        }
    }
    let k = &tool.pin_keys;
    let known = [k.version, k.rev, k.tag, k.branch, k.git];
    let prefix = shared_prefix(&known);
    // Two characters, so a tool whose keys happen to start with the same letter
    // does not read every key in the file as a near miss. Counted as characters
    // and not as bytes, which is what the sentence above says and what a byte
    // length stops being the moment a key is not ASCII: one `ö` is two bytes
    // and would pass a byte test while sharing a single character.
    if prefix.chars().count() < 2 {
        return None;
    }
    names.into_iter().find(|name| {
        name.starts_with(prefix) && !known.contains(&name.as_str()) && *name != k.built
    })
}

/// The longest prefix every one of `names` begins with.
///
/// Walked by character rather than by byte. Nothing makes a pin key ASCII:
/// `PinKeys::defect` checks only that each of the five is non-empty, the fields
/// are public so `pin_keys!` is a convenience rather than a gate, and a quoted
/// toml key may hold anything. Two keys agreeing on a first byte and then
/// diverging inside a multibyte character give a byte-wise common length that
/// lands mid-character, and slicing there panics, on the friendliest error this
/// crate produces.
fn shared_prefix<'a>(names: &[&'a str]) -> &'a str {
    let Some(first) = names.first() else {
        return "";
    };
    let mut len = first.len();
    for n in &names[1 ..] {
        // The byte offset just past the last character the two share, which is
        // a boundary by construction because it is one of `first`'s own.
        let common = first
            .char_indices()
            .zip(n.char_indices())
            .take_while(|((_, a), (_, b))| a == b)
            .map(|((i, c), _)| i + c.len_utf8())
            .last()
            .unwrap_or(0);
        len = len.min(common);
    }
    &first[.. len]
}
