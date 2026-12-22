//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! How often `pin` asks for the toolchain, which starts a `rustc`.

use super::*;

// Fails if the query looks for the engine it prints more than once where the look asks for the
// toolchain: the test below is run where each call of `rustc` is counted.
#[test]
fn a_query_asks_for_the_toolchain_once() {
    crate::test_fixtures::run_counting_rustc(
        "pin_query::tests::toolchain::the_queries_a_rustc_counts_its_calls_in",
    );
}

// Runs the queries of the test above where the calls are counted, and is no check where they are
// not.
#[test]
fn the_queries_a_rustc_counts_its_calls_in() {
    let Some(count) = crate::test_fixtures::rustc_calls() else {
        return;
    };
    let f = Fixture::new();
    let gone = f.gone();
    let bin = f.kept(&gone, "tag:v1");
    let at = f.at_url(Reference::Tag("v1".into()), &gone);
    // the fixture's own call makes the key the engine is kept under
    let before = count();
    let said = f.show(&at).unwrap();
    assert_eq!(field(&said, "from"), "before-lock");
    assert_eq!(field(&said, "engine"), bin);
    assert_eq!(count(), before + 1, "an engine from before a lock");
    f.lock(
        Reference::Tag("v1".into()),
        &gone,
        &"c".repeat(40),
        Some("v1"),
    );
    let said = f.show(&at).unwrap();
    assert_eq!(field(&said, "from"), "lock");
    assert_eq!(count(), before + 2, "a pin its lock holds");
}
