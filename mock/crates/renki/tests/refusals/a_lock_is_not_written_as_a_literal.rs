//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

// A lock is read, and not put together field by field.
use renki::{Locked, Reference, Revision};

fn lock(reference: Reference, commit: Revision) -> Locked {
    Locked {
        reference,
        url: String::new(),
        commit,
        tag: None,
        version: None,
    }
}

fn main() {}
