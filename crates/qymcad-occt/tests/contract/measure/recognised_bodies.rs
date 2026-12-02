//! A MESH RECOGNISED COMES BACK THE SOLID IT WAS MADE FROM: bodies of the kernel - a cube, a washer, a washer chamfered
//! on its rim, a bar with every edge rounded, a torus, a quarter of a cylinder, a cylinder cut on a slant, a smooth
//! loft, a thread on a rod and an auger on a shaft - meshed and recognised come back solids of the volume of the body
//! they were made from and of its faces, or of a few smooth faces for a thread and an auger; meshes drawn by hand - a
//! cube with a dent in its top, a spring of round wire, a box with a vaulted top, a sphere and a cylinder whose corners
//! noise moved - come back solids of the volume their triangles close, the spring of the round wire its facets stand
//! for.

use std::f64::consts::{PI, TAU};

use qymcad_curve2::thread::{AugerSpec, ThreadSide, ThreadStandard};
use qymcad_curve2::wire::encode_curves;
use qymcad_curve2::{Curve, Segment2};
use qymcad_kernel_port::{
    Answer, BodyKey, BodyKind, Combine, EdgeChoice, FilletAsk, FilletRadius, HelicalAsk, HelixKind, HelixPitch, Intent,
    LoftAsk, LoftResult, LoftWalls, PlacedWire, PrimitiveShape, Profiles, Question, RevolveAsk, RevolveTurn, Way, Work,
};
use qymcad_math::{Angle, AxisLine, Frame3, Length, Placement, Point2, Point3, Relative, Rotation3, Unit3, Vec3};
use qymcad_mesh::{Mesh, Triangle, VertexIndex};

use crate::contract::bodies::{primitive, recognised_at};
use crate::contract::fixture::{Ask, Kernel, Lands, block_at, rod_at};
use crate::contract::kit::{Along, Rod, Size, bare, cut, export_mesh, hand_of, spec};

/// The body a recognition starts from, a piece of it, and the recognised one.
const ORIGINAL: u64 = 1;
const PIECE: u64 = 2;
const RECOGNISED: u64 = 3;
/// How far the corners of a noisy mesh are moved off their surface at most, mm.
const NOISE: f64 = 0.005;

/// What a recognition is asked to hold: `tolerance` times the one the mesh gives, and at least `within`, mm.
#[derive(Clone, Copy)]
struct Fit {
    tolerance: f64,
    within: f64,
}

/// The fit a mesh drawn exactly is recognised at: the tolerance the mesh gives.
const EXACT: Fit = Fit { tolerance: 1.0, within: 0.0 };
/// The fit a noisy mesh is recognised at: twice its noise, for the surface fitted to noisy corners stands off the
/// true one itself and the far corners of the band lie past the noise from it. Measured over floors of 0 to 0.02 mm
/// on the sphere of 10 and the cylinder of 10 x 10 at a noise of 0.005: from 0.0087 on they came back 1 and 3 faces;
/// at 0.005 and 0.007, inside the band, 72 and 43, 1 and 164.
const OVER_THE_NOISE: Fit = Fit { tolerance: 1.0, within: 2.0 * NOISE };

/// What a recognised body came back as.
#[derive(Debug)]
struct Came {
    solid: bool,
    faces: usize,
    volume: f64,
}

/// `mesh` recognised as [`RECOGNISED`] in `k` at `fit`.
fn came_back(k: &mut Kernel, mesh: Mesh, fit: Fit) -> Result<Came, String> {
    let work = recognised_at(mesh, Relative::of(fit.tolerance), Length::mm(fit.within));
    k.apply(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(RECOGNISED, work) })
        .map_err(|refusal| format!("refused: {:?}", refusal.reason))?;
    let solid =
        matches!(k.ask(&Question::Kind { body: BodyKey::from_bits(RECOGNISED) }), Answer::Kind(BodyKind::Solid));
    Ok(Came { solid, faces: k.faces(RECOGNISED).len(), volume: k.volume(RECOGNISED) })
}

/// How many faces a recognised body must have.
#[derive(Clone, Copy, Debug)]
enum Faces {
    /// Exactly these.
    Exactly(usize),
    /// As many as the body it was made from.
    AsTheOriginal,
    /// Fewer than these: a few smooth faces, not a mosaic.
    Fewer(usize),
    /// Fewer than twice as many as the body it was made from.
    UnderTwiceTheOriginal,
}

/// A body of the kernel to mesh and recognise.
struct Made {
    name: &'static str,
    build: fn(&mut Kernel),
    deflections: &'static [f64],
    faces: Faces,
    /// How near the volume of the original the recognised one must come, as a share of it.
    share: f64,
}

/// A revolve of the closed profile through `corners` - (along the X axis, from it) - a whole turn about X.
fn turned_about_x(corners: &[Point2]) -> Work {
    let sides: Vec<Curve> = (0..corners.len())
        .map(|i| Curve::Line(Segment2 { from: corners[i], to: corners[(i + 1) % corners.len()] }))
        .collect();
    Work::Revolve(RevolveAsk {
        profiles: Profiles { plane: Frame3::WORLD, regions: vec![encode_curves(&sides)] },
        axis: AxisLine { origin: Point3::ORIGIN, direction: Unit3::X },
        turn: RevolveTurn { angle: Angle::radians(TAU), way: Way::Forward },
        combine: Combine::NewBody,
    })
}

fn cube(k: &mut Kernel) {
    k.block(ORIGINAL, 100.0, Point3::ORIGIN);
}

fn washer(k: &mut Kernel) {
    let ring =
        [Point2 { x: 0.0, y: 5.0 }, Point2 { x: 4.0, y: 5.0 }, Point2 { x: 4.0, y: 10.0 }, Point2 { x: 0.0, y: 10.0 }];
    k.apply(Ask::new_body(ORIGINAL, turned_about_x(&ring))).expect("a washer");
}

fn chamfered_washer(k: &mut Kernel) {
    let ring = [
        Point2 { x: 0.0, y: 5.0 },
        Point2 { x: 4.0, y: 5.0 },
        Point2 { x: 4.0, y: 9.5 },
        Point2 { x: 3.5, y: 10.0 },
        Point2 { x: 0.0, y: 10.0 },
    ];
    k.apply(Ask::new_body(ORIGINAL, turned_about_x(&ring))).expect("a chamfered washer");
}

fn rounded_bar(k: &mut Kernel) {
    let bar = block_at(Vec3 { x: 40.0, y: 20.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody);
    k.apply(Ask::new_body(PIECE, bar)).expect("a bar");
    let round = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Every,
        radius: FilletRadius::Constant { radius: Length::mm(2.0) },
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    });
    k.apply(Ask::on(Lands { body: ORIGINAL, from: PIECE }, round, Intent::ChangesFaces)).expect("a rounded bar");
}

fn torus(k: &mut Kernel) {
    let shape = PrimitiveShape::Torus { ring: Length::mm(20.0), tube: Length::mm(5.0) };
    k.apply(Ask::new_body(ORIGINAL, primitive(shape))).expect("a torus");
}

fn quarter_cylinder(k: &mut Kernel) {
    k.apply(Ask::new_body(PIECE, rod_at(Rod { radius: 10.0, height: 10.0 }, Point3::ORIGIN, Combine::NewBody)))
        .expect("a cylinder");
    let quarter = block_at(Vec3 { x: 20.0, y: 20.0, z: 10.0 }, Point3::ORIGIN, Combine::Intersect);
    k.apply(Ask::on(Lands { body: ORIGINAL, from: PIECE }, quarter, Intent::KeepsVolumeInside)).expect("a quarter");
}

fn slanted_cylinder(k: &mut Kernel) {
    k.apply(Ask::new_body(PIECE, rod_at(Rod { radius: 10.0, height: 40.0 }, Point3::ORIGIN, Combine::NewBody)))
        .expect("a cylinder");
    // a block whose bottom stands 30 deg off level through (0, 0, 30): its corner (30, 40, 0) is put there
    let tilt = Rotation3::about(Unit3::X, Angle::degrees(30.0));
    let corner = tilt.apply(Vec3 { x: 30.0, y: 40.0, z: 0.0 });
    let shift = Vec3 { x: 0.0, y: 0.0, z: 30.0 } - corner;
    let size = qymcad_kernel_port::BlockSize { x: Length::mm(60.0), y: Length::mm(80.0), z: Length::mm(60.0) };
    let knife = Work::Primitive(qymcad_kernel_port::PrimitiveAsk {
        shape: PrimitiveShape::Block { size },
        placement: Placement { rotation: tilt, shift },
        combine: Combine::Cut,
    });
    k.apply(Ask::on(Lands { body: ORIGINAL, from: PIECE }, knife, Intent::RemovesVolumeInside)).expect("a slanted cut");
}

/// A square of a loft: half its side, and the height it stands at.
#[derive(Clone, Copy)]
struct Section {
    half: f64,
    z: f64,
}

/// The square of `section` as a section of a loft.
fn square_at(section: Section) -> PlacedWire {
    let Section { half, z } = section;
    let corners = [
        Point2 { x: -half, y: -half },
        Point2 { x: half, y: -half },
        Point2 { x: half, y: half },
        Point2 { x: -half, y: half },
    ];
    let sides: Vec<Curve> =
        (0..4).map(|i| Curve::Line(Segment2 { from: corners[i], to: corners[(i + 1) % 4] })).collect();
    let plane = Frame3 { origin: Point3 { x: 0.0, y: 0.0, z }, x: Unit3::X, y: Unit3::Y };
    PlacedWire { plane, wire: encode_curves(&sides) }
}

fn smooth_loft(k: &mut Kernel) {
    let sections = [Section { half: 5.0, z: 0.0 }, Section { half: 3.0, z: 15.0 }, Section { half: 5.0, z: 30.0 }]
        .map(square_at)
        .to_vec();
    let loft = Work::Loft(LoftAsk {
        sections,
        walls: LoftWalls::Smooth,
        result: LoftResult::Solid { combine: Combine::NewBody },
        path: None,
    });
    k.apply(Ask::new_body(ORIGINAL, loft)).expect("a loft");
}

/// An M10 x 1.5 cut along 6 mm into the rod `rod`, from `from` up.
fn thread_on_a_rod(k: &mut Kernel, rod: Rod, from: f64) {
    k.apply(Ask::new_body(PIECE, rod_at(rod, Point3::ORIGIN, Combine::NewBody))).expect("a rod");
    let thread = spec(ThreadStandard::MetricIso, Size { nominal: 10.0, pitch: 1.5, fit: 0.0 }, ThreadSide::External);
    let along = Along { from: Point3 { x: 0.0, y: 0.0, z: from }, direction: Unit3::Z, radius: 5.0, run: bare(6.0) };
    cut(k, Lands { body: ORIGINAL, from: PIECE }, crate::contract::kit::thread_ask(&thread, along)).expect("a thread");
}

fn thread_at_the_end(k: &mut Kernel) {
    thread_on_a_rod(k, Rod { radius: 5.0, height: 10.0 }, 0.0);
}

fn thread_in_the_middle(k: &mut Kernel) {
    thread_on_a_rod(k, Rod { radius: 5.0, height: 12.0 }, 3.0);
}

/// A flight 3 thick, two turns rising 20 a turn, wound on a shaft of 10 from 5 to 45, its edges rounded by 0.8.
fn auger(k: &mut Kernel) {
    k.apply(Ask::new_body(PIECE, rod_at(Rod { radius: 5.0, height: 50.0 }, Point3::ORIGIN, Combine::NewBody)))
        .expect("a shaft");
    let flight = AugerSpec {
        shaft: Length::mm(10.0),
        outer: Length::mm(30.0),
        pitch: Length::mm(20.0),
        thickness: Length::mm(3.0),
        edge_radius: Length::mm(0.8),
        ..AugerSpec::default()
    };
    let ask = HelicalAsk {
        axis: AxisLine { origin: Point3 { x: 0.0, y: 0.0, z: 5.0 }, direction: Unit3::Z },
        radius: Length::mm(5.0),
        profile: encode_curves(&flight.flight_profile()),
        pitch: HelixPitch { lead: flight.lead(), starts: 1, hand: hand_of(flight.hand) },
        run: bare(40.0),
        kind: HelixKind::Rib,
        crest_relief: Length::mm(0.0),
    };
    k.apply(Ask::on(Lands { body: ORIGINAL, from: PIECE }, Work::Helical(ask), Intent::AddsVolume)).expect("an auger");
}

fn made() -> Vec<Made> {
    vec![
        Made { name: "cube", build: cube, deflections: &[0.1], faces: Faces::Exactly(6), share: 1e-6 },
        Made { name: "washer", build: washer, deflections: &[0.01], faces: Faces::Exactly(4), share: 0.005 },
        Made {
            name: "chamfered washer",
            build: chamfered_washer,
            deflections: &[0.01],
            faces: Faces::Exactly(5),
            share: 1e-3,
        },
        Made {
            name: "rounded bar",
            build: rounded_bar,
            deflections: &[0.1, 0.02],
            faces: Faces::Exactly(26),
            share: 0.005,
        },
        Made { name: "torus", build: torus, deflections: &[0.01], faces: Faces::Exactly(1), share: 0.005 },
        Made {
            name: "quarter cylinder",
            build: quarter_cylinder,
            deflections: &[0.01],
            faces: Faces::Exactly(5),
            share: 0.005,
        },
        Made {
            name: "cylinder cut on a slant",
            build: slanted_cylinder,
            deflections: &[0.01],
            faces: Faces::Exactly(3),
            share: 1e-3,
        },
        Made {
            name: "smooth loft",
            build: smooth_loft,
            deflections: &[0.01],
            faces: Faces::AsTheOriginal,
            share: 0.005,
        },
        Made {
            name: "thread at the end of a rod",
            build: thread_at_the_end,
            deflections: &[0.05],
            faces: Faces::Fewer(150),
            share: 0.005,
        },
        Made {
            name: "thread in the middle of a rod",
            build: thread_in_the_middle,
            deflections: &[0.05],
            faces: Faces::Fewer(150),
            share: 0.005,
        },
        Made { name: "auger", build: auger, deflections: &[0.05], faces: Faces::UnderTwiceTheOriginal, share: 0.005 },
    ]
}

/// What is wrong with `came` against what it was made from.
fn wrong(came: &Came, want: &Want) -> Option<String> {
    let faces_kept = match want.faces {
        Faces::Exactly(n) => came.faces == n,
        Faces::AsTheOriginal => came.faces == want.original_faces,
        Faces::Fewer(n) => came.faces < n,
        Faces::UnderTwiceTheOriginal => came.faces < 2 * want.original_faces,
    };
    if !came.solid {
        Some(format!("came back a sheet: {came:?}"))
    } else if !faces_kept {
        Some(format!(
            "came back {} faces, wanted {:?} ({} in the original)",
            came.faces, want.faces, want.original_faces
        ))
    } else if (came.volume - want.volume).abs() > want.share * want.volume {
        Some(format!("holds {} mm^3, not {}", came.volume, want.volume))
    } else {
        None
    }
}

/// What a recognised body must come back as.
struct Want {
    faces: Faces,
    original_faces: usize,
    volume: f64,
    share: f64,
}

#[test]
fn a_body_of_the_kernel_meshed_and_recognised_comes_back_the_solid_it_was() {
    let mut failures = Vec::new();
    for row in made() {
        for &deflection in row.deflections {
            let mut k = Kernel::new();
            (row.build)(&mut k);
            let mesh = export_mesh(&k, ORIGINAL, deflection).mesh().clone();
            let want = Want {
                faces: row.faces,
                original_faces: k.faces(ORIGINAL).len(),
                volume: k.volume(ORIGINAL),
                share: row.share,
            };
            match came_back(&mut k, mesh, EXACT) {
                Ok(came) => {
                    if let Some(why) = wrong(&came, &want) {
                        failures.push(format!("{} at {deflection}: {why}", row.name));
                    }
                }
                Err(why) => failures.push(format!("{} at {deflection}: {why}", row.name)),
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// A net of `cells` x `cells` squares over a face: where its corner `(i, j)` stands, and the way the face looks out.
struct Net {
    at: Box<dyn Fn(u32, u32) -> Point3>,
    out: Vec3,
}

/// The faces of `nets` as one mesh, every net its own corners, every triangle wound to look out of its face.
fn of_nets(nets: &[Net], cells: u32) -> Mesh {
    let mut points = Vec::new();
    let mut triangles = Vec::new();
    for net in nets {
        let base = u32::try_from(points.len()).expect("few corners");
        for i in 0..=cells {
            for j in 0..=cells {
                points.push((net.at)(i, j));
            }
        }
        let a = (net.at)(0, 0);
        let turn = ((net.at)(1, 0) - a).cross((net.at)(0, 1) - a);
        let flip = turn.dot(net.out) < 0.0;
        let id = |i: u32, j: u32| VertexIndex::new(base + i * (cells + 1) + j);
        for i in 0..cells {
            for j in 0..cells {
                for corners in [[id(i, j), id(i + 1, j), id(i + 1, j + 1)], [id(i, j), id(i + 1, j + 1), id(i, j + 1)]]
                {
                    let corners = if flip { [corners[0], corners[2], corners[1]] } else { corners };
                    triangles.push(Triangle { corners });
                }
            }
        }
    }
    Mesh::new(points, triangles).expect("a mesh of nets")
}

/// A cube of 100 drawn with a net of 10 x 10 on every face, the middle corner of its top pushed `dent` in.
fn dented_cube(dent: f64) -> Mesh {
    let cells = 10;
    let at = |i: u32| 10.0 * f64::from(i);
    let nets = vec![
        Net {
            at: Box::new(move |i, j| {
                let z = if i == 5 && j == 5 { 100.0 - dent } else { 100.0 };
                Point3 { x: at(i), y: at(j), z }
            }),
            out: Vec3 { x: 0.0, y: 0.0, z: 1.0 },
        },
        Net { at: Box::new(move |i, j| Point3 { x: at(i), y: at(j), z: 0.0 }), out: Vec3 { x: 0.0, y: 0.0, z: -1.0 } },
        Net { at: Box::new(move |i, j| Point3 { x: at(i), y: 0.0, z: at(j) }), out: Vec3 { x: 0.0, y: -1.0, z: 0.0 } },
        Net { at: Box::new(move |i, j| Point3 { x: at(i), y: 100.0, z: at(j) }), out: Vec3 { x: 0.0, y: 1.0, z: 0.0 } },
        Net { at: Box::new(move |i, j| Point3 { x: 0.0, y: at(i), z: at(j) }), out: Vec3 { x: -1.0, y: 0.0, z: 0.0 } },
        Net { at: Box::new(move |i, j| Point3 { x: 100.0, y: at(i), z: at(j) }), out: Vec3 { x: 1.0, y: 0.0, z: 0.0 } },
    ];
    of_nets(&nets, cells)
}

/// A box 40 x 40, its top the vault 5 + 20 sqrt(1 - (x / 24)^2) over it, drawn with nets of 60 x 60.
fn vaulted_box() -> Mesh {
    let cells = 60;
    let top = |x: f64| 5.0 + 20.0 * (1.0 - (x / 24.0).powi(2)).sqrt();
    let s = move |i: u32| -20.0 + 40.0 * f64::from(i) / f64::from(cells);
    let f = move |j: u32| f64::from(j) / f64::from(cells);
    let nets = vec![
        Net {
            at: Box::new(move |i, j| Point3 { x: s(i), y: s(j), z: top(s(i)) }),
            out: Vec3 { x: 0.0, y: 0.0, z: 1.0 },
        },
        Net { at: Box::new(move |i, j| Point3 { x: s(i), y: s(j), z: 0.0 }), out: Vec3 { x: 0.0, y: 0.0, z: -1.0 } },
        Net {
            at: Box::new(move |i, j| Point3 { x: s(i), y: -20.0, z: top(s(i)) * f(j) }),
            out: Vec3 { x: 0.0, y: -1.0, z: 0.0 },
        },
        Net {
            at: Box::new(move |i, j| Point3 { x: s(i), y: 20.0, z: top(s(i)) * f(j) }),
            out: Vec3 { x: 0.0, y: 1.0, z: 0.0 },
        },
        Net {
            at: Box::new(move |i, j| Point3 { x: -20.0, y: s(i), z: top(-20.0) * f(j) }),
            out: Vec3 { x: -1.0, y: 0.0, z: 0.0 },
        },
        Net {
            at: Box::new(move |i, j| Point3 { x: 20.0, y: s(i), z: top(20.0) * f(j) }),
            out: Vec3 { x: 1.0, y: 0.0, z: 0.0 },
        },
    ];
    of_nets(&nets, cells)
}

/// A spring of round wire: a circle of radius 1 swept square to a helix of radius 10 rising 4 a turn, three turns,
/// meshed every 5 deg along and 15 deg round, its ends flat fans; and the exact volume, pi 1^2 times its length.
fn spring() -> Drawn {
    let radius = 10.0_f64;
    let rise = 4.0 / TAU;
    let wire = 1.0;
    let turns = 3.0;
    let along = 216_u32;
    let round = 24_u32;
    let speed = (radius * radius + rise * rise).sqrt();
    let at = |t: f64, phi: f64| {
        let (s, c) = t.sin_cos();
        let tangent = Vec3 { x: -radius * s / speed, y: radius * c / speed, z: rise / speed };
        let normal = Vec3 { x: -c, y: -s, z: 0.0 };
        let binormal = tangent.cross(normal);
        let (sp, cp) = phi.sin_cos();
        let on = (normal * cp + binormal * sp) * wire;
        Point3 { x: radius * c + on.x, y: radius * s + on.y, z: rise * t + on.z }
    };
    let step = |i: u32| TAU * turns * f64::from(i) / f64::from(along);
    let mut points = Vec::new();
    for i in 0..=along {
        for j in 0..round {
            points.push(at(step(i), TAU * f64::from(j) / f64::from(round)));
        }
    }
    let id = |i: u32, j: u32| VertexIndex::new(i * round + j % round);
    let mut triangles = Vec::new();
    for i in 0..along {
        for j in 0..round {
            triangles.push(Triangle { corners: [id(i, j), id(i, j + 1), id(i + 1, j + 1)] });
            triangles.push(Triangle { corners: [id(i, j), id(i + 1, j + 1), id(i + 1, j)] });
        }
    }
    for end in [Fan { ring: 0, looks: Looks::Back }, Fan { ring: along, looks: Looks::On }] {
        let t = step(end.ring);
        let middle = VertexIndex::new(u32::try_from(points.len()).expect("few corners"));
        points.push(Point3 { x: radius * t.cos(), y: radius * t.sin(), z: rise * t });
        for j in 0..round {
            let corners = match end.looks {
                Looks::Back => [middle, id(end.ring, j + 1), id(end.ring, j)],
                Looks::On => [middle, id(end.ring, j), id(end.ring, j + 1)],
            };
            triangles.push(Triangle { corners });
        }
    }
    let exact = PI * wire * wire * TAU * turns * speed;
    Drawn { mesh: Mesh::new(points, triangles).expect("a spring"), volume: exact }
}

/// Which way the fan closing an end of the spring looks along the wire.
#[derive(Clone, Copy)]
enum Looks {
    /// Back along the wire: the start.
    Back,
    /// On along it: the far end.
    On,
}

/// An end of the spring closed by a fan: the ring it closes and the way it looks.
#[derive(Clone, Copy)]
struct Fan {
    ring: u32,
    looks: Looks,
}

/// A mesh drawn by hand and the volume it must come back holding.
struct Drawn {
    mesh: Mesh,
    volume: f64,
}

/// `mesh` with every corner moved off the origin's axis `away` by up to `amount`, by a fixed pattern: noise of a scan.
fn noisy(mesh: &Mesh, amount: f64, away: Vec3) -> Mesh {
    let points = mesh
        .vertices()
        .iter()
        .map(|p| {
            let off = Vec3 { x: p.x * away.x, y: p.y * away.y, z: p.z * away.z };
            let push = off.unit().map_or(Vec3::ZERO, Unit3::get);
            // seeded by where the corner stands, as the released probe seeded it: a corner the mesh holds twice (on a
            // rim) moves the same way in both, and the noisy mesh stays closed
            let micron = |v: f64| (v * 1e3).round().to_bits();
            let seed = micron(p.x).wrapping_mul(73_856_093)
                ^ micron(p.y).wrapping_mul(19_349_663)
                ^ micron(p.z).wrapping_mul(83_492_791);
            let share = f64::from(u32::try_from(seed % 13).unwrap_or(0)) / 6.0 - 1.0;
            *p + push * (amount * share)
        })
        .collect();
    Mesh::new(points, mesh.triangles().to_vec()).expect("a noisy mesh")
}

/// A mesh drawn by hand, and how it must come back.
struct ByHand {
    name: &'static str,
    drawn: Drawn,
    fit: Fit,
    faces: Faces,
    share: f64,
}

fn by_hand() -> Vec<ByHand> {
    let dented = dented_cube(0.02);
    let vault = vaulted_box();
    let mut sphere_kernel = Kernel::new();
    sphere_kernel
        .apply(Ask::new_body(PIECE, primitive(PrimitiveShape::Sphere { radius: Length::mm(10.0) })))
        .expect("a ball");
    let ball = noisy(export_mesh(&sphere_kernel, PIECE, 0.05).mesh(), NOISE, Vec3 { x: 1.0, y: 1.0, z: 1.0 });
    let mut rod_kernel = Kernel::new();
    rod_kernel.cylinder(PIECE);
    let rod = noisy(export_mesh(&rod_kernel, PIECE, 0.05).mesh(), NOISE, Vec3 { x: 1.0, y: 1.0, z: 0.0 });
    vec![
        ByHand {
            name: "cube dented in its top",
            drawn: Drawn { volume: dented.volume(), mesh: dented },
            fit: EXACT,
            faces: Faces::Fewer(20),
            share: 10.0 / 1.0e6,
        },
        ByHand { name: "spring of round wire", drawn: spring(), fit: EXACT, faces: Faces::Fewer(10), share: 0.005 },
        ByHand {
            name: "box with a vaulted top",
            drawn: Drawn { volume: vault.volume(), mesh: vault },
            fit: EXACT,
            faces: Faces::Exactly(6),
            share: 1e-3,
        },
        ByHand {
            name: "noisy sphere held to its noise",
            drawn: Drawn { volume: ball.volume(), mesh: ball },
            fit: OVER_THE_NOISE,
            faces: Faces::Exactly(1),
            share: 0.01,
        },
        ByHand {
            name: "noisy cylinder held to its noise",
            drawn: Drawn { volume: rod.volume(), mesh: rod },
            fit: OVER_THE_NOISE,
            faces: Faces::Exactly(3),
            share: 0.01,
        },
    ]
}

#[test]
fn a_mesh_drawn_by_hand_comes_back_a_solid_of_the_volume_it_closes() {
    let mut failures = Vec::new();
    for row in by_hand() {
        let mut k = Kernel::new();
        let want = Want { faces: row.faces, original_faces: 0, volume: row.drawn.volume, share: row.share };
        match came_back(&mut k, row.drawn.mesh, row.fit) {
            Ok(came) => {
                if let Some(why) = wrong(&came, &want) {
                    failures.push(format!("{}: {why}", row.name));
                }
            }
            Err(why) => failures.push(format!("{}: {why}", row.name)),
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
