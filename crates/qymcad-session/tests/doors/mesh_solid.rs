//! A MESH TURNED INTO A SOLID THROUGH THE DOCUMENT: the block of twelve triangles brought in from an STL becomes a
//! solid by its node - six faces, the two triangles of each side one face, its volume of 12 000 - in the part the mesh
//! came into, the mesh consumed by it; a fine ball of 57 120 triangles made a solid within 0.01 mm comes out a third of
//! the faces at most, holding the mesh's volume within 0.5 per cent; a fine cylinder made lighter within 0.01 mm and
//! recognised within that is its side and two ends. Reported behaviour: a body made of a mesh as it is
//! hung the window on every operation after it; held to a hundred-thousandth of its size, a smooth handle made lighter
//! by 0.01 mm came out 8 544 regions of 21 234 triangles.

use std::f64::consts::{PI, TAU};
use std::path::PathBuf;

use qymcad_doc::{ComponentRec, FeatureKind, Id, MeshRecognisedFeature, MeshSolidFeature, Node, Value};
use qymcad_math::Point3;
use qymcad_mesh::Triangle3;
use qymcad_rebuild::BodyKey;
use qymcad_session::ImportFrom;

use crate::bench::Bench;
use crate::import::{block_stl, stl_of};
use crate::import_sources::land;

/// The part a mesh came into, entered, and the node of the mesh.
struct Brought {
    part: Id<ComponentRec>,
    mesh: Id<Node>,
}

/// `file` brought in as millimetres and its part entered.
fn brought(bench: &mut Bench, file: PathBuf) -> Brought {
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
