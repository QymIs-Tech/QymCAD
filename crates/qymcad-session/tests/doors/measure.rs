//! What the measure reads off a built body: the wall of a hole d10 is a cylinder of diameter 10, the face a chamfer
//! of two equal setbacks leaves stands at 45 deg to the top it cut, and two faces of a block meeting square at 90 deg.

use qymcad_doc::{
    ChamferFeature, ChamferReference, ChamferSize, Combine, FaceOfPair, FeatureKind, FilletFeature, HoleFeature,
    HolePlace, HoleShape, HoleShift, Id, Node, PrimitiveFeature, PrimitiveShape, Target, TopoRef, Value,
};
use qymcad_kernel_port::SurfaceKind;
use qymcad_math::measure::{self, Cylinder, Item, ItemPair, Measured, Size};
use qymcad_math::{Placement, Plane, Vec3};
use qymcad_ops::{DerivedFacts, FaceAxis};

use crate::bench::{Bench, Block, FRONT, UP};

/// A cube of 20 standing on the table, its node.
fn cube(bench: &mut Bench) -> Id<Node> {
    bench.box_primitive(Block { size: Vec3 { x: 20.0, y: 20.0, z: 20.0 }, at: Vec3::ZERO, combine: Combine::NewBody })
}

/// The flat face of the own body of `node` facing `way`, as the measure takes it: its plane.
fn plane_facing(bench: &Bench, node: Id<Node>, way: Vec3) -> Option<Item> {
    let name = bench.face_towards(node, way);
    let place =
        bench.session.read().facts().face_place(Bench::body_ref(node), &TopoRef::one(bench.pick(node, name)))?;
    Some(Item::Plane(Plane { origin: place.origin, normal: place.normal }))
}

/// A flat face of the own body of a node, by the way it faces.
#[derive(Clone, Copy)]
struct Faced {
    node: Id<Node>,
    way: Vec3,
}

/// Two flat faces measured against each other.
#[derive(Clone, Copy)]
struct Between {
    first: Faced,
    second: Faced,
}

/// The angle the measure reads between two flat faces, deg.
fn between(bench: &Bench, faces: Between) -> Option<f64> {
    let first = plane_facing(bench, faces.first.node, faces.first.way)?;
    let second = plane_facing(bench, faces.second.node, faces.second.way)?;
    match measure::pair(ItemPair { first, second }) {
        Measured::Value(found) => found.angle.map(qymcad_math::Angle::to_degrees),
        Measured::NoValue => None,
    }
}

#[test]
fn the_wall_of_a_hole_reads_its_diameter() {
    let mut bench = Bench::new("measure-hole-wall");
    let block = cube(&mut bench);
    let top = TopoRef::one(bench.pick(block, bench.face_towards(block, UP)));
    let hole = bench.feature(FeatureKind::Hole(HoleFeature {
        source: Bench::body_ref(block),
        place: HolePlace::Face { face: top, shift: HoleShift { u: Value::literal(0.0), v: Value::literal(0.0) } },
        diameter: Value::literal(10.0),
        depth: Value::literal(10.0),
        shape: HoleShape::Simple,
    }));
    let diameter = wall_diameter(&bench, hole);
    assert!(diameter.is_some_and(|d| (d - 10.0).abs() < 1e-3), "the wall of the hole reads {diameter:?}, not 10");
}

/// The diameter the measure reads on the round wall of the own body of `node`: its first face on a cylinder (the wall
/// of a hole, of a boss, the face of a rounding).
fn wall_diameter(bench: &Bench, node: Id<Node>) -> Option<f64> {
    let facts = bench.session.read().facts();
    let wall = bench.body(node).built.faces().iter().find_map(|f| {
        let face = facts.face_facts(Bench::body_ref(node), &TopoRef::one(bench.pick(node, f.name)))?;
        match (face.surface, face.axis) {
            (SurfaceKind::Cylinder, FaceAxis::Round(round)) => Cylinder::new(round.axis, round.radius),
            _ => None,
        }
    });
    match wall.map(|c| measure::one(&Item::Cylinder(c))) {
        Some(Measured::Value(found)) => match found.size {
            Some(Size::Diameter(d)) => Some(d.mm),
            Some(Size::Length(_)) | None => None,
        },
        Some(Measured::NoValue) | None => None,
    }
}

/// The flat face of the own body of `node` facing `way` whose centre stands `height` along it, as the measure takes
/// it: its plane.
fn plane_at(bench: &Bench, node: Id<Node>, faced: Level) -> Option<Item> {
    let key = qymcad_rebuild::BodyKey::own(node);
    let derived = bench.derived();
    let name = bench.body(node).built.faces().iter().map(|f| f.name).find(|name| {
        derived.seen_place(key, *name).is_some_and(|seen| {
            seen.way.is_some_and(|w| w.get().dot(faced.way) > 0.999)
                && (seen.at.to_vec().dot(faced.way) - faced.height).abs() < 1e-6
        })
    })?;
    let place =
        bench.session.read().facts().face_place(Bench::body_ref(node), &TopoRef::one(bench.pick(node, name)))?;
    Some(Item::Plane(Plane { origin: place.origin, normal: place.normal }))
}

/// A flat face by the way it faces and how far along that way it stands.
#[derive(Clone, Copy)]
struct Level {
    way: Vec3,
    height: f64,
}

/// The distance the measure reads between two flat faces of the own body of `node`.
fn gap(bench: &Bench, node: Id<Node>, faces: Levels) -> Option<f64> {
    let first = plane_at(bench, node, faces.first)?;
    let second = plane_at(bench, node, faces.second)?;
    match measure::pair(ItemPair { first, second }) {
        Measured::Value(found) => found.distance.map(|d| d.mm),
        Measured::NoValue => None,
    }
}

/// Two flat faces of one body.
#[derive(Clone, Copy)]
struct Levels {
    first: Level,
    second: Level,
}

/// WHAT THE MEASURE READS OFF A HOLE, A BOSS AND A ROUNDING, AND THAT IT CHANGES NOTHING: the cube of 20 stands about Z
/// from the table to 20; a hole d10 10 deep in the middle of its top reads 10 from its floor to the top; a boss d12
/// standing 5 on the top reads its wall 12 and 5 from its top to the top of the cube; a rounding R2 of an upright edge
/// reads its face 4 across; the document is the same after every reading.
#[test]
fn a_hole_a_boss_and_a_rounding_read_their_sizes_and_the_measure_changes_nothing() {
    let mut failures = Vec::new();
    let mut bench = Bench::new("measure-hole-depth");
    let block = cube(&mut bench);
    let top = TopoRef::one(bench.pick(block, bench.face_towards(block, UP)));
    let hole = bench.feature(FeatureKind::Hole(HoleFeature {
        source: Bench::body_ref(block),
        place: HolePlace::Face { face: top, shift: HoleShift { u: Value::literal(0.0), v: Value::literal(0.0) } },
        diameter: Value::literal(10.0),
        depth: Value::literal(10.0),
        shape: HoleShape::Simple,
    }));
    let key = bench.session.read().head().key;
    let up = |height| Level { way: UP, height };
    let depth = gap(&bench, hole, Levels { first: up(20.0), second: up(10.0) });
    if !depth.is_some_and(|d| (d - 10.0).abs() < 1e-6) {
        failures.push(format!("the hole reads {depth:?} deep, not 10"));
    }
    if bench.session.read().head().key != key {
        failures.push("the measure of the hole changed the document".to_owned());
    }
    let mut bench = Bench::new("measure-boss");
    let _block = cube(&mut bench);
    let boss = bench.feature(FeatureKind::Primitive(PrimitiveFeature {
        shape: PrimitiveShape::Cylinder { radius: Value::literal(6.0), height: Value::literal(5.0) },
        placement: Placement::shift(Vec3 { x: 0.0, y: 0.0, z: 20.0 }),
        combine: Combine::Add(Target::PartBody),
    }));
    let wall = wall_diameter(&bench, boss);
    if !wall.is_some_and(|d| (d - 12.0).abs() < 1e-3) {
        failures.push(format!("the wall of the boss reads {wall:?}, not 12"));
    }
    let tall = gap(&bench, boss, Levels { first: up(25.0), second: up(20.0) });
    if !tall.is_some_and(|d| (d - 5.0).abs() < 1e-6) {
        failures.push(format!("the boss reads {tall:?} tall, not 5"));
    }
    let mut bench = Bench::new("measure-rounding");
    let block = cube(&mut bench);
    let upright = bench
        .body(block)
        .lines
        .iter()
        .find(|line| line.points.iter().all(|p| (p.x + 10.0).abs() < 1e-6 && (p.y + 10.0).abs() < 1e-6))
        .map(|line| line.name)
        .expect("the upright edge at (-10, -10)");
    let rounding = bench.feature(FeatureKind::Fillet(FilletFeature {
        legs: qymcad_doc::FilletLegs::Equal,
        counted_from: Vec::new(),
        edge_spans: Vec::new(),
        partial: qymcad_doc::FilletPartial::Whole,
        source: Bench::body_ref(block),
        edges: TopoRef::picks(vec![bench.pick(block, upright)]),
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
    }));
    let across = wall_diameter(&bench, rounding);
    if !across.is_some_and(|d| (d - 4.0).abs() < 1e-3) {
        failures.push(format!("the face of the rounding R2 reads {across:?} across, not 4"));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn a_chamfer_stands_at_45_to_the_top_and_two_faces_of_a_block_at_90() {
    let mut bench = Bench::new("measure-chamfer");
    let block = cube(&mut bench);
    let mut failures = Vec::new();
    let right =
        between(&bench, Between { first: Faced { node: block, way: UP }, second: Faced { node: block, way: FRONT } });
    if !right.is_some_and(|a| (a - 90.0).abs() < 1e-6) {
        failures.push(format!("the top and the front read {right:?}, not 90"));
    }
    let edge = bench
        .edges_at(block, 20.0)
        .into_iter()
        .find(|name| {
            let body = bench.body(block);
            body.built
                .edges()
                .iter()
                .any(|e| e.name == *name && (e.start.y + 10.0).abs() < 1e-6 && (e.end.y + 10.0).abs() < 1e-6)
        })
        .expect("the front top edge");
    let chamfer = bench.feature(FeatureKind::Chamfer(ChamferFeature {
        source: Bench::body_ref(block),
        edges: TopoRef::picks(vec![bench.pick(block, edge)]),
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
    }));
    let slant = Vec3 { x: 0.0, y: -1.0, z: 1.0 } * (1.0 / 2f64.sqrt());
    let opening = between(
        &bench,
        Between { first: Faced { node: chamfer, way: slant }, second: Faced { node: chamfer, way: UP } },
    );
    if !opening.is_some_and(|a| (a - 45.0).abs() < 1e-6) {
        failures.push(format!("the chamfer and the top read {opening:?}, not 45"));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
