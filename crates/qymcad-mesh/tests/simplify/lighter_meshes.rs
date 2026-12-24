//! The volume of a mesh and its lighter form on the inputs the released program held them on and `tests/measure.rs`
//! and `tests/simplify.rs` do not: an empty mesh and a box far from the origin; a fine ball as a triangle file holds
//! it (57 120 triangles, every one on corners of its own), a box of side 100 in a 40 x 40 net on every side, and the
//! same box with its top a nanometre off its sides. A lighter mesh must stay closed: every side of it is a side of
//! two triangles, read as a face of all its triangles having no border.
//!
//! `no_deviation_leaves_the_mesh_as_it_is` is `tests/simplify.rs::no_deviation_gives_the_mesh_back_welded_and_whole`.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicUsize, Ordering};

use qymcad_math::{Affine3, Angle, Frame3, Length, Placement, Plane, Point3, Unit3, Vec3};
use qymcad_mesh::{Mesh, Simplifying, Triangle};
use qymcad_threads::{ThreadCount, ThreadPool};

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
    assert!(closed(&crate::lighter(&fine, 0.0)), "setup: the ball, welded, is closed");
    let light = crate::lighter(&fine, within);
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
        let light = crate::lighter(&row.mesh, 0.001);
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

/// A mesh past the size of a part is made in parts: closed where the parts meet, on its surface, as light as one heap
/// makes a mesh of its kind, and the same mesh to the bit on one thread and on many.
#[test]
fn a_mesh_made_in_parts_is_whole_on_its_surface_and_the_same_on_any_threads() {
    let within = 0.01;
    let fine = crate::ball(&crate::Ball { radius: 10.0, stacks: 160, slices: 320 });
    assert!(fine.triangles().len() > 100_000, "setup: {} triangles make parts", fine.triangles().len());
    let alone = crate::lighter(&fine, within);
    let pool = ThreadPool::start(ThreadCount::new(6)).expect("a pool");
    let threads = pool.budget();
    let how = Simplifying { threads: Some(&threads), ..Simplifying::ALONE };
    assert!(fine.simplified(Length::mm(within), how) == Some(alone.clone()), "threads gave another mesh");
    assert!(closed(&alone), "the parts came back open where they meet");
    let off = alone.vertices().iter().map(|p| (p.distance(Point3::ORIGIN) - 10.0).abs()).fold(0.0, f64::max);
    assert!(off <= within + 0.001, "a corner stands {off} off the ball, over {within} and the sag of its triangles");
    let whole = crate::lighter(&crate::ball(&crate::Ball { radius: 10.0, stacks: 80, slices: 160 }), within);
    let (left, of_one) = (alone.triangles().len(), whole.triangles().len());
    assert!(2 * left <= 3 * of_one, "{left} triangles left of parts, {of_one} of a ball made on one heap");
}

/// TWO SHEETS TOUCHING AT ONE POINT AND MADE IN DIFFERENT PARTS keep the point both stand on: two balls pole to pole,
/// each a part or more of its own, stay each on its surface and share one corner still.
#[test]
fn two_balls_touching_at_a_point_are_made_lighter_apart_and_still_touch_there() {
    let within = 0.01;
    let ball = crate::ball(&crate::Ball { radius: 10.0, stacks: 160, slices: 320 });
    let far = ball.vertices().iter().copied().max_by(|a, b| a.z.total_cmp(&b.z)).expect("a pole");
    let beside =
        ball.transformed(Placement::shift(Vec3 { x: 0.0, y: 0.0, z: 2.0 * far.z }).into()).expect("the ball beside");
    let light = crate::lighter(&Mesh::joined(&[ball, beside]).expect("the two"), within);
    let middles = [Point3::ORIGIN, Point3 { x: 0.0, y: 0.0, z: 2.0 * far.z }];
    let off = |p: &Point3| middles.iter().map(|m| (p.distance(*m) - 10.0).abs()).fold(f64::INFINITY, f64::min);
    let farthest = light.vertices().iter().map(off).fold(0.0, f64::max);
    assert!(farthest <= within + 0.001, "a corner stands {farthest} off both balls, over {within}");
    let mut in_ball = [BTreeSet::new(), BTreeSet::new()];
    for (triangle, placed) in light.triangles().iter().zip(light.placed_triangles()) {
        in_ball[usize::from(placed.centroid().z > far.z)].extend(triangle.corners);
    }
    let [low, high] = in_ball;
    assert_eq!(low.intersection(&high).count(), 1, "the corners the two balls touch at");
}

/// The most parts the ball below is made in: 101 760 triangles in parts of 40 000.
const PARTS: usize = 4;

/// A simplification nobody waits for ends without a mesh, whichever pass it is in: each part asks once more and goes.
#[test]
fn a_simplification_told_to_stop_gives_no_mesh() {
    let fine = crate::ball(&crate::Ball { radius: 10.0, stacks: 160, slices: 320 });
    for at in [0_usize, 5, 20] {
        let asked = AtomicUsize::new(0);
        let stopped = || asked.fetch_add(1, Ordering::Relaxed) >= at;
        let made = fine.simplified(Length::mm(0.01), Simplifying { stopped: &stopped, ..Simplifying::ALONE });
        assert!(made.is_none(), "told to stop at question {at}, it made a mesh");
        assert!(asked.into_inner() <= at + PARTS, "it went on after the stop at question {at}");
    }
}

/// The most triangles of a mesh to one question of its simplification: it asks at every 1 024 corners or triangles of
/// each of its passes, and there are two over the triangles at the least.
const TRIANGLES_A_QUESTION: usize = 1_024;

/// Every eleventh question of the ball below is stopped at: some in every pass.
const TRIES_APART: usize = 11;

/// A SIMPLIFICATION WITH NOTHING TO COLLAPSE IS STOPPED AS ANY: a ball welded and given back whole, and one with no
/// side worth a collapse, ask in every pass over the mesh, not between the collapses alone, and told to stop at any
/// question make no mesh and ask no more. Reported behaviour: a simplification of a heavy mesh cancelled went on to
/// the end of the step it was in.
#[test]
fn a_simplification_is_stopped_in_every_pass_over_the_mesh() {
    let fine = crate::ball(&crate::Ball { radius: 10.0, stacks: 100, slices: 200 });
    let triangles = fine.triangles().len();
    let mut failures = Vec::new();
    for within in [0.0, 1e-9] {
        let asked = AtomicUsize::new(0);
        let never = || {
            asked.fetch_add(1, Ordering::Relaxed);
            false
        };
        let whole = fine.simplified(Length::mm(within), Simplifying { stopped: &never, ..Simplifying::ALONE });
        let questions = asked.load(Ordering::Relaxed);
        if whole != Some(crate::lighter(&fine, within)) {
            failures.push(format!("within {within}: asked and never told to stop, it made another mesh"));
        }
        if questions * TRIANGLES_A_QUESTION < triangles {
            failures.push(format!("within {within}: {questions} questions over {triangles} triangles"));
        }
        for at in (0..questions).step_by(TRIES_APART) {
            let asked = AtomicUsize::new(0);
            let stopped = || asked.fetch_add(1, Ordering::Relaxed) >= at;
            let made = fine.simplified(Length::mm(within), Simplifying { stopped: &stopped, ..Simplifying::ALONE });
            if made.is_some() || asked.load(Ordering::Relaxed) != at + 1 {
                failures.push(format!("within {within}: told to stop at question {at}, it went on"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
