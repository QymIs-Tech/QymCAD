//! A MESH OF TWO HUNDRED THOUSAND TRIANGLES COMES IN WITHIN ITS TIME, HOLDING ITS VOLUME: a binary STL of a sphere of
//! radius 50, 200 bands by 500 slices (199 000 triangles, a band at each pole a fan), is read within the budget the
//! released program gave the whole import of it into a part, held in the tier of time of a release build
//! ([`qymcad_math::work::measures_time`]), and holds the sphere's volume to 1e-3 in every run.
//!
//! A time is measured, so this is a binary of its own: no other check runs beside it.

use std::time::{Duration, Instant};

use qymcad_io::{FormatId, NoSideFiles, NodeContent, ReadLimits, read_mesh};

/// The budget of the released acceptance probe for the whole import of the sphere in a debug build: the read here is
/// a part of it.
const BUDGET: Duration = Duration::from_secs(30);

/// A sphere: how many bands it is cut into from pole to pole, its radius, and how many slices round its axis.
struct Sphere {
    bands: u16,
    radius: f32,
    slices: u16,
}

/// The binary STL of a sphere about the origin: two triangles a cell, one in the bands at the poles.
fn sphere_stl(sphere: &Sphere) -> Vec<u8> {
    let point = |i: u16, j: u16| {
        let t = std::f32::consts::PI * f32::from(i) / f32::from(sphere.bands);
        let p = std::f32::consts::TAU * f32::from(j) / f32::from(sphere.slices);
        [sphere.radius * t.sin() * p.cos(), sphere.radius * t.sin() * p.sin(), sphere.radius * t.cos()]
    };
    let mut tris = Vec::new();
    for i in 0..sphere.bands {
        for j in 0..sphere.slices {
            let corner = point(i, j);
            let below = point(i + 1, j);
            let across = point(i + 1, j + 1);
            let beside = point(i, j + 1);
            if i > 0 {
                tris.push([corner, below, beside]);
            }
            if i + 1 < sphere.bands {
                tris.push([below, across, beside]);
            }
        }
    }
    let mut out = vec![0u8; 80];
    out.extend(u32::try_from(tris.len()).expect("a count").to_le_bytes());
    for t in &tris {
        out.extend([0u8; 12]);
        for corner in t {
            for x in corner {
                out.extend(x.to_le_bytes());
            }
        }
        out.extend([0u8; 2]);
    }
    out
}

#[test]
fn a_mesh_of_two_hundred_thousand_triangles_comes_in_in_time_holding_its_volume() {
    let bytes = sphere_stl(&Sphere { bands: 200, radius: 50.0, slices: 500 });
    let started = Instant::now();
    let tree = read_mesh(&bytes, FormatId::Stl, &ReadLimits::STANDARD, &NoSideFiles).expect("the sphere reads");
    let took = started.elapsed();
    assert!(
        !qymcad_math::work::measures_time() || took <= BUDGET,
        "the sphere took {took:?} to read, the budget is {BUDGET:?}"
    );
    let pieces: Vec<_> = tree
        .nodes()
        .iter()
        .filter_map(|n| match &n.content {
            NodeContent::Piece(p) => Some(p),
            NodeContent::Group | NodeContent::Repeat { .. } => None,
        })
        .collect();
    let triangles: usize = pieces.iter().map(|p| p.mesh.triangles().len()).sum();
    assert_eq!(triangles, 2 * 200 * 500 - 2 * 500, "not every triangle of the sphere came in");
    let volume: f64 = pieces.iter().map(|p| p.mesh.volume()).sum::<f64>().abs();
    let sphere = 4.0 / 3.0 * std::f64::consts::PI * 125_000.0;
    assert!((volume - sphere).abs() < sphere * 1e-3, "the mesh of the sphere holds {volume} mm^3, not {sphere}");
}
