//! The volume of a mesh and its lighter form on the inputs the released program held them on and `tests/measure.rs`
//! and `tests/simplify.rs` do not: an empty mesh and a box far from the origin; a fine ball as a triangle file holds
//! it (57 120 triangles, every one on corners of its own), a box of side 100 in a 40 x 40 net on every side, and the
//! same box with its top a nanometre off its sides. A lighter mesh must stay closed: every side of it is a side of
//! two triangles, read as a face of all its triangles having no border.
//!
//! `no_deviation_leaves_the_mesh_as_it_is` is `tests/simplify.rs::no_deviation_gives_the_mesh_back_welded_and_whole`.

use qymcad_math::{Affine3, Angle, Frame3, Length, Plane, Point3, Unit3, Vec3};
use qymcad_mesh::{Mesh, Triangle};

use crate::blocks::{Block, box_at};
use crate::unshared::unshared;

/// True when the mesh has no border: no side of it belongs to one triangle only.
fn closed(mesh: &Mesh) -> bool {
    let all = mesh.face_of(mesh.triangle_indices().collect()).expect("the triangles of the mesh");
    let frame = Frame3::from_normal(Plane { origin: Point3::ORIGIN, normal: Unit3::Z }, Angle::ZERO);
    let outline = mesh.face_outline(&all, frame).expect("the border of the mesh");
    outline.loops.is_empty() && outline.open_chains == 0
}

#[test]
fn the_volume_of_a_box_far_away_and_of_nothing_is_exact() {
    let far = box_at(Block { min: Vec3 { x: 1000.0, y: -500.0, z: 77.0 }, size: Vec3 { x: 2.0, y: 3.0, z: 4.0 } });
    assert!((far.volume() - 24.0).abs() < 1e-6, "the box 2 x 3 x 4 moved away holds {}", far.volume());
    assert!(Mesh::default().volume().abs() < f64::MIN_POSITIVE, "an empty mesh holds {}", Mesh::default().volume());
}

/// The released oracle: a third of the triangles at most, every corner within 0.01 of the sphere, closed, the volume
/// within half a per cent. The fine ball's corners lie on the sphere itself; the deviation is held to the planes of
/// the triangles replaced, which stand inside the sphere by their sag, 10 (1 - cos(pi / 240)) = 0.0009 mm.
#[test]
fn a_fine_ball_as_a_file_holds_it_comes_back_lighter_and_on_its_surface() {
    let within = 0.01;
    let fine = unshared(&crate::ball(&crate::Ball { radius: 10.0, stacks: 120, slices: 240 }));
    assert_eq!(fine.triangles().len(), 57_120, "setup: 240 slices of 238 triangles");
    assert!(closed(&fine.simplified(Length::mm(0.0))), "setup: the ball, welded, is closed");
    let light = fine.simplified(Length::mm(within));
    let off = light.vertices().iter().map(|p| (p.distance(Point3::ORIGIN) - 10.0).abs()).fold(0.0, f64::max);
    let left = light.triangles().len();
    assert!(3 * left <= fine.triangles().len(), "{left} triangles of {} left", fine.triangles().len());
    assert!(off <= within, "a corner stands {off} off the ball, over {within}");
    assert!(closed(&light), "the ball came back open");
    let lost = (light.volume() - fine.volume()).abs();
    assert!(lost < 0.005 * fine.volume(), "the ball holds {} against {}", light.volume(), fine.volume());
}

/// The box of side 100 in a 40 x 40 net on every side, every side with corners of its own.
fn fine_box() -> Mesh {
    crate::cube(40).transformed(Affine3::scale(10.0)).expect("a box of side 100")
}

/// The box with every corner of its top (z = 100) moved by `nudge`, as an exporter leaves a seam.
fn nudged_top(mesh: &Mesh, nudge: Vec3) -> Mesh {
    let verts = mesh.vertices().iter().map(|p| if (p.z - 100.0).abs() < 1e-12 { *p + nudge } else { *p }).collect();
    let tris: Vec<Triangle> = mesh.triangles().to_vec();
    Mesh::new(verts, tris).expect("the box nudged")
}

/// A box to be made lighter.
struct Light {
    name: &'static str,
    mesh: Mesh,
}

/// The released oracle at a deviation of 0.001: 100 triangles at most, closed, 1e6 mm^3 within 1.
#[test]
fn a_fine_box_comes_back_as_few_triangles_and_closed_even_off_by_the_last_digits() {
    let fine = fine_box();
    let nudge = Vec3 { x: 1e-9, y: -1e-9, z: 0.0 };
    let rows = [
        Light { name: "the box", mesh: fine.clone() },
        Light { name: "the box with its top a nanometre off its sides", mesh: nudged_top(&fine, nudge) },
    ];
    let mut failures = Vec::new();
    for row in rows {
        let light = row.mesh.simplified(Length::mm(0.001));
        if light.triangles().len() > 100 {
            let left = light.triangles().len();
            failures.push(format!("{}: {left} triangles of {} left", row.name, fine.triangles().len()));
        }
        if !closed(&light) {
            failures.push(format!("{}: came back open", row.name));
        }
        if (light.volume() - 1.0e6).abs() >= 1.0 {
            failures.push(format!("{}: holds {}", row.name, light.volume()));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
