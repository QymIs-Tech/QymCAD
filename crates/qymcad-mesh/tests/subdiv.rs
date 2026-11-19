//! The subdivision cage: its limit points where the scheme puts them, its patches where they exist, and a typed
//! refusal for a cage that is not one.

use qymcad_math::{Length, Point3, Vec2};
use qymcad_mesh::VertexIndex;
use qymcad_mesh::subdiv::{Cage, CageFace, CageGrid, CageRefusal, CageTorus, PatchParameter};

#[test]
fn a_cube_corner_lands_halfway_to_the_centre() {
    let side = 10.0;
    let cube = Cage::cube(Length::mm(side));
    let limits = cube.limit_points().unwrap();
    for (corner, limit) in cube.points().iter().zip(&limits) {
        for (got, from) in [limit.x, limit.y, limit.z].into_iter().zip([corner.x, corner.y, corner.z]) {
            assert!((got.abs() - side / 4.0).abs() < 1e-12, "corner {corner:?} goes to {limit:?}");
            assert!(got * from > 0.0, "the limit stays on the corner's side: {corner:?} -> {limit:?}");
        }
    }
    let seven = cube.subdivided(7).unwrap();
    let nearest = seven.points()[0].distance(limits[0]);
    assert!(nearest < 1e-3, "seven steps move the corner to within 1e-3 of its limit, {nearest} off");
}

#[test]
fn the_volume_falls_toward_the_limit_and_a_flat_grid_stays_flat() {
    let mut cage = Cage::cube(Length::mm(10.0));
    let mut previous = cage.volume();
    assert!((previous - 1000.0).abs() < 1e-9, "the cube cage holds 1000: {previous}");
    for _ in 0..3 {
        cage = cage.subdivide().unwrap();
        let volume = cage.volume();
        assert!(volume < previous && volume > 0.0, "the volume has to fall and stay positive: {previous} -> {volume}");
        previous = volume;
    }
    let grid = Cage::grid(CageGrid { columns: 3, rows: 2, size: Vec2 { x: 6.0, y: 4.0 } }).unwrap();
    assert!(!grid.is_closed(), "a grid has a border");
    let stepped = grid.subdivided(2).unwrap();
    assert!(stepped.points().iter().all(|p| p.z.abs() < 1e-12), "a flat grid never bulges");
    let size = stepped.bounds().size();
    assert!((size.x - 6.0).abs() < 1e-9 && (size.y - 4.0).abs() < 1e-9, "an open grid keeps its size: {size:?}");
}

#[test]
fn a_torus_has_a_patch_for_every_face_and_a_cube_counts_its_irregular_faces() {
    let shape = CageTorus { around: 8, across: 6, major: Length::mm(10.0), minor: Length::mm(3.0) };
    let torus = Cage::torus(shape).unwrap();
    assert!(torus.is_closed());
    let set = torus.to_bezier_patches(1).unwrap();
    assert_eq!(set.irregular, 0, "a torus has no extraordinary point");
    assert_eq!(set.patches.len(), torus.faces().len() * 4, "one step quadruples the faces");
    let stepped = torus.subdivided(1).unwrap();
    let limits = stepped.limit_points().unwrap();
    let corner = set.patches[0].eval(PatchParameter { u: 0.0, v: 0.0 });
    let nearest = limits.iter().map(|p| p.distance(corner)).fold(f64::INFINITY, f64::min);
    assert!(nearest < 1e-9, "a patch corner lies on the limit surface: {nearest} off");
    let cube = Cage::cube(Length::mm(10.0)).to_bezier_patches(2).unwrap();
    assert_eq!(cube.irregular, 8 * 3, "each of the cube's eight corners leaves its three faces without a patch");
    let irregular_part = cube.irregular_share.share;
    assert!((irregular_part - 24.0 / 96.0).abs() < 1e-12, "24 of the 96 faces of two steps: {irregular_part}");
}

/// A cage that is not one, and why.
struct Refused {
    name: &'static str,
    points: Vec<Point3>,
    faces: Vec<CageFace>,
    why: CageRefusal,
}

fn face(corners: &[u32]) -> CageFace {
    CageFace { corners: corners.iter().copied().map(VertexIndex::new).collect() }
}

#[test]
fn a_cage_that_is_not_one_is_refused() {
    let three = vec![Point3::ORIGIN, Point3 { x: 1.0, y: 0.0, z: 0.0 }, Point3 { x: 0.0, y: 1.0, z: 0.0 }];
    let rows = vec![
        Refused {
            name: "a face of two corners",
            points: three.clone(),
            faces: vec![face(&[0, 1])],
            why: CageRefusal::TooFewCorners { face: 0, corners: 2 },
        },
        Refused {
            name: "a corner past the points",
            points: three.clone(),
            faces: vec![face(&[0, 1, 2]), face(&[0, 1, 7])],
            why: CageRefusal::CornerOutOfRange { face: 1, corner: 7, points: 3 },
        },
        Refused {
            name: "a NaN point",
            points: vec![Point3::ORIGIN, Point3 { x: f64::NAN, y: 0.0, z: 0.0 }, Point3::ORIGIN],
            faces: vec![face(&[0, 1, 2])],
            why: CageRefusal::PointNotFinite { point: 1 },
        },
    ];
    for row in rows {
        assert_eq!(Cage::new(row.points, row.faces).err(), Some(row.why), "{}", row.name);
    }
    assert!(Cage::new(three, vec![face(&[0, 1, 2])]).is_ok(), "a triangle is a cage");
}
