//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! The address of a built file: an https one or a local one, and nothing else.
//!
//! Every `&str` here is marked for the port to `hilavitkutin_str::Str`, which
//! is a later unit; the markers sit above the item they cover, which is where
//! rustfmt leaves them alone.

use core::fmt;

use notko::Outcome;

use crate::pin::text_kind;
use crate::{BadPin, BadValue, Got, Kind, Literal, Store};

// lint:allow(no-bare-static-str) reason: a static sentence of a refusal. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
const USER_INFORMATION: &str = "it holds user information, which would be sent as a credential";
// lint:allow(no-bare-static-str) reason: a static sentence of a refusal. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
const FRAGMENT: &str = "it holds a fragment, which is never sent";
// lint:allow(no-bare-static-str) reason: a static sentence of a refusal. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
const FILE_HOST: &str = "a file: address names a host";
// lint:allow(no-bare-static-str) reason: a static sentence of a refusal. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
const FILE_PERCENT: &str = "a file: path holds a %, which is not decoded";
// lint:allow(no-bare-static-str) reason: a static sentence of a refusal. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
const SCHEME: &str = "its scheme is not https or file";
// lint:allow(no-bare-static-str) reason: a static sentence of a refusal. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
const PORT: &str = "its port is not a number from 1 to 65535";
// lint:allow(no-bare-static-str) reason: a static sentence of a refusal. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
const CONTROL: &str = "it holds a space or a control character";
// lint:allow(no-bare-static-str) reason: a static sentence of a refusal. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
const NO_HOST: &str = "an https address names no host";
// lint:allow(no-bare-static-str) reason: a static sentence of a refusal. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
const NOT_ABSOLUTE: &str = "a file: address is not file:/// and an absolute path";

/// One of two shapes and nothing else. An https address is the lowercase
/// scheme `https://`, a host of letters, digits, `-` and `.`, or an IPv6
/// literal in brackets, then an optional `:` and a decimal port from 1 to
/// 65535, then an optional path beginning with `/`, taken as `/` where there
/// is none, and an optional `?` query. A local one is `file:///` and an
/// absolute path. An https path and query are taken as written, percent signs
/// and all, and sent to the host they name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Address<'a> {
    // lint:allow(no-bare-string) reason: borrowed from the caller's text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    text:  &'a str,
    // lint:allow(no-bare-numeric, arvo-types-only) reason: a flag of the shape. FIXME(renki_config_s_booleans_port_to_arvo_s_bool): port to arvo's Bool.
    local: bool,
}

impl<'a> Address<'a> {
    /// The address `text` spells, or the refusal with its reason.
    // lint:allow(no-bare-string) reason: the caller's text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    pub fn parse(text: &'a str) -> Outcome<Self, BadPin<'a>> {
        match shape(text) {
            Ok(local) => {
                Outcome::Ok(Address {
                    text,
                    local,
                })
            },
            // lint:allow(no-bare-result) reason: the private reader answers its reason as a plain `Result`; folded into an `Outcome` here.
            Err(why) => Outcome::Err(BadPin::Address(text, why)),
        }
    }

    /// The address as written.
    // lint:allow(no-bare-string) reason: borrowed from the caller's text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    pub const fn as_str(&self) -> &'a str {
        self.text
    }

    /// Whether it is the local shape, `file:///`, and not an https one.
    // lint:allow(no-bare-numeric, arvo-types-only) reason: a flag of the shape. FIXME(renki_config_s_booleans_port_to_arvo_s_bool): port to arvo's Bool.
    pub const fn is_local(&self) -> bool {
        self.local
    }

    /// The path: for an https address the text from the first `/` to the `?`
    /// or the end, and `/` where there is none; for a local one the absolute
    /// path.
    // lint:allow(no-bare-string) reason: borrowed from the caller's text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
    pub fn path(&self) -> &'a str {
        if self.local {
            return &self.text["file://".len() ..];
        }
        let rest = &self.text["https://".len() ..];
        match rest.find(['/', '?']) {
            Some(at) if rest.as_bytes()[at] == b'/' => {
                let path = &rest[at ..];
                path.find('?').map_or(path, |q| &path[.. q])
            },
            _ => "/",
        }
    }
}

impl fmt::Display for Address<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.text)
    }
}

text_kind!(Address, "address");

// lint:allow(no-bare-result, no-bare-string, no-bare-static-str, no-bare-numeric, arvo-types-only) reason: the private reader answers whether it is local or why not as a plain `Result` over text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
fn shape(text: &str) -> Result<bool, &'static str> {
    if text.chars().any(|c| c == ' ' || c.is_control()) {
        return Err(CONTROL);
    }
    let local = if text.starts_with("https://") {
        false
    } else if text.starts_with("file:") {
        true
    } else {
        return Err(SCHEME);
    };
    if text.contains('#') {
        return Err(FRAGMENT);
    }
    if local {
        file(&text["file:".len() ..])
    } else {
        https(&text["https://".len() ..])
    }
    .map(|()| local)
}

// lint:allow(no-bare-result, no-bare-string, no-bare-static-str) reason: the private reader of the part after `file:`. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
fn file(rest: &str) -> Result<(), &'static str> {
    if rest.starts_with("///") {
        if rest.contains('%') {
            return Err(FILE_PERCENT);
        }
        Ok(())
    } else if rest.starts_with("//") {
        Err(FILE_HOST)
    } else {
        Err(NOT_ABSOLUTE)
    }
}

// lint:allow(no-bare-result, no-bare-string, no-bare-static-str) reason: the private reader of the part after `https://`. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
fn https(rest: &str) -> Result<(), &'static str> {
    let end = rest.find(['/', '?']).unwrap_or(rest.len());
    let authority = &rest[.. end];
    if authority.contains('@') {
        return Err(USER_INFORMATION);
    }
    let (host, port) = if let Some(inner) = authority.strip_prefix('[') {
        let Some(close) = inner.find(']') else {
            return Err(NO_HOST);
        };
        let host = &inner[.. close];
        let after = &inner[close + 1 ..];
        let literal = !host.is_empty()
            && host
                .chars()
                .all(|c| c.is_ascii_hexdigit() || c == ':' || c == '.');
        if !literal {
            return Err(NO_HOST);
        }
        match after {
            "" => (host, None),
            _ => (host, Some(after.strip_prefix(':').ok_or(NO_HOST)?)),
        }
    } else {
        match authority.rsplit_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (authority, None),
        }
    };
    let name = !host.is_empty()
        && (authority.starts_with('[')
            || host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.'));
    if !name {
        return Err(NO_HOST);
    }
    match port {
        Some(p) if !is_port(p) => Err(PORT),
        _ => Ok(()),
    }
}

// lint:allow(no-bare-string, no-bare-numeric, arvo-types-only) reason: the private test of a port's text. FIXME(renki_config_s_strings_port_to_the_string_crate_s_str): port to Str.
fn is_port(text: &str) -> bool {
    text.len() <= 5
        && text.bytes().all(|b| b.is_ascii_digit())
        && matches!(text.parse::<u32>(), Ok(1 ..= 65535))
}
