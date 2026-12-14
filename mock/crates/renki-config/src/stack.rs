//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A stack of read layers, and a key answered over it by the merge rule.
//!
//! Every `bool` and `&str` here is marked for the port to arvo's `Bool` and
//! `hilavitkutin_str::Str`, which is a later unit; the markers sit above the
//! item they cover, which is where rustfmt leaves them alone.

use core::fmt;

use notko::{Maybe, Outcome};

use crate::meta::{REPLACE, UNSET, is_meta};
use crate::{
    BadMerge,
    Literal,
    Meet,
    Meta,
    MetaList,
    Part,
    Shape,
    Store,
    Value,
    Walk,
    dotted,
    meet,
    walk,
};

/// One read layer: which part of the manifest it is, a label for the file it
/// came from, its document, held by value, and the `meta` table read out of
/// it. A stack is a slice of slots of these, lowest first, which the caller
/// builds.
pub struct Layer<'a, St: Store> {
    part:  Part<'a>,
    // lint:allow(no-bare-string) reason: the caller's label for the file. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    label: &'a str,
    doc:   St::Document<'a>,
    meta:  Meta<'a, St>,
}

impl<St: Store> Clone for Layer<'_, St> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<St: Store> Copy for Layer<'_, St> {}

impl<St: Store> fmt::Debug for Layer<'_, St> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Layer")
            .field("part", &self.part)
            .field("label", &self.label)
            .finish_non_exhaustive()
    }
}

impl<'a, St: Store> Layer<'a, St> {
    /// The layer `part` of a manifest, read from the file `label` names into
    /// `doc`.
    // lint:allow(no-bare-string) reason: the caller's label for the file. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    pub fn new(part: Part<'a>, label: &'a str, doc: St::Document<'a>) -> Self {
        Layer {
            part,
            label,
            doc,
            meta: Meta::read(&doc),
        }
    }

    /// Which part of the manifest it is.
    pub const fn part(&self) -> Part<'a> {
        self.part
    }

    /// The label of the file it came from.
    // lint:allow(no-bare-string) reason: the caller's label for the file. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    pub const fn label(&self) -> &'a str {
        self.label
    }

    /// Its document.
    pub const fn doc(&self) -> &St::Document<'a> {
        &self.doc
    }

    /// Its `meta` table.
    pub const fn meta(&self) -> &Meta<'a, St> {
        &self.meta
    }
}

/// The layers a slice of slots holds, lowest first, a slot holding none passed
/// over.
fn held<'s, 'a, St: Store>(
    slots: &'s [Maybe<Layer<'a, St>>],
) -> impl Iterator<Item = &'s Layer<'a, St>> {
    slots.iter().filter_map(|s| {
        match s {
            Maybe::Is(l) => Some(l),
            Maybe::Isnt => None,
        }
    })
}

/// A stack of read layers, lowest first, checked whole: every `meta.unset`
/// names a key some lower layer holds, and at every key a layer holds and
/// every table above one, each layer's shape meets the layers' below it. Only
/// [`Stack::new`] makes one, so [`stacked`] and the resolver read no stack
/// that was not checked. Its layers are a slice of slots, and a slot holding
/// no layer is passed over.
pub struct Stack<'a, St: Store> {
    layers: &'a [Maybe<Layer<'a, St>>],
}

impl<St: Store> Clone for Stack<'_, St> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<St: Store> Copy for Stack<'_, St> {}

impl<St: Store> fmt::Debug for Stack<'_, St> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(held(self.layers)).finish()
    }
}

impl<'a, St: Store> Stack<'a, St> {
    /// Check the layers `layers` holds, lowest first, by asking [`stacked`]
    /// every key an `unset` names, every key a layer holds and every table
    /// above one, and answer the checked stack or the first refusal, lowest
    /// layer first.
    pub fn new(layers: &'a [Maybe<Layer<'a, St>>]) -> Outcome<Self, BadStack<'a, St>> {
        let stack = Stack {
            layers,
        };
        for layer in held(layers) {
            // an empty name in `meta.replace` names no key, and the merge
            // would read it as the root every key sits under
            if let Maybe::Is(Literal::List(list)) = layer.meta.replace()
                && walk::find(St::items(list), |i| matches!(i, Literal::Str(""))).is()
            {
                return Outcome::Err(BadStack {
                    layer,
                    key: REPLACE,
                    merge: BadMerge::Empty(MetaList::Replace),
                });
            }
            if let Maybe::Is(Literal::List(list)) = layer.meta.unset() {
                let mut walk_items = St::items(list);
                while let Maybe::Is(item) = walk_items.step() {
                    if let Literal::Str(named) = item
                        && let Outcome::Err(e) = stacked(&stack, named)
                    {
                        return Outcome::Err(e);
                    }
                }
            }
            let mut keys = St::keys(&layer.doc);
            while let Maybe::Is(key) = keys.step() {
                if is_meta(key) {
                    continue;
                }
                // every table above the key, its first segment, its first two,
                // and so on short of the key itself
                let tables = (1 ..)
                    .map(|segments| dotted::first(key, segments))
                    .take_while(|table| table.len() < key.len());
                for asked in tables.chain(core::iter::once(key)) {
                    if let Outcome::Err(e) = stacked(&stack, asked) {
                        return Outcome::Err(e);
                    }
                }
            }
        }
        Outcome::Ok(stack)
    }

    /// The slots, lowest first, as they were given.
    pub const fn layers(&self) -> &'a [Maybe<Layer<'a, St>>] {
        self.layers
    }

    /// The words of `meta.overlays.untracked` that hold for the stack, as
    /// [`Meta::names_untracked`] takes them: [`Meta::untracked_of`] of the base
    /// and `defaults`, found among the slots, the first of each held: the
    /// base's list, else that of `defaults`. Nothing where neither is held or
    /// neither sets a list.
    pub const fn untracked(&self) -> Maybe<Literal<'a, St>> {
        let layers = self.layers;
        let (mut base, mut defaults) = (Maybe::Isnt, Maybe::Isnt);
        let mut at = 0;
        while at < layers.len() {
            if let Maybe::Is(layer) = &layers[at] {
                match (layer.part, &base, &defaults) {
                    (Part::Base, Maybe::Isnt, _) => base = Maybe::Is(&layer.meta),
                    (Part::Layer(name), _, Maybe::Isnt) if name.is_defaults() => {
                        defaults = Maybe::Is(&layer.meta);
                    },
                    _ => {},
                }
            }
            at += 1;
        }
        match (base, defaults) {
            (Maybe::Is(base), defaults) => Meta::untracked_of(base, defaults),
            (Maybe::Isnt, Maybe::Is(defaults)) => defaults.untracked(),
            (Maybe::Isnt, Maybe::Isnt) => Maybe::Isnt,
        }
    }
}

/// A [`BadMerge`] and where it stands: the layer, and the dotted key in it, the
/// higher layer's key where one shape meets another and `meta.unset` where an
/// unset names what no lower layer holds, so a reader writes it at that line.
pub struct BadStack<'a, St: Store> {
    layer: &'a Layer<'a, St>,
    // lint:allow(no-bare-string) reason: a dotted key. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    key:   &'a str,
    merge: BadMerge<'a>,
}

impl<St: Store> Clone for BadStack<'_, St> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<St: Store> Copy for BadStack<'_, St> {}

impl<St: Store> fmt::Debug for BadStack<'_, St> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BadStack")
            .field("layer", &self.layer.label)
            .field("key", &self.key)
            .field("merge", &self.merge)
            .finish()
    }
}

impl<St: Store> fmt::Display for BadStack<'_, St> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.merge, f)
    }
}

impl<'a, St: Store> BadStack<'a, St> {
    /// The layer the refusal stands at.
    pub const fn layer(&self) -> &'a Layer<'a, St> {
        self.layer
    }

    /// The dotted key in that layer it stands at.
    // lint:allow(no-bare-string) reason: a dotted key. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    pub const fn key(&self) -> &'a str {
        self.key
    }

    /// What does not merge.
    pub const fn merge(&self) -> BadMerge<'a> {
        self.merge
    }
}

/// Whether the list literal `list` names `key` itself, or, with `within`, a
/// table `key` sits under.
// lint:allow(no-bare-string, no-bare-numeric, arvo-types-only) reason: dotted keys and a predicate over them. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str. FIXME(renki_config_s_booleans_port_to_arvo_s_bool): port to arvo's Bool.
fn names<'l, St: Store>(list: Maybe<Literal<'l, St>>, key: &str, within: bool) -> Maybe<&'l str> {
    let Maybe::Is(Literal::List(list)) = list else {
        return Maybe::Isnt;
    };
    let mut walk_items = St::items(list);
    while let Maybe::Is(item) = walk_items.step() {
        if let Literal::Str(named) = item {
            let under = dotted::below(key, named).is();
            if (!within && named == key) || (within && under) {
                return Maybe::Is(named);
            }
        }
    }
    Maybe::Isnt
}

/// What a key stands as over a stack: the highest layer that holds it, and the
/// value it holds there, which for a list is the run of every holding layer's.
pub type Holding<'a, St> = (&'a Layer<'a, St>, Value<'a, St>);

/// A dotted key answered over a checked stack, lowest layer first, by
/// [`meet`]: the highest layer holding a scalar wins; for a list, the answer
/// is the [`ListRun`] of every holding layer's list from the lowest one that
/// the highest `meta.replace` and `meta.unset` leave, and the layer named is
/// the highest that holds it. A table at the key answers nothing, since no
/// setting is a table. This is the one walk of the merge rule: a `meta.unset`
/// naming the key, or a table it sits under, where no lower layer holds what
/// it names, and one shape over another, are refused here, and
/// [`Stack::new`] checks a stack by asking this every key, so over a stack it
/// answered nothing is refused.
// lint:allow(no-bare-string) reason: a dotted key. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
pub fn stacked<'a, St: Store>(
    stack: &Stack<'a, St>,
    key: &'a str,
) -> Outcome<Maybe<Holding<'a, St>>, BadStack<'a, St>> {
    let stack = stack.layers;
    // the layer that last set the key, with its shape, and where a list's run starts
    // lint:allow(no-bare-numeric, arvo-types-only) reason: a position in the stack. FIXME(renki_config_s_numbers_port_to_arvo_s_numeric_types): port to arvo.
    let mut last: Maybe<(usize, Shape)> = Maybe::Isnt;
    let mut from = 0;
    for (i, slot) in stack.iter().enumerate() {
        let Maybe::Is(layer) = slot else {
            continue;
        };
        for within in [false, true] {
            if let Maybe::Is(named) = names::<St>(layer.meta.unset(), key, within) {
                if !held(&stack[.. i]).any(|l| St::shape(&l.doc, named).is()) {
                    return Outcome::Err(BadStack {
                        layer,
                        key: UNSET,
                        merge: BadMerge::Unset(named),
                    });
                }
                last = Maybe::Isnt;
            }
        }
        if names::<St>(layer.meta.replace(), key, true).is() {
            last = Maybe::Isnt;
        }
        let Maybe::Is(higher) = St::shape(&layer.doc, key) else {
            continue;
        };
        let replaced = names::<St>(layer.meta.replace(), key, false).is();
        let meets = match last {
            Maybe::Isnt => Meet::Over,
            Maybe::Is((_, lower)) => {
                match meet(lower, higher, replaced) {
                    Outcome::Ok(m) => m,
                    Outcome::Err(merge) => {
                        return Outcome::Err(BadStack {
                            layer,
                            key,
                            merge,
                        });
                    },
                }
            },
        };
        if matches!(meets, Meet::Over) {
            from = i;
        }
        last = Maybe::Is((i, higher));
    }
    let Maybe::Is((at, shape)) = last else {
        return Outcome::Ok(Maybe::Isnt);
    };
    let Maybe::Is(layer) = &stack[at] else {
        return Outcome::Ok(Maybe::Isnt);
    };
    let value = match shape {
        Shape::Table => return Outcome::Ok(Maybe::Isnt),
        Shape::List | Shape::Tables | Shape::Empty => {
            Value::Run(ListRun {
                rest: &stack[from ..],
                key,
            })
        },
        Shape::Scalar => {
            match St::get(&layer.doc, key) {
                Maybe::Is(l) => Value::Stored(l),
                Maybe::Isnt => return Outcome::Ok(Maybe::Isnt),
            }
        },
    };
    Outcome::Ok(Maybe::Is((layer, value)))
}

/// A list appended across a stack: each holding layer's list in turn, from
/// the lowest the merge leaves, as the store's own handle on the list.
/// A kind walks each through [`Store::items`], so the appended list is
/// neither copied nor allocated.
pub struct ListRun<'a, St: Store> {
    rest: &'a [Maybe<Layer<'a, St>>],
    // lint:allow(no-bare-string) reason: a dotted key. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    key:  &'a str,
}

impl<St: Store> Clone for ListRun<'_, St> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<St: Store> Copy for ListRun<'_, St> {}

impl<St: Store> PartialEq for ListRun<'_, St> {
    // lint:allow(no-bare-numeric, arvo-types-only) reason: `PartialEq::eq` is core's signature.
    fn eq(&self, other: &Self) -> bool {
        core::ptr::eq(self.rest, other.rest) && self.key == other.key
    }
}

impl<St: Store> fmt::Debug for ListRun<'_, St> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ListRun")
            .field("key", &self.key)
            .field("layers", &held(self.rest).count())
            .finish()
    }
}

impl<'a, St: Store> Iterator for ListRun<'a, St> {
    type Item = St::List<'a>;

    // lint:allow(no-bare-option) reason: `Iterator::next` is core's signature.
    fn next(&mut self) -> Option<St::List<'a>> {
        while let [slot, tail @ ..] = self.rest {
            self.rest = tail;
            if let Maybe::Is(first) = slot
                && let Maybe::Is(Literal::List(list)) = St::get(&first.doc, self.key)
            {
                return Some(list);
            }
        }
        None
    }
}
