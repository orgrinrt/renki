//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A manifest read off the disk with its layers.
//!
//! The rules are `renki-config`'s; this crate does the reading they need. It
//! is `#![no_std]` and allocates nothing: a file is read through the C library
//! into memory the caller gives, and the i/o is a [`Host`], which [`Unix`]
//! implements over the C library.
//!
//! # `unsafe`
//!
//! The crate uses `unsafe`, and allows it as a whole. Reading a file, listing a
//! directory, resolving a path, copying an environment variable and, with the
//! feature `processes`, running a shell all call the C library directly, with
//! no dependency in between, since the crate has no `std::fs`, and a call
//! across that boundary is `unsafe` in Rust. Every such call sits in the module
//! [`Unix`] lives in, which is the one place to read them.

#![no_std]
// The readme's `rust` blocks are compiled as doctests, so the usage a stranger
// copies is one the crate still accepts. On the crate root rather than on a
// carrier type, since a type would be one more name the design has to account
// for.
#![cfg_attr(doctest, doc = include_str!("../README.md"))]

#[cfg(not(any(
    target_os = "linux",
    target_os = "macos",
    target_os = "freebsd",
    target_os = "netbsd",
    target_os = "openbsd",
    target_os = "illumos"
)))]
compile_error!(
    "renki-manifest reads through the C library of linux, macOS, freebsd, netbsd, openbsd and \
     illumos, and has no `Host` for this target"
);

mod ambient;
mod bump;
mod checks;
mod dump;
mod entry;
mod host;
mod include;
mod layers;
mod manifest;
mod paths;
mod reader;
mod refusal;
mod room;
mod sizing;
mod toml;
mod unix;
mod writer;

pub use ambient::Ambient;
pub use entry::{TomlChildren, TomlEntry};
pub use host::Host;
pub use manifest::Manifest;
pub use refusal::{BadRead, Newline};
pub use room::{Room, Rooms, Shelf};
pub use toml::{
    Toml,
    TomlDocument,
    TomlItems,
    TomlKeys,
    TomlList,
    Unread,
    write_key,
    write_string,
};
pub use unix::Unix;
