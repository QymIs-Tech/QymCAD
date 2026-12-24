//! A datum of an assembly stands on a face, an edge or a vertex of a part placed in it: a plane offset from the top of
//! a block, an axis along one of its upright edges, a point at one of its corners, each read on the part's body and
//! carried into the assembly through a reference the assembly holds, so it stands where the part stands and follows
//! the part when it is moved. A face of the assembly's own body, which it has none of, is refused in words.

use qymcad_doc::{AnyId, AxisDef, DatumBody, Id, Node, OffsetBase, PointDef, Refusal, RefusalCode, TopoRef};
use qymcad_math::{Angle, AxisLine, Placement, Point3, Unit3, Vec3};
use qymcad_ops::{AssemblyOp, Cascade, DatumShape, DeleteNode, OpRequest, PlaceComponent, TimelineOp};
use qymcad_rebuild::DatumPlace;

use crate::bench::{Bench, UP, datum_in, plane_from};

/// The block of the part: 20 x 20 x 10 mm.
const BLOCK: Vec3 = Vec3 { x: 20.0, y: 20.0, z: 10.0 };

/// The plane stands this far over the top of the block, mm.
const OVER: f64 = 5.0;

/// Where the part of the block stands in the assembly at first: shifted.
fn at_first() -> Placement {
    Placement::shift(Vec3 { x: 30.0, y: 0.0, z: 5.0 })
}

/// Where the part of the block is moved to: turned a quarter about the upright of the origin, then shifted.
fn moved() -> Placement {
    let upright = AxisLine { origin: Point3::ORIGIN, direction: Unit3::Z };
    Placement::about_line(upright, Angle::degrees(90.0)).then(Placement::shift(Vec3 { x: -10.0, y: 40.0, z: 0.0 }))
}

/// The nearness of two places read through the kernel's mesh, mm.
const SAME: f64 = 1e-6;

/// What of the block a datum of the assembly stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum On {
    /// Offset over the top face.
    Top,
    /// Along the upright edge at the lower corner of the block.
    Edge,
    /// At that corner.
    Corner,
}

/// A datum of the assembly to make on the block.
struct Case {
    on: On,
    shape: DatumShape,
}

/// A datum made, what it stands on, and the node that holds it.
#[derive(Clone, Copy)]
struct Made {
    id: AnyId,
    on: On,
    node: Option<Id<Node>>,
}

/// Where a datum on `on` stands, read by [`read_at`], with the part placed by `placement` and the lower corner of the
/// block at `corner` in the part.
fn wanted(on: On, placement: Placement, corner: Point3) -> Point3 {
    let at = placement.point(corner);
    match on {
        On::Top => Point3 { x: 0.0, y: 0.0, z: at.z + BLOCK.z + OVER },
        On::Edge => Point3 { x: at.x, y: at.y, z: 0.0 },
        On::Corner => at,
    }
}

/// The place a datum stands at, read as a point: a plane by its height over the origin, an axis by its point at the
/// height 0, a point as it is.
fn read_at(place: DatumPlace) -> Point3 {
    match place {
        DatumPlace::Plane(qymcad_ops::PlacedPlane { frame, .. }) => Point3 { x: 0.0, y: 0.0, z: frame.origin.z },
        DatumPlace::Axis(line) => {
            let along = -line.origin.z / line.direction.get().z;
            line.origin + line.direction.get() * along
        }
        DatumPlace::Point(at) => at,
    }
}

/// Every datum of `made` checked to stand where it should with the part as `at` places it, the faults told under its
/// words.
fn stands(bench: &Bench, made: &[Made], at: Stood) -> Vec<String> {
    let mut faults = Vec::new();
    for one in made {
        let want = wanted(one.on, at.placement, at.corner);
        match bench.derived().datums().get(&one.id).copied().map(read_at) {
            Some(place) if place.distance(want) <= SAME => {}
            other => faults.push(format!("{:?} {}: {other:?}, {want:?} wanted", one.on, at.when)),
        }
    }
    faults
}

/// Where the part stands for a look at the datums, and the words of when.
#[derive(Clone, Copy)]
struct Stood {
    placement: Placement,
    corner: Point3,
    when: &'static str,
}

/// THE DATUMS OF AN ASSEMBLY ON A PART: a plane over the top of the block, an axis along its upright edge and a point
/// at its corner, made in the root on the part's body; each stands where the part stands, shifted and then turned a
/// quarter; the plane deleted, the axis and the point stand and keep their references, the plane's goes; undone, it
/// is back with its reference. Red before: a datum of an assembly on a body was refused.
#[test]
fn a_datum_of_an_assembly_stands_on_a_face_an_edge_and_a_vertex_of_a_part_and_follows_it() {
    let mut bench = Bench::new("assembly-datums-on-a-part");
    let source = bench.part();
    let block = bench.block(BLOCK);
    let top = bench.face_towards(block, UP);
    let body = Bench::body_ref(block);
    let low = |at: Point3| at.x + at.y;
    let edge = bench
        .body(block)
        .built
        .edges()
        .iter()
        .filter(|e| (e.start.z - e.end.z).abs() > 1.0)
        .min_by(|a, b| low(a.start).total_cmp(&low(b.start)))
        .cloned()
        .expect("GUARD: an upright edge");
    // the name the body gives its vertex at the start of the edge, as the kernel named it
    let corner = bench
        .body(block)
        .vertices
        .iter()
        .find(|v| v.at.distance(edge.start) < SAME)
        .map(|v| v.name)
        .expect("GUARD: a vertex at the start of the edge");
    bench.in_root();
    let root = bench.root();
    let place = |bench: &mut Bench, placement: Placement| {
        let _placed =
            bench.run(&OpRequest::Assembly(AssemblyOp::Place(PlaceComponent { component: source, placement })));
    };
    place(&mut bench, at_first());
    let mut face = plane_from(OffsetBase::Face(TopoRef::one(bench.pick(block, top))), OVER);
    if let DatumShape::Plane(shape) = &mut face
        && let qymcad_doc::PlaneDef::Offset(offset) = &mut shape.def
    {
        offset.body = DatumBody::Of(body);
    }
    let cases = [
        Case { on: On::Top, shape: face },
        Case {
            on: On::Edge,
            shape: DatumShape::Axis(AxisDef::FromEdge {
                edge: TopoRef::one(bench.pick(block, edge.name)),
                body: DatumBody::Of(body),
            }),
        },
        Case {
            on: On::Corner,
            shape: DatumShape::Point(PointDef::AtVertex {
                vertex: TopoRef::one(bench.pick(block, corner)),
                body: DatumBody::Of(body),
            }),
        },
    ];
    let mut faults = Vec::new();
    let mut made: Vec<Made> = Vec::new();
    for case in &cases {
        let ids = bench.run(&datum_in(root, case.shape.clone()));
        let node = ids.iter().find_map(|id| if let AnyId::Node(node) = id { Some(*node) } else { None });
        match ids.iter().find(|id| matches!(id, AnyId::Plane(_) | AnyId::Axis(_) | AnyId::Point(_))) {
            Some(id) => made.push(Made { id: *id, on: case.on, node }),
            None => faults.push(format!("{:?}: not made: {ids:?}", case.on)),
        }
    }
    let refs = |bench: &Bench| bench.doc(|doc| doc.external_refs().iter().filter(|r| r.consumer == root).count());
    let corner_at = edge.start;
    faults.extend(stands(&bench, &made, Stood { placement: at_first(), corner: corner_at, when: "shifted" }));
    place(&mut bench, moved());
    faults.extend(stands(&bench, &made, Stood { placement: moved(), corner: corner_at, when: "turned and shifted" }));
    if refs(&bench) != 3 {
        faults.push(format!("{} references held for three datums", refs(&bench)));
    }
    let over_top = made.iter().find(|one| one.on == On::Top).and_then(|one| one.node);
    if let Some(node) = over_top {
        let _gone =
            bench.run(&OpRequest::Timeline(TimelineOp::Delete(DeleteNode { node, dependents: Cascade::Alone })));
        let kept: Vec<Made> = made.iter().filter(|one| one.on != On::Top).copied().collect();
        faults.extend(stands(
            &bench,
            &kept,
            Stood { placement: moved(), corner: corner_at, when: "after the plane went" },
        ));
        if refs(&bench) != 2 {
            faults.push(format!("the plane deleted: {} references held, 2 wanted", refs(&bench)));
        }
        bench.undo_steps(1);
        bench.settle();
        faults.extend(stands(
            &bench,
            &made,
            Stood { placement: moved(), corner: corner_at, when: "the delete undone" },
        ));
        if refs(&bench) != 3 {
            faults.push(format!("the delete undone: {} references held, 3 wanted", refs(&bench)));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The key of the words a refusal says, when it says its own.
fn said(refusal: &Refusal) -> Option<qymcad_phrase::MessageKey> {
    if let RefusalCode::Said(notice) = &refusal.cause { Some(notice.phrase.key.clone()) } else { None }
}

#[test]
fn a_datum_of_an_assembly_on_a_face_of_its_own_body_is_refused_in_words() {
    let mut bench = Bench::new("assembly-datums-own-body");
    let block = bench.block(BLOCK);
    let top = bench.face_towards(block, UP);
    bench.in_root();
    let root = bench.root();
    let own = plane_from(OffsetBase::Face(TopoRef::one(bench.pick(block, top))), OVER);
    let refusal = bench.refused(&datum_in(root, own));
    assert_eq!(
        said(&refusal),
        Some(qymcad_phrase::MessageKey::Builtin(qymcad_phrase::key!("datum-assembly-on-body"))),
        "{refusal:?}"
    );
}
