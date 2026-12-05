//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A walk of a stack's keys that answers each name a caller gives them once,
//! where the layers first hold it.
//!
//! Every `&str` and `usize` here is marked for the port to
//! `hilavitkutin_str::Str` and arvo's numeric types; the markers sit above the
//! item they cover, which is where rustfmt leaves them alone.

use core::fmt;

use notko::Maybe;

use crate::meta::is_meta;
use crate::{Layer, Store, Walk};

/// What name a key stands for, for a [`FirstHeld`] walk: `Isnt` where the
/// walk passes the key over. Implemented for every `Fn(&str) -> Maybe<&str>`,
/// and by a reader on a type of its own where it keeps the walk in a field.
pub trait Naming<'d> {
    /// The name of `key`, borrowed from it.
    // lint:allow(no-bare-string) reason: a dotted key and the name it stands for. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    fn name(&self, key: &'d str) -> Maybe<&'d str>;
}

// lint:allow(no-bare-string) reason: a dotted key and the name it stands for. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
impl<'d, F: Fn(&'d str) -> Maybe<&'d str>> Naming<'d> for F {
    // lint:allow(no-bare-string) reason: a dotted key and the name it stands for. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    fn name(&self, key: &'d str) -> Maybe<&'d str> {
        self(key)
    }
}

/// The keys a stack's layers hold, lowest layer first and each layer's in its
/// document's order, the keys under `meta` passed over, each named by a
/// [`Naming`] and answered only where no key before it in the walk has the
/// same name: the name, the key it is first held at and the layer holding it.
/// It keeps nothing of what it met, so it asks the keys before each one again.
pub struct FirstHeld<'d, St: Store, N> {
    layers: &'d [Maybe<Layer<'d, St>>],
    naming: N,
    // lint:allow(no-bare-numeric, arvo-types-only) reason: a place in the walk. FIXME(renki_config_s_numbers_port_to_arvo_s_numeric_types): port to arvo.
    layer:  usize,
    keys:   Maybe<St::Keys<'d>>,
    // lint:allow(no-bare-numeric, arvo-types-only) reason: a place in the walk. FIXME(renki_config_s_numbers_port_to_arvo_s_numeric_types): port to arvo.
    index:  usize,
}

impl<St: Store, N> fmt::Debug for FirstHeld<'_, St, N> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FirstHeld")
            .field("layer", &self.layer)
            .field("index", &self.index)
            .finish_non_exhaustive()
    }
}

impl<'d, St: Store, N: Naming<'d>> FirstHeld<'d, St, N> {
    /// The walk of the slots `layers`, lowest first, naming each key by
    /// `naming`.
    pub const fn new(layers: &'d [Maybe<Layer<'d, St>>], naming: N) -> Self {
        FirstHeld {
            layers,
            naming,
            layer: 0,
            keys: Maybe::Isnt,
            index: 0,
        }
    }

    /// The name `key` stands for, where it is no key under `meta`.
    // lint:allow(no-bare-string) reason: a dotted key and the name it stands for. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    fn name(&self, key: &'d str) -> Maybe<&'d str> {
        if is_meta(key) { Maybe::Isnt } else { self.naming.name(key) }
    }

    /// Whether a key before the key at `index` of the current layer, in it or
    /// in a layer below, has the name `name`.
    // lint:allow(no-bare-string, no-bare-numeric, arvo-types-only) reason: a name, a place in the walk and a predicate over them. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str. FIXME(renki_config_s_numbers_port_to_arvo_s_numeric_types): port to arvo. FIXME(renki_config_s_booleans_port_to_arvo_s_bool): port to arvo's Bool.
    fn met(&self, name: &str, index: usize) -> bool {
        for (at, slot) in self.layers.iter().enumerate().take(self.layer + 1) {
            let Maybe::Is(layer) = slot else {
                continue;
            };
            let mut keys = St::keys(layer.doc());
            let mut n = 0;
            while let Maybe::Is(key) = keys.step() {
                if at == self.layer && n == index {
                    break;
                }
                n += 1;
                if self.name(key) == Maybe::Is(name) {
                    return true;
                }
            }
        }
        false
    }
}

impl<'d, St: Store, N: Naming<'d>> Walk for FirstHeld<'d, St, N> {
    // lint:allow(no-bare-string) reason: a name and the dotted key it is first held at. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    type Item = (&'d str, &'d str, &'d Layer<'d, St>);

    fn step(&mut self) -> Maybe<Self::Item> {
        loop {
            let layers = self.layers;
            let Some(slot) = layers.get(self.layer) else {
                return Maybe::Isnt;
            };
            let Maybe::Is(layer) = slot else {
                self.layer += 1;
                continue;
            };
            if self.keys.isnt() {
                self.keys = Maybe::Is(St::keys(layer.doc()));
                self.index = 0;
            }
            let next = match &mut self.keys {
                Maybe::Is(keys) => keys.step(),
                Maybe::Isnt => Maybe::Isnt,
            };
            let Maybe::Is(key) = next else {
                self.layer += 1;
                self.keys = Maybe::Isnt;
                continue;
            };
            let index = self.index;
            self.index += 1;
            if let Maybe::Is(name) = self.name(key)
                && !self.met(name, index)
            {
                return Maybe::Is((name, key, layer));
            }
        }
    }
}
