//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A TOML text the launcher reads, through the one store: the memory it is
//! parsed into, owned here at the launcher's std boundary, the parse with the
//! refusal an operator reads, and a text read into a type as one layer.

use notko::{Maybe, Outcome};
use renki_config::{Layer, Part, Shelves, Stack, Store, StoreShelf};
use renki_manifest::Toml;
use serde::de::DeserializeOwned;
use tomlfuse_parse::{Node, nodes_for};

/// A parsed text, as the store answers it.
pub(crate) type Document<'t> = <Toml as Store>::Document<'t>;

/// The memory one TOML text is read into, sized from the store's own answer:
/// as many nodes as a text of its length can need, and the spelling shelf the
/// store said it wants.
pub(crate) struct Shelved {
    nodes:    Vec<Node>,
    spelling: Vec<u8>,
}

impl Shelved {
    /// Shelves `text` cannot outgrow: a read with no spelling shelf is refused
    /// with the whole need of one, which is what is then given.
    pub(crate) fn for_text(text: &str) -> Self {
        let mut nodes = vec![Node::EMPTY; nodes_for(text.len())];
        let mut none: [u8; 0] = [];
        let need = match Toml::parse(text, &mut (&mut nodes[..], &mut none[..])) {
            Outcome::Err(short) if short.shelf() == StoreShelf::Spelling => {
                short.exhausted().wanted
            },
            _ => 0,
        };
        Shelved {
            nodes,
            spelling: vec![0; need],
        }
    }
}

impl Shelves<Node> for Shelved {
    fn shelves(&mut self) -> (&mut [Node], &mut [u8]) {
        (&mut self.nodes, &mut self.spelling)
    }
}

/// `text`, which is `what`, read into `shelves`, or why not, as a sentence
/// about `what`.
pub(crate) fn parse<'t>(
    what: &str,
    text: &'t str,
    shelves: &'t mut Shelved,
) -> Result<Document<'t>, String> {
    match Toml::parse(text, shelves) {
        Outcome::Ok(Outcome::Ok(doc)) => Ok(doc),
        Outcome::Ok(Outcome::Err(e)) => Err(format!("{what} is {e}")),
        Outcome::Err(short) => {
            Err(format!(
                "{what} needs a {} shelf of {} and was read with {}",
                short.shelf(),
                short.exhausted().wanted,
                short.exhausted().had
            ))
        },
    }
}

/// `text`, the file `file`, read into `T` as the one base layer of a stack,
/// or why not, naming the file and, where the type refused it, the line and
/// the key.
pub(crate) fn read_as<T: DeserializeOwned>(file: &str, text: &str) -> Result<T, String> {
    let mut shelves = Shelved::for_text(text);
    let doc = parse(file, text, &mut shelves)?;
    let slots = [Maybe::Is(Layer::new(Part::Base, file, doc))];
    let view = match Stack::new(&slots) {
        Outcome::Ok(view) => view,
        Outcome::Err(e) => return Err(format!("{file} {e}")),
    };
    renki_manifest_serde::from_view::<T>(view).map_err(|e| e.to_string())
}
