//! A NODE DELETED BREAKS NO NEIGHBOUR THAT DOES NOT TOUCH IT, AND WHAT STOOD ON IT ALONE SAYS SO: a rounding of the
//! front top edge of a plate deleted alone, the chamfer of the back top edge laid on the rounded body goes on
//! chamfering the plate - more material than with both, less than the plate; a sketch seated on the top of the rounded
//! body and the pocket it cuts stay cut on the plate's top; a copy of the round face the rounding made, which the plate
//! has not, goes red rather than settle on a neighbour; a pocket cut into the body of the part deleted alone leaves
//! the chamfer below it chamfering the plate; every reader of a rounding deleted - a copy of its top face and a
//! chamfer - reads the plate, and so does a projection of the edge the plate keeps; and what stands on a red node is
//! red too.
//! A sketch seated on a face of a body deleted alone with no body under it stands where it stood, marked, through a
//! save and an open, until a plane is made for it where it stands.
//! Reported behaviour: deleting a rounding that stood above a chamfer in the list made the chamfer fail and leave the
//! body, though the two stand on opposite sides.

use qymcad_doc::{
    AnyId, BodyRef, ChamferFeature, ChamferReference, ChamferSize, Combine, EntityUse, Extent, FaceCopyFeature,
    FaceOfPair, FeatureKind, FilletFeature, Id, NameId, Node, ProjectionFollow, ProjectionSource, Target, TopoRef,
    Value,
};
use qymcad_math::{Frame3, Point2, Vec2, Vec3};
use qymcad_ops::{Cascade, DerivedFacts, EdgeRef, OpRequest, ProjSource, ProjectInto, SketchOp, SketchSeat};

use crate::bench::{Bench, Block, Circle, Rect};
use crate::kit::{contours_of, deleted, made_node, prism, red};

/// The plate: 60 x 40 x 12, standing on XY about the origin as a box primitive stands.
const PLATE: Vec3 = Vec3 { x: 60.0, y: 40.0, z: 12.0 };

/// The front top edge of the plate, at y = -20.
const FRONT: f64 = -PLATE.y / 2.0;
/// The back top edge of the plate, at y = 20.
const BACK: f64 = PLATE.y / 2.0;

/// The top edge of the body of `node` along X at `y`.
fn top_edge(bench: &Bench, node: Id<Node>, y: f64) -> NameId {
    bench
        .body(node)
        .built
        .edges()
        .iter()
        .find(|e| {
            (e.middle.z - PLATE.z).abs() < 1e-6 && (e.middle.y - y).abs() < 1e-6 && e.tangent.get().x.abs() > 0.99
        })
        .map(|e| e.name)
        .expect("a top edge along X")
}

/// The plate, and its front top edge rounded R2.
struct Rounded {
    plate: Id<Node>,
    rounding: Id<Node>,
}

fn rounded(bench: &mut Bench) -> Rounded {
    let plate = bench.box_primitive(Block { size: PLATE, at: Vec3::ZERO, combine: Combine::NewBody });
    let front = top_edge(bench, plate, FRONT);
    let spec = FeatureKind::Fillet(FilletFeature {
        legs: qymcad_doc::FilletLegs::Equal,
        counted_from: Vec::new(),
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        source: Bench::body_ref(plate),
        edges: TopoRef::picks(vec![bench.pick(plate, front)]),
        radius: Value::literal(2.0),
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
    });
    let rounding = made_node(bench, spec);
    bench.settle();
    Rounded { plate, rounding }
}

#[test]
fn deleting_a_rounding_does_not_break_a_chamfer_on_the_other_side() {
    let mut bench = Bench::new("ported-delete-rounding-keeps-chamfer");
    let Rounded { rounding, .. } = rounded(&mut bench);
    let back = top_edge(&bench, rounding, BACK);
    let spec = FeatureKind::Chamfer(ChamferFeature {
        source: Bench::body_ref(rounding),
        edges: TopoRef::picks(vec![bench.pick(rounding, back)]),
        size: ChamferSize::Symmetric { distance: Value::literal(2.0) },
        reference: ChamferReference {
            face: None,
            otherwise: FaceOfPair::First,
            order: qymcad_doc::LegOrder::Axes,
            turned: Vec::new(),
        },
        reach: qymcad_doc::EdgeReach::TangentChain,
        corner: qymcad_doc::ChamferCorner::Flat,
        overflow: qymcad_doc::BlendOverflow::KeepEdge,
        edge_sizes: Vec::new(),
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        counted_from: Vec::new(),
    });
    let chamfer = made_node(&mut bench, spec);
    bench.settle();
    let both = bench.node_volume(chamfer);
    deleted(&mut bench, AnyId::Node(rounding), Cascade::Alone);
    assert!(!red(&bench, chamfer), "the chamfer on the opposite side did not survive the rounding deleted");
    let after = bench.node_volume(chamfer);
    let plate = PLATE.x * PLATE.y * PLATE.z;
    assert!(after < plate - 1.0, "the chamfer takes nothing off: {after} against the plate's {plate}");
    assert!(
        after > both + 1.0,
        "the rounding is gone and the body holds no more than with both: {after} against {both}"
    );
}

#[test]
fn a_sketch_on_a_face_survives_deleting_the_rounding_under_it() {
    let mut bench = Bench::new("ported-delete-rounding-keeps-sketch");
    let Rounded { plate, rounding } = rounded(&mut bench);
    let top = bench.face_towards(rounding, crate::bench::UP);
    let face = bench.face_ref(rounding, top);
    let sketch = bench.sketch_on(SketchSeat::Face(face));
    bench.rect(sketch, Rect { centre: Point2::ORIGIN, half: Vec2 { x: 10.0, y: 5.0 } });
    let down = Extent::Length { value: Value::literal(-4.0) };
    let spec = prism(contours_of(&bench, sketch), down, Combine::Cut(Target::PartBody));
    let pocket = made_node(&mut bench, spec);
    bench.settle();
    let cut = bench.node_volume(pocket);
    deleted(&mut bench, AnyId::Node(rounding), Cascade::Alone);
    assert!(!red(&bench, pocket), "the pocket did not survive the rounding under its sketch deleted");
    let after = bench.node_volume(pocket);
    let plate_volume = PLATE.x * PLATE.y * PLATE.z;
    assert!(after < plate_volume - 100.0, "the pocket stays uncut: {after} against the plate's {plate_volume}");
    assert!(after > cut, "the rounding is gone and the body holds no more: {after} against {cut}");
    let seated = bench.doc(|doc| doc.sketch(sketch).map(|s| s.plane.clone()));
    assert!(
        matches!(&seated, Some(qymcad_doc::SketchPlane::Face { body, .. }) if *body == Bench::body_ref(plate)),
        "the sketch is not seated on the plate: {seated:?}"
    );
    // the face it names is a face of the plate as built now, not one the rounding made
    let named: Vec<NameId> = match &seated {
        Some(qymcad_doc::SketchPlane::Face { face, .. }) => face.query.picked().iter().map(|p| p.name).collect(),
        Some(_) | None => Vec::new(),
    };
    let of_plate: Vec<NameId> = bench.body(plate).built.faces().iter().map(|f| f.name).collect();
    assert!(
        !named.is_empty() && named.iter().all(|n| of_plate.contains(n)),
        "the sketch names the faces {named:?}, not faces of the plate"
    );
}

#[test]
fn a_reference_to_what_the_deleted_node_made_fails_honestly() {
    let mut bench = Bench::new("ported-delete-rounding-copy");
    let Rounded { plate, rounding } = rounded(&mut bench);
    let made: Vec<NameId> = bench.body(plate).built.faces().iter().map(|f| f.name).collect();
    let round = bench
        .body(rounding)
        .built
        .faces()
        .iter()
        .find(|f| !made.contains(&f.name))
        .map(|f| f.name)
        .expect("a face of the rounding");
    let spec = FeatureKind::FaceCopy(FaceCopyFeature {
        source: Bench::body_ref(rounding),
        faces: TopoRef::picks(vec![bench.pick(rounding, round)]),
    });
    let copy = made_node(&mut bench, spec);
    bench.settle();
    assert!(!red(&bench, copy), "GUARD: the copy of the round face is red before the delete");
    deleted(&mut bench, AnyId::Node(rounding), Cascade::Alone);
    assert!(red(&bench, copy), "the copy of a face the deleted rounding made settled on a neighbour");
}

#[test]
fn what_stands_on_a_red_node_is_red_too() {
    let mut bench = Bench::new("ported-red-on-red");
    let plate = bench.box_primitive(Block { size: PLATE, at: Vec3::ZERO, combine: Combine::NewBody });
    let back = top_edge(&bench, plate, BACK);
    let spec = FeatureKind::Chamfer(ChamferFeature {
        source: Bench::body_ref(plate),
        edges: TopoRef::picks(vec![bench.pick(plate, back)]),
        size: ChamferSize::Symmetric { distance: Value::literal(2.0) },
        reference: ChamferReference {
            face: None,
            otherwise: FaceOfPair::First,
            order: qymcad_doc::LegOrder::Axes,
            turned: Vec::new(),
        },
        reach: qymcad_doc::EdgeReach::TangentChain,
        corner: qymcad_doc::ChamferCorner::Flat,
        overflow: qymcad_doc::BlendOverflow::KeepEdge,
        edge_sizes: Vec::new(),
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        counted_from: Vec::new(),
    });
    let chamfer = made_node(&mut bench, spec);
    bench.settle();
    let front = top_edge(&bench, chamfer, FRONT);
    let spec = FeatureKind::Fillet(FilletFeature {
        legs: qymcad_doc::FilletLegs::Equal,
        counted_from: Vec::new(),
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        source: Bench::body_ref(chamfer),
        edges: TopoRef::picks(vec![bench.pick(chamfer, front)]),
        radius: Value::literal(2.0),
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
    });
    let rounding = made_node(&mut bench, spec);
    bench.settle();
    deleted(&mut bench, AnyId::Node(plate), Cascade::Alone);
    assert!(red(&bench, chamfer), "the chamfer on the deleted plate is not red");
    assert!(red(&bench, rounding), "the rounding on the red chamfer is not red");
}

#[test]
fn deleting_a_pocket_on_the_part_body_does_not_break_the_chamfer_below_it() {
    let mut bench = Bench::new("ported-delete-pocket-keeps-chamfer");
    let plate = bench.box_primitive(Block { size: PLATE, at: Vec3::ZERO, combine: Combine::NewBody });
    let top = bench.face_towards(plate, crate::bench::UP);
    let face = bench.face_ref(plate, top);
    let sketch = bench.sketch_on(SketchSeat::Face(face));
    bench.rect(sketch, Rect { centre: Point2::ORIGIN, half: Vec2 { x: 10.0, y: 5.0 } });
    let down = Extent::Length { value: Value::literal(-4.0) };
    let spec = prism(contours_of(&bench, sketch), down, Combine::Cut(Target::PartBody));
    let pocket = made_node(&mut bench, spec);
    bench.settle();
    let back = top_edge(&bench, pocket, BACK);
    let spec = FeatureKind::Chamfer(ChamferFeature {
        source: Bench::body_ref(pocket),
        edges: TopoRef::picks(vec![bench.pick(pocket, back)]),
        size: ChamferSize::Symmetric { distance: Value::literal(2.0) },
        reference: ChamferReference {
            face: None,
            otherwise: FaceOfPair::First,
            order: qymcad_doc::LegOrder::Axes,
            turned: Vec::new(),
        },
        reach: qymcad_doc::EdgeReach::TangentChain,
        corner: qymcad_doc::ChamferCorner::Flat,
        overflow: qymcad_doc::BlendOverflow::KeepEdge,
        edge_sizes: Vec::new(),
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        counted_from: Vec::new(),
    });
    let chamfer = made_node(&mut bench, spec);
    bench.settle();
    assert!(!red(&bench, chamfer), "GUARD: the chamfer is red before the delete");
    deleted(&mut bench, AnyId::Node(pocket), Cascade::Alone);
    assert!(!red(&bench, chamfer), "the chamfer below a pocket on the part body did not survive the pocket deleted");
    // the plate less the chamfer of 2 x 2 along the back edge of 60: 28800 - 120
    let after = bench.node_volume(chamfer);
    let want = PLATE.x * PLATE.y * PLATE.z - 0.5 * 2.0 * 2.0 * PLATE.x;
    assert!((after - want).abs() < 1.0, "the chamfer on the plate holds {after}, not {want}");
}

#[test]
fn every_reader_of_a_rounding_deleted_reads_the_body_under_it() {
    let mut bench = Bench::new("ported-delete-rounding-two-readers");
    let Rounded { rounding, .. } = rounded(&mut bench);
    let top = bench.face_towards(rounding, crate::bench::UP);
    let spec = FeatureKind::FaceCopy(FaceCopyFeature {
        source: Bench::body_ref(rounding),
        faces: TopoRef::picks(vec![bench.pick(rounding, top)]),
    });
    let copy = made_node(&mut bench, spec);
    let back = top_edge(&bench, rounding, BACK);
    let spec = FeatureKind::Chamfer(ChamferFeature {
        source: Bench::body_ref(rounding),
        edges: TopoRef::picks(vec![bench.pick(rounding, back)]),
        size: ChamferSize::Symmetric { distance: Value::literal(2.0) },
        reference: ChamferReference {
            face: None,
            otherwise: FaceOfPair::First,
            order: qymcad_doc::LegOrder::Axes,
            turned: Vec::new(),
        },
        reach: qymcad_doc::EdgeReach::TangentChain,
        corner: qymcad_doc::ChamferCorner::Flat,
        overflow: qymcad_doc::BlendOverflow::KeepEdge,
        edge_sizes: Vec::new(),
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        counted_from: Vec::new(),
    });
    let chamfer = made_node(&mut bench, spec);
    bench.settle();
    assert!(!red(&bench, copy) && !red(&bench, chamfer), "GUARD: a reader of the rounding is red before the delete");
    deleted(&mut bench, AnyId::Node(rounding), Cascade::Alone);
    let mut faults = Vec::new();
    if red(&bench, copy) {
        faults.push("the copy of the top face, which the plate keeps, went red");
    }
    if red(&bench, chamfer) {
        faults.push("the chamfer, the second reader of the rounding, went red");
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_projection_of_an_edge_of_a_rounding_deleted_reads_the_edge_of_the_body_under_it() {
    let mut bench = Bench::new("ported-delete-rounding-projection");
    let Rounded { plate, rounding } = rounded(&mut bench);
    let back = top_edge(&bench, rounding, BACK);
    let sketch = bench.sketch();
    let edge = EdgeRef { body: Bench::body_ref(rounding), edges: TopoRef::picks(vec![bench.pick(rounding, back)]) };
    let _projected = bench.run(&OpRequest::Sketch(SketchOp::Project(ProjectInto {
        sketch,
        source: ProjSource::Edges(vec![edge]),
        follow: ProjectionFollow::Associative,
        usage: EntityUse::Construction,
    })));
    bench.settle();
    let read = |bench: &Bench| -> Vec<BodyRef> {
        bench
            .sketch_held(sketch)
            .projections
            .iter()
            .map(|p| match &p.source {
                ProjectionSource::Edge { body, .. } | ProjectionSource::Face { body, .. } => *body,
            })
            .collect()
    };
    assert_eq!(read(&bench), vec![Bench::body_ref(rounding)], "GUARD: the projection reads the rounding");
    deleted(&mut bench, AnyId::Node(rounding), Cascade::Alone);
    assert_eq!(read(&bench), vec![Bench::body_ref(plate)], "the projection of the rounding deleted reads no plate");
    let node = bench.doc(|doc| qymcad_doc::node_holding(doc, AnyId::Sketch(sketch)).map(|n| n.id)).expect("its node");
    assert!(!red(&bench, node), "the sketch of the projection went red with the rounding deleted");
}

/// Whether the sketch `now` reads stands at `before`, with the same axes.
fn stands_at(now: &Seated, before: Option<Frame3>) -> bool {
    let Some(a) = before else { return false };
    let Some(b) = now.frame else { return false };
    let along = |p: qymcad_math::Unit3, q: qymcad_math::Unit3| p.get().dot(q.get()) > 1.0 - 1e-12;
    a.origin.distance(b.origin) < 1e-9 && along(a.x, b.x) && along(a.y, b.y)
}

/// Where `sketch` is seated and where its frame stands.
fn seated(bench: &Bench, sketch: Id<qymcad_doc::SketchRec>) -> Seated {
    let plane = bench.doc(|doc| doc.sketch(sketch).map(|s| s.plane.clone()));
    Seated { plane, frame: bench.session.read().facts().sketch_plane(sketch) }
}

/// What a sketch is seated on and where its frame stands.
struct Seated {
    plane: Option<qymcad_doc::SketchPlane>,
    frame: Option<Frame3>,
}

/// A SKETCH ON A FACE OF A BODY DELETED ALONE STANDS WHERE IT STOOD, MARKED, UNTIL A PLANE IS MADE FOR IT: the plate
/// deleted alone - the sketch on its top is still seated on that face, stands where it stood and is marked as having
/// lost its support, also once saved and opened; a plane made where it stands seats it there, unmarked, at the same
/// place. Reported behaviour: the sketch was moved onto a datum plane without a word; the person wants to be asked.
#[test]
fn a_sketch_on_a_face_of_a_body_deleted_stands_where_it_stood_marked_until_a_plane_is_made_for_it() {
    let mut bench = Bench::new("ported-delete-body-leaves-sketch");
    let plate = bench.box_primitive(Block { size: PLATE, at: Vec3::ZERO, combine: Combine::NewBody });
    bench.settle();
    let top = bench.face_towards(plate, crate::bench::UP);
    let face = bench.face_ref(plate, top);
    let sketch = bench.sketch_on(SketchSeat::Face(face));
    bench.circle(sketch, Circle { centre: Point2::ORIGIN, radius: 6.0 });
    bench.settle();
    let before = seated(&bench, sketch).frame;
    deleted(&mut bench, AnyId::Node(plate), Cascade::Alone);
    let mut faults = Vec::new();
    let left = seated(&bench, sketch);
    if !matches!(left.plane, Some(qymcad_doc::SketchPlane::Face { .. })) || !stands_at(&left, before) {
        faults.push(format!("the sketch left: on {:?} at {:?}, before at {before:?}", left.plane, left.frame));
    }
    if !lost(&bench, sketch) {
        faults.push("the sketch whose face is gone is not marked".to_owned());
    }
    let again = bench.reopened("left.qcad");
    let opened = seated(&again, sketch);
    if opened.plane != left.plane || !stands_at(&opened, before) || !lost(&again, sketch) {
        faults.push(format!("opened again the sketch stands on {:?} at {:?}", opened.plane, opened.frame));
    }
    let _planed = bench.run(&OpRequest::Sketch(SketchOp::PlaneWhereItStands(sketch)));
    bench.settle();
    let planed = seated(&bench, sketch);
    if !matches!(planed.plane, Some(qymcad_doc::SketchPlane::Datum(_)))
        || !stands_at(&planed, before)
        || lost(&bench, sketch)
    {
        faults.push(format!("a plane made for it: on {:?} at {:?}", planed.plane, planed.frame));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Whether the rebuild marks `sketch` as standing without its support.
fn lost(bench: &Bench, sketch: Id<qymcad_doc::SketchRec>) -> bool {
    let read = bench.session.read();
    let node = qymcad_doc::node_holding(read.doc(), AnyId::Sketch(sketch)).map(|n| n.id);
    node.and_then(|node| read.derived().node(node))
        .is_some_and(|built| built.notes.contains(&qymcad_rebuild::NodeNote::SeatLost))
}
