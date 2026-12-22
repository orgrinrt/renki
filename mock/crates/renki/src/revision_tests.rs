//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! What a rev's text is read as.

use super::*;

const C: &str = "0123456789abcdef0123456789abcdef01234567";

// Fails if a rev that is a full commit is kept as text, so that no row and no ask takes it, or a
// revision of one commit differs by where it came from.
#[test]
fn a_rev_that_is_a_full_commit_is_that_commit() {
    let Outcome::Ok(commit) = Commit::parse(C) else {
        panic!("{C} is a full commit");
    };
    let rev = Revision::as_written(C);
    assert_eq!(rev.commit(), Some(&commit));
    assert_eq!(rev, Revision::from(commit));
    assert_eq!((rev.as_str(), rev.to_string()), (C, C.to_string()));
}

// Fails if a rev that is no full commit is answered as one, or its text is changed.
#[test]
fn a_rev_that_is_no_full_commit_stays_as_written() {
    for text in ["abc1234", &C[.. 39], &C.to_uppercase(), "", "v1.2.3"] {
        let rev = Revision::as_written(text);
        assert_eq!(rev.commit(), None, "{text}");
        assert_eq!((rev.as_str(), rev.to_string()), (text, text.to_string()));
    }
}
