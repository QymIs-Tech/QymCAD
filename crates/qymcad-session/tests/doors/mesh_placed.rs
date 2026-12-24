//! A MESH BODY MOVED, COPIED AND REFLECTED AS A MESH, through the document: the block of twelve triangles brought in
//! from an STL is moved, copied, set in a row, set round an axis and mirrored with no recognition before; every body
//! stands where the node puts it, a mesh of the volume of the block, its faces named as those of the block or apart
//! from them. What cannot be done to a mesh - copies united with it, a boolean, a rounding - is refused in words of its
//! own.
//!
//! Reported behaviour: a mesh that was not recognised could not be moved: the move said a body it needs was not built.

use std::collections::BTreeSet;

use qymcad_doc::{
    ArrayAxis, ArrayKeeps, ArrayRow, Axis3, BasePlane, BodyBooleanFeature, BodyOp, BodyRef, BodySlot,
    CircularArrayFeature, FeatureKind, FeaturePlane, LinearArrayFeature, MeshRecognisedFeature, MirrorFeature,
    MirrorKeeps, MoveBy, MoveFeature, MoveKeeps, NameId, RowStep, ToolMet, Value, XyzValues,
};
use qymcad_math::{Box3, Length, Point3, Span3, Vec3};
use qymcad_rebuild::{BodyDerived, BodyKey, Sheetness};

use crate::bench::Bench;
use crate::import::block_stl;
use crate::mesh_solid::{Brought, brought};

/// How near a corner of a body stands to where it should, mm: a file of single precision writes the block exactly.
const WITHIN: f64 = 1e-6;

/// The volume of the block 40 x 30 x 10, mm^3.
const VOLUME: f64 = 12_000.0;

/// How the faces of the bodies a node makes are named against those of the body they come from.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Named {
    /// By the same names.
    Kept,
    /// Every one by a name of its own, no two bodies sharing one.
    Apart,
}

/// A node on the block, and the bodies it must make, in the order of their slots.
struct Case {
    what: &'static str,
    kind: FeatureKind,
    boxes: Vec<Corners>,
    named: Named,
    /// The bodies standing after it, the block among them where the node leaves it.
    standing: usize,
}

/// The two corners of a box.
#[derive(Clone, Copy, Debug)]
struct Corners {
    min: Vec3,
    max: Vec3,
}

/// The numbers of `of` as values.
fn xyz(of: Vec3) -> XyzValues {
    XyzValues { x: Value::literal(of.x), y: Value::literal(of.y), z: Value::literal(of.z) }
}

/// The block carried by `by`.
fn block_at(by: Vec3) -> Corners {
    Corners { min: by, max: by + Vec3 { x: 40.0, y: 30.0, z: 10.0 } }
}

/// The block turned a quarter about Z through the origin, then carried by `by`.
fn turned_at(by: Vec3) -> Corners {
    Corners { min: by + x(-30.0), max: by + Vec3 { x: 0.0, y: 40.0, z: 10.0 } }
}

fn x(shift: f64) -> Vec3 {
    Vec3 { x: shift, y: 0.0, z: 0.0 }
}

/// The move of `source` by 100 along X after a quarter turn about Z.
fn moved(source: BodyRef, keeps: MoveKeeps) -> FeatureKind {
    let by = MoveBy { shift: xyz(x(100.0)), turn: xyz(Vec3 { x: 0.0, y: 0.0, z: 90.0 }) };
    FeatureKind::Move(MoveFeature { source, by, keeps })
}

/// Three of `source` in a row, 50 apart along X.
fn row(source: BodyRef, keeps: ArrayKeeps) -> FeatureKind {
    let along = |count: f64, step: f64| ArrayRow { count: Value::literal(count), step: RowStep::Vector(xyz(x(step))) };
    FeatureKind::LinearArray(LinearArrayFeature {
        source,
        features: Vec::new(),
        keeps,
        first: along(3.0, 50.0),
        second: along(1.0, 0.0),
        third: along(1.0, 0.0),
    })
}

/// Four of `source` round the Z of the part.
fn round(source: BodyRef, keeps: ArrayKeeps) -> FeatureKind {
    FeatureKind::CircularArray(CircularArrayFeature {
        source,
        features: Vec::new(),
        keeps,
        count: Value::literal(4.0),
        angle: Value::literal(360.0),
        axis: ArrayAxis::Part(Axis3::Z),
    })
}

/// `source` reflected through the plane YZ.
fn mirrored(source: BodyRef, keeps: MirrorKeeps) -> FeatureKind {
    let plane = FeaturePlane::World(BasePlane::Yz);
    FeatureKind::Mirror(MirrorFeature { source, features: Vec::new(), plane, keeps })
}

/// Every way a mesh is placed again.
fn cases(source: BodyRef) -> Vec<Case> {
    let image = Corners { min: x(-40.0), max: Vec3 { x: 0.0, y: 30.0, z: 10.0 } };
    let half_turn = Corners { min: Vec3 { x: -40.0, y: -30.0, z: 0.0 }, max: Vec3 { x: 0.0, y: 0.0, z: 10.0 } };
    let three_quarters = Corners { min: Vec3 { x: 0.0, y: -40.0, z: 0.0 }, max: Vec3 { x: 30.0, y: 0.0, z: 10.0 } };
    vec![
        Case {
            what: "moved",
            kind: moved(source, MoveKeeps::Moved),
            boxes: vec![turned_at(x(100.0))],
            named: Named::Kept,
            standing: 1,
        },
        Case {
            what: "copied",
            kind: moved(source, MoveKeeps::Both),
            boxes: vec![turned_at(x(100.0))],
            named: Named::Apart,
            standing: 2,
        },
        Case {
            what: "in a row",
            kind: row(source, ArrayKeeps::Apart),
            boxes: vec![block_at(x(50.0)), block_at(x(100.0))],
            named: Named::Apart,
            standing: 3,
        },
        Case {
            what: "round an axis",
            kind: round(source, ArrayKeeps::Apart),
            boxes: vec![turned_at(Vec3::ZERO), half_turn, three_quarters],
            named: Named::Apart,
            standing: 4,
        },
        Case {
            what: "reflected beside",
            kind: mirrored(source, MirrorKeeps::Apart),
            boxes: vec![image],
            named: Named::Kept,
            standing: 2,
        },
        Case {
            what: "reflected in place",
            kind: mirrored(source, MirrorKeeps::Image),
            boxes: vec![image],
            named: Named::Kept,
            standing: 1,
        },
    ]
}

/// The names of the faces and edges of `body`.
fn names_of(body: &BodyDerived) -> BTreeSet<NameId> {
    let faces = body.built.faces().iter().map(|face| face.name);
    faces.chain(body.built.edges().iter().map(|edge| edge.name)).collect()
}

/// What is wrong with `body` against the box `want`.
fn off(body: &BodyDerived, want: Corners) -> Option<String> {
    let mesh = body.built.mesh();
    let Box3::Spanned(span) = mesh.bounds() else { return Some("no extent".to_owned()) };
    let far = (span.min.to_vec() - want.min).length().max((span.max.to_vec() - want.max).length());
    let box_grown = span.grown(Length::mm(WITHIN));
    let inside = |at: Point3| box_grown.holds(Span3 { min: at, max: at });
    let laid = body.lines.iter().flat_map(|line| line.points.iter().copied()).all(inside)
        && body.vertices.iter().map(|vertex| vertex.at).all(inside);
    let right = body.sheet == Sheetness::Mesh
        && body.built.faces().len() == 6
        && body.lines.len() == 12
        && body.vertices.len() == 8
        && (mesh.volume() - VOLUME).abs() < WITHIN * VOLUME
        && far < WITHIN
        && laid;
    (!right).then(|| {
        format!(
            "{:?} of {} faces, {} edges, {} vertices, {} mm^3, {:?}..{:?} against {want:?}, its edges on it: {laid}",
            body.sheet,
            body.built.faces().len(),
            body.lines.len(),
            body.vertices.len(),
            mesh.volume(),
            span.min,
            span.max
        )
    })
}

/// The faults of `case` as the document holds it now.
fn faults_of(
    bench: &Bench,
    node: qymcad_doc::Id<qymcad_doc::Node>,
    case: &Case,
    block: &BTreeSet<NameId>,
) -> Vec<String> {
    let mut faults = Vec::new();
    let mut seen = block.clone();
    for (index, want) in (0u32..).zip(&case.boxes) {
        let key = BodyKey { node, slot: BodySlot { index } };
        let Some(body) = bench.derived().body(key) else {
            faults.push(format!("{}: no body {index}: {:?}", case.what, bench.state(node)));
            continue;
        };
        faults.extend(off(body, *want).map(|off| format!("{}: body {index} is {off}", case.what)));
        let of_faces = names_of(body);
        let named = if of_faces == *block { Named::Kept } else { Named::Apart };
        let own = case.named == Named::Kept || of_faces.is_disjoint(&seen);
        if named != case.named || !own {
            faults.push(format!("{}: body {index} is named {named:?}, its names its own: {own}", case.what));
        }
        seen.extend(of_faces);
    }
    let standing = bench.derived().bodies().values().filter(|body| body.consumed_by.is_none()).count();
    if standing != case.standing {
        faults.push(format!("{}: {standing} bodies stand, not {}", case.what, case.standing));
    }
    faults
}

#[test]
fn a_mesh_is_moved_copied_and_reflected_as_a_mesh_and_undone_and_redone() {
    let mut bench = Bench::new("mesh-placed");
    let file = block_stl(&bench.folder());
    let Brought { mesh, .. } = brought(&mut bench, file);
    let block = names_of(bench.body(mesh));
    let mut faults = Vec::new();
    for case in cases(Bench::body_ref(mesh)) {
        let node = bench.feature(case.kind.clone());
        bench.settle();
        faults.extend(faults_of(&bench, node, &case, &block));
        bench.undo_steps(1);
        bench.settle();
        let left = bench.derived().bodies().len();
        if left != 1 {
            faults.push(format!("{}: undone, {left} bodies are held", case.what));
        }
        bench.redo_steps(1);
        bench.settle();
        faults.extend(faults_of(&bench, node, &case, &block).into_iter().map(|fault| format!("redone, {fault}")));
        bench.undo_steps(1);
        bench.settle();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A MESH MOVED IS RECOGNISED WHERE IT STANDS: the block moved, then recognised, is the box of six faces there.
#[test]
fn a_mesh_moved_is_recognised_where_it_stands() {
    let mut bench = Bench::new("mesh-placed-recognised");
    let file = block_stl(&bench.folder());
    let Brought { mesh, .. } = brought(&mut bench, file);
    let there = bench.feature(moved(Bench::body_ref(mesh), MoveKeeps::Moved));
    let exact = bench.feature(FeatureKind::MeshRecognised(MeshRecognisedFeature {
        source: Bench::body_ref(there),
        tolerance: Value::literal(1.0),
        sharp: Value::literal(30.0),
        simplify: Value::literal(0.0),
    }));
    bench.settle();
    let body = bench.body(exact);
    let Box3::Spanned(span) = body.built.mesh().bounds() else { panic!("the box recognised has no extent") };
    let want = turned_at(x(100.0));
    assert_eq!(body.sheet, Sheetness::Solid);
    assert_eq!(body.built.faces().len(), 6);
    assert!((span.min.to_vec() - want.min).length() < 1e-4 && (span.max.to_vec() - want.max).length() < 1e-4);
}

#[test]
fn what_a_mesh_cannot_take_is_refused_in_words_of_its_own() {
    let mut bench = Bench::new("mesh-placed-refused");
    let file = block_stl(&bench.folder());
    let Brought { mesh, .. } = brought(&mut bench, file);
    let source = Bench::body_ref(mesh);
    let copy = bench.feature(moved(source, MoveKeeps::Both));
    bench.settle();
    let boolean = |op| {
        FeatureKind::BodyBoolean(BodyBooleanFeature {
            base: source,
            tool: Bench::body_ref(copy),
            op,
            met: ToolMet::InPart,
        })
    };
    let united = "rebuild-mesh-not-united";
    let exact_wanted = "rebuild-mesh-body";
    let asked = [
        Refused { kind: row(source, ArrayKeeps::United), says: united },
        Refused { kind: round(source, ArrayKeeps::United), says: united },
        Refused { kind: mirrored(source, MirrorKeeps::Both), says: united },
        Refused { kind: boolean(BodyOp::Cut), says: exact_wanted },
        Refused { kind: boolean(BodyOp::Union), says: exact_wanted },
        Refused { kind: boolean(BodyOp::Intersect), says: exact_wanted },
    ];
    let mut faults = Vec::new();
    for Refused { kind, says } in asked {
        let node = bench.feature(kind.clone());
        bench.settle();
        let said = bench.newly_failed(&[]);
        if bench.failed_nodes() != [node] || !said.iter().all(|why| why.contains(says)) {
            faults.push(format!("{kind:?} said {said:?}, not {says}"));
        }
        bench.undo_steps(1);
        bench.settle();
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A node a mesh cannot take, and the key of the words it is refused in.
struct Refused {
    kind: FeatureKind,
    says: &'static str,
}
