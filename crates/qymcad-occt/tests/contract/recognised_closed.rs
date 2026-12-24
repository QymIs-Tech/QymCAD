//! A RECOGNISED MESH IS A BODY WITH NO HOLES, NEAR ITS TRIANGLES: the body of a closed mesh is one sound solid whose
//! drawn mesh is closed, with its tolerance a few steps of what it was recognised within and the volume of the mesh -
//! on corners moved off their surfaces as a scan or a coarse export moves them, and on a mesh whose caps have a hole.
//! The body of an open mesh is a sound skin whose only free sides are the border of the mesh.

use std::collections::BTreeMap;
use std::f64::consts::TAU;
use std::sync::Arc;

use qymcad_kernel_port::{Answer, BodyKey, Intent, KindCounts, NeverStop, Question, RecogniseAsk, SurfaceKind, Work};
use qymcad_math::{Angle, Length, Point3, Relative};
use qymcad_mesh::{Mesh, Triangle, VertexIndex};

use super::fixture::{Ask, Kernel};

/// The body recognised.
const BUILT: u64 = 1;

/// What the meshes are recognised within, mm.
const WITHIN: f64 = 0.02;

/// The greatest tolerance of a body recognised within [`WITHIN`], mm: eight steps.
const MOST_TOLERANCE: f64 = 8.0 * WITHIN;

/// A profile's place: its distance from the Z axis and its height, mm.
#[derive(Clone, Copy)]
struct At {
    reach: f64,
    height: f64,
}

/// How a mesh of revolution is laid: steps round the axis, whether its last band closes on its first, and how far its
/// corners are moved off their surfaces, mm.
#[derive(Clone, Copy)]
struct Lay {
    around: u32,
    ends: Ends,
    moved: f64,
}

/// Whether the last ring of a profile joins its first.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ends {
    /// The profile is a loop.
    Joined,
    /// The profile ends where it ends: at the axis, or at a border of the mesh.
    Open,
}

/// The order the triangles of a mesh stand in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Order {
    AsLaid,
    Reversed,
}

/// The mesh of `profile` turned about Z.
fn turned(profile: &[At], lay: Lay) -> Mesh {
    let rings = u32::try_from(profile.len()).expect("a short profile");
    let mut vertices = Vec::new();
    for (ring, at) in (0_u32..).zip(profile) {
        for step in 0..lay.around {
            let turn = TAU * f64::from(step) / f64::from(lay.around);
            // a move of its own for every corner off the axis, the same on every run
            let moved = if at.reach > 0.0 { lay.moved } else { 0.0 };
            let by = |k: f64| moved * (f64::from(ring * lay.around + step) * k).sin();
            let reach = at.reach + by(12.9898);
            vertices.push(Point3 { x: reach * turn.cos(), y: reach * turn.sin(), z: at.height + by(78.233) });
        }
    }
    let corner = |ring: u32, step: u32| VertexIndex::new((ring % rings) * lay.around + step % lay.around);
    let bands = if lay.ends == Ends::Joined { rings } else { rings - 1 };
    let mut triangles = Vec::new();
    for ring in 0..bands {
        for step in 0..lay.around {
            let (near, far) = (step, step + 1);
            triangles.push(Triangle { corners: [corner(ring, near), corner(ring, far), corner(ring + 1, far)] });
            triangles.push(Triangle { corners: [corner(ring, near), corner(ring + 1, far), corner(ring + 1, near)] });
        }
    }
    Mesh::new(vertices, triangles).expect("a mesh")
}

/// A tube of radii 5 and 10, 20 high, its caps laid in two bands that meet at `between` from the axis.
fn tube(between: f64) -> Vec<At> {
    vec![
        At { reach: 10.0, height: 0.0 },
        At { reach: 10.0, height: 20.0 },
        At { reach: between, height: 20.0 },
        At { reach: 5.0, height: 20.0 },
        At { reach: 5.0, height: 0.0 },
        At { reach: between, height: 0.0 },
    ]
}

/// A solid rod of radius 10 and 20 high, its wall in 19 bands, its ends drawn to the axis.
fn rod() -> Vec<At> {
    let mut profile = vec![At { reach: 0.0, height: 0.0 }];
    profile.extend((0..20).map(|k| At { reach: 10.0, height: 20.0 * f64::from(k) / 19.0 }));
    profile.push(At { reach: 0.0, height: 20.0 });
    profile
}

/// The recognition of `mesh`.
fn ask_of(mesh: &Mesh) -> RecogniseAsk {
    RecogniseAsk {
        mesh: Arc::new(mesh.clone()),
        tolerance: Relative::of(1.0),
        sharp: Angle::degrees(30.0),
        within: Length::mm(WITHIN),
    }
}

/// The sides of a drawn mesh one triangle only stands on, its corners told apart by where they stand.
fn open_sides(mesh: &Mesh) -> usize {
    let places: Vec<_> =
        mesh.vertices().iter().map(|p| [p.x, p.y, p.z].map(|c| ((c * 1e5).round() + 0.0).to_bits())).collect();
    let mut sides = BTreeMap::new();
    for triangle in mesh.triangles() {
        let corners = triangle.corners.map(|corner| places[usize::try_from(corner.get()).expect("a corner")]);
        for k in 0..3 {
            let mut side = [corners[k], corners[(k + 1) % 3]];
            side.sort_unstable();
            if side[0] != side[1] {
                *sides.entry(side).or_insert(0_usize) += 1;
            }
        }
    }
    sides.values().filter(|&&count| count == 1).count()
}

/// The body recognised from `mesh`, and the open sides of the mesh it is drawn by.
fn built(k: &mut Kernel, mesh: &Mesh) -> usize {
    let ask = Ask { intent: Intent::ChangesFaces, ..Ask::new_body(BUILT, Work::Recognise(ask_of(mesh))) };
    let landed = k.apply(ask).expect("a recognised body");
    open_sides(landed.built.mesh())
}

/// The tolerance of the body, mm.
fn tolerance(k: &Kernel) -> f64 {
    let answer = k.ask(&Question::Tolerance { body: BodyKey::from_bits(BUILT) });
    if let Answer::Tolerance(length) = answer { length.mm } else { panic!("the tolerance answered {answer:?}") }
}

/// Reported behaviour: a mesh recognised into exact surfaces comes out with holes and ragged faces.
#[test]
fn a_rough_mesh_is_recognised_into_one_sound_solid_near_its_triangles() {
    let mut failures = Vec::new();
    for moved in [0.0, 0.005, 0.01, 0.02] {
        let mesh = turned(&rod(), Lay { around: 72, ends: Ends::Open, moved });
        let mut k = Kernel::new();
        let open = built(&mut k, &mesh);
        let tolerance = tolerance(&k);
        let volume = k.volume(BUILT);
        let meant = mesh.volume();
        if !k.sound(BUILT) || open != 0 {
            failures.push(format!("moved by {moved}: not sound, or drawn with {open} open sides"));
        }
        if tolerance > MOST_TOLERANCE {
            failures.push(format!("moved by {moved}: a tolerance of {tolerance} mm, over {MOST_TOLERANCE}"));
        }
        if (volume - meant).abs() > 0.005 * meant {
            failures.push(format!("moved by {moved}: {volume} mm^3 of the mesh's {meant}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// THE HOLE OF A CAP IS A HOLE whichever of its loops the recognition names first: added to the cap, it made the face
/// too large for its triangles, and the cap was given back to them.
#[test]
fn a_cap_keeps_its_hole_whichever_loop_comes_first() {
    let mut failures = Vec::new();
    for (between, order) in
        [6.0, 7.5, 9.0].into_iter().flat_map(|between| [(between, Order::AsLaid), (between, Order::Reversed)])
    {
        let laid = turned(&tube(between), Lay { around: 64, ends: Ends::Joined, moved: 0.0 });
        let mut triangles = laid.triangles().to_vec();
        if order == Order::Reversed {
            triangles.reverse();
        }
        let mesh = Mesh::new(laid.vertices().to_vec(), triangles).expect("a mesh");
        let mut k = Kernel::new();
        let kinds = k.session().recognised_kinds(&ask_of(&mesh), &NeverStop).expect("the kinds").counts;
        if kinds != (KindCounts { plane: 2, cylinder: 2, ..KindCounts::default() }) {
            failures.push(format!("bands meeting at {between}, {order:?}: recognised as {kinds:?}"));
        }
        let open = built(&mut k, &mesh);
        let flat = k.faces(BUILT).iter().filter(|face| face.kind == SurfaceKind::Plane).count();
        if flat != 2 || open != 0 {
            failures.push(format!("bands meeting at {between}, {order:?}: {flat} flat faces, {open} open sides"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// AN OPEN MESH IS AN OPEN SKIN, its border the only sides free: the bottom of the tube left out, two borders of 64 sides.
#[test]
fn an_open_mesh_is_recognised_into_a_sound_skin_open_at_its_border_alone() {
    let mesh = turned(&tube(7.5)[..5], Lay { around: 64, ends: Ends::Open, moved: 0.0 });
    let mut k = Kernel::new();
    let open = built(&mut k, &mesh);
    assert!(k.sound(BUILT), "the skin of a tube is not sound");
    let Answer::Topology(topology) = k.ask(&Question::Topology { body: BodyKey::from_bits(BUILT) }) else {
        panic!("no topology of the skin");
    };
    assert_eq!(topology.free_edges, 128, "the free sides of the skin are not its two borders of 64");
    assert_eq!(topology.faces, 3, "the skin of a tube with no bottom has three faces");
    assert!(open >= 2, "the skin is drawn closed");
}
