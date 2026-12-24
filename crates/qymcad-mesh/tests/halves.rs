//! A mesh cut by a plane into two: every body of a table - boxes, a tube, a step, arms, boxes touching along an edge,
//! run through one another, a box with a hollow - cut by planes of every lean, along its faces and through its corners,
//! gives two meshes closed corner to corner that hold its volume between them; a mesh open where it is cut says so.

use std::collections::HashMap;

use qymcad_math::{Plane, Point2, Point3, Unit3, Vec3, ring_area};
use qymcad_mesh::{Mesh, MeshHalves, MeshSplitRefusal, Triangle, triangulate_every_corner};

#[path = "common/blocks.rs"]
mod blocks;
#[path = "common/cube.rs"]
mod cube;
#[path = "common/joined.rs"]
mod joined;
#[path = "common/tube.rs"]
mod tube;

use blocks::{Block, box_at};
use cube::cube;
use joined::joined;
use tube::{Tube, tube};

/// A body of the table and the point the planes pass about.
struct Body {
    name: &'static str,
    mesh: Mesh,
    middle: Point3,
}

/// A cube of `side` with its least corner at `min`.
fn cube_at(min: Vec3, side: f64) -> Mesh {
    box_at(Block { min, size: Vec3 { x: side, y: side, z: side } })
}

fn inside_out(mesh: &Mesh) -> Mesh {
    let turned = mesh.triangles().iter().map(|t| t.reversed()).collect();
    Mesh::new(mesh.vertices().to_vec(), turned).unwrap()
}

/// A box 10 x 10 x 10 with a step 5 high cut out of its half, one shell of ten corners.
fn step() -> Mesh {
    let side = [[0.0, 0.0], [10.0, 0.0], [10.0, 5.0], [5.0, 5.0], [5.0, 10.0], [0.0, 10.0]];
    let at = |y: f64| side.iter().map(move |&[x, z]| Point3 { x, y, z });
    let verts: Vec<Point3> = at(0.0).chain(at(10.0)).collect();
    let ends = [[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 5]];
    let mut tris: Vec<Triangle> = Vec::new();
    for [a, b, c] in ends {
        tris.push(Triangle::from([a, b, c]));
        tris.push(Triangle::from([a + 6, c + 6, b + 6]));
    }
    for k in 0..6 {
        let next = (k + 1) % 6;
        tris.push(Triangle::from([k, k + 6, next + 6]));
        tris.push(Triangle::from([k, next + 6, next]));
    }
    Mesh::new(verts, tris).unwrap()
}

fn bodies() -> Vec<Body> {
    let middle = Point3 { x: 5.0, y: 5.0, z: 5.0 };
    let hollow = inside_out(&cube_at(Vec3 { x: 3.0, y: 3.0, z: 3.0 }, 4.0));
    let touching = joined(&[cube(1), cube_at(Vec3 { x: 10.0, y: 10.0, z: 0.0 }, 10.0)]);
    let crossing = joined(&[cube(1), cube_at(Vec3 { x: 6.0, y: 6.0, z: 2.0 }, 10.0)]);
    let arms = joined(&[
        cube(1),
        cube_at(Vec3 { x: 20.0, y: 0.0, z: 0.0 }, 10.0),
        cube_at(Vec3 { x: 40.0, y: 0.0, z: 3.0 }, 10.0),
    ]);
    let pipe = Tube { outer: 10.0, inner: 5.0, height: 20.0, segments: 32 };
    vec![
        Body { name: "box", mesh: cube(1), middle },
        Body { name: "box of many triangles", mesh: cube(4), middle },
        Body { name: "step", mesh: step(), middle },
        Body { name: "tube", mesh: tube(&pipe), middle: Point3 { x: 0.0, y: 0.0, z: 10.0 } },
        Body { name: "box with a hollow", mesh: joined(&[cube(2), hollow]), middle },
        Body { name: "boxes touching along an edge", mesh: touching, middle: Point3 { x: 10.0, y: 10.0, z: 5.0 } },
        Body { name: "boxes run through one another", mesh: crossing, middle: Point3 { x: 8.0, y: 8.0, z: 6.0 } },
        Body { name: "three boxes apart", mesh: arms, middle: Point3 { x: 25.0, y: 5.0, z: 5.0 } },
    ]
}

/// The planes a body is cut by: 26 ways a grid of steps points, at 5 depths each, the depth 0 through the middle.
fn planes(middle: Point3) -> Vec<Plane> {
    let steps = [-1.0, 0.0, 1.0];
    let leans = [1.0, 0.37];
    let mut found = Vec::new();
    for x in steps {
        for y in steps {
            for z in steps {
                for lean in leans {
                    let Some(normal) = (Vec3 { x, y: y * lean, z }).unit() else { continue };
                    for depth in [-2.0, -0.731, 0.0, 1.0, 2.5] {
                        found.push(Plane { origin: middle + normal.get() * depth, normal });
                    }
                }
            }
        }
    }
    found
}

/// How many sides of the triangles of `mesh` no other triangle runs the other way, its corners told by their index.
fn open_sides(mesh: &Mesh) -> u64 {
    let mut runs: HashMap<[u32; 2], i64> = HashMap::new();
    for triangle in mesh.triangles() {
        let corners = triangle.corners.map(qymcad_mesh::VertexIndex::get);
        for k in 0..3 {
            let [from, to] = [corners[k], corners[(k + 1) % 3]];
            *runs.entry([from.min(to), from.max(to)]).or_insert(0) += if from < to { 1 } else { -1 };
        }
    }
    runs.values().map(|run| run.unsigned_abs()).sum()
}

fn cut(mesh: &Mesh, plane: Plane) -> Result<MeshHalves, MeshSplitRefusal> {
    mesh.halves(plane, &|| false)
}

fn level(z: f64) -> Plane {
    Plane { origin: Point3 { x: 0.0, y: 0.0, z }, normal: Unit3::Z }
}

#[test]
fn a_closed_mesh_cut_by_any_plane_gives_two_closed_meshes_of_its_volume() {
    let mut wrong = Vec::new();
    let mut cuts = 0;
    for Body { name, mesh, middle } in bodies() {
        let whole = mesh.volume();
        for plane in planes(middle) {
            let halves = match cut(&mesh, plane) {
                Ok(halves) => halves,
                Err(why) => {
                    wrong.push(format!("{name}, {plane:?}: {why:?}"));
                    continue;
                }
            };
            cuts += 1;
            let MeshHalves { below, above, unclosed, .. } = halves;
            let open = [open_sides(&below), open_sides(&above)];
            let lost = below.volume() + above.volume() - whole;
            let strays = below.vertices().iter().any(|v| plane.depth(*v) > 1e-9)
                || above.vertices().iter().any(|v| plane.depth(*v) < -1e-9);
            if open != [0, 0] || unclosed != 0 || lost.abs() > 1e-6 * whole || strays {
                wrong.push(format!("{name}, {plane:?}: open {open:?}, unclosed {unclosed}, lost {lost}, {strays}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {cuts} cuts: {}", wrong.len(), wrong.join("\n"));
    assert!(cuts > 1500, "only {cuts} cuts were made");
}

#[test]
fn a_cut_holds_the_volumes_of_its_two_sides() {
    let sides = |mesh: &Mesh, z: f64| cut(mesh, level(z)).map(|h| [h.below.volume(), h.above.volume()]).unwrap();
    let near = |found: [f64; 2], asked: [f64; 2], what: &str| {
        let off = (found[0] - asked[0]).abs().max((found[1] - asked[1]).abs());
        assert!(off < 1e-6, "{what}: {found:?}, not {asked:?}");
    };
    near(sides(&cube(1), 3.0), [300.0, 700.0], "a box across");
    near(sides(&cube(2), 5.0), [500.0, 500.0], "a box through a row of its corners");
    near(sides(&step(), 5.0), [500.0, 250.0], "a step along its own flat face");
    let hollow = inside_out(&cube_at(Vec3 { x: 3.0, y: 3.0, z: 3.0 }, 4.0));
    near(sides(&joined(&[cube(1), hollow]), 4.0), [384.0, 552.0], "a box through its hollow");
}

#[test]
fn a_plane_beside_a_mesh_or_along_its_outer_face_is_refused() {
    for z in [-1.0, 0.0, 10.0, 11.0] {
        assert_eq!(cut(&cube(2), level(z)), Err(MeshSplitRefusal::PlaneMisses), "at {z}");
    }
}

#[test]
fn a_cut_nobody_waits_for_is_stopped() {
    assert_eq!(cube(2).halves(level(5.0), &|| true), Err(MeshSplitRefusal::Stopped));
}

/// The box with the triangles `gone` left out of it.
fn without(gone: impl Fn(Vec3) -> bool) -> Mesh {
    let whole = cube(4);
    let kept: Vec<Triangle> = whole
        .triangles()
        .iter()
        .zip(whole.placed_triangles())
        .filter(|(_, placed)| !gone(placed.centroid().to_vec()))
        .map(|(triangle, _)| *triangle)
        .collect();
    Mesh::new(whole.vertices().to_vec(), kept).unwrap()
}

#[test]
fn a_mesh_open_away_from_the_cut_is_closed_at_it() {
    let lid_off = without(|at| at.z > 9.999);
    let halves = cut(&lid_off, level(4.0)).unwrap();
    assert_eq!(halves.unclosed, 0);
    assert_eq!(open_sides(&halves.below), 0, "the part below has none of the opening");
    assert!((halves.below.volume() - 400.0).abs() < 1e-6, "{}", halves.below.volume());
    assert_eq!(open_sides(&halves.above), 16, "the opening of the lid, four sides an edge, and nothing else");
}

#[test]
fn a_mesh_open_where_it_is_cut_says_so_and_is_left_open_there() {
    let wall_off = without(|at| at.x > 9.999);
    let halves = cut(&wall_off, level(4.0)).unwrap();
    assert_eq!(halves.unclosed, 1);
    assert!(open_sides(&halves.below) > 0 && open_sides(&halves.above) > 0);
}

#[test]
fn a_polygon_filled_with_every_corner_kept_has_every_side_of_its_rings() {
    let spot = |[x, y]: [f64; 2]| Point2 { x, y };
    // a square with corners in the middle of its sides, and a hole with the same, level with corners of the outline
    let outer = [[0.0, 0.0], [5.0, 0.0], [10.0, 0.0], [10.0, 5.0], [10.0, 10.0], [5.0, 10.0], [0.0, 10.0], [0.0, 5.0]];
    let hole = [[4.0, 4.0], [5.0, 4.0], [6.0, 4.0], [6.0, 5.0], [6.0, 6.0], [4.0, 6.0]];
    let [outer, hole] = [outer.to_vec(), hole.to_vec()].map(|ring| ring.into_iter().map(spot).collect::<Vec<_>>());
    let filled = triangulate_every_corner(&outer, std::slice::from_ref(&hole)).unwrap();
    let area: f64 = filled.iter().map(|t| t.signed_area()).sum();
    assert!((area - (ring_area(&outer) - ring_area(&hole).abs())).abs() < 1e-9, "{area}");
    assert_eq!(filled.len(), outer.len() + hole.len(), "corners of the rings and twice the holes, less two");
    assert!(filled.iter().all(|t| t.signed_area() > 1e-9), "a triangle of no area where the rings need none");
    let has = |from: Point2, to: Point2| {
        filled.iter().any(|t| (0..3).any(|k| t.corners[k].point == from && t.corners[(k + 1) % 3].point == to))
    };
    for k in 0..outer.len() {
        assert!(has(outer[k], outer[(k + 1) % outer.len()]), "side {k} of the outline is no side of a triangle");
    }
    for k in 0..hole.len() {
        assert!(has(hole[(k + 1) % hole.len()], hole[k]), "side {k} of the hole is no side of a triangle");
    }
}
