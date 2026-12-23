//! What is made of a mesh once and on many threads is what one thread makes: the hierarchy of boxes answers a line as
//! the one grown on the caller does, the normals of the corners are the same to the bit; and the shelf hands every
//! equal mesh the lists of the first, and a mesh that differs in one coordinate its own.

use proptest::prelude::*;
use qymcad_math::{Angle, Point3, Span3, Vec3};
use qymcad_mesh::{Bvh, Line, Mesh, MeshShelf, Visited, span_of};
use qymcad_threads::{ThreadCount, ThreadPool};

#[path = "common/cube.rs"]
mod cube;

/// The boxes of the triangles of `mesh`.
fn boxes(mesh: &Mesh) -> Vec<Span3> {
    mesh.placed_triangles().filter_map(|t| span_of(t.corners)).collect()
}

/// A pool of six threads.
fn six() -> ThreadPool {
    ThreadPool::start(ThreadCount::new(6)).expect("a pool")
}

/// Where `line` first meets `mesh`, through `tree`.
fn met(mesh: &Mesh, tree: &Bvh, line: &Line) -> Option<f64> {
    let triangles: Vec<_> = mesh.placed_triangles().collect();
    tree.walk_ray(line, &mut Visited::default(), &mut |item, _, _| {
        usize::try_from(item).ok().and_then(|at| triangles.get(at)).and_then(|t| t.meets(line.origin, line.dir))
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// Every line meets a mesh where it meets it through the hierarchy grown on the caller, whatever the number of its
    /// triangles: under the size of a part, over it, and not a power of two of it.
    #[test]
    fn a_hierarchy_grown_on_threads_answers_every_line_as_the_one_grown_alone(
        cells in 2_u32..70,
        x in -2.0..12.0_f64,
        y in -2.0..12.0_f64,
        lean in -0.6..0.6_f64,
    ) {
        let mesh = cube::cube(cells);
        let pool = six();
        let boxes = boxes(&mesh);
        let (alone, grown) = (Bvh::build(&boxes), Bvh::build_on(&boxes, &pool.budget()));
        prop_assert_eq!(alone.bounds(), grown.bounds());
        let dir = Vec3 { x: lean, y: -lean / 3.0, z: -1.0 }.unit().expect("a direction").get();
        let line = Line { origin: Point3 { x, y, z: 20.0 }, dir, from: f64::NEG_INFINITY };
        prop_assert_eq!(met(&mesh, &alone, &line), met(&mesh, &grown, &line));
    }
}

#[test]
fn the_normals_of_the_corners_are_the_same_on_threads() {
    let mesh = cube::cube(60);
    let pool = six();
    let crease = Angle::degrees(30.0);
    assert!(
        mesh.corner_normals(crease, None) == mesh.corner_normals(crease, Some(&pool.budget())),
        "threads gave other normals"
    );
}

#[test]
fn equal_meshes_share_the_lists_of_the_first_and_another_keeps_its_own() {
    let mut shelf = MeshShelf::default();
    let first = shelf.one_of(cube::cube(8));
    let again = cube::cube(8);
    assert!(!again.shares(&first), "setup: a mesh made again has lists of its own");
    assert!(shelf.one_of(again).shares(&first), "an equal mesh kept its own lists");
    // one coordinate moved, in every place in turn: the key of the shelf reads a few vertices only
    for at in 0..first.vertices().len() {
        let mut vertices = first.vertices().to_vec();
        vertices[at].x += 1e-9;
        let other = Mesh::new(vertices, first.triangles().to_vec()).expect("the mesh moved by a hair");
        let kept = shelf.one_of(other.clone());
        assert!(kept == other && !kept.shares(&first), "the mesh with vertex {at} moved became the first one");
    }
}
