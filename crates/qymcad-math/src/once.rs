//! Things listed each once. The one job owned here: [`each_once`], in a time that grows with the list and not
//! with its square - a frame drawn over a drawing of 3236 curves picks some nine thousand things, and a list searched
//! for each of them held the window for seconds.

use std::collections::HashSet;
use std::hash::Hash;

/// `items`, each once, where it first comes.
#[must_use]
pub fn each_once<T: Copy + Eq + Hash>(items: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut seen = HashSet::new();
    items.into_iter().filter(|item| seen.insert(*item)).collect()
}
