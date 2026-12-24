//! Datums stand where their definition puts them: a plane offset from a base plane goes to the positive axis across
//! it, from a face along the face's outward normal, from another plane by the two offsets added; a point at its
//! coordinates, however far; an axis with no direction, or through one point twice, is refused; a profile drawn on a
//! datum plane is extruded from where the plane stands; the numbers of a plane and a point follow their formulas.
//!
//! The extrude on a datum plane replaces the released `feature/timeline::extrude_on_datum_plane_is_placed_in_world`
//! (core) and `sketch_seat::a_sketch_sits_on_a_datum_plane_and_the_body_stands_on_it` (acceptance).

use qymcad_doc::{
    AnyId, Axis3, AxisDef, BasePlane, Combine, DatumNumber, DatumValue, FeatureKind, Id, NameId, OffsetBase, PointDef,
    PointRec, PrimitiveFeature, PrimitiveShape, TopoRef, Value, ValueInput, ValueKey, VertexEnd, VertexName,
};
use qymcad_math::{Angle, Placement, Point3, Vec2, Vec3};
use qymcad_ops::{DatumShape, OffsetBy, OffsetFrom, OpRequest, offset_plane};
use qymcad_rebuild::DatumPlace;
use qymcad_session::OpOutcome;

use crate::bench::{Bench, Block};
use crate::bench::{datum, plane_from, plane_made};
use crate::kit::{SAME, face_facing, formula, made_node, xyz};

/// No tilt and no turn, `offset` mm off.
fn straight(offset: f64) -> OffsetBy {
    OffsetBy {
        offset,
        shift: Vec2::ZERO,
        tilt_x: Angle::degrees(0.0),
        tilt_y: Angle::degrees(0.0),
        turn: Angle::degrees(0.0),
    }
}

/// A base plane and the place a plane 10 off it stands at.
struct Base {
    plane: BasePlane,
    at: Point3,
}

#[test]
fn a_plane_offset_from_a_base_plane_goes_to_the_positive_axis_across_it() {
    let rows = [
        Base { plane: BasePlane::Xy, at: Point3 { x: 0.0, y: 0.0, z: 10.0 } },
        Base { plane: BasePlane::Xz, at: Point3 { x: 0.0, y: 10.0, z: 0.0 } },
        Base { plane: BasePlane::Yz, at: Point3 { x: 10.0, y: 0.0, z: 0.0 } },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let laid = offset_plane(OffsetFrom::World(row.plane), straight(10.0));
        if laid.frame.origin.distance(row.at) > SAME {
            faults.push(format!("{:?}: the plane stands at {:?}, not {:?}", row.plane, laid.frame.origin, row.at));
        }
        let again = offset_plane(OffsetFrom::World(row.plane), straight(10.0));
        if again != laid {
            faults.push(format!("{:?}: laid twice, the plane stands apart: {laid:?} and {again:?}", row.plane));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A PLANE SHIFTED STANDS BESIDE ITS BASE BY THE NUMBERS TYPED, WHATEVER ITS TILT: each base plane with an offset of 10
/// and a shift of 7 and -4 along its own axes stands at that point, straight and tilted 35 and 20 and turned 50 alike;
/// the shift turns nothing, the axes and the normal of the plane being those of the same plane with no shift.
#[test]
fn a_plane_shifted_along_its_base_stands_there_whatever_its_tilt() {
    let rows = [
        Base { plane: BasePlane::Xy, at: Point3 { x: 7.0, y: -4.0, z: 10.0 } },
        Base { plane: BasePlane::Xz, at: Point3 { x: 7.0, y: 10.0, z: -4.0 } },
        Base { plane: BasePlane::Yz, at: Point3 { x: 10.0, y: 7.0, z: -4.0 } },
    ];
    let tilted = OffsetBy {
        tilt_x: Angle::degrees(35.0),
        tilt_y: Angle::degrees(20.0),
        turn: Angle::degrees(50.0),
        ..straight(10.0)
    };
    let mut faults = Vec::new();
    for row in &rows {
        for unshifted in [straight(10.0), tilted] {
            let from = OffsetFrom::World(row.plane);
            let laid = offset_plane(from, OffsetBy { shift: Vec2 { x: 7.0, y: -4.0 }, ..unshifted }).frame;
            let base = offset_plane(from, unshifted).frame;
            if laid.origin.distance(row.at) > SAME || laid.x != base.x || laid.y != base.y {
                faults.push(format!("{:?}: {laid:?} by {unshifted:?}, not at {:?}", row.plane, row.at));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Where the datum a step made stands after the rebuild.
fn placed(bench: &mut Bench, request: &OpRequest) -> Option<DatumPlace> {
    let made = bench.run(request);
    let id = made.iter().find(|id| matches!(id, AnyId::Plane(_) | AnyId::Axis(_) | AnyId::Point(_))).copied()?;
    bench.session.read().derived().datums().get(&id).copied()
}

/// The height a datum plane stands at.
fn height(place: Option<DatumPlace>) -> Option<f64> {
    match place {
        Some(DatumPlace::Plane(qymcad_ops::PlacedPlane { frame, .. })) => Some(frame.origin.z),
        _ => None,
    }
}

#[test]
fn a_plane_off_a_face_stands_out_from_it_and_offsets_from_a_plane_add() {
    let mut bench = Bench::new("ported-datum-planes");
    let _block = bench.box_primitive(Block {
        size: Vec3 { x: 20.0, y: 20.0, z: 20.0 },
        at: Vec3::ZERO,
        combine: Combine::NewBody,
    });
    let top = face_facing(&bench, Vec3 { x: 0.0, y: 0.0, z: 1.0 });
    let request = datum(&bench, plane_from(OffsetBase::Face(top), 5.0));
    let off_face = height(placed(&mut bench, &request));
    assert!(off_face.is_some_and(|z| (z - 25.0).abs() < SAME), "5 off the top at 20 stands at {off_face:?}");
    let first = bench.run(&datum(&bench, plane_from(OffsetBase::World(BasePlane::Xy), 10.0)));
    let plane = plane_made(&first).expect("a plane");
    let request = datum(&bench, plane_from(OffsetBase::Plane(plane), 5.0));
    let on_plane = height(placed(&mut bench, &request));
    assert!(on_plane.is_some_and(|z| (z - 15.0).abs() < SAME), "5 off a plane 10 up stands at {on_plane:?}");
}

#[test]
fn a_point_stands_at_its_coordinates_plain_negative_and_far() {
    let mut bench = Bench::new("ported-datum-points");
    let mut faults = Vec::new();
    for at in [
        Point3 { x: 10.0, y: 20.0, z: 30.0 },
        Point3 { x: -15.0, y: -5.0, z: -25.0 },
        Point3 { x: 1e7, y: -1e7, z: 1e7 },
    ] {
        let request = datum(&bench, DatumShape::Point(PointDef::Manual { at: xyz(at) }));
        match placed(&mut bench, &request) {
            Some(DatumPlace::Point(p)) if p.distance(at) <= SAME * at.to_vec().length().max(1.0) => {}
            other => faults.push(format!("{at:?}: {other:?}")),
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn an_axis_of_no_direction_or_through_one_point_twice_is_refused() {
    let mut bench = Bench::new("ported-datum-axes");
    let none = DatumShape::Axis(AxisDef::Manual {
        origin: Box::new(xyz(Point3::ORIGIN)),
        direction: Box::new(xyz(Point3::ORIGIN)),
    });
    let _refused = bench.refused(&datum(&bench, none));
    let at = xyz(Point3 { x: 5.0, y: 0.0, z: 0.0 });
    let made = bench.run(&datum(&bench, DatumShape::Point(PointDef::Manual { at })));
    let point: Id<PointRec> =
        made.iter().find_map(|id| if let AnyId::Point(p) = id { Some(*p) } else { None }).expect("a point");
    let _twice = bench.refused(&datum(&bench, DatumShape::Axis(AxisDef::TwoPoints { from: point, to: point })));
}

/// An end of a seam and where it stands.
#[derive(Clone, Copy)]
struct Pole {
    end: VertexEnd,
    at: Point3,
}

/// A POINT ON EITHER POLE OF A SPHERE STANDS AT THAT POLE: the two poles are the two ends of the one seam, each named
/// by its end, and a point held by the name of one stands at the end of the seam that name says, not at the other.
#[test]
fn a_point_on_either_pole_of_a_sphere_stands_at_that_pole() {
    let mut bench = Bench::new("ported-datum-poles");
    let sphere = FeatureKind::Primitive(PrimitiveFeature {
        shape: PrimitiveShape::Sphere { radius: Value::literal(5.0) },
        placement: Placement::IDENTITY,
        combine: Combine::NewBody,
    });
    let node = made_node(&mut bench, sphere);
    let seam = {
        let body = bench.body(node);
        let edges = body.built.edges();
        let [seam] = edges else { panic!("a sphere has one edge, its seam: {}", edges.len()) };
        seam.clone()
    };
    let mut faults = Vec::new();
    for pole in [Pole { end: VertexEnd::Start, at: seam.start }, Pole { end: VertexEnd::Finish, at: seam.end }] {
        let Pole { end, at } = pole;
        let name = NameId::of_vertex(&VertexName::at_end(seam.name, end));
        let vertex = TopoRef::one(bench.pick(node, name));
        let request =
            datum(&bench, DatumShape::Point(PointDef::AtVertex { vertex, body: qymcad_doc::DatumBody::OfPart }));
        match placed(&mut bench, &request) {
            Some(DatumPlace::Point(p)) if p.distance(at) <= SAME => {}
            other => faults.push(format!("{end:?}: {other:?}, the pole stands at {at:?}")),
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// AN EXTRUDE ON A DATUM PLANE STANDS ON IT: a square of 10 drawn on a plane 10 above XY and extruded 5 holds 500 and
/// stands from 10 to 15, its middle at 12.5.
#[test]
fn an_extrude_on_a_datum_plane_stands_where_the_plane_stands() {
    let mut bench = Bench::new("ported-datum-extrude");
    let plane = plane_made(&bench.run(&datum(&bench, plane_from(OffsetBase::World(BasePlane::Xy), 10.0))));
    let sketch = bench.sketch_on(qymcad_ops::SketchSeat::Datum(plane.expect("a plane")));
    bench.square(sketch, 5.0);
    let node = bench.extrude(sketch, 5.0);
    let mesh = bench.body(node).built.mesh();
    let middle = mesh.bounds().centre().map(|c| c.z);
    assert!((mesh.volume() - 500.0).abs() < 1e-6, "the prism holds {}", mesh.volume());
    assert!(middle.is_some_and(|z| (z - 12.5).abs() < SAME), "the prism stands about {middle:?}, not 12.5");
}

/// WHAT IS DRAWN ON A PLANE GOES WITH IT WHEN IT IS SHIFTED: a square of 10 on a plane 10 off each base plane, extruded
/// 5; the plane shifted 30 along the X of its base and -20 along its Y, the prism goes by exactly that and holds the
/// same 500, and shifted back it stands where it stood. The same with the plane tilted and turned, and with the square
/// drawn on a plane off the one shifted, shifted itself. Shifted, the plane given by numbers where it stands leaves the
/// prism in its place.
#[test]
fn an_extrude_on_a_datum_plane_goes_with_the_plane_shifted() {
    let mut faults = Vec::new();
    for base in BasePlane::ALL {
        for under in [Under::Straight, Under::Tilted, Under::PlaneOffIt] {
            faults.extend(shifted_under(base, under));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// How the plane shifted stands and what the square is drawn on.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Under {
    /// The plane as it is laid.
    Straight,
    /// The plane tilted 25 about X and 40 about Y and turned 30.
    Tilted,
    /// A plane 3 off the plane shifted, shifted 7 along X itself.
    PlaneOffIt,
}

/// The faults of the prism over a plane off `base` shifted and shifted back.
fn shifted_under(base: BasePlane, under: Under) -> Vec<String> {
    let mut bench = Bench::new("datum-shift-extrude");
    let laid = bench.run(&datum(&bench, plane_from(OffsetBase::World(base), 10.0)));
    let plane = plane_made(&laid).expect("a plane");
    let set = |bench: &mut Bench, to: &[DatumSet]| {
        for DatumSet { plane, field, number } in to {
            let key = ValueKey::Datum(DatumValue::Plane { datum: *plane, field: *field });
            assert!(matches!(bench.set(key, ValueInput::Literal(*number)), OpOutcome::Done { .. }), "{field:?} is set");
        }
        bench.settle();
    };
    let of_it = |field, number| DatumSet { plane, field, number };
    let mut drawn_on = plane;
    match under {
        Under::Straight => {}
        Under::Tilted => set(
            &mut bench,
            &[of_it(DatumNumber::TiltX, 25.0), of_it(DatumNumber::TiltY, 40.0), of_it(DatumNumber::Turn, 30.0)],
        ),
        Under::PlaneOffIt => {
            let off = bench.run(&datum(&bench, plane_from(OffsetBase::Plane(plane), 3.0)));
            drawn_on = plane_made(&off).expect("a plane off it");
            set(&mut bench, &[DatumSet { plane: drawn_on, field: DatumNumber::ShiftX, number: 7.0 }]);
        }
    }
    let sketch = bench.sketch_on(qymcad_ops::SketchSeat::Datum(drawn_on));
    bench.square(sketch, 5.0);
    let node = bench.extrude(sketch, 5.0);
    let middle = |bench: &Bench| bench.body(node).built.mesh().bounds().centre().expect("a prism");
    let stood = middle(&bench);
    let along = base.frame();
    let gone = along.x.get() * 30.0 - along.y.get() * 20.0;
    let mut faults = Vec::new();
    let mut held = |bench: &Bench, at: &str, want: Point3| {
        let volume = bench.node_volume(node);
        if (volume - 500.0).abs() > 1e-6 || middle(bench).distance(want) > SAME {
            faults.push(format!("{base:?} {under:?} {at}: {volume} mm^3 about {:?}, not {want:?}", middle(bench)));
        }
    };
    set(&mut bench, &[of_it(DatumNumber::ShiftX, 30.0), of_it(DatumNumber::ShiftY, -20.0)]);
    held(&bench, "shifted", stood + gone);
    set(&mut bench, &[of_it(DatumNumber::ShiftX, 0.0), of_it(DatumNumber::ShiftY, 0.0)]);
    held(&bench, "shifted back", stood);
    set(&mut bench, &[of_it(DatumNumber::ShiftX, 30.0), of_it(DatumNumber::ShiftY, -20.0)]);
    let holder = bench.doc(|doc| qymcad_doc::node_holding(doc, AnyId::Plane(plane)).map(|node| node.id));
    let here = qymcad_ops::FeatureOp::DatumWhereItStands(holder.expect("the node of the plane"));
    let _made = bench.run(&OpRequest::Feature(here));
    bench.settle();
    held(&bench, "given by numbers where it stands", stood + gone);
    faults
}

/// A number of a datum plane set.
#[derive(Clone, Copy, Debug)]
struct DatumSet {
    plane: Id<qymcad_doc::PlaneRec>,
    field: DatumNumber,
    number: f64,
}

/// The datum place of `id` derived now.
fn place_of(bench: &Bench, id: AnyId) -> Option<DatumPlace> {
    bench.session.read().derived().datums().get(&id).copied()
}

/// A DATUM FOLLOWS ITS FORMULA: the offset of a plane 5 off XY written as `h`, a parameter of 30, sets the plane at 30
/// and moves it to 12 with `h`; the height of a point at (1, 2, 3) written as `g * 2`, `g` 7, sets it at 14 while its
/// other two numbers stay, and `g` of 10 lifts it to 20.
#[test]
fn the_offset_of_a_plane_and_a_number_of_a_point_follow_their_formulas() {
    let mut bench = Bench::new("ported-datum-formulas");
    bench.param("h", 30.0);
    bench.param("g", 7.0);
    let made = bench.run(&datum(&bench, plane_from(OffsetBase::World(BasePlane::Xy), 5.0)));
    let plane = plane_made(&made).expect("a plane");
    let offset = ValueKey::Datum(DatumValue::Plane { datum: plane, field: DatumNumber::Offset });
    assert!(matches!(bench.set(offset, formula("h")), OpOutcome::Done { .. }), "the offset written as h");
    let made =
        bench.run(&datum(&bench, DatumShape::Point(PointDef::Manual { at: xyz(Point3 { x: 1.0, y: 2.0, z: 3.0 }) })));
    let point: Id<PointRec> =
        made.iter().find_map(|id| if let AnyId::Point(p) = id { Some(*p) } else { None }).expect("a point");
    let up = ValueKey::Datum(DatumValue::Point { datum: point, field: DatumNumber::At(Axis3::Z) });
    assert!(matches!(bench.set(up, formula("g*2")), OpOutcome::Done { .. }), "the height written as g * 2");
    bench.settle();
    let mut faults = Vec::new();
    let check = |bench: &Bench, faults: &mut Vec<String>, stand: Stand| {
        let plane_at = height(place_of(bench, AnyId::Plane(plane)));
        if !plane_at.is_some_and(|z| (z - stand.plane).abs() < SAME) {
            faults.push(format!("the plane stands at {plane_at:?}, not {}", stand.plane));
        }
        match place_of(bench, AnyId::Point(point)) {
            Some(DatumPlace::Point(p)) if p.distance(Point3 { x: 1.0, y: 2.0, z: stand.point }) < SAME => {}
            other => faults.push(format!("the point stands at {other:?}, not (1, 2, {})", stand.point)),
        }
    };
    check(&bench, &mut faults, Stand { plane: 30.0, point: 14.0 });
    bench.set_param("h", 12.0);
    bench.set_param("g", 10.0);
    check(&bench, &mut faults, Stand { plane: 12.0, point: 20.0 });
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Where the plane and the point of the formulas probe must stand, as heights.
#[derive(Clone, Copy)]
struct Stand {
    plane: f64,
    point: f64,
}
