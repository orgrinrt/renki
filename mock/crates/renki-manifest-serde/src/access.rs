//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! How serde steps through a place: the names of a table merged across the
//! layers, the entries of one layer's table, the elements of a list appended
//! across the layers or of one layer's list, and an enum's one variant.

use renki_config::{ListRun, Stack, Store, Walk, dotted};
use renki_manifest::{Toml, TomlChildren, TomlEntry, TomlList};
use serde::de::value::{BorrowedStrDeserializer, StrDeserializer};
use serde::de::{self, DeserializeSeed, Unexpected, Visitor};

use crate::node::{Answer, Next, Node, layer_of};
use crate::refusal::{At, Raised, place};

/// The longest quoted key holding an escape that a walk decodes.
const KEY: usize = 256;

/// What a name that holds an escape and is longer than `KEY` is refused with.
const LONG_NAME: &str = "the name holds an escape and is longer than 256 bytes";

/// What a name whose quotes do not close where its segment ends is refused with.
const QUOTE_NAME: &str = "the name's quotes do not close where its segment ends";

/// What a name holding an escape of no basic string is refused with.
const ESCAPE_NAME: &str = "the name holds an escape that is no escape of a basic string";

/// The words a key's name is refused with, true of what refused it.
const fn refused_name(bad: dotted::BadName) -> &'static str {
    match bad {
        dotted::BadName::Quote => QUOTE_NAME,
        dotted::BadName::Escape => ESCAPE_NAME,
        dotted::BadName::Short => LONG_NAME,
    }
}

/// The names directly under `key` in any layer of the view, each once, in
/// byte order; under the root, `meta` left out.
pub(crate) struct Names<'r> {
    view:    Stack<'r, Toml>,
    key:     Option<&'r str>,
    last:    Option<&'r str>,
    pending: Option<Node<'r>>,
}

impl<'r> Names<'r> {
    pub(crate) const fn new(view: Stack<'r, Toml>, key: Option<&'r str>) -> Self {
        Names {
            view,
            key,
            last: None,
            pending: None,
        }
    }

    /// The smallest name after the last one, with its dotted key.
    fn after(&self) -> Option<(&'r str, &'r str)> {
        let mut best: Option<(&'r str, &'r str)> = None;
        for slot in self.view.layers() {
            let Some(layer) = slot.as_ref().map_or(None, Some) else {
                continue;
            };
            let mut keys = Toml::keys(layer.doc());
            while let Some(k) = keys.step().map_or(None, Some) {
                let rest = match self.key {
                    Some(p) => {
                        match dotted::below(k, p).map_or(None, Some) {
                            Some(rest) => rest,
                            None => continue,
                        }
                    },
                    None => k,
                };
                let start = k.len() - rest.len();
                let (name, _) = dotted::split(rest);
                if self.key.is_none() && name == "meta" {
                    continue;
                }
                if let Some(last) = self.last
                    && name <= last
                {
                    continue;
                }
                if let Some((b, _)) = best
                    && name >= b
                {
                    continue;
                }
                best = Some((name, &k[.. start + name.len()]));
            }
        }
        best
    }

    /// The next name the merge leaves something at, and that place.
    pub(crate) fn step(&mut self) -> Answer<'r, Option<(&'r str, Node<'r>)>> {
        loop {
            let Some((name, key)) = self.after() else {
                return Ok(None);
            };
            self.last = Some(name);
            if let Some(node) = Node::of(self.view, key)? {
                return Ok(Some((name, node)));
            }
        }
    }
}

impl<'r> de::MapAccess<'r> for Names<'r> {
    type Error = Raised<'r>;

    fn next_key_seed<K: DeserializeSeed<'r>>(&mut self, seed: K) -> Next<'r, K::Value> {
        let Some((name, node)) = self.step()? else {
            return Ok(None);
        };
        self.pending = Some(node);
        // the name the segment spells, quotes and escapes off: lent from the
        // room where it holds no escape, decoded into bytes of this call's own
        // where it does
        let mut spelling = [0u8; KEY];
        let handed = match Result::from(dotted::name(name, &mut spelling)) {
            Ok(dotted::Name::Borrowed(text)) => {
                seed.deserialize(BorrowedStrDeserializer::<Raised<'r>>::new(text))
            },
            Ok(dotted::Name::Decoded(text)) => {
                seed.deserialize(StrDeserializer::<Raised<'r>>::new(text))
            },
            Err(bad) => Err(de::Error::custom(refused_name(bad))),
        };
        handed.map(Some).map_err(|e| e.at(node.at()))
    }

    fn next_value_seed<V: DeserializeSeed<'r>>(&mut self, seed: V) -> Answer<'r, V::Value> {
        match self.pending.take() {
            Some(node) => seed.deserialize(node),
            None => Err(de::Error::custom("a value asked for before its name")),
        }
    }
}

/// A key's name handed to a seed: lent from the text where it has no
/// escape, decoded into a buffer of the walk's where it has one.
fn named<'r, K: DeserializeSeed<'r>>(entry: TomlEntry<'r>, seed: K) -> Answer<'r, K::Value> {
    let Some(key) = entry.parsed().key() else {
        return Err(de::Error::custom("an entry with no name"));
    };
    let name = key.name();
    if let Some(s) = name.as_borrowed() {
        return seed.deserialize(BorrowedStrDeserializer::<Raised<'r>>::new(s));
    }
    let mut buf = [0u8; KEY];
    match name.decode_into(&mut buf) {
        Ok(s) => seed.deserialize(StrDeserializer::<Raised<'r>>::new(s)),
        Err(_) => Err(de::Error::custom(LONG_NAME)),
    }
}

/// The entries of one layer's table.
pub(crate) struct Fields<'r> {
    children: TomlChildren<'r>,
    at:       At<'r>,
    pending:  Option<Node<'r>>,
}

impl<'r> Fields<'r> {
    pub(crate) fn new(entry: TomlEntry<'r>, at: At<'r>) -> Self {
        Fields {
            children: entry.children(),
            at,
            pending: None,
        }
    }
}

/// An entry of one layer, standing at its own line.
const fn entry_node<'r>(entry: TomlEntry<'r>, at: At<'r>, line: usize) -> Node<'r> {
    Node::Entry {
        entry,
        at: At {
            line: Some(place(line)),
            ..at
        },
    }
}

impl<'r> de::MapAccess<'r> for Fields<'r> {
    type Error = Raised<'r>;

    fn next_key_seed<K: DeserializeSeed<'r>>(&mut self, seed: K) -> Next<'r, K::Value> {
        let Some(child) = self.children.step().map_or(None, Some) else {
            return Ok(None);
        };
        let node = entry_node(child, self.at, child.line());
        self.pending = Some(node);
        named(child, seed).map(Some).map_err(|e| e.at(node.at()))
    }

    fn next_value_seed<V: DeserializeSeed<'r>>(&mut self, seed: V) -> Answer<'r, V::Value> {
        match self.pending.take() {
            Some(node) => seed.deserialize(node),
            None => Err(de::Error::custom("a value asked for before its name")),
        }
    }
}

/// The elements of a list appended across the layers, each standing at its
/// layer and its place in the appended list.
pub(crate) struct Items<'r> {
    view:  Stack<'r, Toml>,
    run:   ListRun<'r, Toml>,
    key:   &'r str,
    at:    At<'r>,
    list:  Option<(TomlChildren<'r>, &'r str)>,
    place: usize,
}

impl<'r> Items<'r> {
    pub(crate) const fn new(
        view: Stack<'r, Toml>,
        run: ListRun<'r, Toml>,
        key: &'r str,
        at: At<'r>,
    ) -> Self {
        Items {
            view,
            run,
            key,
            at,
            list: None,
            place: 0,
        }
    }

    /// The next list of the run, with the file of the layer holding it.
    fn open(&mut self, list: TomlList<'r>) {
        let file = match layer_of(self.view, self.key, list) {
            Some(layer) => layer.label(),
            None => self.at.file,
        };
        self.list = Some((list.entry().children(), file));
    }
}

impl<'r> de::SeqAccess<'r> for Items<'r> {
    type Error = Raised<'r>;

    fn next_element_seed<T: DeserializeSeed<'r>>(&mut self, seed: T) -> Next<'r, T::Value> {
        loop {
            if let Some((children, file)) = &mut self.list
                && let Some(entry) = children.step().map_or(None, Some)
            {
                let at = At {
                    file,
                    line: Some(place(entry.line())),
                    key: Some(self.key),
                    element: Some(place(self.place)),
                };
                self.place += 1;
                let node = Node::Entry {
                    entry,
                    at,
                };
                return seed.deserialize(node).map(Some).map_err(|e| e.at(at));
            }
            match self.run.next() {
                Some(list) => self.open(list),
                None => return Ok(None),
            }
        }
    }
}

/// The elements of one layer's list, inside an element of another.
pub(crate) struct Elements<'r> {
    children: TomlChildren<'r>,
    at:       At<'r>,
}

impl<'r> Elements<'r> {
    pub(crate) fn new(entry: TomlEntry<'r>, at: At<'r>) -> Self {
        Elements {
            children: entry.children(),
            at,
        }
    }
}

impl<'r> de::SeqAccess<'r> for Elements<'r> {
    type Error = Raised<'r>;

    fn next_element_seed<T: DeserializeSeed<'r>>(&mut self, seed: T) -> Next<'r, T::Value> {
        let Some(child) = self.children.step().map_or(None, Some) else {
            return Ok(None);
        };
        let node = entry_node(child, self.at, child.line());
        seed.deserialize(node)
            .map(Some)
            .map_err(|e| e.at(node.at()))
    }
}

/// An enum's variant: a string naming a unit variant, or a table of one
/// name naming the variant and holding its content.
pub(crate) struct Variant<'r> {
    node: Node<'r>,
}

impl<'r> Variant<'r> {
    pub(crate) const fn new(node: Node<'r>) -> Self {
        Variant {
            node,
        }
    }
}

/// The content of the variant an enum names, where it holds any.
pub(crate) struct Content<'r> {
    value: Option<Node<'r>>,
}

impl<'r> de::EnumAccess<'r> for Variant<'r> {
    type Error = Raised<'r>;
    type Variant = Content<'r>;

    fn variant_seed<S: DeserializeSeed<'r>>(self, seed: S) -> Answer<'r, (S::Value, Content<'r>)> {
        match self.node {
            Node::Entry {
                entry,
                ..
            } if entry.string().map_or(None, Some).is_some() => {
                let name = entry.string().map_or(None, Some).unwrap_or_default();
                let v = seed.deserialize(BorrowedStrDeserializer::<Raised<'r>>::new(name))?;
                Ok((v, Content {
                    value: None,
                }))
            },
            Node::Entry {
                entry,
                at,
            } => {
                let mut children = entry.children();
                let (Some(child), None) = (
                    children.step().map_or(None, Some),
                    children.step().map_or(None, Some),
                ) else {
                    return Err(one_name());
                };
                let v = named(child, seed)?;
                Ok((v, Content {
                    value: Some(entry_node(child, at, child.line())),
                }))
            },
            Node::Table {
                view,
                key,
                ..
            } => {
                let mut names = Names::new(view, key);
                let (Some((name, node)), None) = (names.step()?, names.step()?) else {
                    return Err(one_name());
                };
                let v = seed.deserialize(BorrowedStrDeserializer::<Raised<'r>>::new(name))?;
                Ok((v, Content {
                    value: Some(node),
                }))
            },
            Node::Run {
                ..
            } => {
                Err(de::Error::invalid_type(
                    Unexpected::Seq,
                    &"a string or a table of one name",
                ))
            },
        }
    }
}

/// The refusal of an enum's table holding no name or more than one.
fn one_name<'r>() -> Raised<'r> {
    de::Error::invalid_length(0, &"a table of one name, the variant's")
}

impl<'r> de::VariantAccess<'r> for Content<'r> {
    type Error = Raised<'r>;

    fn unit_variant(self) -> Answer<'r, ()> {
        match self.value {
            None => Ok(()),
            Some(_) => Err(de::Error::invalid_type(Unexpected::Map, &"a unit variant")),
        }
    }

    fn newtype_variant_seed<T: DeserializeSeed<'r>>(self, seed: T) -> Answer<'r, T::Value> {
        match self.value {
            Some(node) => seed.deserialize(node),
            None => {
                Err(de::Error::invalid_type(
                    Unexpected::UnitVariant,
                    &"a newtype variant",
                ))
            },
        }
    }

    fn tuple_variant<V: Visitor<'r>>(self, _len: usize, visitor: V) -> Answer<'r, V::Value> {
        match self.value {
            Some(node) => de::Deserializer::deserialize_seq(node, visitor),
            None => {
                Err(de::Error::invalid_type(
                    Unexpected::UnitVariant,
                    &"a tuple variant",
                ))
            },
        }
    }

    fn struct_variant<V: Visitor<'r>>(
        self,
        _fields: &'static [&'static str],
        visitor: V,
    ) -> Answer<'r, V::Value> {
        match self.value {
            Some(node) => de::Deserializer::deserialize_map(node, visitor),
            None => {
                Err(de::Error::invalid_type(
                    Unexpected::UnitVariant,
                    &"a struct variant",
                ))
            },
        }
    }
}

#[cfg(test)]
#[path = "access_tests.rs"]
mod tests;
