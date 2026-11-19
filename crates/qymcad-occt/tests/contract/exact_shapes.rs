//! THE EXACT SHAPES OF THE KERNEL: a ring of radii 10 and 4 pushed up is a tube of four faces - two annular ends and two
//! cylinders - holding its volume; a cylinder and a truncated cone are three faces, a sphere and a torus one; the round
//! wall of a cylinder gives the Z axis through its centre and a flat end no axis; a side of a cube drafted 10 deg about
//! its foot leans its top 10 tan 10 deg off; a sweep stands over its profile where the profile is drawn, a path drawn
//! from its far end alike, its side faces one to an edge of the profile.

use core::f64::consts::PI;

use qymcad_curve2::wire::encode_curves;
use qymcad_curve2::{Arc2, Curve, Segment2, Sweep};
use qymcad_kernel_port::{
    Answer, BodyKey, BoxReading, Combine, DraftAsk, FaceAxis, FaceOn, FaceRole, Intent, NameId, PlacedWire,
    PrimitiveShape, Profiles, Question, SurfaceKind, SweepAsk, SweepPath, Work,
};
use qymcad_math::{Angle, Box3, Frame3, Length, Plane, Point2, Point3, Unit3, Vec3};

use super::bodies::primitive;
use super::fixture::{Ask, Kernel, Lands};
use super::kit::{Way, export_mesh, prism, square_run, wire};

const BODY: u64 = 1;
const DRAFTED: u64 = 2;

/// A whole circle of `radius` about `centre`.
fn circle(centre: Point2, radius: f64) -> Curve {
    Curve::Round(Arc2 { centre, radius, start: Angle::radians(0.0), sweep: Sweep::Whole })
}

#[test]
fn a_ring_pushed_up_is_a_tube_of_four_faces() {
    let mut k = Kernel::new();
    let ring = wire(&[circle(Point2::ORIGIN, 10.0)], &[vec![circle(Point2::ORIGIN, 4.0)]]);
    k.apply(Ask::new_body(BODY, prism(ring, 8.0, Combine::NewBody))).expect("a tube");
    let faces = k.faces(BODY);
    let rounds = faces.iter().filter(|f| f.kind == SurfaceKind::Cylinder).count();
    let volume = k.volume(BODY);
    let want = PI * (100.0 - 16.0) * 8.0;
    assert!(faces.len() == 4 && rounds == 2, "the tube has {} faces, {rounds} of them round", faces.len());
    assert!((volume - want).abs() < 1e-6 * want, "the tube holds {volume}, not {want}");
}

/// A primitive and the faces it has.
struct Primitive {
    name: &'static str,
    shape: PrimitiveShape,
    faces: usize,
}

#[test]
fn a_cylinder_and_a_cone_are_three_faces_a_sphere_and_a_torus_one() {
    let mm = Length::mm;
    let rows = [
        Primitive { name: "cylinder", shape: PrimitiveShape::Cylinder { radius: mm(5.0), height: mm(20.0) }, faces: 3 },
        Primitive { name: "sphere", shape: PrimitiveShape::Sphere { radius: mm(7.0) }, faces: 1 },
        Primitive {
            name: "truncated cone",
            shape: PrimitiveShape::Cone { bottom: mm(6.0), top: mm(3.0), height: mm(10.0) },
            faces: 3,
        },
        Primitive { name: "torus", shape: PrimitiveShape::Torus { ring: mm(10.0), tube: mm(3.0) }, faces: 1 },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut k = Kernel::new();
        k.apply(Ask::new_body(BODY, primitive(row.shape))).expect("a primitive");
        let faces = k.faces(BODY).len();
        if faces != row.faces {
            faults.push(format!("a {} has {faces} faces, not {}", row.name, row.faces));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn the_round_wall_of_a_cylinder_gives_the_z_axis_and_a_flat_end_none() {
    let mut k = Kernel::new();
    let shape = PrimitiveShape::Cylinder { radius: Length::mm(5.0), height: Length::mm(20.0) };
    k.apply(Ask::new_body(BODY, primitive(shape))).expect("a cylinder");
    let mut faults = Vec::new();
    for face in k.faces(BODY) {
        let answer = k.ask(&Question::FaceAxis { face: FaceOn { body: BodyKey::from_bits(BODY), face: face.name } });
        match (face.kind, answer) {
            (SurfaceKind::Cylinder, Answer::FaceAxis(FaceAxis::Axis { axis })) => {
                let off = Vec3 { x: axis.origin.x, y: axis.origin.y, z: 0.0 }.length();
                if axis.direction.get().z.abs() < 0.999 || off > 1e-6 {
                    faults.push(format!("the wall's axis is {axis:?}, not Z through the centre"));
                }
            }
            (SurfaceKind::Plane, Answer::FaceAxis(FaceAxis::NotRound)) => {}
            (kind, other) => faults.push(format!("a face of {kind:?} answered {other:?}")),
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The span along X of the corners of the mesh of `body` standing between `low` and `high`.
fn span_x(k: &Kernel, body: u64, band: Band) -> f64 {
    let built = export_mesh(k, body, 0.1);
    let xs: Vec<f64> =
        built.mesh().vertices().iter().filter(|p| p.z >= band.low && p.z <= band.high).map(|p| p.x).collect();
    xs.iter().copied().fold(f64::MIN, f64::max) - xs.iter().copied().fold(f64::MAX, f64::min)
}

/// A band of heights.
#[derive(Clone, Copy)]
struct Band {
    low: f64,
    high: f64,
}

#[test]
fn a_side_of_a_cube_drafted_about_its_foot_leans_its_top_by_the_angle() {
    let mut k = Kernel::new();
    k.block(BODY, 10.0, Point3::ORIGIN);
    let side = k.face(BODY, Vec3 { x: 1.0, y: 0.0, z: 0.0 }, Point3 { x: 10.0, y: 5.0, z: 5.0 });
    let draft = Work::Draft(DraftAsk {
        faces: vec![side],
        angle: Angle::degrees(10.0),
        pull: Unit3::Z,
        neutral: Plane { origin: Point3::ORIGIN, normal: Unit3::Z },
    });
    k.apply(Ask::on(Lands { body: DRAFTED, from: BODY }, draft, Intent::ChangesFaces)).expect("a draft");
    let foot = span_x(&k, DRAFTED, Band { low: -0.01, high: 0.01 });
    let top = span_x(&k, DRAFTED, Band { low: 9.99, high: 10.01 });
    let lean = 10.0 * 10.0_f64.to_radians().tan();
    assert!(k.faces(DRAFTED).len() >= 6, "the drafted cube is open: {} faces", k.faces(DRAFTED).len());
    assert!(((foot - top).abs() - lean).abs() < 0.05, "the foot spans {foot} and the top {top}: not {lean} apart");
}

/// A sweep of the table: the triangle drawn on `on`, the path from `from` to `to` drawn on `path`, and the box it must
/// fill.
struct Run {
    name: &'static str,
    on: Frame3,
    corners: [Point2; 3],
    path: Frame3,
    from: Point2,
    to: Point2,
    min: Point3,
    max: Point3,
}

/// The closed wire of the straight sides through `corners`.
fn sides(corners: &[Point2]) -> Vec<Curve> {
    (0..corners.len())
        .map(|i| Curve::Line(Segment2 { from: corners[i], to: corners[(i + 1) % corners.len()] }))
        .collect()
}

#[test]
fn a_sweep_stands_over_its_profile_where_it_is_drawn() {
    let table = Frame3::WORLD;
    // an upright plane through y = 3: its X the world X, its Y the world Z
    let upright = Frame3 { origin: Point3 { x: 0.0, y: 3.0, z: 0.0 }, x: Unit3::X, y: Unit3::Z };
    // the face x = -5 looking down -X: its X the world Z, its Y the world Y
    let side = Frame3 { origin: Point3 { x: -5.0, y: 0.0, z: 0.0 }, x: Unit3::Z, y: Unit3::Y };
    // the face y = -20 looking down -Y: its X the world X, its Y the world Z
    let front = Frame3 { origin: Point3 { x: 0.0, y: -20.0, z: 0.0 }, x: Unit3::X, y: Unit3::Z };
    let triangle = [Point2 { x: 4.0, y: 3.0 }, Point2 { x: 8.0, y: 3.0 }, Point2 { x: 4.0, y: 6.0 }];
    let rows = [
        Run {
            name: "up from a corner of a triangle on the table",
            on: table,
            corners: triangle,
            path: upright,
            from: Point2 { x: 4.0, y: 0.0 },
            to: Point2 { x: 4.0, y: 20.0 },
            min: Point3 { x: 4.0, y: 3.0, z: 0.0 },
            max: Point3 { x: 8.0, y: 6.0, z: 20.0 },
        },
        Run {
            name: "the same path drawn from its far end",
            on: table,
            corners: triangle,
            path: upright,
            from: Point2 { x: 4.0, y: 20.0 },
            to: Point2 { x: 4.0, y: 0.0 },
            min: Point3 { x: 4.0, y: 3.0, z: 0.0 },
            max: Point3 { x: 8.0, y: 6.0, z: 20.0 },
        },
        Run {
            name: "along X from a triangle on a side face",
            on: side,
            corners: [Point2 { x: 30.0, y: -20.0 }, Point2 { x: 31.0, y: -16.0 }, Point2 { x: 30.0, y: -16.0 }],
            path: front,
            from: Point2 { x: -5.0, y: 30.0 },
            to: Point2 { x: 5.0, y: 30.0 },
            min: Point3 { x: -5.0, y: -20.0, z: 30.0 },
            max: Point3 { x: 5.0, y: -16.0, z: 31.0 },
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut k = Kernel::new();
        let profiles = Profiles { plane: row.on, regions: vec![encode_curves(&sides(&row.corners))] };
        let line = Curve::Line(Segment2 { from: row.from, to: row.to });
        let path = SweepPath::Sketch { path: PlacedWire { plane: row.path, wire: encode_curves(&[line]) } };
        let sweep = Work::Sweep(SweepAsk { profiles, path, combine: Combine::NewBody });
        if let Err(refused) = k.apply(Ask::new_body(BODY, sweep)) {
            faults.push(format!("{}: refused {:?}", row.name, refused.reason));
            continue;
        }
        let bounds = k.ask(&Question::Bounds { body: BodyKey::from_bits(BODY), reading: BoxReading::Exact });
        let Answer::Bounds(Box3::Spanned(span)) = bounds else {
            faults.push(format!("{}: no box: {bounds:?}", row.name));
            continue;
        };
        let stands = span.min.distance(row.min) < 0.05 && span.max.distance(row.max) < 0.05;
        if !stands {
            faults.push(format!("{}: stands at {span:?}, not from {:?} to {:?}", row.name, row.min, row.max));
        }
        // three sides along the path and the two ends
        let faces = k.faces(BODY).len();
        if faces != 5 {
            faults.push(format!("{}: {faces} faces, not the three sides of the triangle and its two ends", row.name));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A profile of the mitred sweeps: a square of half 1 about the origin, a hole of half `hole` in it where it has one,
/// the volume and the faces the sweep must have.
struct Mitred {
    name: &'static str,
    hole: Option<f64>,
    volume: f64,
    faces: usize,
}

/// The four sides of the square of half `half` about the origin, run the way asked.
fn square_about(half: f64, way: Way) -> Vec<Curve> {
    square_run(Point2 { x: -half, y: -half }, 2.0 * half, way)
}

/// A SQUARE SWEPT ALONG A PATH WITH A CORNER IS MITRED THERE: a square of 2 on the XZ plane about the origin, run up Y
/// 10 and on along X 5 - one solid of the four walls along each run and the two caps, 10 faces, holding the square
/// times the length of the path, 4 x 15 = 60 mm^3, the inner edge of the corner at y = 9 and the outer at y = 11; with
/// a hole of 1 the walls of the hole run round the corner too, 18 faces and 3 x 15 = 45 mm^3. Reported behaviour: run
/// whole through the corner, a face of the square crossed itself there and the sweep was refused as a broken solid.
#[test]
fn a_square_swept_along_a_path_with_a_corner_is_mitred_there() {
    let rows = [
        Mitred { name: "a square", hole: None, volume: 60.0, faces: 10 },
        Mitred { name: "a square with a square hole", hole: Some(0.5), volume: 45.0, faces: 18 },
    ];
    let xz = Frame3 { origin: Point3::ORIGIN, x: Unit3::X, y: Unit3::Z };
    let corner = Point2 { x: 0.0, y: 10.0 };
    let runs = [
        Curve::Line(Segment2 { from: Point2::ORIGIN, to: corner }),
        Curve::Line(Segment2 { from: corner, to: Point2 { x: 5.0, y: 10.0 } }),
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut k = Kernel::new();
        let holes: Vec<Vec<Curve>> = row.hole.map(|h| square_about(h, Way::Clockwise)).into_iter().collect();
        let profiles = Profiles { plane: xz, regions: vec![wire(&square_about(1.0, Way::CounterClockwise), &holes)] };
        let path = SweepPath::Sketch { path: PlacedWire { plane: Frame3::WORLD, wire: encode_curves(&runs) } };
        let sweep = Work::Sweep(SweepAsk { profiles, path, combine: Combine::NewBody });
        if let Err(refused) = k.apply(Ask::new_body(BODY, sweep)) {
            faults.push(format!("{}: refused {refused:?}, notes {:?}", row.name, k.notes()));
            continue;
        }
        if k.faces(BODY).len() != row.faces {
            faults.push(format!("{}: {} faces, not {}", row.name, k.faces(BODY).len(), row.faces));
        }
        // every face named apart, one cap at each end: the walls of every loop took their names round the corner
        let names: Vec<NameId> = k.faces(BODY).iter().map(|f| f.name).collect();
        let apart: std::collections::BTreeSet<NameId> = names.iter().copied().collect();
        if apart.len() != names.len() {
            faults.push(format!("{}: {} faces under {} names", row.name, names.len(), apart.len()));
        }
        for cap in [FaceRole::CapStart, FaceRole::CapEnd] {
            let caps = names.iter().filter(|n| k.face_name(**n).is_some_and(|f| f.role == cap)).count();
            if caps != 1 {
                faults.push(format!("{}: {caps} faces named {cap:?}, not one", row.name));
            }
        }
        let volume = k.volume(BODY);
        if (volume - row.volume).abs() > 1e-6 {
            faults
                .push(format!("{}: it holds {volume} mm^3, not the profile along the path, {}", row.name, row.volume));
        }
        let ys: Vec<f64> =
            k.edges(BODY).iter().flat_map(|e| e.polyline.iter().map(|p| p.y).collect::<Vec<_>>()).collect();
        for y in [9.0, 11.0] {
            if !ys.iter().any(|v| (v - y).abs() < 1e-9) {
                faults.push(format!("{}: no edge of the corner ends at y = {y}", row.name));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
