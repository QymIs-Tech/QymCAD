//! The regions of the contours of a sketch: the boundary of a contour, the nesting of contours in each other, the
//! parent of a glyph, and a point inside a region.

use super::{Box2, Contour, EntityRec, GlyphLoopAt, INSIDE, Id, Point2, Region};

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

/// What the nesting of the regions is read from, worked out once per region: the point that stands for it, the size
/// of its outer loop, and every hole of every region with its box. Asked of every region about every other, the
/// holes were laid as points and the areas summed again at every pair: 2.3 s a frame of a drag in a sketch of 973
/// curves, the whole frame but the solve. A region is asked only of the holes whose box holds its point.
pub(super) struct Nesting {
    /// The point just inside each region.
    pub(super) inside: Vec<Option<Point2>>,
    /// The size of each region's outer loop.
    pub(super) area: Vec<f64>,
    /// Every hole of every region.
    pub(super) holes: Vec<HoleAt>,
}

/// A hole of a region and its box: a hole holds a point only within its box.
pub(super) struct HoleAt {
    region: usize,
    hole: usize,
    bounds: Box2,
}

impl Nesting {
    pub(super) fn of(all: &[Region<Id<EntityRec>>]) -> Nesting {
        let holes = all
            .iter()
            .enumerate()
            .flat_map(|(region, r)| {
                r.holes.iter().enumerate().map(move |(hole, h)| HoleAt { region, hole, bounds: h.bounds() })
            })
            .collect();
        Nesting {
            inside: all.iter().map(|r| inner_point(&r.outer)).collect(),
            area: all.iter().map(|r| r.outer.signed_area().abs()).collect(),
            holes,
        }
    }

    /// The place of the region at `index` lies directly inside: the smallest region one of whose holes holds it, the
    /// first of equal ones in the order of the regions.
    pub(super) fn parent_of(&self, index: usize, all: &[Region<Id<EntityRec>>]) -> Option<usize> {
        let inside = (*self.inside.get(index)?)?;
        let at_point = Box2::of_points([inside]);
        let mut best: Option<usize> = None;
        for at in &self.holes {
            if at.region == index || best == Some(at.region) {
                continue;
            }
            if at.bounds != Box2::Empty && !at.bounds.meets(at_point) {
                continue;
            }
            let Some(hole) = all.get(at.region).and_then(|r| r.holes.get(at.hole)) else { continue };
            if !hole.contains(inside) {
                continue;
            }
            let area = |r: usize| self.area.get(r).copied().unwrap_or(f64::INFINITY);
            best = match best {
                Some(b) if area(b).total_cmp(&area(at.region)).then(b.cmp(&at.region)).is_le() => Some(b),
                Some(_) | None => Some(at.region),
            };
        }
        best
    }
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
