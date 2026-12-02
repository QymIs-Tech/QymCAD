//! A fillet of two legs, as the rebuild reads it: the first leg on the reference face of each edge, the second on the
//! other, the reference read by the doors a chamfer of two distances reads it by - a face chosen by hand, the side of
//! the pair by the axes or by the walk, the edges turned by hand; a law of the radius or a span beside two legs refused
//! in words.

use std::f64::consts::PI;

use qymcad_doc::{
    ChamferReference, FaceOfPair, FeatureKind, FilletBy, FilletFeature, FilletLegs, FilletPartial, FilletSection,
    LegOrder, TopoRef, Value,
};
use qymcad_math::{Point3, Vec3, tol};
use qymcad_rebuild::NodeOutcome;

use crate::bench::{Bench, UP};
use crate::edges::{Ends, edge_between};

/// The block, 20 x 20 x 10 about the origin in X and Y, its floor at 0.
const BLOCK: Vec3 = Vec3 { x: 20.0, y: 20.0, z: 10.0 };
/// The legs: 1 on the reference face, 3 on the other.
const FIRST: f64 = 1.0;
const SECOND: f64 = 3.0;
/// How near the measured area of the top stands to the one worked out, mm^2: the top is flat and exact.
const WITHIN: f64 = 0.05;
/// How near the volume of the mesh stands to the exact one, mm^3: the mesh lays chords under the quarter ellipse, so
/// it holds less than the body (measured: 0.162 mm^3 short over the edge of 20).
const VOLUME_WITHIN: f64 = 0.5;

/// What a row asks of the fillet on the top front edge.
#[derive(Clone, Copy, Debug)]
enum Asked {
    /// No face chosen, the first side by the axes - the top.
    FirstSide,
    /// The same edge turned by hand: the first leg on the front.
    Turned,
    /// No face chosen, the second side by the axes - the front.
    SecondSide,
    /// The top chosen by hand and the second side for the edges not on it: the edge lies on the top, measured from it.
    TopChosen,
    /// The first side by the walk of the edge: one face or the other, built either way.
    ByWalk,
    /// The first side by the axes and a conic section: the legs laid on the poles of the conic.
    Conic,
    /// A radius at a vertex beside the two legs.
    AtVertex,
    /// A radius of its own for the edge.
    EdgeRadius,
    /// A radius at a point along the edge.
    AtPoint,
    /// By a chord.
    ByChord,
    /// A full round.
    FullRound,
    /// A span of the edge.
    Span,
    /// By a chord as wide as the first leg, turned 15 deg: legs sin 60 deg on the top and sin 30 deg on the front.
    ChordTilted,
    /// A tilt by the radius: no chord to turn.
    TiltByRadius,
}

/// What a row wants.
#[derive(Clone, Copy, Debug)]
enum Wants {
    /// Built, the top losing the strip of the leg on it: its area, mm^2.
    Top(f64),
    /// Built, the top losing the strip of one leg or the other.
    EitherLeg,
    /// Refused, its words naming this key.
    Refused(&'static str),
}

/// A row of the table: what is asked and what it wants.
struct Row {
    asked: Asked,
    wants: Wants,
}

/// The block after the fillet.
#[derive(Debug)]
struct Measured {
    /// The area of its top, mm^2.
    top: f64,
    /// Its volume, mm^3.
    volume: f64,
}

/// The reference of the row asked: the first side by the axes, unless the row asks another.
fn reference_of(
    asked: Asked,
    bench: &Bench,
    block: qymcad_doc::Id<qymcad_doc::Node>,
    front: qymcad_doc::Picked,
) -> ChamferReference {
    let mut reference =
        ChamferReference { face: None, otherwise: FaceOfPair::First, order: LegOrder::Axes, turned: Vec::new() };
    match asked {
        Asked::Turned => reference.turned = vec![TopoRef::one(front)],
        Asked::SecondSide => reference.otherwise = FaceOfPair::Second,
        Asked::TopChosen => {
            reference.face = Some(TopoRef::one(bench.pick(block, bench.face_towards(block, UP))));
            reference.otherwise = FaceOfPair::Second;
        }
        Asked::ByWalk => reference.order = LegOrder::Walk,
        Asked::FirstSide
        | Asked::Conic
        | Asked::AtVertex
        | Asked::EdgeRadius
        | Asked::AtPoint
        | Asked::ByChord
        | Asked::FullRound
        | Asked::Span
        | Asked::ChordTilted
        | Asked::TiltByRadius => {}
    }
    reference
}

/// The block after the fillet asked, or the words of the refusal.
fn rounded(asked: Asked) -> Result<Measured, String> {
    let mut bench = Bench::new("fillet-two-legs");
    let block = bench.block(BLOCK);
    let p = |x, y, z| Point3 { x, y, z };
    let front = edge_between(&bench, block, &Ends { a: p(-10.0, -10.0, 10.0), b: p(10.0, -10.0, 10.0) });
    let corner = p(10.0, -10.0, 10.0);
    let vertex = bench.body(block).vertices.iter().find(|v| v.at.distance(corner) < tol::WELD.mm).map(|v| v.name);
    let reference = reference_of(asked, &bench, block, front);
    let tilted = matches!(asked, Asked::ChordTilted | Asked::TiltByRadius);
    let legs = if tilted {
        FilletLegs::Tilted { tilt: Value::literal(15.0), reference }
    } else {
        FilletLegs::Two { second: Value::literal(SECOND), reference }
    };
    let mut spec = FilletFeature {
        legs,
        counted_from: Vec::new(),
        edge_spans: Vec::new(),
        partial: FilletPartial::Whole,
        source: Bench::body_ref(block),
        edges: TopoRef::picks(vec![front]),
        radius: Value::literal(FIRST),
        at_vertices: Vec::new(),
        edge_radii: Vec::new(),
        along: Vec::new(),
        transition: qymcad_doc::FilletTransition::Smooth,
        reach: qymcad_doc::EdgeReach::PickedOnly,
        corner: qymcad_doc::FilletCorner::Ball,
        by: FilletBy::Radius,
        section: FilletSection::Circular,
        tangency: Value::literal(1.0),
        overflow: qymcad_doc::BlendOverflow::KeepEdge,
    };
    match asked {
        Asked::Conic => spec.section = FilletSection::Conic { rho: Value::literal(0.5) },
        Asked::AtVertex => {
            let vertex = vertex.expect("the corner of the edge");
            spec.at_vertices = vec![qymcad_doc::VertexRadius {
                vertex: TopoRef::one(bench.pick(block, vertex)),
                radius: Value::literal(2.0),
            }];
        }
        Asked::EdgeRadius => {
            spec.edge_radii =
                vec![qymcad_doc::EdgeOwnRadius { edge: TopoRef::one(front), radius: Value::literal(2.0) }];
        }
        Asked::AtPoint => {
            spec.along = vec![qymcad_doc::PointRadius {
                edge: TopoRef::one(front),
                share: Value::literal(0.5),
                radius: Value::literal(2.0),
            }];
        }
        Asked::ByChord | Asked::ChordTilted => spec.by = FilletBy::Chord,
        Asked::FullRound => spec.by = FilletBy::FullRound,
        Asked::Span => spec.partial = FilletPartial::Span { start: Value::literal(0.2), end: Value::literal(0.8) },
        Asked::FirstSide
        | Asked::Turned
        | Asked::SecondSide
        | Asked::TopChosen
        | Asked::ByWalk
        | Asked::TiltByRadius => {}
    }
    let node = bench.feature(FeatureKind::Fillet(spec));
    bench.settle();
    match bench.state(node) {
        Some(NodeOutcome::Built) => {
            let body = bench.body(node);
            let top = body
                .built
                .faces()
                .iter()
                .filter(|f| f.face.normal().is_some_and(|n| (n.get().z - 1.0).abs() <= tol::DIRECTION))
                .map(|f| f.face.area())
                .sum();
            Ok(Measured { top, volume: body.built.mesh().volume() })
        }
        state => Err(format!("{state:?}")),
    }
}

/// A FILLET OF TWO LEGS LAYS ITS FIRST LEG ON THE REFERENCE FACE AND TURNS WHERE ASKED: the top front edge of the block
/// rounded by legs 1 and 3 with the top as its reference - the first side by the axes, or the top chosen by hand -
/// leaves the top 20 x 19 = 380 mm^2, and so does a conic section on the same legs; turned by hand or measured from the
/// second side, 20 x 17 = 340; by the walk one of the two; a circular one loses the corner the quarter ellipse leaves,
/// (1 - pi/4) x 1 x 3 x 20 = 12.876 mm^3. A radius at a vertex, at a point or of the edge, a chord, a full round or a
/// span beside two legs is refused in words. A chord 1 wide turned 15 deg lays sin 60 deg on the top, which keeps
/// 20 x (20 - 0.866) mm^2; a tilt by the radius is refused.
#[test]
fn a_fillet_of_two_legs_lays_its_first_leg_on_the_reference_face_and_turns_where_asked() {
    let lost = (1.0 - PI / 4.0) * FIRST * SECOND * BLOCK.x;
    let whole = BLOCK.x * BLOCK.y * BLOCK.z;
    let on_top = BLOCK.x * (BLOCK.y - FIRST);
    let off_top = BLOCK.x * (BLOCK.y - SECOND);
    let law = "rebuild-legs-with-law";
    let row = |asked, wants| Row { asked, wants };
    let rows = [
        row(Asked::FirstSide, Wants::Top(on_top)),
        row(Asked::TopChosen, Wants::Top(on_top)),
        row(Asked::Conic, Wants::Top(on_top)),
        row(Asked::Turned, Wants::Top(off_top)),
        row(Asked::SecondSide, Wants::Top(off_top)),
        row(Asked::ByWalk, Wants::EitherLeg),
        row(Asked::AtVertex, Wants::Refused(law)),
        row(Asked::EdgeRadius, Wants::Refused(law)),
        row(Asked::AtPoint, Wants::Refused(law)),
        row(Asked::ByChord, Wants::Refused(law)),
        row(Asked::FullRound, Wants::Refused(law)),
        row(Asked::Span, Wants::Refused(law)),
        row(Asked::ChordTilted, Wants::Top(BLOCK.x * (BLOCK.y - FIRST * 60.0_f64.to_radians().sin()))),
        row(Asked::TiltByRadius, Wants::Refused(law)),
    ];
    let mut faults = Vec::new();
    for Row { asked, wants } in rows {
        let got = rounded(asked);
        // the volume worked out is of legs 1 and 3; a conic or a chord turned lays others
        let circular = !matches!(asked, Asked::Conic | Asked::ChordTilted);
        match (wants, &got) {
            (Wants::Top(top), Ok(measured)) => {
                if (measured.top - top).abs() > WITHIN {
                    faults.push(format!("{asked:?}: the top {} mm^2, not {top}", measured.top));
                }
                if circular && (measured.volume - (whole - lost)).abs() > VOLUME_WITHIN {
                    faults.push(format!("{asked:?}: {} mm^3, not {}", measured.volume, whole - lost));
                }
            }
            (Wants::EitherLeg, Ok(measured)) => {
                if [on_top, off_top].iter().all(|top| (measured.top - top).abs() > WITHIN) {
                    faults.push(format!("{asked:?}: the top {} mm^2, neither {on_top} nor {off_top}", measured.top));
                }
            }
            (Wants::Refused(said), Err(refusal)) if refusal.contains(said) => {}
            _ => faults.push(format!("{asked:?}: wanted {wants:?}, got {got:?}")),
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
