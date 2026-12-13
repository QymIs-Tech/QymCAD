//! The letters of a text as contours of its sketch. A text keeps its outlines for a height of 1 mm in its own frame
//! ([`qymcad_doc::TextRec`]); here every loop of a text whose letters are geometry is laid where the text stands
//! (scaled by its evaluated height, turned by its turn, moved to its start) and becomes a closed contour named by the
//! loop ([`GlyphOf`]), so a letter reaches a profile as a region. The inner loop of a letter (the hole of an `O`) names
//! the outer loop it lies in as its parent, as a circle inside a square does.
//!
//! The placing and scaling of a loop is the text door's ([`placed_loop`]), which also leaves out the pieces of no
//! length an outline closes with.

use qymcad_curve2::text::{TextPlace, placed_loop};
use qymcad_curve2::{Closure, Contour, TaggedEdge, Winding};
use qymcad_doc::{
    EntityUse, Evaluation, GlyphLoop, GlyphOf, SketchItem, SketchItemValue, SketchRec, TextRec, ValueKey,
};
use qymcad_math::{Length, tol};

use crate::SheetLine;

/// A loop of a text laid where the text stands.
pub(super) struct GlyphLoopAt {
    /// The loop it is.
    pub(super) of: GlyphOf,
    /// Its curves, running counter-clockwise.
    pub(super) contour: Contour<GlyphOf>,
}

/// Every loop of every geometry text of the sketch, laid where its text stands. A text whose height has no number
/// lays nothing: its fault is in the evaluation.
pub(super) fn text_loops(sketch: &SketchRec, evaluation: &Evaluation) -> Vec<GlyphLoopAt> {
    let mut out = Vec::new();
    for text in sketch.texts.iter().filter(|t| t.usage == EntityUse::Geometry) {
        if let Some(place) = text_place(sketch, text, evaluation) {
            out.extend(loops_of(text, place));
        }
    }
    out
}

/// WHERE A TEXT OF `sketch` IS WRITTEN: its height as `evaluation` holds it, the turn of its baseline and where it
/// starts. `None` while its height has no number. The one read of a text's place: the scene, the contours of its
/// letters and the ghost of a move carrying it go through it.
#[must_use]
pub fn text_place(sketch: &SketchRec, text: &TextRec, evaluation: &Evaluation) -> Option<TextPlace> {
    let key = ValueKey::SketchItem(SketchItemValue { sketch: sketch.id, item: SketchItem::TextHeight(text.id) });
    let height = evaluation.number(&key).ok()?;
    Some(TextPlace { height: Length::mm(height), turn: text.turn, at: text.at })
}

/// THE OUTLINES OF A TEXT WRITTEN AT `place`: each loop of `outlines` (traced for 1 mm at the text's own origin) laid
/// as one line through the points of its curves ([`placed_loop`]).
#[must_use]
pub fn text_lines(outlines: &[GlyphLoop], place: TextPlace) -> Vec<SheetLine> {
    outlines
        .iter()
        .map(|glyph| SheetLine {
            points: placed_loop(&glyph.curves, place).iter().flat_map(|curve| curve.polyline(tol::SAG_MAX)).collect(),
        })
        .collect()
}

/// The loops of one text written at `place` ([`placed_loop`]).
pub(super) fn loops_of(text: &TextRec, place: TextPlace) -> Vec<GlyphLoopAt> {
    let mut out = Vec::new();
    for (index, glyph) in text.outlines.iter().enumerate() {
        let Ok(outline) = u32::try_from(index) else {
            continue;
        };
        let of = GlyphOf { text: text.id, outline };
        let edges: Vec<TaggedEdge<GlyphOf>> =
            placed_loop(&glyph.curves, place).into_iter().map(|curve| TaggedEdge { curve, tag: of }).collect();
        let Ok(contour) = Contour::new(edges) else {
            continue;
        };
        if contour.closure() == Closure::Closed {
            out.push(GlyphLoopAt { of, contour: contour.canonical(Winding::CounterClockwise) });
        }
    }
    out
}
