//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! `serde::Deserialize` for each kind of a pin and for a built file's row, over
//! borrowed text, for the feature `serde`.
//!
//! Every `&str` and `Result` here is marked for the port to
//! `hilavitkutin_str::Str`, which is a later unit, and `serde`'s own
//! signatures answer in core's `Result`.

use core::fmt;

use notko::{Maybe, Outcome};
use serde::de::{Deserialize, Deserializer, Error, MapAccess, Visitor};

use crate::{Address, Built, Commit, Requirement, Sha256, Target, Version};

/// A kind that borrows its text: `deserialize_str` and a borrowed string.
macro_rules! borrowed_text {
    ($ty:ident, $expecting:literal) => {
        impl<'de: 'a, 'a> Deserialize<'de> for $ty<'a> {
            // lint:allow(no-bare-result) reason: `Deserialize::deserialize` is serde's signature.
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                struct Read;
                impl<'de> Visitor<'de> for Read {
                    type Value = $ty<'de>;

                    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                        f.write_str($expecting)
                    }

                    // lint:allow(no-bare-result, no-bare-string) reason: `Visitor::visit_borrowed_str` is serde's signature.
                    fn visit_borrowed_str<E: Error>(self, text: &'de str) -> Result<$ty<'de>, E> {
                        match $ty::parse(text) {
                            Outcome::Ok(v) => Ok(v),
                            Outcome::Err(bad) => Err(E::custom(bad)),
                        }
                    }
                }
                deserializer.deserialize_str(Read)
            }
        }
    };
}

borrowed_text!(Target, "a target triple");
borrowed_text!(Address, "an https or file:/// address");
borrowed_text!(Version, "a version");
borrowed_text!(Requirement, "a version requirement");

/// A kind that is a value: `deserialize_str` and any string.
macro_rules! text_of_a_value {
    ($ty:ident, $expecting:literal) => {
        impl<'de> Deserialize<'de> for $ty {
            // lint:allow(no-bare-result) reason: `Deserialize::deserialize` is serde's signature.
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                struct Read;
                impl Visitor<'_> for Read {
                    type Value = $ty;

                    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                        f.write_str($expecting)
                    }

                    // lint:allow(no-bare-result, no-bare-string) reason: `Visitor::visit_str` is serde's signature.
                    fn visit_str<E: Error>(self, text: &str) -> Result<$ty, E> {
                        match $ty::parse(text) {
                            Outcome::Ok(v) => Ok(v),
                            Outcome::Err(bad) => Err(E::custom(bad)),
                        }
                    }
                }
                deserializer.deserialize_str(Read)
            }
        }
    };
}

text_of_a_value!(Commit, "a full commit");
text_of_a_value!(Sha256, "a sha256 as 64 lowercase hex digits");

impl<'de: 'a, 'a> Deserialize<'de> for Built<'a> {
    // lint:allow(no-bare-result) reason: `Deserialize::deserialize` is serde's signature.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Read;
        impl<'de> Visitor<'de> for Read {
            type Value = Built<'de>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a table of rev, url and sha256")
            }

            // lint:allow(no-bare-result) reason: `Visitor::visit_map` is serde's signature.
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Built<'de>, M::Error> {
                let (mut rev, mut url, mut sha256) = (Maybe::Isnt, Maybe::Isnt, Maybe::Isnt);
                // lint:allow(no-bare-option, no-bare-string, no-bare-result) reason: `MapAccess::next_key` is serde's signature, and a key is borrowed text.
                while let Some(key) = map.next_key::<&'de str>()? {
                    match key {
                        "rev" => rev = Maybe::Is(map.next_value::<Commit>()?),
                        "url" => url = Maybe::Is(map.next_value::<Address<'de>>()?),
                        "sha256" => sha256 = Maybe::Is(map.next_value::<Sha256>()?),
                        other => {
                            return Err(M::Error::unknown_field(other, &["rev", "url", "sha256"]));
                        },
                    }
                }
                let Maybe::Is(rev) = rev else {
                    return Err(M::Error::missing_field("rev"));
                };
                let Maybe::Is(url) = url else {
                    return Err(M::Error::missing_field("url"));
                };
                let Maybe::Is(sha256) = sha256 else {
                    return Err(M::Error::missing_field("sha256"));
                };
                Ok(Built::new(rev, url, sha256))
            }
        }
        deserializer.deserialize_map(Read)
    }
}
