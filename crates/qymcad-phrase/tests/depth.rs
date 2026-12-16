//! The nesting depth of a phrase through its public door: every kind of argument counted, a phrase inside a list
//! counted as nested, and lists and phrases built to every depth up to past the bound answer that depth.

use qymcad_phrase::{Arg, DisplayName, Measure, Phrase, Precision, key};

/// An argument and the depth a phrase holding it alone has.
struct Row {
    arg: Arg,
    depth: usize,
}

#[test]
fn every_kind_of_argument_adds_the_depth_of_the_phrases_inside_it() {
    let measure = Measure { value: 1.0, precision: Precision::Whole };
    let inner = || Phrase::new(key!("inner"));
    let rows = [
        Row { arg: Arg::Count(3), depth: 1 },
        Row { arg: Arg::length(1.0), depth: 1 },
        Row { arg: Arg::Angle(1.0), depth: 1 },
        Row { arg: Arg::Clock(std::time::Duration::from_secs(83)), depth: 1 },
        Row { arg: Arg::Number(measure), depth: 1 },
        Row { arg: Arg::Text("a".into()), depth: 1 },
        Row { arg: Arg::Phrase(Box::new(inner())), depth: 2 },
        Row { arg: Arg::List(Vec::new()), depth: 1 },
        Row { arg: Arg::List(vec![Arg::Text("a".into()), Arg::Count(1)]), depth: 1 },
        Row { arg: Arg::names([DisplayName::Given("a".into()), DisplayName::Made(inner())]), depth: 2 },
        Row { arg: Arg::List(vec![Arg::List(vec![Arg::Phrase(Box::new(inner()))])]), depth: 2 },
    ];
    for row in rows {
        let phrase = Phrase::new(key!("outer")).with("x", row.arg.clone());
        assert_eq!(phrase.depth(), row.depth, "{:?}", row.arg);
    }
}

#[test]
fn a_phrase_nested_through_lists_and_phrases_by_turns_has_the_depth_of_its_phrases() {
    for levels in 0..20_usize {
        let mut phrase = Phrase::new(key!("inner"));
        for level in 0..levels {
            let arg = if level % 2 == 0 {
                Arg::List(vec![Arg::Text("a".into()), Arg::Phrase(Box::new(phrase))])
            } else {
                Arg::Phrase(Box::new(phrase))
            };
            phrase = Phrase::new(key!("outer")).with("x", arg);
        }
        assert_eq!(phrase.depth(), levels + 1, "{levels} levels");
    }
}
