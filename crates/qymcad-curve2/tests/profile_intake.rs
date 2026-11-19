//! What a profile hands the kernel, read on this side of the wire: a curved profile is one edge a curve, never a
//! segment of its laid points - an ellipse 10 by 5 alone, half of it closed by a line, a closed spline of four nodes, a
//! spline of five nodes closed by a line, and the ring between an ellipse and its offset by 3; each region is encoded
//! as many edges as it has curves, each of the kind of its curve, and the ring holds the area between its curves.
//! Two rectangles side by side, or overlapping, picked together are one region by their union.

use core::f64::consts::PI;

use qymcad_curve2::arrange::{Region, regions};
use qymcad_curve2::boolean2::{Op, Operands, apply};
use qymcad_curve2::wire::{EdgeRole, EdgeShape, encode};
use qymcad_curve2::{Closure, Contour, Curve, EllipseArc2, Offset, OffsetSide, Segment2, Sweep, TaggedEdge};
use qymcad_math::{Angle, Length, Point2, Span2, Vec2, tol};

#[macro_use]
#[path = "common/line.rs"]
mod line;
#[macro_use]
#[expect(dead_code, reason = "each probe of the curves takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
use kit::{points, spline, tagged};

fn ellipse(sweep: Sweep) -> Curve {
    Curve::Oval(EllipseArc2 {
        centre: Point2::ORIGIN,
        major: Vec2 { x: 10.0, y: 0.0 },
        minor: Vec2 { x: 0.0, y: 5.0 },
        start: Angle::ZERO,
        sweep,
    })
}

/// The kind of a curve, and of the record it is encoded as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Line,
    Round,
    Oval,
    Spline,
}

fn kind_of(curve: &Curve) -> Kind {
    match curve {
        Curve::Line(_) => Kind::Line,
        Curve::Round(_) => Kind::Round,
        Curve::Oval(_) => Kind::Oval,
        Curve::Spline(_) => Kind::Spline,
    }
}

fn kind_of_record(shape: &EdgeShape) -> Kind {
    match shape {
        EdgeShape::Segment(_) => Kind::Line,
        EdgeShape::Arc(_) | EdgeShape::Circle(_) => Kind::Round,
        EdgeShape::Oval(_) => Kind::Oval,
        EdgeShape::Spline(_) => Kind::Spline,
    }
}

/// What is wrong with the wire of `region` against the curves it was found from: an edge a curve, of its kind.
fn wire_faults(region: &Region<usize>, curves: usize) -> Option<String> {
    let wire = encode(&region.outer, &region.holes, &|_: &TaggedEdge<usize>| EdgeRole::Positional);
    let edges: Vec<&EdgeShape> =
        std::iter::once(wire.outer()).chain(wire.holes()).flat_map(|lp| lp.edges.iter().map(|e| &e.shape)).collect();
    let wanted: Vec<Kind> = std::iter::once(&region.outer)
        .chain(&region.holes)
        .flat_map(|c| c.edges().iter().map(|e| kind_of(&e.curve)))
        .collect();
    let got: Vec<Kind> = edges.iter().copied().map(kind_of_record).collect();
    (edges.len() != curves || got != wanted).then(|| format!("{} edges of {got:?} for {curves} curves", edges.len()))
}

/// A profile of the table: its curves and the area of its one region.
struct Profile {
    name: &'static str,
    curves: Vec<Curve>,
    area: Option<f64>,
}

#[test]
fn a_curved_profile_is_one_edge_a_curve() {
    let profiles = [
        Profile { name: "an ellipse", curves: vec![ellipse(Sweep::Whole)], area: Some(PI * 50.0) },
        Profile {
            name: "half an ellipse closed by a line",
            curves: vec![ellipse(Sweep::Part(Angle::HALF_TURN)), line!(p!(-10.0, 0.0) => p!(10.0, 0.0))],
            area: Some(PI * 25.0),
        },
        Profile {
            name: "a closed spline of four nodes",
            curves: vec![spline(points(&[[12.0, 0.0], [0.0, 7.0], [-10.0, 0.0], [0.0, -6.0]]), Closure::Closed)],
            area: None,
        },
        Profile {
            name: "a spline of five nodes closed by a line",
            curves: vec![
                spline(points(&[[-10.0, 0.0], [-6.0, 5.0], [0.0, 7.0], [6.0, 4.0], [10.0, 0.0]]), Closure::Open),
                line!(p!(10.0, 0.0) => p!(-10.0, 0.0)),
            ],
            area: None,
        },
    ];
    let mut failures = Vec::new();
    for profile in profiles {
        let count = profile.curves.len();
        let found = regions(&tagged(profile.curves), tol::WELD);
        let [region] = found.list.as_slice() else {
            failures.push(format!("{}: {} regions", profile.name, found.list.len()));
            continue;
        };
        failures.extend(wire_faults(region, count).map(|why| format!("{}: {why}", profile.name)));
        if let Some(area) = profile.area
            && (region.outer.signed_area() - area).abs() > 1e-3 * area
        {
            failures.push(format!("{}: an area of {}, not {area}", profile.name, region.outer.signed_area()));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_wall_between_an_ellipse_and_its_offset_is_an_edge_a_curve() {
    let inner = ellipse(Sweep::Whole);
    let outwards = Offset { distance: Length::mm(3.0), side: OffsetSide::Right };
    let outer = inner.offset(outwards).expect("an offset outwards");
    let pieces = outer.len();
    let mut curves = vec![inner];
    curves.extend(outer.iter().cloned());
    let found = regions(&tagged(curves), tol::WELD);
    let ring = found.list.iter().find(|r| r.holes.len() == 1).expect("the ring between the two");
    assert_eq!(wire_faults(ring, pieces + 1), None);
    let inside = Contour::new(outer.into_iter().map(|curve| TaggedEdge { curve, tag: 0_usize }).collect())
        .expect("the offset is a loop");
    let want = inside.signed_area().abs() - PI * 50.0;
    let got = ring.outer.signed_area() - ring.holes[0].signed_area().abs();
    assert!((got - want).abs() < 5e-3 * want, "the ring holds {got}, not {want}");
}

/// The sides of a rectangle, tagged by `tag`.
fn rect(span: Span2, tag: usize) -> Contour<usize> {
    let Span2 { min: low, max: high } = span;
    let c = [low, p!(high.x, low.y), high, p!(low.x, high.y)];
    let edges = (0..4).map(|k| TaggedEdge { curve: line!(c[k] => c[(k + 1) % 4]), tag }).collect();
    Contour::new(edges).expect("a rectangle")
}

#[test]
fn rectangles_picked_together_are_one_region_by_their_union() {
    let left = rect(Span2 { min: p!(0.0, 0.0), max: p!(10.0, 10.0) }, 0);
    let touching = rect(Span2 { min: p!(10.0, 0.0), max: p!(20.0, 10.0) }, 1);
    let overlapping = rect(Span2 { min: p!(5.0, 5.0), max: p!(15.0, 15.0) }, 1);
    let unions = [Union { second: touching, area: 200.0 }, Union { second: overlapping, area: 175.0 }];
    for pick in unions {
        let sides = Operands { first: std::slice::from_ref(&left), second: std::slice::from_ref(&pick.second) };
        let united = apply(sides, Op::Union);
        assert_eq!(united.len(), 1, "two rectangles picked together are one region: {united:?}");
        let got = united[0].signed_area();
        assert!((got - pick.area).abs() < 1e-6, "the union holds {got}, not {}", pick.area);
    }
}

/// A rectangle united with the left one and the area of the union.
struct Union {
    second: Contour<usize>,
    area: f64,
}
