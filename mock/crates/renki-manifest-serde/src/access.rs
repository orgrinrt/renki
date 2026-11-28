//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! How serde steps through a place: the names of a table merged across the
//! layers, the entries of one layer's table, the elements of a list appended
//! across the layers or of one layer's list, and an enum's one variant.

use notko::Maybe;
use renki_config::{ListRun, Stack, Store, Walk};
use renki_manifest::{Toml, TomlChildren, TomlEntry, TomlList};
use serde::de::value::{BorrowedStrDeserializer, StrDeserializer};
use serde::de::{self, DeserializeSeed, Unexpected, Visitor};

use crate::node::{Answer, Next, Node, layer_of};
use crate::refusal::{At, Raised};

/// The longest quoted key holding an escape that a walk decodes.
const KEY: usize = 256;

/// The names directly under `key` in any layer of the view, each once, in
/// byte order; under the root, `meta` left out.
pub(crate) struct Names<'r> {
    view:    Stack<'r, Toml>,
    key:     Maybe<&'r str>,
    last:    Maybe<&'r str>,
    pending: Maybe<Node<'r>>,
}

impl<'r> Names<'r> {
    pub(crate) const fn new(view: Stack<'r, Toml>, key: Maybe<&'r str>) -> Self {
        Names {
            view,
            key,
            last: Maybe::Isnt,
            pending: Maybe::Isnt,
        }
    }

    /// The smallest name after the last one, with its dotted key.
    fn after(&self) -> Maybe<(&'r str, &'r str)> {
        let mut best: Maybe<(&'r str, &'r str)> = Maybe::Isnt;
        for slot in self.view.layers() {
            let Maybe::Is(layer) = slot else {
                continue;
            };
            let mut keys = Toml::keys(layer.doc());
            while let Maybe::Is(k) = keys.step() {
                let start = match self.key {
                    Maybe::Is(p) => {
                        match k.strip_prefix(p) {
                            Some(rest) if rest.starts_with('.') => p.len() + 1,
                            _ => continue,
                        }
                    },
                    Maybe::Isnt => 0,
                };
                let rest = &k[start ..];
                let name = &rest[.. rest.find('.').unwrap_or(rest.len())];
                if self.key.isnt() && name == "meta" {
                    continue;
                }
                if let Maybe::Is(last) = self.last
                    && name <= last
                {
                    continue;
                }
                if let Maybe::Is((b, _)) = best
                    && name >= b
                {
                    continue;
                }
                best = Maybe::Is((name, &k[.. start + name.len()]));
            }
        }
        best
    }

    /// The next name the merge leaves something at, and that place.
    pub(crate) fn step(&mut self) -> Answer<'r, Maybe<(&'r str, Node<'r>)>> {
        loop {
            let Maybe::Is((name, key)) = self.after() else {
                return Ok(Maybe::Isnt);
            };
            self.last = Maybe::Is(name);
            if let Maybe::Is(node) = Node::of(self.view, key)? {
                return Ok(Maybe::Is((name, node)));
            }
        }
    }
}

impl<'r> de::MapAccess<'r> for Names<'r> {
    type Error = Raised<'r>;

    fn next_key_seed<K: DeserializeSeed<'r>>(&mut self, seed: K) -> Next<'r, K::Value> {
        let Maybe::Is((name, node)) = self.step()? else {
            return Ok(None);
        };
        self.pending = Maybe::Is(node);
        seed.deserialize(BorrowedStrDeserializer::<Raised<'r>>::new(name))
            .map(Some)
            .map_err(|e| e.at(node.at()))
    }

    fn next_value_seed<V: DeserializeSeed<'r>>(&mut self, seed: V) -> Answer<'r, V::Value> {
        match self.pending.take() {
            Maybe::Is(node) => seed.deserialize(node),
            Maybe::Isnt => Err(de::Error::custom("a value asked for before its name")),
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
        Err(_) => Err(de::Error::custom("a quoted key too long to decode")),
    }
}

/// The entries of one layer's table.
pub(crate) struct Fields<'r> {
    children: TomlChildren<'r>,
    at:       At<'r>,
    pending:  Maybe<Node<'r>>,
}

impl<'r> Fields<'r> {
    pub(crate) fn new(entry: TomlEntry<'r>, at: At<'r>) -> Self {
        Fields {
            children: entry.children(),
            at,
            pending: Maybe::Isnt,
        }
    }
}

/// An entry of one layer, standing at its own line.
const fn entry_node<'r>(entry: TomlEntry<'r>, at: At<'r>, line: usize) -> Node<'r> {
    Node::Entry {
        entry,
        at: At {
            line: Maybe::Is(line),
            ..at
        },
    }
}

impl<'r> de::MapAccess<'r> for Fields<'r> {
    type Error = Raised<'r>;

    fn next_key_seed<K: DeserializeSeed<'r>>(&mut self, seed: K) -> Next<'r, K::Value> {
        let Maybe::Is(child) = self.children.step() else {
            return Ok(None);
        };
        let node = entry_node(child, self.at, child.line());
        self.pending = Maybe::Is(node);
        named(child, seed).map(Some).map_err(|e| e.at(node.at()))
    }

    fn next_value_seed<V: DeserializeSeed<'r>>(&mut self, seed: V) -> Answer<'r, V::Value> {
        match self.pending.take() {
            Maybe::Is(node) => seed.deserialize(node),
            Maybe::Isnt => Err(de::Error::custom("a value asked for before its name")),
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
    list:  Maybe<(TomlChildren<'r>, &'r str)>,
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
            list: Maybe::Isnt,
            place: 0,
        }
    }

    /// The next list of the run, with the file of the layer holding it.
    fn open(&mut self, list: TomlList<'r>) {
        let file = match layer_of(self.view, self.key, list) {
            Maybe::Is(layer) => layer.label(),
            Maybe::Isnt => self.at.file,
        };
        self.list = Maybe::Is((list.entry().children(), file));
    }
}

impl<'r> de::SeqAccess<'r> for Items<'r> {
    type Error = Raised<'r>;

    fn next_element_seed<T: DeserializeSeed<'r>>(&mut self, seed: T) -> Next<'r, T::Value> {
        loop {
            if let Maybe::Is((children, file)) = &mut self.list
                && let Maybe::Is(entry) = children.step()
            {
                let at = At {
                    file,
                    line: Maybe::Is(entry.line()),
                    key: Maybe::Is(self.key),
                    element: Maybe::Is(self.place),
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
        let Maybe::Is(child) = self.children.step() else {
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
    value: Maybe<Node<'r>>,
}

impl<'r> de::EnumAccess<'r> for Variant<'r> {
    type Error = Raised<'r>;
    type Variant = Content<'r>;

    fn variant_seed<S: DeserializeSeed<'r>>(self, seed: S) -> Answer<'r, (S::Value, Content<'r>)> {
        match self.node {
            Node::Entry {
                entry,
                ..
            } if entry.string().is() => {
                let name = entry.string().unwrap_or_default();
                let v = seed.deserialize(BorrowedStrDeserializer::<Raised<'r>>::new(name))?;
                Ok((v, Content {
                    value: Maybe::Isnt,
                }))
            },
            Node::Entry {
                entry,
                at,
            } => {
                let mut children = entry.children();
                let (Maybe::Is(child), Maybe::Isnt) = (children.step(), children.step()) else {
                    return Err(one_name());
                };
                let v = named(child, seed)?;
                Ok((v, Content {
                    value: Maybe::Is(entry_node(child, at, child.line())),
                }))
            },
            Node::Table {
                view,
                key,
                ..
            } => {
                let mut names = Names::new(view, key);
                let (Maybe::Is((name, node)), Maybe::Isnt) = (names.step()?, names.step()?) else {
                    return Err(one_name());
                };
                let v = seed.deserialize(BorrowedStrDeserializer::<Raised<'r>>::new(name))?;
                Ok((v, Content {
                    value: Maybe::Is(node),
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
            Maybe::Isnt => Ok(()),
            Maybe::Is(_) => Err(de::Error::invalid_type(Unexpected::Map, &"a unit variant")),
        }
    }

    fn newtype_variant_seed<T: DeserializeSeed<'r>>(self, seed: T) -> Answer<'r, T::Value> {
        match self.value {
            Maybe::Is(node) => seed.deserialize(node),
            Maybe::Isnt => {
                Err(de::Error::invalid_type(
                    Unexpected::UnitVariant,
                    &"a newtype variant",
                ))
            },
        }
    }

    fn tuple_variant<V: Visitor<'r>>(self, _len: usize, visitor: V) -> Answer<'r, V::Value> {
        match self.value {
            Maybe::Is(node) => de::Deserializer::deserialize_seq(node, visitor),
            Maybe::Isnt => {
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
            Maybe::Is(node) => de::Deserializer::deserialize_map(node, visitor),
            Maybe::Isnt => {
                Err(de::Error::invalid_type(
                    Unexpected::UnitVariant,
                    &"a struct variant",
                ))
            },
        }
    }
}
