//! A FACE RENAMED IS FOUND WHERE IT WAS PICKED: a sketch seated on the side of a block by a pick whose name the build
//! no longer holds - the side renamed, as the side of a base is when the tabs on it are deleted - and whose place is a
//! point of the side away from its centre, as the place of a side picked before the block grew. Each such point on the
//! side seats the sketch, found by place; a point off the side, or on it with the other way, leaves it unplaced.
//! Reported behaviour: the side of a base picked at (11.5, 0, 2.5), its centre now at (11.5, 0, 3.0), was lost, and
//! every sketch on it went unplaced.

use qymcad_doc::{FaceRef, NameId, PlaceHint, TopoRef};
use qymcad_math::{Point2, Point3, Vec3};
use qymcad_ops::SketchSeat;
use qymcad_rebuild::NodeNote;

use crate::bench::{Bench, Circle};

/// Whether a place seats the sketch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seat {
    /// The sketch stands on the side, found by place.
    Found,
    /// The sketch is left unplaced.
    Unplaced,
}

/// One place a pick saw the side at, and whether it seats the sketch.
struct Case {
    what: &'static str,
    at: Point3,
    way: Vec3,
    seat: Seat,
}

/// A name no build of the probe holds.
const RENAMED: NameId = NameId::from_bits(0x5eed_0000_0000_0001);

#[test]
fn a_sketch_on_a_side_renamed_is_seated_at_every_point_of_the_side_it_was_picked_at() {
    // the block is 20 x 20 x 10 about the origin: its side facing +X stands at x = 10, y in (-10, 10), z in (0, 10)
    let out = Vec3 { x: 1.0, y: 0.0, z: 0.0 };
    let cases = [
        Case { what: "below the centre", at: Point3 { x: 10.0, y: 0.0, z: 2.5 }, way: out, seat: Seat::Found },
        Case { what: "near a corner", at: Point3 { x: 10.0, y: 9.0, z: 9.0 }, way: out, seat: Seat::Found },
        Case { what: "on its edge", at: Point3 { x: 10.0, y: -10.0, z: 5.0 }, way: out, seat: Seat::Found },
        Case { what: "past the side", at: Point3 { x: 10.0, y: 0.0, z: 12.0 }, way: out, seat: Seat::Unplaced },
        Case { what: "off the plane", at: Point3 { x: 11.0, y: 0.0, z: 5.0 }, way: out, seat: Seat::Unplaced },
        Case {
            what: "the other way",
            at: Point3 { x: 10.0, y: 0.0, z: 5.0 },
            way: Vec3 { x: -1.0, y: 0.0, z: 0.0 },
            seat: Seat::Unplaced,
        },
    ];
    for case in cases {
        let mut bench = Bench::new(&format!("renamed-side-{}", case.what.replace(' ', "-")));
        let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 10.0 });
        let way = case.way.unit().expect("a way");
        let seen = PlaceHint { at: case.at, way: Some(way) };
        let face = TopoRef::one(qymcad_doc::Picked { name: RENAMED, seen: Some(seen) });
        let sketch = bench.sketch_on(SketchSeat::Face(FaceRef { body: Bench::body_ref(block), face }));
        bench.settle();
        let read = bench.session.read();
        let node = qymcad_doc::node_holding(read.doc(), qymcad_doc::AnyId::Sketch(sketch)).expect("its node").id;
        let state = read.derived().node(node).expect("the sketch's node");
        // a face not found is no refusal of a sketch: it stands where it stood, marked as such (`SeatLost`)
        let lost = state.notes.contains(&NodeNote::SeatLost);
        let built = matches!(state.outcome, qymcad_rebuild::NodeOutcome::Built);
        let seat = if built && !lost { Seat::Found } else { Seat::Unplaced };
        assert_eq!(seat, case.seat, "{}: the sketch seated", case.what);
        if seat == Seat::Found {
            let by_place = state.notes.iter().any(|note| matches!(note, NodeNote::FoundByPlace { .. }));
            assert!(by_place, "{}: said found by place", case.what);
        }
    }
}

/// One place a pick saw the side of the cylinder at - its centre, with no way, as a round face is seen - and whether
/// the side is found there.
struct RoundCase {
    what: &'static str,
    at: Point3,
    found: Seat,
}

/// A ROUND FACE RENAMED IS FOUND BY ITS CENTRE MOVED ALONG ITS AXIS: the side of a cylinder of radius 5 and height 10
/// standing on the origin, its centre now on the axis at z = 5, picked under a name no build holds and seen at a
/// centre of its own: on the axis anywhere along the side it is found - the side of a cylinder seen before it grew or
/// shrank - off the axis, or on it past the side, nothing is. Reported behaviour: a face renamed after its base was
/// edited was lost, its centre moved; a round face was lost the same way.
#[test]
fn a_round_face_renamed_is_found_by_its_centre_moved_along_its_axis_alone() {
    let on_axis = |z: f64| Point3 { x: 0.0, y: 0.0, z };
    let cases = [
        RoundCase { what: "where it stands", at: on_axis(5.0), found: Seat::Found },
        RoundCase { what: "lower on the axis", at: on_axis(2.5), found: Seat::Found },
        // the centre of the top face stands on the axis at z = 10 and is found there itself
        RoundCase { what: "near its top", at: on_axis(9.5), found: Seat::Found },
        RoundCase { what: "past its top", at: on_axis(12.0), found: Seat::Unplaced },
        RoundCase { what: "off the axis", at: Point3 { x: 1.0, y: 0.0, z: 5.0 }, found: Seat::Unplaced },
        RoundCase { what: "on its rim", at: Point3 { x: 5.0, y: 0.0, z: 5.0 }, found: Seat::Unplaced },
    ];
    let mut bench = Bench::new("renamed-round-side");
    let sketch = bench.sketch();
    bench.circle(sketch, Circle { centre: Point2::ORIGIN, radius: 5.0 });
    let post = bench.extrude(sketch, 10.0);
    bench.settle();
    let sides: Vec<NameId> = bench.body(post).kinds.axes().keys().copied().collect();
    assert_eq!(sides.len(), 1, "GUARD: the cylinder has one round face, its side: {sides:?}");
    let key = qymcad_rebuild::BodyKey::own(post);
    let mut faults = Vec::new();
    for case in cases {
        let face = TopoRef::one(qymcad_doc::Picked { name: RENAMED, seen: Some(PlaceHint { at: case.at, way: None }) });
        let found = match bench.derived().resolve(&face, key) {
            Ok(names) if names == sides => Seat::Found,
            Ok(_) | Err(_) => Seat::Unplaced,
        };
        if found != case.found {
            faults.push(format!("{}: {found:?}, wanted {:?}", case.what, case.found));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// TWO WHOLE ROUND FACES ON ONE AXIS ARE NOT TOLD APART BY A CENTRE: a tube - a post of radius 5 and 10 high about the
/// origin, a bore of radius 3 cut through it - its walls renamed and seen at a centre on the axis within them: neither
/// wall is taken, the pick is lost rather than carried onto the wrong one.
#[test]
fn a_wall_of_a_tube_renamed_is_never_taken_for_the_other_wall() {
    let mut bench = Bench::new("renamed-tube-wall");
    let sketch = bench.sketch();
    bench.circle(sketch, Circle { centre: Point2::ORIGIN, radius: 5.0 });
    let _post = bench.extrude(sketch, 10.0);
    let bore = bench.sketch();
    bench.circle(bore, Circle { centre: Point2::ORIGIN, radius: 3.0 });
    let up = qymcad_doc::Extent::Length { value: qymcad_doc::Value::literal(10.0) };
    let tube = bench.prism(bore, up, qymcad_doc::Combine::Cut(qymcad_doc::Target::PartBody));
    bench.settle();
    let walls = bench.body(tube).kinds.axes().len();
    assert_eq!(walls, 2, "GUARD: the tube has two round faces");
    let key = qymcad_rebuild::BodyKey::own(tube);
    for z in [2.5, 5.0, 7.5] {
        let at = Point3 { x: 0.0, y: 0.0, z };
        let face = TopoRef::one(qymcad_doc::Picked { name: RENAMED, seen: Some(PlaceHint { at, way: None }) });
        let found = bench.derived().resolve(&face, key);
        assert!(!matches!(&found, Ok(names) if !names.is_empty()), "at z = {z}: taken {found:?}");
    }
}

/// Where a pick of the curved side of the spline post is seen.
#[derive(Clone, Copy, Debug)]
enum SplineSeen {
    /// The place the derived data keeps beside a pick of the side ([`qymcad_rebuild::Derived::seen_place`]).
    Kept,
    /// Another point of the side, low on it where the spline runs through a node: where the side stood when picked
    /// before the post grew.
    OnTheSide,
    /// The centre inside the curve, where no face stands.
    Inside,
    /// A point beside the post.
    Outside,
}

/// A CURVED FACE WITH NO AXIS RENAMED IS FOUND WHERE IT WAS PICKED: a post 10 high on a closed spline through four
/// points about the origin, its curved side - a face no axis runs along - picked under a name no build holds and seen
/// at the place the derived data keeps for it, or at another point of it: found; seen at the centre inside the curve
/// or beside the post: nothing is. Reported behaviour: a face renamed after its base was edited was lost; the place
/// kept for a curved face with no axis was its centre of area, which lies off it.
#[test]
fn a_curved_face_with_no_axis_renamed_is_found_where_it_was_picked() {
    let mut bench = Bench::new("renamed-spline-side");
    let sketch = bench.sketch();
    let nodes = [
        Point2 { x: 10.0, y: 0.0 },
        Point2 { x: 0.0, y: 7.0 },
        Point2 { x: -10.0, y: 0.0 },
        Point2 { x: 0.0, y: -7.0 },
    ];
    let spline = qymcad_ops::SplineBy {
        nodes: nodes.into_iter().map(qymcad_ops::Spot::At).collect(),
        ends: qymcad_doc::SplineEnds::Closed,
    };
    let _drawn = bench.draw(sketch, qymcad_ops::Shape::Spline(spline));
    let post = bench.extrude(sketch, 10.0);
    bench.settle();
    let key = qymcad_rebuild::BodyKey::own(post);
    let body = bench.body(post);
    let sides: Vec<NameId> =
        body.built.faces().iter().filter(|face| face.face.normal().is_none()).map(|face| face.name).collect();
    assert!(body.kinds.axes().is_empty() && sides.len() == 1, "GUARD: one curved side and no axis: {sides:?}");
    let kept = sides.first().and_then(|side| bench.derived().seen_place(key, *side)).expect("GUARD: a place kept");
    let mut faults = Vec::new();
    for seen in [SplineSeen::Kept, SplineSeen::OnTheSide, SplineSeen::Inside, SplineSeen::Outside] {
        let at = match seen {
            SplineSeen::Kept => kept.at,
            SplineSeen::OnTheSide => Point3 { x: 10.0, y: 0.0, z: 2.5 },
            SplineSeen::Inside => Point3 { x: 0.0, y: 0.0, z: 5.0 },
            SplineSeen::Outside => Point3 { x: 20.0, y: 0.0, z: 5.0 },
        };
        let face = TopoRef::one(qymcad_doc::Picked { name: RENAMED, seen: Some(PlaceHint { at, way: None }) });
        let found = match bench.derived().resolve(&face, key) {
            Ok(names) if names == sides => Seat::Found,
            Ok(_) | Err(_) => Seat::Unplaced,
        };
        let wanted = match seen {
            SplineSeen::Kept | SplineSeen::OnTheSide => Seat::Found,
            SplineSeen::Inside | SplineSeen::Outside => Seat::Unplaced,
        };
        if found != wanted {
            faults.push(format!("{seen:?} at {at:?}: {found:?}, wanted {wanted:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
