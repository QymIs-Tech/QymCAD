//! EVERY FACE IS DRAWN AND THE MESH FOLLOWS THE SIZE OF THE BODY: every face of a body has triangles in its display
//! mesh and in an export mesh at 0.2, 0.05 and 0.01 mm - a box, a block rounded at every edge, a threaded shaft, two
//! blocks apart in one body, a frame whose rim a rounding ate from one side (a U-shaped face, which the mesher once
//! gave up on silently); that U-shaped rim keeps its area and the frame's mesh its volume; the round rim of a tube
//! eaten across its width is one round face of its half round; the box a body is drawn by is its own; a cylinder of 2 m
//! is lighter at its own deflection than at a fixed 0.5 mm and still round.
//!
//! The rest of `tess_adaptive.rs` is held by `tests/deflection.rs` (the rule) and
//! `qymcad-occt/tests/contract/tessellation.rs` (small not faceted, one count at every scale, a ball of 100 m).

use std::collections::HashMap;

use qymcad_curve2::thread::{ThreadSide, ThreadStandard};
use qymcad_kernel_port::{
    Answer, BodyKey, BoxReading, Combine, EdgeChoice, FilletAsk, FilletRadius, Intent, NameId, PatternAsk, Question,
    ShellAsk, ShellSide, SurfaceKind, Work,
};
use qymcad_math::{Box3, Length, Placement, Point3, Unit3, Vec3};
use qymcad_mesh::Built;

use crate::contract::fixture::block_at;
use crate::contract::fixture::{Ask, Kernel, Lands};
use crate::contract::kit::{Along, Rod, Size, bare, cut, export_mesh, rod, spec, thread_ask};

/// The deflections a body is asked at: the window's own, then an export's three.
const EXPORT_STEPS: [f64; 3] = [0.2, 0.05, 0.01];

/// The open frame of the reported part: a block 50 cube shelled 2 inward with its top and bottom opened (body 2),
/// then the outer and inner edges of the top at the front rounded R1, the whole width of the wall, eating the rim
/// from one side into a U (body 3).
fn eaten_frame(k: &mut Kernel) -> Result<u64, String> {
    k.block(1, 50.0, Point3::ORIGIN);
    let top = k.face(1, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 25.0, y: 25.0, z: 50.0 });
    let bottom = k.face(1, Vec3 { x: 0.0, y: 0.0, z: -1.0 }, Point3 { x: 25.0, y: 25.0, z: 0.0 });
    let shell = Work::Shell(ShellAsk {
        reach: qymcad_kernel_port::ChainReach::Asked,
        thickness: Length::mm(2.0),
        side: ShellSide::Inward,
        open: vec![top, bottom],
    });
    k.apply(Ask::on(Lands { body: 2, from: 1 }, shell, Intent::RemovesVolumeInside))
        .map_err(|r| format!("the shell: {:?}", r.reason))?;
    let edges = vec![k.edge(2, Point3 { x: 25.0, y: 0.0, z: 50.0 }), k.edge(2, Point3 { x: 25.0, y: 2.0, z: 50.0 })];
    let round = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges },
        radius: FilletRadius::Constant { radius: Length::mm(1.0) },
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    });
    k.apply(Ask::on(Lands { body: 3, from: 2 }, round, Intent::ChangesFaces))
        .map_err(|r| format!("the rounding: {:?}", r.reason))?;
    Ok(3)
}

/// A body of the table, built in `k`, and the key it landed as.
struct Drawn {
    name: &'static str,
    build: fn(&mut Kernel) -> Result<u64, String>,
}

/// Every body of the table.
fn bodies() -> Vec<Drawn> {
    vec![
        Drawn {
            name: "a block 10 x 20 x 5",
            build: |k| {
                let block = block_at(Vec3 { x: 10.0, y: 20.0, z: 5.0 }, Point3::ORIGIN, Combine::NewBody);
                k.apply(Ask::new_body(1, block)).map(|_| 1).map_err(|r| format!("{:?}", r.reason))
            },
        },
        Drawn {
            name: "a block 10 rounded R1 at every edge",
            build: |k| {
                k.block(1, 10.0, Point3::ORIGIN);
                let round = Work::Fillet(FilletAsk {
                    spans: Vec::new(),
                    partial: qymcad_kernel_port::FilletPartial::Whole,
                    overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                    edges: EdgeChoice::Every,
                    radius: FilletRadius::Constant { radius: Length::mm(1.0) },
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::FilletCorner::Ball,
                    section: qymcad_kernel_port::FilletSection::Circular,
                    turned: Vec::new(),
                });
                k.apply(Ask::on(Lands { body: 2, from: 1 }, round, Intent::ChangesFaces))
                    .map(|_| 2)
                    .map_err(|r| format!("{:?}", r.reason))
            },
        },
        Drawn {
            name: "a shaft threaded M12 x 1.75",
            build: |k| {
                let thread = spec(
                    ThreadStandard::MetricIso,
                    Size { nominal: 12.0, pitch: 1.75, fit: 0.0 },
                    ThreadSide::External,
                );
                rod(k, 1, Rod { radius: 6.0, height: 30.0 });
                let along = Along { from: Point3::ORIGIN, direction: Unit3::Z, radius: 6.0, run: bare(20.0) };
                cut(k, Lands { body: 2, from: 1 }, thread_ask(&thread, along)).map(|()| 2)
            },
        },
        Drawn {
            name: "two blocks 10 apart in one body",
            build: |k| {
                k.block(1, 10.0, Point3::ORIGIN);
                let copies = vec![Placement::IDENTITY, Placement::shift(Vec3 { x: 30.0, y: 0.0, z: 0.0 })];
                k.apply(Ask::on(
                    Lands { body: 2, from: 1 },
                    Work::Pattern(PatternAsk { joins: qymcad_kernel_port::PatternJoins::United, copies }),
                    Intent::Places,
                ))
                .map(|_| 2)
                .map_err(|r| format!("{:?}", r.reason))
            },
        },
        Drawn { name: "a frame whose rim a rounding ate from one side", build: eaten_frame },
    ]
}

/// The faces of `body` with no triangle in `built`.
fn bare_faces(k: &Kernel, body: u64, built: &Built<NameId>) -> Vec<NameId> {
    let drawn: HashMap<NameId, usize> = built.faces().iter().map(|f| (f.name, f.face.triangles().len())).collect();
    k.faces(body).into_iter().map(|f| f.name).filter(|name| drawn.get(name).is_none_or(|n| *n == 0)).collect()
}

#[test]
fn every_face_has_triangles_in_the_window_and_in_every_export() {
    let mut faults = Vec::new();
    for drawn in bodies() {
        let mut k = Kernel::new();
        let body = match (drawn.build)(&mut k) {
            Ok(body) => body,
            Err(why) => {
                faults.push(format!("{}: not built: {why}", drawn.name));
                continue;
            }
        };
        let window = k.session().mesh(BodyKey::from_bits(body)).expect("the display mesh");
        let bare = bare_faces(&k, body, &window);
        if !bare.is_empty() {
            faults.push(format!("{}: {} faces undrawn in the window", drawn.name, bare.len()));
        }
        for step in EXPORT_STEPS {
            let bare = bare_faces(&k, body, &export_mesh(&k, body, step));
            if !bare.is_empty() {
                faults.push(format!("{}: {} faces undrawn at {step} mm", drawn.name, bare.len()));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn a_rim_eaten_from_one_side_stays_one_face_with_its_area_and_the_mesh_its_volume() {
    // the U of the rim: 384 less the strip of 96 eaten, 288 mm^2, in one face; the frame 19178.5 mm^3 by its exact
    // volume and by its mesh (a rim undrawn left the mesh at 14379, less than the frame with a chamfer taken off)
    let mut k = Kernel::new();
    let body = eaten_frame(&mut k).expect("the eaten frame");
    let landed = k.session().mesh(BodyKey::from_bits(body)).expect("the display mesh");
    let tops: Vec<NameId> =
        k.faces(body).into_iter().filter(|f| f.normal.get().z > 0.9 && f.at.z > 49.0).map(|f| f.name).collect();
    let mut faults = Vec::new();
    if tops.len() != 1 {
        faults.push(format!("the rim is {} faces, not one U", tops.len()));
    }
    for top in &tops {
        let area: f64 = landed.faces().iter().filter(|f| f.name == *top).map(|f| f.face.area()).sum();
        if (area - 288.0).abs() >= 1.0 {
            faults.push(format!("the rim holds {area:.2} mm^2, not 288"));
        }
    }
    let exact = k.volume(body);
    let drawn = landed.mesh().volume();
    if (exact - 19_178.5).abs() >= 1.0 || (drawn - 19_178.5).abs() >= 1.0 {
        faults.push(format!("the frame is {exact:.2} mm^3, its mesh {drawn:.2}, not 19178.5"));
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// THE ROUND RIM OF A TUBE EATEN ACROSS ITS WIDTH IS ONE ROUND FACE: a rod R10 x 20 shelled 2 inward from its top, the
/// outer and the inner circles of the rim rounded R1 - each rounding meets the other across the wall, the rim eaten
/// whole into a half round about r = 9. The blends of the circles are built on the body with its seams moved, and the
/// face eaten is laid by the kernel itself, no face of the result taken apart after it: sound, no face left lying in
/// the plane of the top, and the volume of the tube less the square 2 x 1 of the rim and plus the half disc R1, by
/// Pappus about the axis: the tube with its bottom 2 thick, 2000 pi - 64 pi 18 = 848 pi, less 18 pi (2 - pi / 2).
#[test]
fn a_round_rim_eaten_across_its_width_is_one_round_face_and_the_volume_of_its_half_round() {
    let mut k = Kernel::new();
    rod(&mut k, 1, Rod { radius: 10.0, height: 20.0 });
    let top = k.face(1, Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 0.0, y: 0.0, z: 20.0 });
    let shell = Work::Shell(ShellAsk {
        reach: qymcad_kernel_port::ChainReach::Asked,
        thickness: Length::mm(2.0),
        side: ShellSide::Inward,
        open: vec![top],
    });
    k.apply(Ask::on(Lands { body: 2, from: 1 }, shell, Intent::RemovesVolumeInside)).expect("the tube");
    // the rims by their radius: the middle of a whole circle stands across the axis from its seam, so the edge whose
    // middle is nearest a point of the outer rim may be the inner one
    let rim = |radius: f64| {
        k.edges(2)
            .into_iter()
            .find(|e| {
                (e.edge.middle.z - 20.0).abs() < 1e-6 && (e.edge.middle.x.hypot(e.edge.middle.y) - radius).abs() < 1e-6
            })
            .map(|e| e.edge.name)
            .expect("a rim of the tube")
    };
    let rims = vec![rim(10.0), rim(8.0)];
    let round = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: rims },
        radius: FilletRadius::Constant { radius: Length::mm(1.0) },
        chain: qymcad_kernel_port::ChainReach::Tangent,
        corner: qymcad_kernel_port::FilletCorner::Ball,
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    });
    let landed = k.apply(Ask::on(Lands { body: 3, from: 2 }, round, Intent::ChangesFaces));
    let mut faults = Vec::new();
    if let Err(refused) = &landed {
        faults.push(format!("the rim rounded: refused {:?}", refused.reason));
    }
    let sound = k.ask(&Question::Validity { body: BodyKey::from_bits(3) });
    if !matches!(sound, Answer::Validity(qymcad_kernel_port::Validity::Sound)) {
        faults.push(format!("the rim rounded: {sound:?}"));
    }
    let flat_tops = k
        .faces(3)
        .into_iter()
        .filter(|f| f.kind == SurfaceKind::Plane && f.normal.get().z > 1.0 - 1e-9 && (f.at.z - 20.0).abs() < 1e-6)
        .count();
    if flat_tops != 0 {
        faults.push(format!("{flat_tops} faces still lie in the plane of the top"));
    }
    let pi = std::f64::consts::PI;
    let want = 848.0 * pi - 18.0 * pi * (2.0 - pi / 2.0);
    let got = k.volume(3);
    if (got - want).abs() > 1e-3 {
        faults.push(format!("the tube rounded holds {got:.6} mm^3, not {want:.6}"));
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn the_box_of_a_cylinder_is_its_own() {
    // R5 x 20: a box of 10 x 10 x 20 within 0.3, a diagonal of 24.49 within 0.5
    let mut k = Kernel::new();
    rod(&mut k, 1, Rod { radius: 5.0, height: 20.0 });
    let Answer::Bounds(Box3::Spanned(span)) =
        k.ask(&Question::Bounds { body: BodyKey::from_bits(1), reading: BoxReading::Exact })
    else {
        panic!("a cylinder with no box")
    };
    let size = span.max - span.min;
    let diagonal = span.min.distance(span.max);
    let fine = (size.x - 10.0).abs() < 0.3 && (size.y - 10.0).abs() < 0.3 && (size.z - 20.0).abs() < 0.3;
    assert!(fine && (diagonal - 24.49).abs() < 0.5, "the box {span:?}, its diagonal {diagonal:.2}");
}

#[test]
fn a_cylinder_of_two_metres_is_lighter_at_its_own_deflection_than_at_half_a_millimetre() {
    // R2000 x 4000: its display mesh, at the ceiling of 1 mm, under 0.85 of the triangles at a fixed 0.5 mm
    let mut k = Kernel::new();
    rod(&mut k, 1, Rod { radius: 2000.0, height: 4000.0 });
    let own = k.session().mesh(BodyKey::from_bits(1)).expect("the display mesh").mesh().triangles().len();
    let fixed = export_mesh(&k, 1, 0.5).mesh().triangles().len();
    let ratio = f64::from(u32::try_from(own).unwrap_or(u32::MAX)) / f64::from(u32::try_from(fixed).unwrap_or(1).max(1));
    assert!(ratio < 0.85, "{own} triangles at its own deflection against {fixed} at 0.5 mm");
}
