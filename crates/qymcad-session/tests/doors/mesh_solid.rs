//! A MESH TURNED INTO A SOLID THROUGH THE DOCUMENT: the block of twelve triangles brought in from an STL becomes a
//! solid by its node - six faces, the two triangles of each side one face, its volume of 12 000 - in the part the mesh
//! came into, the mesh consumed by it; a fine ball of 57 120 triangles made a solid within 0.01 mm comes out a third of
//! the faces at most, holding the mesh's volume within 0.5 per cent; a fine cylinder made lighter within 0.01 mm and
//! recognised within that is its side and two ends. Reported behaviour: a body made of a mesh as it is
//! hung the window on every operation after it; held to a hundred-thousandth of its size, a smooth handle made lighter
//! by 0.01 mm came out 8 544 regions of 21 234 triangles.

use std::f64::consts::{PI, TAU};
use std::path::PathBuf;

use qymcad_doc::{
    AnyId, BasePlane, BodyRef, BodySlot, ComponentRec, FeatureField, FeatureKind, FeaturePlane, FeatureValue, Id,
    MeshRecognisedFeature, MeshSolidFeature, Node, SplitBodyFeature, Value, ValueInput, ValueKey,
};
use qymcad_kernel_port::PieceCount;
use qymcad_math::Point3;
use qymcad_mesh::Triangle3;
use qymcad_ops::{Batch, BatchStep, FeatureOp, OnMadeBody, OpRequest, StepDoes, StepIndex};
use qymcad_rebuild::{BodyKey, Sheetness};
use qymcad_session::ImportFrom;

use crate::bench::Bench;
use crate::import::{block_stl, stl_of};
use crate::import_sources::land;

/// The part a mesh came into, entered, and the node of the mesh.
pub(crate) struct Brought {
    pub(crate) part: Id<ComponentRec>,
    pub(crate) mesh: Id<Node>,
}

/// `file` brought in as millimetres and its part entered.
pub(crate) fn brought(bench: &mut Bench, file: PathBuf) -> Brought {
    let part = *land(bench, ImportFrom::File(file)).first().expect("the mesh lands as a part");
    bench.enter(part);
    let mesh = bench.doc(|doc| doc.timeline().in_order().last().map(|node| node.id)).expect("the node of the mesh");
    Brought { part, mesh }
}

#[test]
fn a_mesh_brought_in_becomes_a_solid_of_its_flat_faces_in_its_part() {
    let mut bench = Bench::new("ported-mesh-solid-block");
    let file = block_stl(&bench.folder());
    let Brought { part, mesh } = brought(&mut bench, file);
    let solid = bench.feature(FeatureKind::MeshSolid(MeshSolidFeature {
        source: Bench::body_ref(mesh),
        simplify: Value::literal(0.0),
    }));
    bench.settle();
    let body = bench.body(solid);
    let faces = body.built.faces().len();
    let volume = body.built.mesh().volume();
    let consumed = bench.derived().body(BodyKey::own(mesh)).and_then(|b| b.consumed_by);
    let stands = bench.doc(|doc| doc.timeline().node(solid).map(|node| node.part));
    assert_eq!(faces, 6, "a side of two triangles is not one face: {faces} faces");
    assert!((volume - 12_000.0).abs() < 1e-6, "the solid holds {volume} mm^3, not the block's 12 000");
    assert_eq!(consumed, Some(solid), "the mesh stands beside the solid, a second body of the part");
    assert_eq!(stands, Some(part), "the solid does not stand in the mesh's part");
    assert!((bench.part_volume(part) - 12_000.0).abs() < 1e-6, "the part does not end in the solid");
}

/// The split of `mesh` across, `at` above the plane XY of its part.
fn split_at(mesh: Id<Node>, at: f64) -> FeatureKind {
    FeatureKind::SplitBody(SplitBodyFeature {
        source: Bench::body_ref(mesh),
        plane: FeaturePlane::World(BasePlane::Xy),
        offset: Value::literal(at),
        pieces: PieceCount::of(2),
    })
}

#[test]
fn a_mesh_is_split_by_a_plane_and_one_part_of_it_is_recognised() {
    let mut bench = Bench::new("mesh-split-recognised");
    let file = block_stl(&bench.folder());
    let Brought { mesh, .. } = brought(&mut bench, file);
    let split = bench.feature(split_at(mesh, 4.0));
    bench.settle();
    let own = BodyRef { node: split, slot: BodySlot::OWN };
    let above = BodyRef { node: split, slot: BodySlot { index: 1 } };
    let volume = |bench: &Bench, body: BodyRef| {
        let held = bench.derived().body(BodyKey::from(body)).expect("a side of the split");
        assert_eq!(held.sheet, Sheetness::Mesh, "a side of a mesh is a mesh");
        held.built.mesh().volume()
    };
    // the block stands 40 x 30 from the plane XY, 10 high
    assert!((volume(&bench, own) - 4_800.0).abs() < 1e-6);
    assert!((volume(&bench, above) - 7_200.0).abs() < 1e-6);
    let exact = bench.feature(FeatureKind::MeshRecognised(MeshRecognisedFeature {
        source: own,
        tolerance: Value::literal(1.0),
        sharp: Value::literal(30.0),
        simplify: Value::literal(0.0),
    }));
    bench.settle();
    assert_eq!(bench.body(exact).built.faces().len(), 6, "the part recognised is a box");
    assert!((bench.body(exact).built.mesh().volume() - 4_800.0).abs() < 1e-6);
    assert!((volume(&bench, above) - 7_200.0).abs() < 1e-6, "the other part is a mesh still");
    let consumed = |body: BodyRef| bench.derived().body(BodyKey::from(body)).and_then(|held| held.consumed_by);
    assert_eq!([consumed(own), consumed(above)], [Some(exact), None]);
    // the plane moved, the part recognised is recognised again on what is below it now
    let offset = ValueKey::Feature(FeatureValue { node: split, field: FeatureField::SplitOffset });
    let _moved = bench.set(offset, ValueInput::Literal(6.0));
    bench.settle();
    assert_eq!(bench.body(exact).built.faces().len(), 6);
    assert!((bench.body(exact).built.mesh().volume() - 7_200.0).abs() < 1e-6, "the part does not follow the plane");
    assert!((volume(&bench, above) - 4_800.0).abs() < 1e-6);
}

#[test]
fn a_plane_beside_a_mesh_splits_nothing_and_the_node_says_so() {
    let mut bench = Bench::new("mesh-split-missed");
    let file = block_stl(&bench.folder());
    let Brought { mesh, .. } = brought(&mut bench, file);
    let split = bench.feature(split_at(mesh, 25.0));
    bench.settle();
    let failed = bench.newly_failed(&[]);
    assert_eq!(bench.failed_nodes(), vec![split]);
    assert!(failed.iter().all(|why| why.contains("mesh-split-plane-misses")), "{failed:?}");
}

/// A ball of a mesh: its radius, its bands from pole to pole and the steps of each round it.
struct Ball {
    radius: f64,
    rings: u32,
    around: u32,
}

/// The triangles of `ball`, wound outwards.
fn ball(ball: &Ball) -> Vec<Triangle3> {
    let Ball { radius, rings, around } = *ball;
    let at = |ring: u32, step: u32| {
        let tilt = PI * f64::from(ring) / f64::from(rings);
        let turn = TAU * f64::from(step % around) / f64::from(around);
        Point3 { x: radius * tilt.sin() * turn.cos(), y: radius * tilt.sin() * turn.sin(), z: radius * tilt.cos() }
    };
    let mut triangles = Vec::new();
    for ring in 0..rings {
        for step in 0..around {
            let quad = [at(ring, step), at(ring + 1, step), at(ring + 1, step + 1), at(ring, step + 1)];
            if ring > 0 {
                triangles.push(Triangle3 { corners: [quad[0], quad[1], quad[3]] });
            }
            if ring + 1 < rings {
                triangles.push(Triangle3 { corners: [quad[1], quad[2], quad[3]] });
            }
        }
    }
    triangles
}

#[test]
fn a_heavy_mesh_becomes_a_lighter_solid_of_its_volume() {
    let mut bench = Bench::new("ported-mesh-solid-ball");
    let triangles = ball(&Ball { radius: 10.0, rings: 120, around: 240 });
    let file = stl_of(&bench.folder(), "ball.stl", &triangles);
    let Brought { mesh, .. } = brought(&mut bench, file);
    // the volume the mesh brought in holds, as the body of its node
    let want = bench.node_volume(mesh);
    let solid = bench.feature(FeatureKind::MeshSolid(MeshSolidFeature {
        source: Bench::body_ref(mesh),
        simplify: Value::literal(0.01),
    }));
    bench.settle();
    let body = bench.body(solid);
    let faces = body.built.faces().len();
    let volume = body.built.mesh().volume();
    assert!(faces * 3 <= triangles.len(), "the solid has {faces} faces of a mesh of {} triangles", triangles.len());
    assert!((volume - want).abs() < 0.005 * want, "the solid holds {volume} against the mesh's {want}");
}

/// A cylinder of a mesh standing on the origin: its radius and height, its steps round and its rows of quads up.
struct Rod {
    radius: f64,
    height: f64,
    around: u32,
    rows: u32,
}

/// The triangles of `rod`, its caps fanned from their centres, wound outwards.
fn cylinder(rod: &Rod) -> Vec<Triangle3> {
    let Rod { radius, height, around, rows } = *rod;
    let at = |row: u32, step: u32| {
        let turn = TAU * f64::from(step % around) / f64::from(around);
        Point3 { x: radius * turn.cos(), y: radius * turn.sin(), z: height * f64::from(row) / f64::from(rows) }
    };
    let bottom = Point3::ORIGIN;
    let top = Point3 { x: 0.0, y: 0.0, z: height };
    let mut triangles = Vec::new();
    for step in 0..around {
        for row in 0..rows {
            let quad = [at(row, step), at(row, step + 1), at(row + 1, step + 1), at(row + 1, step)];
            triangles.push(Triangle3 { corners: [quad[0], quad[1], quad[2]] });
            triangles.push(Triangle3 { corners: [quad[0], quad[2], quad[3]] });
        }
        triangles.push(Triangle3 { corners: [bottom, at(0, step + 1), at(0, step)] });
        triangles.push(Triangle3 { corners: [top, at(rows, step), at(rows, step + 1)] });
    }
    triangles
}

#[test]
fn a_simplified_mesh_is_recognised_within_its_simplification() {
    let mut bench = Bench::new("ported-mesh-recognised-simplified");
    let rod = cylinder(&Rod { radius: 10.0, height: 40.0, around: 360, rows: 80 });
    let file = stl_of(&bench.folder(), "rod.stl", &rod);
    let Brought { mesh, .. } = brought(&mut bench, file);
    let recognised = bench.feature(FeatureKind::MeshRecognised(MeshRecognisedFeature {
        source: Bench::body_ref(mesh),
        tolerance: Value::literal(1.0),
        sharp: Value::literal(30.0),
        simplify: Value::literal(0.01),
    }));
    bench.settle();
    let body = bench.body(recognised);
    let faces = body.built.faces().len();
    let volume = body.built.mesh().volume();
    let want = PI * 100.0 * 40.0;
    assert_eq!(faces, 3, "the rod came back as {faces} faces, not its side and two ends");
    assert!((volume - want).abs() < 0.005 * want, "the rod holds {volume} against {want}");
}

/// ONE SIDE OF A PLANE IS RECOGNISED IN ONE CHANGE: the mesh split and either side recognised by one request - one step
/// of undo, the side chosen an exact box and the other a mesh; undone, the mesh stands whole, and done again both
/// nodes stand.
#[test]
fn a_side_of_a_mesh_is_split_off_and_recognised_in_one_change() {
    /// The side recognised and the volumes of the two, mm^3.
    struct Row {
        slot: BodySlot,
        other: BodySlot,
        volume: f64,
        rest: f64,
    }
    let above = BodySlot { index: 1 };
    let rows = [
        Row { slot: BodySlot::OWN, other: above, volume: 4_800.0, rest: 7_200.0 },
        Row { slot: above, other: BodySlot::OWN, volume: 7_200.0, rest: 4_800.0 },
    ];
    for row in rows {
        let mut bench = Bench::new(&format!("mesh-side-{}", row.slot.index));
        let file = block_stl(&bench.folder());
        let Brought { part, mesh } = brought(&mut bench, file);
        let made = bench.run(&side_recognised(&bench, mesh, row.slot));
        bench.settle();
        let nodes: Vec<Id<Node>> =
            made.iter().filter_map(|id| if let AnyId::Node(node) = id { Some(*node) } else { None }).collect();
        let [split, exact] = nodes.as_slice() else { panic!("two nodes, not {made:?}") };
        let stands = |bench: &Bench| {
            let side = bench.body(*exact);
            assert_eq!(side.sheet, Sheetness::Solid);
            assert_eq!(side.built.faces().len(), 6);
            assert!((side.built.mesh().volume() - row.volume).abs() < 1e-6);
            let rest = bench.derived().body(BodyKey { node: *split, slot: row.other }).expect("the other side");
            assert_eq!(rest.sheet, Sheetness::Mesh);
            assert!((rest.built.mesh().volume() - row.rest).abs() < 1e-6);
            assert_eq!(rest.consumed_by, None);
        };
        stands(&bench);
        bench.undo_steps(1);
        bench.settle();
        assert!(bench.doc(|doc| doc.timeline().node(*split).is_none() && doc.timeline().node(*exact).is_none()));
        assert!((bench.part_volume(part) - 12_000.0).abs() < 1e-6, "the mesh stands whole again");
        bench.redo_steps(1);
        bench.settle();
        stands(&bench);
    }
}

/// The request that splits `mesh` 4 above XY and recognises its side `slot`.
fn side_recognised(bench: &Bench, mesh: Id<Node>, slot: BodySlot) -> OpRequest {
    let recognised = FeatureKind::MeshRecognised(MeshRecognisedFeature {
        source: Bench::body_ref(mesh),
        tolerance: Value::literal(1.0),
        sharp: Value::literal(30.0),
        simplify: Value::literal(0.0),
    });
    let OpRequest::Feature(FeatureOp::Create(create)) = bench.create(recognised) else {
        panic!("a node is made by a creation")
    };
    let steps = vec![
        BatchStep { at: None, does: StepDoes::Request(bench.create(split_at(mesh, 4.0))) },
        BatchStep {
            at: None,
            does: StepDoes::OnMadeBody(Box::new(OnMadeBody {
                create: *create,
                instead_of: Bench::body_ref(mesh),
                step: StepIndex { index: 0 },
                slot,
            })),
        },
    ];
    OpRequest::Batch(Batch { steps })
}
