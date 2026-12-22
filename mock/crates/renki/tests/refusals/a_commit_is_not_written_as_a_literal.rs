//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

// A commit is read from text and not put together, so none holds digits that
// were not checked.
use renki_config::Commit;

fn main() {
    let _ = Commit {
        digits: [b'g'; 64],
        len:    64,
    };
}
