//! A CORNER SET BACK STOPS EACH ROUNDING AT ITS DISTANCE: the three edges meeting at a corner of a block of 20 rounded
//! R3 with the corner set back d meet in no ball; each rounding stops d from the vertex along its edge, so the corners
//! of the patch between them stand where one coordinate is nought and the other two are 3 and d, every way round -
//! and the body is sound. A setback nearer the vertex than the ball reaches (2, under the radius) and one past the
//! edges of 20 (25) are refused as setbacks: met there, the roundings build.

use qymcad_kernel_port::{
    Answer, BodyKey, ChainReach, Combine, EdgeChoice, FilletAsk, FilletCorner, FilletRadius, Intent, Question,
    SurfaceKind, Validity, Work,
};
use qymcad_math::{Length, Point3, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands, block_at};

/// The block.
const BLOCK: u64 = 1;
/// The rounding.
const OUT: u64 = 2;

/// The radius of the roundings, mm.
const R: f64 = 3.0;

/// The middles of the three edges meeting at the corner of the block at the origin.
const AT_THE_CORNER: [Point3; 3] =
    [Point3 { x: 10.0, y: 0.0, z: 0.0 }, Point3 { x: 0.0, y: 10.0, z: 0.0 }, Point3 { x: 0.0, y: 0.0, z: 10.0 }];

/// How far a corner of the patch may stand from where it is worked out, mm.
const AT_WITHIN: f64 = 1e-5;

/// The block with its corner rounded R3, set back `setback`.
fn rounded(k: &mut Kernel, setback: f64) -> Result<(), String> {
    let block = block_at(Vec3 { x: 20.0, y: 20.0, z: 20.0 }, Point3::ORIGIN, Combine::NewBody);
    k.apply(Ask::new_body(BLOCK, block)).expect("the block");
    let edges = EdgeChoice::Named { edges: AT_THE_CORNER.iter().map(|at| k.edge(BLOCK, *at)).collect() };
    let work = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges,
        radius: FilletRadius::Constant { radius: Length::mm(R) },
        chain: ChainReach::Tangent,
        corner: FilletCorner::Setback { distance: Length::mm(setback) },
        section: qymcad_kernel_port::FilletSection::Circular,
        turned: Vec::new(),
    });
    k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::ChangesFaces))
        .map(|_| ())
        .map_err(|refused| format!("{:?}", refused.reason))
}

/// The corners of the patch of a corner set back `d`: one coordinate nought, the other two R and d.
fn patch_corners(d: f64) -> Vec<Point3> {
    vec![
        Point3 { x: 0.0, y: R, z: d },
        Point3 { x: R, y: 0.0, z: d },
        Point3 { x: 0.0, y: d, z: R },
        Point3 { x: d, y: 0.0, z: R },
        Point3 { x: R, y: d, z: 0.0 },
        Point3 { x: d, y: R, z: 0.0 },
    ]
}

#[test]
fn a_corner_set_back_stops_each_rounding_its_distance_from_the_vertex() {
    let mut faults = Vec::new();
    for d in [3.0, 5.0, 10.0] {
        let mut k = Kernel::new();
        if let Err(said) = rounded(&mut k, d) {
            faults.push(format!("set back {d}: refused {said}"));
            continue;
        }
        if !matches!(k.ask(&Question::Validity { body: BodyKey::from_bits(OUT) }), Answer::Validity(Validity::Sound)) {
            faults.push(format!("set back {d}: the body is not sound"));
        }
        if k.faces(OUT).iter().any(|f| f.kind == SurfaceKind::Sphere) {
            faults.push(format!("set back {d}: the corner is still a ball"));
        }
        let ends: Vec<Point3> = k
            .edges(OUT)
            .iter()
            .flat_map(|e| [e.polyline.first().copied(), e.polyline.last().copied()])
            .flatten()
            .collect();
        for want in patch_corners(d) {
            if !ends.iter().any(|at| at.distance(want) <= AT_WITHIN) {
                faults.push(format!("set back {d}: no corner of the patch at {want:?}"));
            }
        }
    }
    for d in [2.0, 25.0] {
        let mut k = Kernel::new();
        match rounded(&mut k, d) {
            Err(said) if said.starts_with("CornerSetbackNotBuilt") => {}
            other => faults.push(format!("set back {d}, under the radius or past the edges: {other:?}")),
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
