//--------------------------------------------------------------------------------------------------
// Copyright (c) 2026                   orgrinrt                 ort@hiisi.digital
// SPDX-License-Identifier: MPL-2.0     https://mozilla.org/MPL/2.0        contact@hiisi.digital
//--------------------------------------------------------------------------------------------------

//! `Literal::got` answers the shape a literal holds, which is what every kind
//! refuses a literal of another shape by, and what a kind of a tool's own
//! refuses it by in the crate's words.

mod common;
#[path = "common/doc.rs"]
mod doc;

use common::Toy;
use doc::doc;
use notko::{Maybe, Outcome};
use renki_config::{BadValue, Bool, Got, Int, Kind, Literal, PathText, PredicateName, Store, Text};

const TEXT: &str = "b = true\ni = 3\ns = \"x\"\nt = \"y\"\nl = [1, 2]\n";

const BOOL: Got<'static> = Literal::<Toy>::Bool(true).got();
const TEXT_X: Got<'static> = Literal::<Toy>::Str("x").got();

fn lit(key: &str) -> Literal<'static, Toy> {
    match Toy::get(&doc(TEXT), key) {
        Maybe::Is(l) => l,
        Maybe::Isnt => panic!("{key} is not in the text"),
    }
}

#[test]
fn each_shape_answers_its_own_got_and_a_text_carries_its_text() {
    assert_eq!(lit("b").got(), Got::Bool);
    assert_eq!(lit("i").got(), Got::Int);
    assert_eq!(lit("l").got(), Got::List);
    assert_eq!(lit("s").got(), Got::Text("x"));
    // two texts are two answers, and the shapes are told apart
    assert_ne!(lit("s").got(), lit("t").got());
    assert_ne!(lit("b").got(), lit("i").got());
    assert_ne!(lit("i").got(), lit("l").got());
}

#[test]
fn the_answer_is_settled_before_the_program_runs() {
    assert_eq!(BOOL, Got::Bool);
    assert_eq!(TEXT_X, Got::Text("x"));
}

/// Every literal in `others` is refused by `K` with what `Literal::got`
/// answers for it, and `good` is read.
fn refuses<K: Kind>(good: Literal<'static, Toy>, others: &[Literal<'static, Toy>]) {
    assert!(
        K::from_literal::<Toy>(good).is_ok(),
        "{} reads {good:?}",
        K::NAME
    );
    for lit in others {
        match K::from_literal::<Toy>(*lit) {
            Outcome::Err(bad) => {
                assert_eq!(bad.got(), lit.got(), "{} refusing {lit:?}", K::NAME);
                assert_eq!(bad.kind(), K::NAME);
                assert_eq!(bad.to_string(), format!("{} is not {}", lit.got(), K::NAME));
            },
            Outcome::Ok(_) => panic!("{} read {lit:?}", K::NAME),
        }
    }
}

#[test]
fn every_kind_refuses_a_literal_of_another_shape_by_what_it_holds() {
    let (b, i, s, l) = (lit("b"), lit("i"), lit("s"), lit("l"));
    refuses::<Bool>(b, &[i, s, l]);
    refuses::<Int>(i, &[b, s, l]);
    refuses::<Text>(s, &[b, i, l]);
    refuses::<PathText>(s, &[b, i, l]);
    refuses::<PredicateName>(s, &[b, i, l]);
}

#[test]
fn a_kind_of_a_tools_own_refuses_in_the_crates_words() {
    // what a consumer writes for a literal of the wrong shape
    fn mine(lit: Literal<'static, Toy>) -> Outcome<&'static str, BadValue<'static>> {
        match lit {
            Literal::Str(s) => Outcome::Ok(s),
            other => Outcome::Err(BadValue::new("mine", other.got())),
        }
    }
    assert_eq!(mine(lit("s")).unwrap(), "x");
    assert_eq!(
        mine(lit("i")).unwrap_err().to_string(),
        "an integer is not mine"
    );
    assert_eq!(
        mine(lit("b")).unwrap_err().to_string(),
        "a boolean is not mine"
    );
    assert_eq!(
        mine(lit("l")).unwrap_err().to_string(),
        "a list is not mine"
    );
}
