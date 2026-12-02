//! THE TESSELLATION AT EVERY SCALE: a cylinder of radius 1 mm to 2 m is drawn round - its vertices at most 0.32 rad
//! apart about its axis, 21 segments a turn or more - with about the same number of triangles from 1 mm to 200 mm; a
//! ball of 100 m holds at most 40 times the triangles of a ball of 10 mm; every body of the run passes the invariants
//! of a landed body (every face tessellated, the mesh holding the body's volume within its sag), and two solids apart in
//! one body are both drawn; a straight edge is a line by its kind and is drawn through its two ends, a round one stays
//! round and is drawn along its curve.

use qymcad_kernel_port::{Combine, Intent, Landed, PatternAsk, PrimitiveAsk, PrimitiveShape, Work};
use qymcad_math::{Length, Placement, Vec3};

use super::bodies::{Bands, ball_mesh};
use super::fixture::{Ask, Kernel, Lands};
use super::invariant::{Neighbours, faults};

/// The largest step about the axis between vertices of a round body: above it the facets of a small part show (13
/// segments a turn at 0.5 rad did; 21 at 0.3 read smooth).
const SMOOTH_STEP: f64 = 0.32;
/// How many times the triangles of a round body may grow from 1 mm to 200 mm across: the deflection is a share of
/// the size, so the count barely moves (measured within 1.6 times).
const SAME_COUNT: f64 = 1.6;
/// How many times the triangles of a ball of 100 m may exceed those of a ball of 10 mm: past a 10 m diagonal the
/// ceiling of the deflection grows with the size (a fixed 1 mm gave 2500 times, past 2 GB of window).
const HUGE_BALL: usize = 40;

/// A primitive of `shape` landed as body 1.
fn landed(k: &mut Kernel, shape: PrimitiveShape) -> Landed {
    let work = Work::Primitive(PrimitiveAsk { shape, placement: Placement::IDENTITY, combine: Combine::NewBody });
    k.apply(Ask::new_body(1, work)).expect("a primitive")
}

/// The largest step about the Z axis between the vertices of a mesh, the turn closing it counted.
fn largest_step(landed: &Landed) -> f64 {
    let mut angles: Vec<f64> =
        landed.built.mesh().vertices().iter().filter(|v| v.x.hypot(v.y) > 1e-9).map(|v| v.y.atan2(v.x)).collect();
    angles.sort_by(f64::total_cmp);
    angles.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let (Some(first), Some(last)) = (angles.first(), angles.last()) else { return std::f64::consts::TAU };
    let wrap = first + std::f64::consts::TAU - last;
    angles.windows(2).map(|w| w[1] - w[0]).fold(wrap, f64::max)
}

#[test]
fn a_round_body_is_drawn_smooth_and_alike_from_one_millimetre_to_two_metres() {
    let mut faults_found = Vec::new();
    let mut counts = Vec::new();
    for radius in [1.0, 10.0, 100.0, 200.0, 1000.0, 2000.0] {
        let mut k = Kernel::new();
        let shape = PrimitiveShape::Cylinder { radius: Length::mm(radius), height: Length::mm(2.0 * radius) };
        let landed = landed(&mut k, shape);
        let step = largest_step(&landed);
        if step > SMOOTH_STEP {
            faults_found.push(format!("r = {radius} mm: vertices {step:.3} rad apart about the axis"));
        }
        faults_found.extend(
            faults(&k, &landed, Neighbours::OneFacePerSurface).into_iter().map(|f| format!("r = {radius}: {f}")),
        );
        if radius <= 200.0 {
            counts.push(landed.built.mesh().triangles().len());
        }
    }
    let (Some(least), Some(most)) = (counts.iter().min(), counts.iter().max()) else { panic!("no count") };
    let spread = f64::from(u32::try_from(*most).unwrap_or(u32::MAX)) / f64::from(u32::try_from(*least).unwrap_or(1));
    if spread > SAME_COUNT {
        faults_found.push(format!("the triangles grow with the size from 1 to 200 mm: {counts:?}"));
    }
    assert!(faults_found.is_empty(), "{}", faults_found.join("\n"));
}

#[test]
fn a_ball_of_a_hundred_metres_is_not_millions_of_triangles() {
    let mut small = Kernel::new();
    let small = landed(&mut small, PrimitiveShape::Sphere { radius: Length::mm(10.0) }).built.mesh().triangles().len();
    let mut huge = Kernel::new();
    let huge = landed(&mut huge, PrimitiveShape::Sphere { radius: Length::mm(100_000.0) });
    let count = huge.built.mesh().triangles().len();
    assert!(count <= HUGE_BALL * small, "a ball of 100 m holds {count} triangles against {small} of 10 mm");
}

#[test]
fn two_solids_apart_in_one_body_are_both_drawn_whole() {
    for shape in [
        PrimitiveShape::Sphere { radius: Length::mm(5.0) },
        PrimitiveShape::Torus { ring: Length::mm(10.0), tube: Length::mm(2.0) },
        PrimitiveShape::Cone { bottom: Length::mm(5.0), top: Length::mm(0.0), height: Length::mm(8.0) },
    ] {
        let mut k = Kernel::new();
        landed(&mut k, shape);
        let copies = vec![Placement::IDENTITY, Placement::shift(Vec3 { x: 100.0, y: 0.0, z: 0.0 })];
        let both = k
            .apply(Ask::on(
                Lands { body: 2, from: 1 },
                Work::Pattern(PatternAsk { joins: qymcad_kernel_port::PatternJoins::United, copies }),
                Intent::Places,
            ))
            .expect("two copies apart");
        let found = faults(&k, &both, Neighbours::OneFacePerSurface);
        assert!(found.is_empty(), "{shape:?} twice apart: {found:?}");
    }
}

/// A SMALL TRIANGLE OF A MESH IS NO CRACK: the door takes out faces narrower than the precision a limiting rounding
/// leaves, not faces of a small area. A ball of 0.2 mm in 40 x 20 bands is 800 flat faces (the two triangles of a quad
/// of a band lie in one plane), of 2e-4 mm^2 and more and about 0.01 mm wide; landed, the door notes no crack taken out
/// and every face stays. Reported behaviour: the funnel
/// knew a crack by its area alone, and on a 178 032-triangle mesh every operation copied the body and ran the repair of
/// small faces over it for nothing, 50 s each.
#[test]
fn the_faces_of_a_fine_mesh_are_not_taken_for_cracks() {
    let mut k = Kernel::new();
    let mesh = std::sync::Arc::new(ball_mesh(0.2, Bands { around: 40, up: 20 }));
    let work = Work::FromMesh(qymcad_kernel_port::MeshAsk { mesh });
    let _noted = k.notes();
    k.apply(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(1, work) }).expect("a body of the mesh");
    let cracks: Vec<String> =
        k.notes().iter().filter(|n| n.step == "clean/slivers").map(|n| format!("{n:?}")).collect();
    assert!(cracks.is_empty(), "small triangles of a mesh were taken for cracks: {cracks:?}");
    assert_eq!(k.faces(1).len(), 800, "every face of the mesh stays a face");
}

/// A STRAIGHT EDGE IS A LINE BY ITS KIND, DRAWN THROUGH ITS TWO ENDS: every edge of a block is `EdgeShape::Straight` and
/// its line holds 2 points; a cylinder's rims are round and drawn by more. Red before: a straight edge was "any other
/// curve", drawn by 25 points, and a pick took an edge for an axis only by counting 2.
#[test]
fn a_straight_edge_is_a_line_by_its_kind_and_is_drawn_through_its_two_ends() {
    use qymcad_mesh::EdgeShape;
    let mut k = Kernel::new();
    let size = qymcad_kernel_port::BlockSize { x: Length::mm(30.0), y: Length::mm(20.0), z: Length::mm(10.0) };
    let block = landed(&mut k, PrimitiveShape::Block { size });
    let mut faults = Vec::new();
    for edge in block.built.edges() {
        let drawn = block.lines.iter().find(|l| l.name == edge.name).map(|l| l.points.len());
        if edge.shape != EdgeShape::Straight || drawn != Some(2) {
            faults.push(format!("a block edge is {:?}, drawn by {drawn:?} points", edge.shape));
        }
    }
    let mut k = Kernel::new();
    let rod = landed(&mut k, PrimitiveShape::Cylinder { radius: Length::mm(5.0), height: Length::mm(10.0) });
    let rims: Vec<_> = rod.built.edges().iter().filter(|e| matches!(e.shape, EdgeShape::Circular(_))).collect();
    if rims.len() != 2 {
        faults.push(format!("the cylinder has {} round edges, not its two rims", rims.len()));
    }
    for rim in rims {
        let drawn = rod.lines.iter().find(|l| l.name == rim.name).map_or(0, |l| l.points.len());
        if drawn <= 2 {
            faults.push(format!("a rim of the cylinder is drawn by {drawn} points"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// How far a piece of the drawn rim of a disc of radius 100 may stand off the circle, mm: 24 points stood 0.86 mm off.
const RIM_SAG: f64 = 0.1;

/// THE RIM OF A DISC IS DRAWN ROUND: a cylinder of radius 100 and height 20 - every piece of the line drawn for each rim
/// within 0.1 mm of the circle at its middle. Reported behaviour: the edges of cylinders were drawn as broken lines,
/// 24 points on every rim whatever its size.
#[test]
fn the_rim_of_a_disc_is_drawn_round() {
    use qymcad_mesh::EdgeShape;
    let mut k = Kernel::new();
    let disc = landed(&mut k, PrimitiveShape::Cylinder { radius: Length::mm(100.0), height: Length::mm(20.0) });
    let mut faults = Vec::new();
    for rim in disc.built.edges().iter().filter(|e| matches!(e.shape, EdgeShape::Circular(_))) {
        let Some(line) = disc.lines.iter().find(|l| l.name == rim.name) else {
            faults.push("a rim is drawn by no line".to_owned());
            continue;
        };
        let off = line
            .points
            .windows(2)
            .map(|pair| {
                let middle =
                    Vec3 { x: f64::midpoint(pair[0].x, pair[1].x), y: f64::midpoint(pair[0].y, pair[1].y), z: 0.0 };
                100.0 - middle.length()
            })
            .fold(0.0, f64::max);
        if off > RIM_SAG {
            faults.push(format!("a rim drawn by {} points stands {off:.3} mm off the circle", line.points.len()));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
