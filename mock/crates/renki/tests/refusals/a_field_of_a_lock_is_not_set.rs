//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

// A lock that was read holds what its reading checked. None of its fields is
// one a consumer sets, so what `Resolved::without_network` is handed is what a
// lock said.
use renki::{Locked, Reference, Revision};

fn set(lock: &mut Locked, commit: Revision, reference: Reference) {
    lock.commit = commit;
    lock.tag = None;
    lock.version = None;
    lock.url = String::new();
    lock.reference = reference;
}

fn main() {}
