//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

// Where a commit is wanted, text that spells one is not: it is read as a
// commit first, which is the one way to have one.
use renki::Revision;
use renki_config::Commit;

fn wants(_: Commit) {}

fn main() {
    let read = Commit::parse("0123456789abcdef0123456789abcdef01234567").unwrap();
    wants(read);
    let _ = Revision::from(read);
    wants("0123456789abcdef0123456789abcdef01234567");
}
