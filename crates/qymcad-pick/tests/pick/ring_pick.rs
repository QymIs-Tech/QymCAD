//! A RING IS PICKED WHERE THE POINTER STANDS IN IT: a circle of radius 7.5 about the zero of the sketch with a hole of
//! radius 1.5 in it, on a sheet of 4 px per mm. A press in the hole takes the hole; in the ring - near the hole's edge
//! (1.5 mm = 6 px off it, within the reach of a curve), in its middle, near its own edge inside - and just outside its
//! edge, the ring. Reported behaviour: a ring of a sketch clicked near its hole took the hole, and the bosses
//! extruded of it came out as thin pins.

use qymcad_curve2::{Arc2, Contour, Curve, Sweep, TaggedEdge};
use qymcad_doc::{ContourRec, EntityUse, Id};
use qymcad_math::{Angle, Point2};
use qymcad_pick::{Hit, PickScope, SheetContour, WantKind, Wants, pick_sheet};

use crate::kit::{Board, NORMAL};

/// A press and the contour it takes.
struct Row {
    what: &'static str,
    /// How far from the centre, mm, along X.
    off: f64,
    /// The contour it takes.
    takes: Takes,
}

/// Which contour a press takes.
#[derive(Clone, Copy, Debug)]
enum Takes {
    /// The hole.
    Hole,
    /// The ring.
    Ring,
}

/// The contour of the whole circle of `radius` about the zero, drawn on `board` as `id`.
fn circle(board: &mut Board, radius: f64, id: Id<ContourRec>) -> SheetContour {
    let curve = Curve::Round(Arc2 { centre: Point2::ORIGIN, radius, start: Angle::ZERO, sweep: Sweep::Whole });
    let tag = board.curve(curve.clone(), EntityUse::Geometry);
    let outline = Contour::new(vec![TaggedEdge { curve, tag }]).expect("a closed circle");
    SheetContour { id, outline }
}

#[test]
fn a_ring_is_picked_wherever_the_pointer_stands_in_it_and_its_hole_only_inside_the_hole() {
    let mut board = Board::new();
    let ring_id: Id<ContourRec> = board.fresh();
    let hole_id: Id<ContourRec> = board.fresh();
    let ring = circle(&mut board, 7.5, ring_id);
    let hole = circle(&mut board, 1.5, hole_id);
    board.sketch.contours = vec![ring, hole];
    let rows = [
        Row { what: "in the hole", off: 0.5, takes: Takes::Hole },
        Row { what: "in the ring near the hole's edge", off: 3.0, takes: Takes::Ring },
        Row { what: "in the middle of the ring", off: 4.5, takes: Takes::Ring },
        Row { what: "in the ring near its edge", off: 7.3, takes: Takes::Ring },
        Row { what: "just outside the ring", off: 8.5, takes: Takes::Ring },
    ];
    let wants = Wants { kinds: vec![WantKind::Contour], scope: PickScope::InContext };
    let mut faults = Vec::new();
    for row in rows {
        let scene = board.scene();
        let at = board.pointer(Point2 { x: row.off, y: 0.0 });
        let wanted = match row.takes {
            Takes::Hole => hole_id,
            Takes::Ring => ring_id,
        };
        let got = pick_sheet(&scene, at, &wants, &NORMAL);
        let took = matches!(got, Some(Hit::Contour { contour, .. }) if contour == wanted);
        if !took {
            faults.push(format!("{}: {got:?}", row.what));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
