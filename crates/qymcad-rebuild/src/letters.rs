//! The letters of a text as the loops of a profile. A text keeps its outlines traced for a height of 1 mm at its own
//! origin ([`qymcad_doc::TextRec`]); a contour of a letter names its loop ([`GlyphOf`]) instead of curves of the
//! sketch. The one job owned here is "the loop a contour of a letter stands for, where the text stands": laid by the
//! one text door ([`placed_loop`]) at the evaluated height, its turn and its start, so the rebuild reads the very loops
//! the sketch's contours were found from.
//!
//! Each edge of a letter carries the text and its place among the curves of the text's outlines: the side faces a
//! letter grows are named after them, so a face of a letter keeps its name while the text keeps its string.

use qymcad_curve2::text::{TextPlace, placed_loop};
use qymcad_curve2::{Contour, TaggedEdge, Winding};
use qymcad_doc::{
    AnyId, ContourAsked, ContourRec, GlyphOf, Id, Refusal, RefusalPlace, SketchItem, SketchItemValue, SketchRec,
    TextRec, ValueKey,
};
use qymcad_kernel_port::EntityKey;
use qymcad_math::Length;

use crate::RebuildRefusal;
use crate::ctx::Ctx;

/// An edge of a letter: the text and the edge's place among the curves of the text's outlines, counted over every loop
/// before its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct LetterEdge {
    /// The text.
    pub(crate) text: Id<TextRec>,
    /// The place of the edge.
    pub(crate) place: u32,
}

impl LetterEdge {
    /// The key the side face grown from this edge is named after: the text's, as a curve's is the curve's.
    pub(crate) fn key(self) -> EntityKey {
        EntityKey::from_bits(self.text.raw())
    }
}

/// The loop the letter contour `contour` stands for, laid where its text stands and running counter-clockwise.
pub(crate) fn letter_loop(
    ctx: &Ctx<'_>,
    sketch: &SketchRec,
    contour: Id<ContourRec>,
    glyph: GlyphOf,
) -> Result<Contour<LetterEdge>, Refusal> {
    let refused = || RebuildRefusal::ContourNotRegion { contour }.at(RefusalPlace::Record(AnyId::Contour(contour)));
    let text = sketch.texts.get(glyph.text).ok_or_else(refused)?;
    let key = ValueKey::SketchItem(SketchItemValue { sketch: sketch.id, item: SketchItem::TextHeight(text.id) });
    let height = ctx.value(&key)?;
    let at = usize::try_from(glyph.outline).map_err(|_| refused())?;
    let outline = text.outlines.get(at).ok_or_else(refused)?;
    let before: usize = text.outlines.iter().take(at).map(|l| l.curves.len()).sum();
    let place = TextPlace { height: Length::mm(height), turn: text.turn, at: text.at };
    let edges = placed_loop(&outline.curves, place)
        .into_iter()
        .enumerate()
        .map(|(index, curve)| TaggedEdge {
            curve,
            tag: LetterEdge { text: text.id, place: qymcad_value::count32(before + index) },
        })
        .collect();
    let laid = Contour::new(edges).map_err(|_| refused())?;
    if laid.closure() != qymcad_curve2::Closure::Closed {
        return Err(refused());
    }
    Ok(laid.canonical(Winding::CounterClockwise))
}

/// The letter contours lying directly inside `contour`: the inner loops of a letter (the hole of an `O`), or the
/// letters written inside a contour of curves, while still usable ([`SketchRec::usable_contours`]): a letter whose text
/// is a construction aid is no hole. Each is left out of the region of `contour`, as a circle inside a square is.
pub(crate) fn letters_inside(sketch: &SketchRec, contour: Id<ContourRec>) -> Vec<LetterChild> {
    sketch
        .usable_contours(ContourAsked::Region)
        .filter(|c| c.parent == Some(contour))
        .filter_map(|c| c.glyph.map(|glyph| LetterChild { contour: c.id, glyph }))
        .collect()
}

/// A letter contour lying directly inside another contour.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LetterChild {
    /// The contour.
    pub(crate) contour: Id<ContourRec>,
    /// The loop it names.
    pub(crate) glyph: GlyphOf,
}
