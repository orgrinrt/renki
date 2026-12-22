//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! What must not compile, pinned so a later loosening cannot restore it.

#[test]
fn a_lock_a_revision_and_a_commit_take_no_text_of_a_consumers() {
    let t = trybuild::TestCases::new();
    t.compile_fail("tests/refusals/*.rs");
}
