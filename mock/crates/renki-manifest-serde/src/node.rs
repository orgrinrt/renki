//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! What the walk hands serde at one place of the view: a table merged across
//! the layers, a value from the layer the merge named, a list appended
//! across them, or an entry of one layer inside an element.

use renki_config::{Layer, ListRun, Literal, Stack, Store, Value, Walk, stacked};
use renki_manifest::{Toml, TomlEntry};
use serde::de::{self, Visitor};
use tomlfuse_parse::{Holds, Scalar};

use crate::access::{Elements, Fields, Items, Names, Variant};
use crate::refusal::{At, Raised, place};

/// Core's answer to a serde call, which serde's `Deserializer` and its
/// accesses fix in every signature.
pub(crate) type Answer<'r, T> = Result<T, Raised<'r>>;

/// The next of a walk serde steps, which its accesses fix as core's.
pub(crate) type Next<'r, T> = Answer<'r, Option<T>>;

/// What one place of the view is, as the walk hands it over.
#[derive(Clone, Copy)]
pub(crate) enum Node<'r> {
    /// A table merged across the layers, the root where it has no key.
    Table {
        view: Stack<'r, Toml>,
        key:  Option<&'r str>,
        at:   At<'r>,
    },
    /// An entry of one layer: a value the merge named, or a place inside an
    /// element of a list.
    Entry {
        entry: TomlEntry<'r>,
        at:    At<'r>,
    },
    /// A list appended across the layers.
    Run {
        view: Stack<'r, Toml>,
        run:  ListRun<'r, Toml>,
        key:  &'r str,
        at:   At<'r>,
    },
}

impl<'r> Node<'r> {
    /// Where a refusal of this place stands.
    pub(crate) const fn at(&self) -> At<'r> {
        match self {
            Node::Table {
                at,
                ..
            }
            | Node::Entry {
                at,
                ..
            }
            | Node::Run {
                at,
                ..
            } => *at,
        }
    }

    /// The place `key` names under the merged view, or `None` where the
    /// merge leaves nothing there.
    pub(crate) fn of(view: Stack<'r, Toml>, key: &'r str) -> Answer<'r, Option<Node<'r>>> {
        let highest = highest(view, key);
        let Some((layer, entry)) = highest else {
            return Ok(None);
        };
        let at = At {
            file:    layer.label(),
            line:    Some(place(entry.line())),
            key:     Some(key),
            element: None,
        };
        if matches!(entry.parsed().holds(), Holds::Table | Holds::InlineTable) {
            return Ok(if table_holds(view, key) {
                Some(Node::Table {
                    view,
                    key: Some(key),
                    at,
                })
            } else {
                None
            });
        }
        match Result::from(stacked(&view, key)).map(|m| m.map_or(None, Some)) {
            Ok(Some((winner, Value::Stored(_)))) => {
                match Toml::entry(winner.doc(), key).map_or(None, Some) {
                    Some(entry) => {
                        Ok(Some(Node::Entry {
                            entry,
                            at: At {
                                file: winner.label(),
                                line: Some(place(entry.line())),
                                ..at
                            },
                        }))
                    },
                    None => Ok(None),
                }
            },
            Ok(Some((_, Value::Run(run)))) => {
                Ok(Some(Node::Run {
                    view,
                    run,
                    key,
                    at,
                }))
            },
            _ => Ok(None),
        }
    }
}

/// The highest layer holding `key`, with its entry.
pub(crate) fn highest<'r>(
    view: Stack<'r, Toml>,
    key: &str,
) -> Option<(&'r Layer<'r, Toml>, TomlEntry<'r>)> {
    let mut found = None;
    for slot in view.layers() {
        if let Some(layer) = slot.as_ref().map_or(None, Some)
            && let Some(entry) = Toml::entry(layer.doc(), key).map_or(None, Some)
        {
            found = Some((layer, entry));
        }
    }
    found
}

/// Whether a table the merge left anything under, or one no layer put
/// anything in, stands in the view.
fn table_holds(view: Stack<'_, Toml>, key: &str) -> bool {
    let mut under = false;
    for slot in view.layers() {
        let Some(layer) = slot.as_ref().map_or(None, Some) else {
            continue;
        };
        let mut keys = Toml::keys(layer.doc());
        while let Some(k) = keys.step().map_or(None, Some) {
            let Some(rest) = k.strip_prefix(key) else {
                continue;
            };
            if !rest.starts_with('.') {
                continue;
            }
            under = true;
            if matches!(
                Result::from(stacked(&view, k)).map(|m| m.map_or(None, Some)),
                Ok(Some(_))
            ) {
                return true;
            }
        }
    }
    !under
}

/// The layer whose document holds `list` at `key`, and where its elements
/// start in the appended list.
pub(crate) fn layer_of<'r>(
    view: Stack<'r, Toml>,
    key: &str,
    list: renki_manifest::TomlList<'r>,
) -> Option<&'r Layer<'r, Toml>> {
    for slot in view.layers() {
        if let Some(layer) = slot.as_ref().map_or(None, Some)
            && let Some(Literal::List(mine)) = Toml::get(layer.doc(), key).map_or(None, Some)
            && mine == list
        {
            return Some(layer);
        }
    }
    None
}

impl<'de> de::Deserializer<'de> for Node<'de> {
    type Error = Raised<'de>;

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf unit unit_struct newtype_struct seq tuple
        tuple_struct map struct identifier ignored_any
    }

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Answer<'de, V::Value> {
        let at = self.at();
        let answer = match self {
            Node::Table {
                view,
                key,
                ..
            } => visitor.visit_map(Names::new(view, key)),
            Node::Run {
                view,
                run,
                key,
                at,
            } => visitor.visit_seq(Items::new(view, run, key, at)),
            Node::Entry {
                entry,
                at,
            } => {
                match entry.parsed().holds() {
                    Holds::Table | Holds::InlineTable => visitor.visit_map(Fields::new(entry, at)),
                    Holds::Array | Holds::ArrayOfTables => {
                        visitor.visit_seq(Elements::new(entry, at))
                    },
                    Holds::Scalar => scalar(entry, visitor),
                }
            },
        };
        answer.map_err(|e| e.at(at))
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Answer<'de, V::Value> {
        let at = self.at();
        visitor.visit_some(self).map_err(|e| e.at(at))
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _variants: &'static [&'static str],
        visitor: V,
    ) -> Answer<'de, V::Value> {
        let at = self.at();
        visitor.visit_enum(Variant::new(self)).map_err(|e| e.at(at))
    }
}

/// A value of one entry handed to `visitor` as serde has its kind.
fn scalar<'r, V: Visitor<'r>>(entry: TomlEntry<'r>, visitor: V) -> Answer<'r, V::Value> {
    if let Some(s) = entry.string().map_or(None, Some) {
        return visitor.visit_borrowed_str(s);
    }
    let parsed = entry.parsed();
    match parsed.scalar() {
        Some(Scalar::Integer(i)) => visitor.visit_i64(i),
        Some(Scalar::Boolean(b)) => visitor.visit_bool(b),
        Some(Scalar::Float(f)) => visitor.visit_f64(f),
        Some(Scalar::Datetime(_)) => {
            visitor.visit_borrowed_str(parsed.value_text().unwrap_or_default())
        },
        _ => visitor.visit_unit(),
    }
}
