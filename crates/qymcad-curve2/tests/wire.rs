//! The profile wire: every curve kind written into its record and read back as the same curve, the roles carried
//! edge by edge, the holes kept apart from the outer loop, and a malformed spline record refused.

use core::f64::consts::{FRAC_PI_2, PI};

use qymcad_curve2::wire::{
    EdgeRole, EdgeShape, ProfileWire, SplineRecord, WIRE_VERSION, WireEdge, WirePoint, encode, encode_curves,
};
use qymcad_curve2::{Arc2, BSpline, Closure, Contour, Curve, EllipseArc2, Segment2, Sweep, TaggedEdge};
use qymcad_math::{Angle, Point2, Vec2, tol};

#[macro_use]
#[expect(dead_code, reason = "each probe of the curves takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;

/// An outer loop of every open kind: a line, a counter-clockwise half circle, the upper half of an ellipse and a spline
/// back to the start; tagged 0 to 3.
fn outer() -> Contour<u32> {
    let bump = Curve::Round(Arc2 {
        centre: p!(10.0, 5.0),
        radius: 5.0,
        start: Angle::radians(-FRAC_PI_2),
        sweep: Sweep::Part(Angle::radians(PI)),
    });
    // The upper half of the ellipse about (5, 10) with semi-axes 5 and 2: from (10, 10) through (5, 12) to (0, 10).
    let cap = Curve::Oval(EllipseArc2 {
        centre: p!(5.0, 10.0),
        major: Vec2 { x: 5.0, y: 0.0 },
        minor: Vec2 { x: 0.0, y: 2.0 },
        start: Angle::ZERO,
        sweep: Sweep::Part(Angle::radians(PI)),
    });
    let poles = vec![p!(0.0, 10.0), p!(-3.0, 7.0), p!(-3.0, 3.0), p!(0.0, 0.0)];
    let back = Curve::Spline(
        BSpline::new(vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0], poles, Closure::Open).expect("a Bezier"),
    );
    let curves = vec![Curve::Line(Segment2 { from: p!(0.0, 0.0), to: p!(10.0, 0.0) }), bump, cap, back];
    let edges = (0..4_u32).zip(curves).map(|(tag, curve)| TaggedEdge { curve, tag }).collect();
    Contour::new(edges).expect("the outer loop closes")
}

/// Two holes: a whole circle and a whole ellipse, tagged 10 and 11.
fn holes() -> Vec<Contour<u32>> {
    let circle = Curve::Round(Arc2 { centre: p!(3.0, 3.0), radius: 1.0, start: Angle::ZERO, sweep: Sweep::Whole });
    let oval = Curve::Oval(EllipseArc2 {
        centre: p!(6.0, 6.0),
        major: Vec2 { x: 0.0, y: 1.5 },
        minor: Vec2 { x: -0.5, y: 0.0 },
        start: Angle::ZERO,
        sweep: Sweep::Whole,
    });
    vec![
        Contour::new(vec![TaggedEdge { curve: circle, tag: 10 }]).expect("a circle"),
        Contour::new(vec![TaggedEdge { curve: oval, tag: 11 }]).expect("an ellipse"),
    ]
}

/// An edge as written and the edge it was written from.
struct Written<'a> {
    record: &'a WireEdge,
    source: &'a TaggedEdge<u32>,
}

impl Written<'_> {
    /// True when the record reads back as the source's curve: every one of 33 places of the source lies on the curve
    /// read back, and the two run between the same ends.
    fn reads_back(&self) -> bool {
        let Ok(read) = self.record.curve() else { return false };
        let source = &self.source.curve;
        let range = source.range();
        let on = (0..=32).all(|k| {
            let q = source.at(range.from + f64::from(k) / 32.0 * (range.to - range.from));
            read.nearest(q).point.distance(q) <= tol::SAME_POINT.mm
        });
        let ends = match (source.ends(), read.ends()) {
            (Some(a), Some(b)) => {
                a.start.distance(b.start) <= tol::SAME_POINT.mm && a.end.distance(b.end) <= tol::SAME_POINT.mm
            }
            (None, None) => true,
            (Some(_), None) | (None, Some(_)) => false,
        };
        on && ends
    }
}

fn role_of(edge: &TaggedEdge<u32>) -> EdgeRole {
    EdgeRole::Named { face: edge.tag + 100 }
}

#[test]
fn every_curve_kind_reads_back_from_its_record_with_its_role() {
    let outer = outer();
    let holes = holes();
    let wire: ProfileWire = encode(&outer, &holes, &role_of);
    assert_eq!(wire.version(), WIRE_VERSION);
    assert_eq!(wire.holes().len(), 2);
    let loops = core::iter::once((wire.outer(), &outer)).chain(wire.holes().iter().zip(&holes));
    for (written, source) in loops {
        assert_eq!(written.edges.len(), source.edges().len());
        for (record, edge) in written.edges.iter().zip(source.edges()) {
            assert!(Written { record, source: edge }.reads_back(), "edge {} reads back as another curve", edge.tag);
            assert_eq!(record.role, role_of(edge));
        }
    }
    let kinds: Vec<&str> = wire
        .outer()
        .edges
        .iter()
        .chain(wire.holes().iter().flat_map(|h| h.edges.iter()))
        .map(|e| match e.shape {
            EdgeShape::Segment(_) => "segment",
            EdgeShape::Arc(_) => "arc",
            EdgeShape::Circle(_) => "circle",
            EdgeShape::Oval(_) => "oval",
            EdgeShape::Spline(_) => "spline",
        })
        .collect();
    assert_eq!(kinds, vec!["segment", "arc", "oval", "spline", "circle", "oval"]);
}

#[test]
fn a_profile_from_no_sketch_is_positional_and_has_no_holes() {
    let groove = qymcad_curve2::thread::ThreadSpec::default().geometry().groove;
    let wire = encode_curves(&groove);
    assert_eq!(wire.holes(), []);
    assert_eq!(wire.outer().edges.len(), groove.len());
    assert!(wire.outer().edges.iter().all(|e| e.role == EdgeRole::Positional));
}

#[test]
fn a_spline_record_that_is_no_clamped_cubic_is_refused() {
    let point = |x: f64| WirePoint { x, y: 0.0 };
    let short = WireEdge {
        shape: EdgeShape::Spline(SplineRecord {
            poles: vec![point(0.0), point(1.0), point(2.0), point(3.0)],
            knots: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
            closure: Closure::Open,
        }),
        role: EdgeRole::Positional,
    };
    assert!(short.curve().is_err());
}
