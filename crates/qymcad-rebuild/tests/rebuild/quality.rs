//! The mesh density of the program sets how finely bodies are laid: the same cylinder laid at the draft, the normal and
//! the fine density holds more triangles at each and stands nearer the volume of the exact cylinder, within 1 % at
//! the fine one, and its wall strays less from the round it is laid on; a thin rod, whose round the angle of the
//! density decides, turns by no more than that angle between two nodes of its rim.

use std::f64::consts::PI;

use qymcad_doc::{Combine, FeatureKind, PrimitiveFeature, PrimitiveShape, Value};
use qymcad_math::Placement;
use qymcad_settings::MeshDensity;

use crate::bench::Bench;

/// The density of the table and the triangles the cylinder was laid in at it.
#[derive(Debug)]
struct Laid {
    quality: MeshDensity,
    triangles: usize,
    /// How far its volume stands off the exact cylinder's, mm^3.
    off: f64,
    /// How far the middle of a triangle of its wall stands in from the round, at most, mm: the error of the surface.
    sag: f64,
}

/// How far the middle of a triangle of the wall of the cylinder of R10 about Z stands in from its round, at most: a
/// triangle of the wall has its corners on the round at two heights; one of a cap is laid from the nodes of its rim
/// alone, so its corners stand on the round too, but at one height, and it is passed over.
fn sag_of(mesh: &qymcad_mesh::Mesh) -> f64 {
    mesh.placed_triangles()
        .filter(|t| t.corners.iter().all(|c| (c.x.hypot(c.y) - 10.0).abs() < 1e-6))
        .filter(|t| t.corners.iter().any(|c| (c.z - t.corners[0].z).abs() > 1e-6))
        .map(|t| {
            let x = t.corners.iter().map(|c| c.x).sum::<f64>() / 3.0;
            let y = t.corners.iter().map(|c| c.y).sum::<f64>() / 3.0;
            10.0 - x.hypot(y)
        })
        .fold(0.0, f64::max)
}

/// The program's mesh density set to `density` and the rebuild it starts settled.
fn drawn_at(bench: &mut Bench, density: MeshDensity) {
    let general = qymcad_settings::GeneralSettings { mesh_density: density, ..bench.session.read().general().clone() };
    bench.session.settings_changed(general);
    bench.settle();
}

/// The largest turn about Z between two neighbouring nodes of the rim of a rod of radius `radius` about Z at z = 0.
fn largest_turn(mesh: &qymcad_mesh::Mesh, radius: f64) -> f64 {
    let mut turns: Vec<f64> = mesh
        .placed_triangles()
        .flat_map(|t| t.corners)
        .filter(|c| c.z.abs() < 1e-6 && (c.x.hypot(c.y) - radius).abs() < 1e-6)
        .map(|c| c.y.atan2(c.x))
        .collect();
    turns.sort_by(f64::total_cmp);
    turns.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let closing = turns.first().zip(turns.last()).map_or(0.0, |(first, last)| first + 2.0 * PI - last);
    turns.windows(2).map(|pair| pair[1] - pair[0]).fold(closing, f64::max)
}

/// A density and the largest turn its rim may make between two nodes, rad.
struct Turn {
    density: MeshDensity,
    most: f64,
}

/// A THIN ROD IS LAID AS ROUND AS THE ANGLE OF THE DENSITY: a cylinder of radius 2 and height 1000, whose deflection
/// (a share of its 1000 mm box) is larger than its radius, so the angle alone decides its round - laid at the draft,
/// the normal and the fine density (0.5, 0.3 and 0.15 rad) its rim turns by no more than half of it between two nodes,
/// as the kernel lays a round: measured 0.242, 0.150 and 0.075 rad. Reported behaviour: the edges of cylinders were
/// drawn faceted whatever precision was chosen.
#[test]
fn a_thin_rod_is_laid_as_round_as_the_angle_of_the_density() {
    let mut bench = Bench::new("rebuild-density-rod");
    let rod = bench.feature(FeatureKind::Primitive(PrimitiveFeature {
        shape: PrimitiveShape::Cylinder { radius: Value::literal(2.0), height: Value::literal(1000.0) },
        placement: Placement::IDENTITY,
        combine: Combine::NewBody,
    }));
    let mut faults = Vec::new();
    let rows = [
        Turn { density: MeshDensity::Draft, most: 0.25 },
        Turn { density: MeshDensity::Normal, most: 0.15 },
        Turn { density: MeshDensity::Fine, most: 0.075 },
    ];
    for Turn { density, most } in rows {
        drawn_at(&mut bench, density);
        let turn = largest_turn(bench.body(rod).built.mesh(), 2.0);
        if turn > most + 1e-6 || turn <= 0.0 {
            faults.push(format!("{density:?}: the rim turns {turn} rad between two nodes, {most} at most"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_finer_quality_lays_the_same_body_in_more_triangles() {
    let mut bench = Bench::new("rebuild-quality");
    let rod = bench.feature(FeatureKind::Primitive(PrimitiveFeature {
        shape: PrimitiveShape::Cylinder { radius: Value::literal(10.0), height: Value::literal(20.0) },
        placement: Placement::IDENTITY,
        combine: Combine::NewBody,
    }));
    let exact = PI * 100.0 * 20.0;
    let mut laid = Vec::new();
    let mut failures = Vec::new();
    for quality in [MeshDensity::Draft, MeshDensity::Normal, MeshDensity::Fine] {
        drawn_at(&mut bench, quality);
        let mesh = bench.body(rod).built.mesh();
        let off = (mesh.volume() - exact).abs();
        if quality == MeshDensity::Fine && off > 0.01 * exact {
            failures.push(format!("{quality:?}: {off} off the cylinder's {exact}, past 1 %"));
        }
        laid.push(Laid { quality, triangles: mesh.triangle_indices().count(), off, sag: sag_of(mesh) });
    }
    for pair in laid.windows(2) {
        if pair[1].off > pair[0].off + 1e-9 {
            failures.push(format!(
                "{:?} stands {} off the cylinder, {:?} {}",
                pair[1].quality, pair[1].off, pair[0].quality, pair[0].off
            ));
        }
        if pair[1].sag >= pair[0].sag {
            failures.push(format!(
                "{:?} strays {} from the round, {:?} {}",
                pair[1].quality, pair[1].sag, pair[0].quality, pair[0].sag
            ));
        }
        if pair[0].triangles >= pair[1].triangles {
            failures.push(format!(
                "{:?} lays {} triangles, {:?} no more: {}",
                pair[1].quality, pair[1].triangles, pair[0].quality, pair[0].triangles
            ));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
