//! Phrases built with nested phrases: over generated trees of phrases, the flat form the SDK writes names only parts
//! after the part naming them, and reads back as the same tree.

use proptest::prelude::*;
use qymcad_plugin_sdk::wit::qymcad::plugin::types::{Arg, MessageKey, Phrase, PhrasePart};
use qymcad_plugin_sdk::words::own;

/// A phrase as a tree: its key, its text arguments, and the phrases nested in it, in that order.
#[derive(Clone, Debug, PartialEq)]
struct Tree {
    key: String,
    texts: Vec<String>,
    kids: Vec<Tree>,
}

fn tree() -> impl Strategy<Value = Tree> {
    let leaf = ("[a-z][a-z0-9-]{0,8}", proptest::collection::vec("\\PC{0,6}", 0..3)).prop_map(|(key, texts)| Tree {
        key,
        texts,
        kids: Vec::new(),
    });
    leaf.prop_recursive(4, 24, 3, |inner| {
        ("[a-z][a-z0-9-]{0,8}", proptest::collection::vec("\\PC{0,6}", 0..3), proptest::collection::vec(inner, 0..3))
            .prop_map(|(key, texts, kids)| Tree { key, texts, kids })
    })
}

/// The phrase of `tree`, built the way a plugin builds one.
fn phrase_of(tree: &Tree) -> Phrase {
    let mut phrase = Phrase::of(own(&tree.key));
    for (at, text) in tree.texts.iter().enumerate() {
        phrase = phrase.with(&format!("text-{at}"), Arg::Text(text.clone()));
    }
    for (at, kid) in tree.kids.iter().enumerate() {
        phrase = phrase.with_phrase(&format!("kid-{at}"), phrase_of(kid));
    }
    phrase
}

/// The tree a part of `phrase` stands for, reading its nested parts by their indices.
fn tree_of(part: &PhrasePart, parts: &[PhrasePart]) -> Tree {
    let MessageKey::Own(key) = &part.key else { panic!("every key here is the plugin's own") };
    let mut tree = Tree { key: key.clone(), texts: Vec::new(), kids: Vec::new() };
    for arg in &part.args {
        match &arg.value {
            Arg::Text(text) => tree.texts.push(text.clone()),
            Arg::Part(index) => {
                let index = usize::try_from(*index).expect("an index fits");
                tree.kids.push(tree_of(&parts[index], parts));
            }
            Arg::Count(_) | Arg::Length(_) | Arg::Angle(_) | Arg::Number(_) | Arg::Items(_) => {
                panic!("no argument of this kind is given: {arg:?}")
            }
        }
    }
    tree
}

/// The indices of `part`'s nested parts.
fn indices(part: &PhrasePart) -> Vec<usize> {
    part.args
        .iter()
        .filter_map(|arg| match arg.value {
            Arg::Part(index) => Some(usize::try_from(index).expect("an index fits")),
            Arg::Count(_) | Arg::Length(_) | Arg::Angle(_) | Arg::Number(_) | Arg::Text(_) | Arg::Items(_) => None,
        })
        .collect()
}

proptest! {
    #[test]
    fn a_nested_phrase_names_only_later_parts_and_reads_back_as_its_tree(tree in tree()) {
        let phrase = phrase_of(&tree);
        for index in indices(&phrase.head) {
            prop_assert!(index < phrase.parts.len(), "the head names part {} of {}", index, phrase.parts.len());
        }
        for (at, part) in phrase.parts.iter().enumerate() {
            for index in indices(part) {
                prop_assert!(index > at && index < phrase.parts.len(), "part {} names part {}", at, index);
            }
        }
        prop_assert_eq!(tree_of(&phrase.head, &phrase.parts), tree);
    }
}
