//! The spans and blocks the checks of the Markdown subset write their wanted answers with.

use qymcad_help::{Block, Cell, Face, Slant, Span, SpanLook, Weight};

/// Plain text.
pub(crate) fn plain(text: &str) -> Span {
    Span { text: text.to_owned(), look: SpanLook::default(), link: None }
}

/// Text with a look.
pub(crate) fn looks(text: &str, look: SpanLook) -> Span {
    Span { text: text.to_owned(), look, link: None }
}

pub(crate) const BOLD: SpanLook = SpanLook { weight: Weight::Bold, slant: Slant::Upright, face: Face::Prose };
pub(crate) const ITALIC: SpanLook = SpanLook { weight: Weight::Regular, slant: Slant::Italic, face: Face::Prose };
pub(crate) const CODE: SpanLook = SpanLook { weight: Weight::Regular, slant: Slant::Upright, face: Face::Code };

/// A cell of plain text.
pub(crate) fn cell(text: &str) -> Cell {
    Cell { spans: vec![plain(text)] }
}

/// One row: the text, the blocks.
pub(crate) struct Row {
    pub(crate) why: &'static str,
    pub(crate) markdown: &'static str,
    pub(crate) want: Vec<Block>,
}
