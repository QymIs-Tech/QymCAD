//! What the program writes into an article from its own tables: the sections of the settings, the keys, the gestures
//! of the mouse. The one job owned here: put such blocks after the written text of the article they belong to.
//!
//! A list typed into an article goes stale the first time a setting or a key is added, and nothing tells: the article
//! keeps describing last year's program. So the program builds these blocks from the very tables its window is made
//! of, and the help only places them; it knows no setting, key or gesture itself.

use crate::{Article, ArticleId, Block, Span, SpanLook};

/// Blocks the program built for one article.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Generated {
    /// The article they belong to.
    pub article: ArticleId,
    /// The blocks, in order.
    pub blocks: Vec<Block>,
}

impl Article<'_> {
    /// The blocks of the text, then every generated block of this article, in the order given. Generated blocks of
    /// other articles are left out.
    #[must_use]
    pub fn blocks_with(&self, generated: &[Generated]) -> Vec<Block> {
        let mut blocks = self.blocks();
        for more in generated.iter().filter(|more| more.article == self.entry.id) {
            blocks.extend(more.blocks.iter().cloned());
        }
        blocks
    }
}

impl Span {
    /// Ordinary text.
    #[must_use]
    pub fn plain(text: &str) -> Span {
        Span { text: text.to_owned(), look: SpanLook::default(), link: None }
    }

    /// Text set as code: a key, a name typed as it stands.
    #[must_use]
    pub fn code(text: &str) -> Span {
        Span { text: text.to_owned(), look: SpanLook { face: crate::Face::Code, ..SpanLook::default() }, link: None }
    }
}
