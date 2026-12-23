//! A mesh made lighter within a deviation keeps its volume and its surface within that deviation, welds what an
//! exporter left apart, and gives a flat side back as few triangles.

use core::f64::consts::{PI, TAU};

use qymcad_math::{Box3, Length, Point3, Span3};
use qymcad_mesh::{Mesh, Simplifying, Triangle, Triangle3};

#[path = "common/blocks.rs"]
mod blocks;
#[path = "common/cube.rs"]
mod cube;
#[path = "common/unshared.rs"]
mod unshared;

use cube::cube;

#[path = "simplify/lighter_meshes.rs"]
mod lighter_meshes;

#[path = "simplify/shading_normals.rs"]
mod shading_normals;

/// A ball of `radius` about the origin: `stacks` bands from pole to pole, `slices` around, wound outward.
struct Ball {
    radius: f64,
    stacks: u32,
    slices: u32,
}

fn ball(b: &Ball) -> Mesh {
    let mut verts = vec![Point3 { x: 0.0, y: 0.0, z: b.radius }];
    for j in 1..b.stacks {
        let down = PI * f64::from(j) / f64::from(b.stacks);
        for i in 0..b.slices {
            let around = TAU * f64::from(i) / f64::from(b.slices);
            verts.push(Point3 {
                x: b.radius * down.sin() * around.cos(),
                y: b.radius * down.sin() * around.sin(),
                z: b.radius * down.cos(),
            });
        }
    }
    verts.push(Point3 { x: 0.0, y: 0.0, z: -b.radius });
    let south = u32::try_from(verts.len() - 1).unwrap();
    let band = |j: u32| move |i: u32| 1 + (j - 1) * b.slices + i % b.slices;
    let mut tris = Vec::new();
    let first = band(1);
    let last = band(b.stacks - 1);
    for i in 0..b.slices {
        tris.push([0, first(i), first(i + 1)]);
        tris.push([last(i), south, last(i + 1)]);
    }
    for j in 1..b.stacks - 1 {
        let upper = band(j);
        let lower = band(j + 1);
        for i in 0..b.slices {
            tris.push([upper(i), lower(i), upper(i + 1)]);
            tris.push([upper(i + 1), lower(i), lower(i + 1)]);
        }
    }
    Mesh::new(verts, tris.into_iter().map(Triangle::from).collect()).unwrap()
}

/// The mesh made lighter within `mm`, to the end.
fn lighter(mesh: &Mesh, mm: f64) -> Mesh {
    mesh.simplified(Length::mm(mm), Simplifying::ALONE).expect("nobody stops it")
}

fn surface(mesh: &Mesh) -> f64 {
    mesh.placed_triangles().map(Triangle3::facet).map(|f| f.area).sum()
}

#[test]
fn a_flat_sided_box_comes_back_as_few_triangles_of_the_same_volume() {
    let fine = cube(10);
    let light = lighter(&fine, 0.01);
    assert!(light.triangles().len() <= 60, "1200 triangles of six flat sides kept {}", light.triangles().len());
    assert!((light.volume() - 1000.0).abs() < 1e-6, "volume {}", light.volume());
    match light.bounds() {
        Box3::Spanned(Span3 { min, max }) => {
            assert!(min.distance(Point3::ORIGIN) < 1e-9 && max.distance(Point3 { x: 10.0, y: 10.0, z: 10.0 }) < 1e-9);
        }
        Box3::Empty => panic!("the box vanished"),
    }
}

#[test]
fn no_deviation_gives_the_mesh_back_welded_and_whole() {
    let fine = cube(10);
    let welded = lighter(&fine, 0.0);
    assert_eq!(welded.triangles().len(), fine.triangles().len(), "no triangle is taken away");
    // The grid points of a box's surface: 11^3 points of the solid grid less the 9^3 inside it.
    assert_eq!(welded.vertices().len(), 11 * 11 * 11 - 9 * 9 * 9, "the corners along the edges are welded");
    assert!((welded.volume() - 1000.0).abs() < 1e-9);
    let nan = lighter(&fine, f64::NAN);
    assert_eq!(nan.triangles().len(), fine.triangles().len(), "a deviation that is not a number simplifies nothing");
}

#[test]
fn a_ball_keeps_its_volume_and_surface_within_the_deviation() {
    let within = 0.05;
    let fine = ball(&Ball { radius: 10.0, stacks: 48, slices: 96 });
    let light = lighter(&fine, within);
    assert!(
        light.triangles().len() < fine.triangles().len() / 2,
        "a ball of {} triangles kept {}",
        fine.triangles().len(),
        light.triangles().len()
    );
    let lost = (light.volume() - fine.volume()).abs();
    assert!(lost <= surface(&fine) * within, "the volume moved by {lost} mm^3, more than the deviation allows");
    // The fine ball's facets stand inside the sphere by their sag, 10 (1 - cos(pi / 48)) = 0.021 mm at most.
    let sag = 10.0 * (1.0 - (PI / 48.0).cos());
    let worst = light.vertices().iter().map(|p| (p.distance(Point3::ORIGIN) - 10.0).abs()).fold(0.0, f64::max);
    assert!(worst <= within + sag + 1e-9, "a corner strayed {worst} mm off the ball");
    assert!(light.volume() > 0.0, "the ball still faces out");
}
