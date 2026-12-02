//! A reference lost by an edit above it is never silent and never guessed: a node whose picked edge or face is gone
//! is refused, or built from what is left with a warning beside it; it is never green with nothing said. Undone, the
//! edit gives every node back built, with nothing to say.

use qymcad_doc::{
    Combine, Extent, FeatureField, FeatureKind, FeatureValue, FilletFeature, HoleFeature, HolePlace, HoleShape,
    HoleShift, Id, NameId, Node, Picked, PushFaceFeature, ShellFeature, ShellSide, Target, TopoRef, Value, ValueInput,
    ValueKey,
};
use qymcad_math::{Length, Point2, Vec2, Vec3};
use qymcad_ops::SketchSeat;
use qymcad_rebuild::NodeOutcome;
use qymcad_session::OpOutcome;

use crate::bench::{Bench, DOWN, Pocket, Rect};

/// The block of every check: 20 x 20 x 10 mm.
const BLOCK: Vec3 = Vec3 { x: 20.0, y: 20.0, z: 10.0 };

/// What a node of the check holds by reference on the floor of the pocket.
#[derive(Clone, Copy, Debug)]
enum Holds {
    /// A fillet of R0.5 on one edge of the pocket's floor.
    AnEdge,
    /// A fillet of R0.5 on an edge of the floor and an edge of the bottom of the block.
    AnEdgeAndOneBelow,
    /// A boss sketched on the pocket's floor.
    TheFace,
    /// A shell open at the pocket's floor and the block's bottom: one of its two faces goes.
    AShellOfTwoFaces,
    /// A hole drilled into the pocket's floor.
    AHole,
    /// The pocket's floor pushed up by 1.
    APushedFace,
}

/// How a node stands after its reference went.
#[derive(Debug)]
enum Told {
    /// Refused, or not built for what it reads, in words.
    Refused,
    /// Built, with a warning beside it.
    Warned,
    /// Built green, saying nothing: the reference was guessed or dropped in silence.
    Silent,
}

/// The name of the floor of the pocket on the body of `pocket`.
fn floor_of(bench: &Bench, pocket: Id<Node>) -> NameId {
    bench
        .body(pocket)
        .built
        .faces()
        .iter()
        .map(|f| f.name)
        .find(|name| {
            let seen = bench.pick(pocket, *name).seen;
            let up = |s: &qymcad_doc::PlaceHint| s.way.is_some_and(|w| w.get().z > 0.999);
            seen.is_some_and(|s| (s.at.z - (BLOCK.z - 3.0)).abs() < 1e-6 && up(&s))
        })
        .expect("the floor of the pocket")
}

/// A rounding R0.5 of `picks` on the body of `source`, the picked edges alone.
fn fillet(source: Id<Node>, picks: Vec<Picked>) -> FeatureKind {
    FeatureKind::Fillet(FilletFeature {
        legs: qymcad_doc::FilletLegs::Equal,
        counted_from: Vec::new(),
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        source: Bench::body_ref(source),
        edges: TopoRef::picks(picks),
        radius: Value::literal(0.5),
        at_vertices: Vec::new(),
        edge_radii: Vec::new(),
        along: Vec::new(),
        transition: qymcad_doc::FilletTransition::Smooth,
        reach: qymcad_doc::EdgeReach::TangentChain,
        corner: qymcad_doc::FilletCorner::Ball,
        by: qymcad_doc::FilletBy::Radius,
        section: qymcad_doc::FilletSection::Circular,
        tangency: Value::literal(1.0),
        overflow: qymcad_doc::BlendOverflow::KeepEdge,
    })
}

/// The node of `holds` laid on the body of `pocket`.
fn lay(bench: &mut Bench, pocket: Id<Node>, holds: Holds) -> Id<Node> {
    let floor_edge = bench.edges_at(pocket, BLOCK.z - 3.0).first().copied().expect("an edge of the floor");
    let bottom_edge = bench.edges_at(pocket, 0.0).first().copied().expect("an edge of the bottom");
    match holds {
        Holds::AnEdge => {
            let spec = fillet(pocket, vec![bench.pick(pocket, floor_edge)]);
            bench.feature(spec)
        }
        Holds::AnEdgeAndOneBelow => {
            let spec = fillet(pocket, vec![bench.pick(pocket, floor_edge), bench.pick(pocket, bottom_edge)]);
            bench.feature(spec)
        }
        Holds::TheFace => {
            let floor = floor_of(bench, pocket);
            let face = bench.face_ref(pocket, floor);
            let sketch = bench.sketch_on(SketchSeat::Face(face));
            bench.rect(sketch, Rect { centre: Point2::ORIGIN, half: Vec2 { x: 1.0, y: 1.0 } });
            bench.prism(sketch, Extent::Length { value: Value::literal(1.0) }, Combine::Add(Target::PartBody))
        }
        Holds::AShellOfTwoFaces => {
            let floor = bench.pick(pocket, floor_of(bench, pocket));
            let bottom = bench.pick(pocket, bench.face_towards(pocket, DOWN));
            bench.feature(FeatureKind::Shell(ShellFeature {
                reach: qymcad_doc::EdgeReach::PickedOnly,
                source: Bench::body_ref(pocket),
                open: TopoRef::picks(vec![floor, bottom]),
                thickness: Value::literal(1.0),
                side: ShellSide::Inward,
            }))
        }
        Holds::AHole => {
            let floor = TopoRef::one(bench.pick(pocket, floor_of(bench, pocket)));
            bench.feature(FeatureKind::Hole(HoleFeature {
                source: Bench::body_ref(pocket),
                place: HolePlace::Face {
                    face: floor,
                    shift: HoleShift { u: Value::literal(0.0), v: Value::literal(0.0) },
                },
                diameter: Value::literal(2.0),
                depth: Value::literal(2.0),
                shape: HoleShape::Simple,
            }))
        }
        Holds::APushedFace => {
            let floor = TopoRef::one(bench.pick(pocket, floor_of(bench, pocket)));
            bench.feature(FeatureKind::PushFace(PushFaceFeature {
                source: Bench::body_ref(pocket),
                face: floor,
                distance: Value::literal(1.0),
            }))
        }
    }
}

/// How `node` stands now.
fn told(bench: &Bench, node: Id<Node>) -> Told {
    let derived = bench.derived().node(node).cloned().expect("the node is derived");
    match derived.outcome {
        NodeOutcome::Failed { .. } | NodeOutcome::Unbuilt { .. } => Told::Refused,
        NodeOutcome::Built if derived.notes.is_empty() => Told::Silent,
        NodeOutcome::Built => Told::Warned,
        other @ (NodeOutcome::Suppressed | NodeOutcome::PastBar) => panic!("{node:?} stands {other:?}"),
    }
}

#[test]
fn a_reference_lost_by_an_edit_above_is_never_silent() {
    let rows = [
        Holds::AnEdge,
        Holds::AnEdgeAndOneBelow,
        Holds::TheFace,
        Holds::AShellOfTwoFaces,
        Holds::AHole,
        Holds::APushedFace,
    ];
    let mut failures = Vec::new();
    for holds in rows {
        let mut bench = Bench::new(&format!("lost-{holds:?}"));
        let block = bench.block(BLOCK);
        let pocket = bench.pocket(block, Pocket { half: 3.0, depth: Length::mm(3.0) });
        let node = lay(&mut bench, pocket, holds);
        if !matches!(told(&bench, node), Told::Silent) || bench.state(node) != Some(NodeOutcome::Built) {
            failures.push(format!("{holds:?}: laid, it stands {:?}", bench.state(node)));
            continue;
        }
        let depth = ValueKey::Feature(FeatureValue { node: pocket, field: FeatureField::Distance });
        let through = bench.set(depth, ValueInput::Literal(-BLOCK.z));
        assert!(matches!(through, OpOutcome::Done { .. }), "{holds:?}: {through:?}");
        let answer = told(&bench, node);
        if matches!(answer, Told::Silent) {
            failures.push(format!("{holds:?}: the floor gone, the node is green and says nothing"));
        }
        let _undone = bench.session.undo();
        bench.settle();
        if !matches!(told(&bench, node), Told::Silent) || bench.state(node) != Some(NodeOutcome::Built) {
            failures.push(format!("{holds:?}: undone, it stands {:?} ({:?})", bench.state(node), told(&bench, node)));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// How far along its edge the place of the pick stands from the middle of the edge, mm: an edge grown or shortened
/// since it was picked, its middle moved off the place seen.
const OFF_THE_MIDDLE: f64 = 3.0;

/// A PICK WHOSE NAME THE TABLE DOES NOT HOLD IS FOUND BY THE EDGE ITS LINE RUNS THROUGH: a top edge of the block picked
/// under a name no build gave (a file that kept no names, or a name of a build before), seen 3 mm off the middle of the
/// edge along it, is found by its place, and the rounding of it builds.
///
/// Reported behaviour: the root of a boss on a plate, opened with the names of an older build, is refused for an edge
/// lost: an edge not standing at the middle seen is looked for only among the edges standing there.
#[test]
fn a_pick_of_a_name_the_table_does_not_hold_is_found_by_the_edge_its_line_runs_through() {
    let mut bench = Bench::new("lost-unknown-name");
    let block = bench.block(BLOCK);
    let edge = bench.edges_at(block, BLOCK.z).first().copied().expect("a top edge");
    let seen = bench.pick(block, edge).seen.expect("the top edge seen");
    let way = seen.way.expect("the way of the top edge");
    let at = seen.at + way.get() * OFF_THE_MIDDLE;
    let unknown = NameId::from_bits(0x5eed_0f0a_11ed_0001);
    let picked = Picked { name: unknown, seen: Some(qymcad_doc::PlaceHint { at, way: Some(way) }) };
    let node = bench.feature(fillet(block, vec![picked]));
    let derived = bench.derived().node(node).cloned().expect("the rounding is derived");
    let found = derived.resolved.iter().find(|found| found.was == unknown).map(|found| found.now);
    assert_eq!(derived.outcome, NodeOutcome::Built, "the rounding of the edge stands {:?}", derived.outcome);
    assert_eq!(found, Some(edge), "the pick is found as {found:?}, not as the top edge {edge:?}");
}
