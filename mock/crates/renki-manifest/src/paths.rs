//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A path as the reader names it, as text: a label is relative to the base's
//! directory unless it is absolute, and every `.`, `..` and link in it is
//! left for the file system to resolve.

use notko::Maybe;

/// Where the last `/` of `p` is.
fn last_slash(p: &[u8]) -> Maybe<usize> {
    match p.iter().rposition(|b| *b == b'/') {
        Some(i) => Maybe::Is(i),
        None => Maybe::Isnt,
    }
}

/// The directory `p` sits in: `/` for one under the root, empty for one with
/// no `/`.
pub(crate) fn dir_of(p: &[u8]) -> &[u8] {
    match last_slash(p) {
        Maybe::Is(0) => b"/",
        Maybe::Is(i) => &p[.. i],
        Maybe::Isnt => b"",
    }
}

/// The last segment of `p`.
pub(crate) fn base_of(p: &[u8]) -> &[u8] {
    match last_slash(p) {
        Maybe::Is(i) => &p[i + 1 ..],
        Maybe::Isnt => p,
    }
}

/// The parts of `name` joined under `dir`, as the reader writes it.
pub(crate) fn join2<'a>(dir: &'a [u8], name: &'a [u8]) -> [&'a [u8]; 3] {
    match dir {
        b"" => [b"", b"", name],
        b"/" => [b"/", b"", name],
        _ => [dir, b"/", name],
    }
}

/// An include entry joined to the directory of the file naming it, or the
/// entry itself where it is absolute.
pub(crate) fn join_label<'a>(dir: &'a [u8], rel: &'a [u8]) -> [&'a [u8]; 3] {
    if rel.first() == Some(&b'/') {
        return [b"", b"", rel];
    }
    join2(dir, rel)
}

/// Where a label is opened from, the base's directory being `bdir`.
pub(crate) fn open_of<'a>(bdir: &'a [u8], label: &'a [u8]) -> [&'a [u8]; 3] {
    if label.first() == Some(&b'/') || bdir.is_empty() {
        return [b"", b"", label];
    }
    join2(bdir, label)
}

/// Where the directory a label names is listed from; the base's own where it
/// is empty, which is `.` where the base has none.
pub(crate) fn listed_of<'a>(bdir: &'a [u8], dir: &'a [u8]) -> [&'a [u8]; 3] {
    match (dir, bdir) {
        (b"", b"") => [b"", b"", b"."],
        (b"", _) => [b"", b"", bdir],
        _ => open_of(bdir, dir),
    }
}

/// `parts` written into `into` one after another; how many bytes, or `Isnt`
/// where `into` is too short.
pub(crate) fn write(into: &mut [u8], parts: &[&[u8]]) -> Maybe<usize> {
    let mut at = 0;
    for part in parts {
        let Some(to) = into.get_mut(at .. at + part.len()) else {
            return Maybe::Isnt;
        };
        to.copy_from_slice(part);
        at += part.len();
    }
    Maybe::Is(at)
}

/// The length of `parts` joined.
pub(crate) fn len(parts: &[&[u8]]) -> usize {
    parts.iter().map(|p| p.len()).sum()
}
