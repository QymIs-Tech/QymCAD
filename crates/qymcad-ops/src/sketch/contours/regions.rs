//! The regions of the contours of a sketch: the boundary of a contour, the parent of a glyph, and a point inside a loop.

use super::{Contour, EntityRec, GlyphLoopAt, INSIDE, Id, Point2, Region};

/// The curves a contour is cut from, in order along it, each once.
pub(super) fn boundary(contour: &Contour<Id<EntityRec>>) -> Vec<Id<EntityRec>> {
    let mut out: Vec<Id<EntityRec>> = Vec::new();
    for edge in contour.edges() {
        if !out.contains(&edge.tag) {
            out.push(edge.tag);
        }
    }
    out
}

/// The place of the loop of a text the loop at `index` lies directly inside, among the loops of the same text: the
/// smallest that holds the whole of it. A loop that crosses another is no hole of it but a stroke over it, as a font
/// fills its glyphs (the non-zero rule): the bars of a "+" of a variable font lie one over the other, and the one whose
/// first edge started inside the other was cut out of it as a hole - a face the kernel built broken. Reported
/// behaviour: a cut through such a text cut some letters and not others and broke the body.
pub(super) fn glyph_parent(index: usize, all: &[GlyphLoopAt]) -> Option<usize> {
    let one = all.get(index)?;
    let inside = inner_point(&one.contour)?;
    let holds = |other: &GlyphLoopAt| other.contour.contains(inside) && other.contour.holds_whole(&one.contour);
    all.iter()
        .enumerate()
        .filter(|(at, other)| *at != index && other.of.text == one.of.text && holds(other))
        .min_by(|a, b| a.1.contour.signed_area().abs().total_cmp(&b.1.contour.signed_area().abs()))
        .map(|(at, _)| at)
}

/// The place of the smallest region of the curves whose outer loop holds a loop of a text: a letter written inside a
/// square lies in the square.
pub(super) fn region_around<T: Copy>(contour: &Contour<T>, all: &[Region<Id<EntityRec>>]) -> Option<usize> {
    let inside = inner_point(contour)?;
    all.iter()
        .enumerate()
        .filter(|(_, region)| region.outer.contains(inside))
        .min_by(|a, b| a.1.outer.signed_area().abs().total_cmp(&b.1.outer.signed_area().abs()))
        .map(|(at, _)| at)
}

/// A point just inside a counter-clockwise contour: off the middle of its first edge, to the left of its run.
fn inner_point<T: Copy>(contour: &Contour<T>) -> Option<Point2> {
    let edge = contour.edges().first()?;
    let range = edge.curve.range();
    let t = f64::midpoint(range.from, range.to);
    let way = edge.curve.tangent(t)?;
    Some(edge.curve.at(t) + way.get().left() * INSIDE)
}
