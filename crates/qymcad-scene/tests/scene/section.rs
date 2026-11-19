//! A section hides the half past its plane, a flip shows the other half, a shift moves the cut, and turning it off
//! gives the whole model back; the cut is closed by a cap made from the mesh, nudged a hair into the side cut away, in
//! every height band of a threaded shaft too; nothing of it reaches the document.

use qymcad_curve2::thread::{Hand, ThreadSide, ThreadStandard};
use qymcad_doc::{
    ByStandard, Combine, FeatureKind, HelixRun, PrimitiveFeature, PrimitiveShape, Target, ThreadFeature, ThreadPitch,
    ThreadSize, TopoRef, Value,
};
use qymcad_math::{Placement, Plane, Point3, Unit3, Vec3};
use qymcad_scene::{
    BlockAsk, BlockCache, BufferLimits, Fill, HiddenBecause, PieceOf, Scene, SceneCache, SectionPlane, Shown,
    gpu_blocks, section_caps,
};
use qymcad_settings::FaceShading;

use crate::kit::{Bench, ViewAsk};

/// The block of the checks: 20 x 20 x 10 mm, from -10 to 10 along X and Y, from 0 to 10 along Z.
const BLOCK: Vec3 = Vec3 { x: 20.0, y: 20.0, z: 10.0 };

/// How far a kept corner may stand past the plane: the cut runs exactly along it, so only rounding.
const ON_PLANE: f64 = 1e-6;

/// How far into the side cut away a cap is nudged at most: a thousandth of the 20 mm size of the caps is 0.02 mm.
const NUDGE_MOST: f64 = 0.05;

/// A section plane through `origin` cutting away the side `normal` points to.
fn cut(origin: Point3, normal: Unit3) -> SectionPlane {
    SectionPlane { plane: Plane { origin, normal } }
}

/// A point on the X axis.
fn on_x(x: f64) -> Point3 {
    Point3 { x, y: 0.0, z: 0.0 }
}

/// The corners of every triangle the scene draws, the caps aside.
fn kept_corners(scene: &Scene) -> Vec<Point3> {
    scene.items().iter().flat_map(|i| i.triangles().iter().flat_map(|t| t.corners.corners)).collect()
}

/// The area of the caps of `scene` cut by `plane`, mm^2.
fn cap_area(scene: &Scene, plane: &SectionPlane) -> f64 {
    section_caps(scene, plane).iter().flat_map(|c| c.triangles.iter().map(|t| t.area())).sum()
}

/// One section of the block and what it must leave.
struct Row {
    name: &'static str,
    section: SectionPlane,
    /// Where every kept corner's X stands.
    kept: Side,
    /// The area of the caps, mm^2.
    cap: f64,
}

/// Where the kept corners stand along X.
#[derive(Clone, Copy, Debug)]
enum Side {
    /// At or below `x`, and some exactly at it.
    AtMost { x: f64 },
    /// At or above `x`, and some exactly at it.
    AtLeast { x: f64 },
}

#[test]
fn a_section_hides_half_flips_shifts_and_gives_the_model_back() {
    let mut bench = Bench::new("section-half");
    let block = bench.block(BLOCK);
    let mut cache = SceneCache::default();
    let whole = bench.scene(&ViewAsk::default(), &mut cache);
    let whole_triangles: usize = whole.items().iter().map(|i| i.triangles().len()).sum();
    let rev = bench.session.read().state().rev;
    let rows = [
        Row {
            name: "through the middle, +X",
            section: cut(on_x(0.0), Unit3::X),
            kept: Side::AtMost { x: 0.0 },
            cap: 200.0,
        },
        Row {
            name: "flipped, -X",
            section: cut(on_x(0.0), Unit3::X.reversed()),
            kept: Side::AtLeast { x: 0.0 },
            cap: 200.0,
        },
        Row {
            name: "flipped and shifted to X = -5",
            section: cut(on_x(-5.0), Unit3::X.reversed()),
            kept: Side::AtLeast { x: -5.0 },
            cap: 200.0,
        },
    ];
    let mut failures = Vec::new();
    for row in &rows {
        let ask = ViewAsk { section: Some(row.section), ..ViewAsk::default() };
        let scene = bench.scene(&ask, &mut cache);
        let corners = kept_corners(&scene);
        let bound = match row.kept {
            Side::AtMost { x } | Side::AtLeast { x } => x,
        };
        let past = corners.iter().any(|p| match row.kept {
            Side::AtMost { x } => p.x > x + ON_PLANE,
            Side::AtLeast { x } => p.x < x - ON_PLANE,
        });
        let at = corners.iter().any(|p| (p.x - bound).abs() < ON_PLANE);
        if corners.is_empty() || past || !at {
            failures.push(format!(
                "{}: {} corners kept, one past the plane: {past}, one on it: {at}",
                row.name,
                corners.len()
            ));
        }
        let area = cap_area(&scene, &row.section);
        if (area - row.cap).abs() > row.cap * 1e-6 {
            failures.push(format!("{}: the cap covers {area} mm^2, the cut is {} mm^2", row.name, row.cap));
        }
        for cap in section_caps(&scene, &row.section) {
            let off = cap.triangles.iter().flat_map(|t| t.corners).map(|p| row.section.depth(p));
            if off.clone().any(|d| !(0.0..=NUDGE_MOST).contains(&d)) {
                let depths: Vec<f64> = off.collect();
                failures.push(format!("{}: a cap corner stands {depths:?} mm past the plane", row.name));
            }
            if cap.open_chains != 0 || cap.refused != 0 {
                failures.push(format!("{}: {} open walks, {} regions refused", row.name, cap.open_chains, cap.refused));
            }
        }
        if bench.session.read().state().rev != rev || scene.key().doc != rev {
            failures.push(format!("{}: looking inside moved the document's revision", row.name));
        }
    }
    let back = bench.scene(&ViewAsk::default(), &mut cache);
    let back_triangles: usize = back.items().iter().map(|i| i.triangles().len()).sum();
    if back_triangles != whole_triangles || back.section().is_some() {
        failures.push(format!("off: {back_triangles} triangles drawn against {whole_triangles} before the section"));
    }
    if back.item(Bench::item(block)).is_none() {
        failures.push("off: the block is not in the scene".to_owned());
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A plane that crosses no body.
struct Miss {
    name: &'static str,
    plane: SectionPlane,
}

/// The cap is cut from the mesh of the scene, so it stands with no exact body asked of the kernel.
#[test]
fn the_cap_is_cut_from_the_mesh_where_the_plane_crosses_a_body_and_nowhere_else() {
    let mut bench = Bench::new("section-caps");
    let block = bench.block(BLOCK);
    let mut cache = SceneCache::default();
    let mut failures = Vec::new();
    let across = cut(Point3 { x: 0.0, y: 0.0, z: 5.0 }, Unit3::Z);
    let scene = bench.scene(&ViewAsk { section: Some(across), ..ViewAsk::default() }, &mut cache);
    let area = cap_area(&scene, &across);
    if (area - 400.0).abs() > 400.0 * 1e-6 {
        failures.push(format!("across at Z = 5: the cap covers {area} mm^2, not 400"));
    }
    let blocks = gpu_blocks(
        &scene,
        BlockAsk { limits: BufferLimits { max_buffer_bytes: 1 << 28 }, shading: FaceShading::Smooth },
        &mut BlockCache::default(),
    );
    if !blocks.pieces.iter().any(|p| p.of == PieceOf::Caps) || blocks.looks.last().map(|l| l.fill) != Some(Fill::Flat) {
        failures.push("across at Z = 5: the card is given no piece of caps in a flat row of its own".to_owned());
    }
    let misses = [
        Miss { name: "above the block", plane: cut(Point3 { x: 0.0, y: 0.0, z: 100.0 }, Unit3::Z) },
        Miss { name: "beside the block", plane: cut(Point3 { x: 50.0, y: 0.0, z: 0.0 }, Unit3::X) },
    ];
    for Miss { name, plane } in misses {
        let scene = bench.scene(&ViewAsk { section: Some(plane), ..ViewAsk::default() }, &mut cache);
        if !section_caps(&scene, &plane).is_empty() {
            failures.push(format!("{name}: a cap where the plane crosses nothing"));
        }
        if scene.item(Bench::item(block)).is_none() {
            failures.push(format!("{name}: the block left the scene though nothing of it is cut away"));
        }
    }
    let all_away = cut(on_x(-50.0), Unit3::X);
    let ask = ViewAsk { section: Some(all_away), ..ViewAsk::default() };
    let scene = bench.scene(&ask, &mut cache);
    if scene.item(Bench::item(block)).is_some() {
        failures.push("cut all away: the block is still in the scene".to_owned());
    }
    if bench.shown(&ask, Bench::item(block)) != Shown::No(HiddenBecause::CutAway) {
        failures.push(format!("cut all away: the rule says {:?}", bench.shown(&ask, Bench::item(block))));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Reported behaviour: the section of a threaded part was filled in the smooth part and empty in the thread.
#[test]
fn the_cap_covers_the_threaded_zone_too() {
    let mut bench = Bench::new("section-thread");
    let lit = Value::literal;
    let shaft = bench.feature(FeatureKind::Primitive(PrimitiveFeature {
        shape: PrimitiveShape::Cylinder { radius: lit(10.0), height: lit(60.0) },
        placement: Placement::IDENTITY,
        combine: Combine::Add(Target::PartBody),
    }));
    let rim = bench.edges_at(shaft, 60.0).first().copied().expect("the top rim of the shaft");
    let _thread = bench.feature(FeatureKind::Thread(ThreadFeature {
        source: qymcad_doc::BodyRef::from(qymcad_rebuild::BodyKey::own(shaft)),
        rim: TopoRef::picks(vec![bench.pick(shaft, rim)]),
        size: ThreadSize {
            standard: ThreadStandard::MetricIso,
            nominal: lit(20.0),
            pitch: ThreadPitch::Given(lit(2.5)),
            fit: lit(0.2),
            crest_radius: ByStandard::Standard,
            root_radius: ByStandard::Standard,
            profile_angle: lit(60.0),
            depth: ByStandard::Standard,
            starts: lit(1.0),
            hand: Hand::Right,
            side: ThreadSide::External,
        },
        run: HelixRun { length: lit(30.0), lead_in: lit(0.0), lead_out: lit(0.0) },
    }));
    let along = cut(Point3::ORIGIN, Unit3::Y);
    let scene = bench.scene(&ViewAsk { section: Some(along), ..ViewAsk::default() }, &mut SceneCache::default());
    let caps = section_caps(&scene, &along);
    let mut failures = Vec::new();
    for cap in &caps {
        if cap.open_chains != 0 || cap.refused != 0 {
            failures.push(format!("{:?}: {} open walks, {} regions refused", cap.item, cap.open_chains, cap.refused));
        }
    }
    let triangles: Vec<_> = caps.iter().flat_map(|c| c.triangles.iter()).collect();
    let pitch = 2.5;
    for band in 0..24_u32 {
        let low = f64::from(band) * pitch;
        let high = low + pitch;
        let met = triangles.iter().any(|t| {
            let lo = t.corners.iter().map(|p| p.z).fold(f64::INFINITY, f64::min);
            let hi = t.corners.iter().map(|p| p.z).fold(f64::NEG_INFINITY, f64::max);
            hi >= low && lo <= high
        });
        if !met {
            failures.push(format!("no cap between Z = {low} and Z = {high}"));
        }
    }
    let area: f64 = triangles.iter().map(|t| t.area()).sum();
    if !(1110.0..=1200.0).contains(&area) {
        failures.push(format!("the cap covers {area} mm^2, the cut is 1110 to 1200 mm^2"));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
