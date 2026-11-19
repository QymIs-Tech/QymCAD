//! A PICK TAKES ONLY WHAT IS DRAWN: a curve is caught on itself and nowhere it does not run - an arc not where the cut
//! half of its circle had been, a line not on its straight past its end, a spline not past its last node. Reported
//! behaviour: a trimmed arc was caught where its cut half had been.

use qymcad_curve2::{Arc2, BSpline, Closure, Curve, EllipseArc2, Segment2, SplineThrough, Sweep};
use qymcad_doc::{EntityRec, EntityUse, Id};
use qymcad_math::{Angle, Point2, Vec2};
use qymcad_pick::{Hit, SketchHit, SketchKind, pick_sheet};

use crate::kit::{Board, NORMAL, sheet_wants};

/// How far round an arc a place must stand, degrees, to be taken for on it or for clear of it: the reach of a curve,
/// 8 px, is 2 mm at 4 px per mm, which a radius of 10 spans in 11.5 deg; past 20 deg of either end a place on the
/// circle stands 3.5 mm or more from the arc.
const CLEAR_DEG: f64 = 20.0;

/// A place the pointer stands at and the curve it must take there, or none.
struct Place {
    what: &'static str,
    at: Point2,
    takes: Option<Id<EntityRec>>,
}

/// The curve the pick takes at `at`, wishing only for curves.
fn curve_under(board: &Board, at: Point2) -> Option<Id<EntityRec>> {
    let hit = pick_sheet(&board.scene(), board.pointer(at), &sheet_wants(&[SketchKind::Curve]), &NORMAL);
    let Some(Hit::Sketch { sketch: _, hit: SketchHit::Curve { curve, at: _ } }) = hit else { return None };
    Some(curve)
}

/// Every place of `places` the pick answers otherwise.
fn faults_of(board: &Board, places: &[Place]) -> Vec<String> {
    places
        .iter()
        .filter_map(|place| {
            let got = curve_under(board, place.at);
            let want = place.takes;
            (got != want).then(|| format!("{} at {:?}: took {got:?}, want {want:?}", place.what, place.at))
        })
        .collect()
}

#[test]
fn a_click_past_a_curve_does_not_take_it() {
    // the released case: the upper half of a circle of R 10, the line along its diameter from (-20, 0) to (20, 0)
    let mut released = Board::new();
    let arc = released.curve(
        Curve::Round(Arc2 {
            centre: Point2::ORIGIN,
            radius: 10.0,
            start: Angle::ZERO,
            sweep: Sweep::Part(Angle::degrees(180.0)),
        }),
        EntityUse::Geometry,
    );
    released.curve(Curve::Line(Segment2 { from: p!(-20.0, 0.0), to: p!(20.0, 0.0) }), EntityUse::Geometry);
    let mut faults = faults_of(
        &released,
        &[
            Place { what: "the top of the arc", at: p!(0.0, 10.0), takes: Some(arc) },
            Place { what: "where the cut half had been", at: p!(0.0, -10.0), takes: None },
        ],
    );
    // every other kind, each far from the others: a line, a spline, a whole circle
    let mut kinds = Board::new();
    let line = kinds.curve(Curve::Line(Segment2 { from: p!(200.0, 0.0), to: p!(220.0, 0.0) }), EntityUse::Geometry);
    let nodes = vec![p!(300.0, 0.0), p!(310.0, 8.0), p!(320.0, 0.0)];
    let through = SplineThrough { nodes, handles: Vec::new(), closure: Closure::Open };
    let spline = kinds
        .curve(Curve::Spline(BSpline::through(&through).expect("a spline through three nodes")), EntityUse::Geometry);
    let circle = kinds.curve(
        Curve::Round(Arc2 { centre: p!(400.0, 0.0), radius: 10.0, start: Angle::ZERO, sweep: Sweep::Whole }),
        EntityUse::Geometry,
    );
    faults.extend(faults_of(
        &kinds,
        &[
            Place { what: "the middle of the line", at: p!(210.0, 0.0), takes: Some(line) },
            Place { what: "the straight of the line 10 past its end", at: p!(230.0, 0.0), takes: None },
            Place { what: "the middle node of the spline", at: p!(310.0, 8.0), takes: Some(spline) },
            Place { what: "10 past the last node of the spline", at: p!(330.0, 0.0), takes: None },
            Place { what: "the bottom of the whole circle", at: p!(400.0, -10.0), takes: Some(circle) },
            Place { what: "the centre of the whole circle", at: p!(400.0, 0.0), takes: None },
        ],
    ));
    assert!(faults.is_empty(), "{faults:#?}");
}

/// An arc cut from a whole circle or ellipse: the whole curve, where the arc starts on it and how far it runs.
struct Cut {
    what: &'static str,
    whole: Curve,
    start: Angle,
    sweep: Sweep,
}

impl Cut {
    /// The arc as drawn.
    fn arc(&self) -> Curve {
        match &self.whole {
            Curve::Round(circle) => Curve::Round(Arc2 { start: self.start, sweep: self.sweep, ..*circle }),
            Curve::Oval(ellipse) => Curve::Oval(EllipseArc2 { start: self.start, sweep: self.sweep, ..*ellipse }),
            Curve::Line(_) | Curve::Spline(_) => self.whole.clone(),
        }
    }

    /// The place of the whole curve at the (eccentric) angle `deg`; `None` for a curve with no angle.
    fn at(&self, deg: f64) -> Option<Point2> {
        let turn = deg.to_radians();
        match &self.whole {
            Curve::Round(circle) => Some(circle.centre + Vec2::at_heading(Angle::radians(turn)) * circle.radius),
            Curve::Oval(ellipse) => Some(ellipse.centre + ellipse.major * turn.cos() + ellipse.minor * turn.sin()),
            Curve::Line(_) | Curve::Spline(_) => None,
        }
    }
}

/// How many places are generated round the whole curve: one every 15 deg.
const STEPS: u32 = 24;

#[test]
fn places_round_the_whole_curve_of_an_arc_are_taken_only_where_the_arc_runs() {
    let cuts = [
        Cut {
            what: "a third of a circle of R 10 from 30 deg",
            whole: Curve::Round(Arc2 { centre: Point2::ORIGIN, radius: 10.0, start: Angle::ZERO, sweep: Sweep::Whole }),
            start: Angle::degrees(30.0),
            sweep: Sweep::Part(Angle::degrees(120.0)),
        },
        Cut {
            what: "the upper half of an ellipse of 20 by 10 about (100, 0)",
            whole: Curve::Oval(EllipseArc2 {
                centre: p!(100.0, 0.0),
                major: Vec2 { x: 20.0, y: 0.0 },
                minor: Vec2 { x: 0.0, y: 10.0 },
                start: Angle::ZERO,
                sweep: Sweep::Whole,
            }),
            start: Angle::ZERO,
            sweep: Sweep::Part(Angle::degrees(180.0)),
        },
    ];
    let mut faults = Vec::new();
    for cut in &cuts {
        let mut board = Board::new();
        let id = board.curve(cut.arc(), EntityUse::Geometry);
        let runs = match cut.sweep {
            Sweep::Part(angle) => angle.to_degrees(),
            Sweep::Whole => 360.0,
        };
        let mut places = Vec::new();
        for step in 0..STEPS {
            let deg = f64::from(step) * 360.0 / f64::from(STEPS);
            let Some(at) = cut.at(deg) else { continue };
            // how far past the start the place stands, round the way the arc runs, 0..360 deg
            let along = (deg - cut.start.to_degrees()).rem_euclid(360.0);
            if (CLEAR_DEG..=runs - CLEAR_DEG).contains(&along) {
                places.push(Place { what: cut.what, at, takes: Some(id) });
            } else if (runs + CLEAR_DEG..=360.0 - CLEAR_DEG).contains(&along) {
                places.push(Place { what: cut.what, at, takes: None });
            }
        }
        faults.extend(faults_of(&board, &places));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
