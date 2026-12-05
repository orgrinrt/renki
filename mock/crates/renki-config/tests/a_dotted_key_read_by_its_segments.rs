//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! A dotted key read by its segments: `dotted::under`, `below`, `split` and
//! `first`, each answer and each case that must answer nothing.

use notko::Maybe;
use renki_config::dotted::{below, first, split, under};

#[test]
fn under_answers_the_rest_after_the_head_and_its_dot() {
    assert_eq!(
        under("git.pre-commit.0.run", "git"),
        Maybe::Is("pre-commit.0.run")
    );
    assert_eq!(
        under("git.pre-commit.0.run", "git.pre-commit"),
        Maybe::Is("0.run")
    );
}

#[test]
fn under_answers_an_empty_rest_for_the_head_itself() {
    assert_eq!(under("git.pre-commit", "git.pre-commit"), Maybe::Is(""));
}

#[test]
fn under_refuses_a_sibling_that_shares_the_head_s_bytes() {
    assert_eq!(under("gitx.a", "git"), Maybe::Isnt);
    assert_eq!(under("git-x", "git"), Maybe::Isnt);
}

#[test]
fn under_refuses_a_key_shorter_than_the_head_or_elsewhere() {
    assert_eq!(under("git", "git.pre-commit"), Maybe::Isnt);
    assert_eq!(under("claude.stop", "git"), Maybe::Isnt);
    assert_eq!(under("", "git"), Maybe::Isnt);
}

#[test]
fn under_the_empty_head_is_the_whole_key() {
    assert_eq!(under("git.pre-commit", ""), Maybe::Is("git.pre-commit"));
    assert_eq!(under("", ""), Maybe::Is(""));
}

#[test]
fn below_answers_only_a_key_strictly_under_the_head() {
    assert_eq!(
        below("meta.predicates.ci.env", "meta.predicates"),
        Maybe::Is("ci.env")
    );
    assert_eq!(below("meta.predicates", "meta.predicates"), Maybe::Isnt);
    assert_eq!(below("meta.predicatesx.ci", "meta.predicates"), Maybe::Isnt);
    assert_eq!(below("meta", "meta.predicates"), Maybe::Isnt);
}

#[test]
fn split_answers_the_first_segment_and_the_rest() {
    assert_eq!(split("git.pre-commit.0"), ("git", "pre-commit.0"));
    assert_eq!(split("git.pre-commit"), ("git", "pre-commit"));
}

#[test]
fn split_of_a_key_with_no_dot_is_the_key_and_nothing() {
    assert_eq!(split("git"), ("git", ""));
    assert_eq!(split(""), ("", ""));
}

#[test]
fn split_reads_a_leading_or_trailing_dot_as_an_empty_segment() {
    assert_eq!(split(".a"), ("", "a"));
    assert_eq!(split("a."), ("a", ""));
}

#[test]
fn first_answers_the_prefix_of_so_many_segments() {
    assert_eq!(first("git.pre-commit.0.run", 1), "git");
    assert_eq!(first("git.pre-commit.0.run", 2), "git.pre-commit");
    assert_eq!(first("git.pre-commit.0.run", 3), "git.pre-commit.0");
}

#[test]
fn first_of_as_many_segments_as_the_key_has_or_more_is_the_whole_key() {
    assert_eq!(first("git.pre-commit.0.run", 4), "git.pre-commit.0.run");
    assert_eq!(first("git.pre-commit.0.run", 9), "git.pre-commit.0.run");
}

#[test]
fn first_of_no_segments_is_empty() {
    assert_eq!(first("git.pre-commit", 0), "");
}

#[test]
fn every_answer_is_given_at_compile_time() {
    const UNDER: Maybe<&str> = under("a.b.c", "a");
    const BELOW: Maybe<&str> = below("a.b", "a.b");
    const SPLIT: (&str, &str) = split("a.b.c");
    const FIRST: &str = first("a.b.c", 2);
    assert_eq!(UNDER, Maybe::Is("b.c"));
    assert_eq!(BELOW, Maybe::Isnt);
    assert_eq!(SPLIT, ("a", "b.c"));
    assert_eq!(FIRST, "a.b");
}

#[test]
fn a_key_ending_in_a_dot_is_under_its_head_with_an_empty_rest() {
    assert_eq!(under("git.", "git"), Maybe::Is(""));
    assert_eq!(below("git.", "git"), Maybe::Isnt);
    assert_eq!(split("git."), ("git", ""));
    assert_eq!(first("git.", 1), "git");
}

#[test]
fn a_doubled_dot_reads_as_an_empty_segment() {
    assert_eq!(split("a..b"), ("a", ".b"));
    assert_eq!(under("a..b", "a"), Maybe::Is(".b"));
    assert_eq!(below("a..b", "a."), Maybe::Is("b"));
    assert_eq!(first("a..b", 1), "a");
    assert_eq!(first("a..b", 2), "a.");
}

#[test]
fn below_the_empty_head_is_every_key_but_the_empty_one() {
    assert_eq!(below("git.pre-commit", ""), Maybe::Is("git.pre-commit"));
    assert_eq!(below("git", ""), Maybe::Is("git"));
    assert_eq!(below("", ""), Maybe::Isnt);
}

#[test]
fn a_key_with_a_leading_dot_is_under_no_named_head() {
    assert_eq!(under(".git", "git"), Maybe::Isnt);
    assert_eq!(split(".git"), ("", "git"));
}
