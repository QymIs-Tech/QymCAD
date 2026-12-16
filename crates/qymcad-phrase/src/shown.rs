//! The words a phrase is read as, behind a trait: the program reads them out of its catalogue, a check reads a phrase
//! as its key, and every reader of words below the interface - a tool comparing names, a post writing a name into a
//! program - reads them through it. The one job owned here: the door of the words, so no crate holds a second one.

use std::sync::Arc;

use crate::{DisplayName, Phrase};

/// The words the person reads a phrase as, in the language chosen: what a tool compares a name it offers with the names
/// the tree shows, and what a post writes a name into a program in. Implemented by the program over its catalogue.
pub trait ShownWords {
    /// The words of `phrase`.
    fn say(&self, phrase: &Phrase) -> String;

    /// The words of the shown name `name`: a name typed as it is, a name the program made as [`ShownWords::say`] says
    /// its phrase - what a name a tool offers or searches for is compared with, and what a file is written with.
    fn name(&self, name: &DisplayName) -> String {
        name.said(&|phrase| self.say(phrase))
    }

    /// The same words owned, for a job off the window's thread: a program of a machine is written there with them.
    fn owned(&self) -> Arc<dyn ShownWords + Send + Sync>;
}

/// The words of a program that holds no catalogue (a check): a phrase is read as its key and arguments written out, so
/// two phrases read alike exactly when they are equal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NoWords;

impl ShownWords for NoWords {
    fn say(&self, phrase: &Phrase) -> String {
        format!("{phrase:?}")
    }

    fn owned(&self) -> Arc<dyn ShownWords + Send + Sync> {
        Arc::new(*self)
    }
}
