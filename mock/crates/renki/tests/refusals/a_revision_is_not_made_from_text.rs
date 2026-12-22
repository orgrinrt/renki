//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

// A revision is a full commit, or a rev the launcher read out of a pin. Text a
// consumer holds is neither.
use renki::Revision;

fn main() {
    let _ = Revision::as_written("0123456789abcdef0123456789abcdef01234567");
    let _ = Revision::from("0123456789abcdef0123456789abcdef01234567");
}
