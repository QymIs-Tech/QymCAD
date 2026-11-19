//! The edges of a reference body as a sheet shows them. The one job owned here: read one edge of a body the sketch
//! refers to (the face it lies on, a neighbour in the assembly) as a run of pieces on the sheet, each point also known
//! in the world, so the pick, the snap and the drawing take the one list.
//!
//! Reported behaviour: two projections of the same edges stood side by side, one for the snap and one for the click,
//! and the snap pulled the cursor to an edge the click could not take. Here the edges are one list of the
//! [`SheetSketch`](crate::SheetSketch), and both read it.

use qymcad_curve2::{Curve, Segment2};
use qymcad_doc::ItemRef;
use qymcad_math::{Point2, Point3, tol};
use qymcad_select::SubRef;

/// A point of a reference edge: where it lands on the sheet, and where it stands in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReferencePoint {
    /// The point projected onto the plane of the sketch, in sketch units.
    pub on_sheet: Point2,
    /// The point itself, in the world.
    pub in_world: Point3,
}

/// An edge of a body the sketch refers to, laid on the sheet as the run of its points. Derived by the maker of the
/// sheet from the scene, never stored.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetReference {
    /// The item shown the edge belongs to: the body, or the component it is seen through.
    pub item: ItemRef,
    /// The edge.
    pub edge: SubRef,
    /// Its points in order along it; a closed edge repeats its first point last.
    pub points: Vec<ReferencePoint>,
}

/// The place of a reference edge nearest a point of the sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ReferenceNear {
    /// On the sheet.
    pub(crate) on_sheet: Point2,
    /// In the world, between the two points of the piece it lies on.
    pub(crate) in_world: Point3,
}

impl SheetReference {
    /// The pieces of the edge on the sheet, each as a line with the two world points it runs between.
    pub(crate) fn pieces(&self) -> impl Iterator<Item = ReferencePiece> + '_ {
        self.points.windows(2).map(|pair| ReferencePiece { from: pair[0], to: pair[1] })
    }

    /// Whether the edge closes on itself: a closed edge has no end a point may snap to.
    pub(crate) fn is_closed(&self) -> bool {
        match (self.points.first(), self.points.last()) {
            (Some(first), Some(last)) => {
                self.points.len() > 2 && first.on_sheet.distance(last.on_sheet) <= tol::WELD.mm
            }
            (None, _) | (_, None) => false,
        }
    }

    /// The ends of an open edge on the sheet; none for a closed one.
    pub(crate) fn ends(&self) -> Vec<Point2> {
        if self.is_closed() {
            return Vec::new();
        }
        let mut out: Vec<Point2> = self.points.first().map(|p| p.on_sheet).into_iter().collect();
        if self.points.len() > 1 {
            out.extend(self.points.last().map(|p| p.on_sheet));
        }
        out
    }

    /// The place of the edge nearest `here`, a point of the sheet; `None` for an edge with no piece. The sheet is seen
    /// square on, so the place nearest on the sheet is the place nearest on the screen.
    pub(crate) fn nearest(&self, here: Point2) -> Option<ReferenceNear> {
        let mut best: Option<NearOnPiece> = None;
        for piece in self.pieces() {
            let line = piece.line();
            let found = line.nearest(here);
            let off = found.point.distance(here);
            if best.as_ref().is_none_or(|b| off < b.off) {
                let range = line.range();
                let run = range.to - range.from;
                let share = if run.abs() > tol::DIRECTION { (found.t - range.from) / run } else { 0.0 };
                best = Some(NearOnPiece {
                    off,
                    near: ReferenceNear {
                        on_sheet: found.point,
                        in_world: piece.from.in_world.lerp(piece.to.in_world, share),
                    },
                });
            }
        }
        best.map(|b| b.near)
    }
}

/// One piece of a reference edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ReferencePiece {
    pub(crate) from: ReferencePoint,
    pub(crate) to: ReferencePoint,
}

impl ReferencePiece {
    /// The piece on the sheet as a line.
    pub(crate) fn line(self) -> Curve {
        Curve::Line(Segment2 { from: self.from.on_sheet, to: self.to.on_sheet })
    }
}

/// A place nearest on one piece and how far it is.
struct NearOnPiece {
    off: f64,
    near: ReferenceNear,
}
