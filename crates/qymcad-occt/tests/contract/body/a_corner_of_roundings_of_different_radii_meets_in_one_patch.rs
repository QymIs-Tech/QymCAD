//! A CORNER OF ROUNDINGS OF DIFFERENT RADII MEETS IN ONE PATCH: the three edges meeting at a corner of a block of 10
//! rounded at radii of their own - 1 along x, 2 along y, 3 along z - land sound, taking off what the kernel's stand of
//! the same corner takes (to 971.0718 mm^3 left); with the corner set back d, each rounding stops d from the vertex
//! along its edge, so the corners of the patch stand where one coordinate is d along an edge and the others its radius
//! from each of its faces - and a setback of 2, nearer than the largest radius (3), is refused as a setback. The edge
//! along x takes its radius as the fillet's default, in no set. Two radii on one chain of tangent edges - a line and the
//! arc of a rounding beside it - are refused in words, reaching along the chain or not; one radius on both builds.

use qymcad_kernel_port::{
    Answer, BodyKey, ChainReach, EdgeChoice, EdgeRadius, FilletAsk, FilletCorner, FilletRadius, FilletSection, Intent,
    NameId, Question, RefusalReason, Validity, Work,
};
use qymcad_math::{Length, Point3};

use crate::contract::fixture::{Ask, Kernel, Lands};

/// The block.
const BLOCK: u64 = 1;
/// The block rounded on one edge, for the chain.
const ROUND_EDGED: u64 = 2;
/// The rounding.
const OUT: u64 = 3;
/// The side of the block.
const SIDE: f64 = 10.0;
/// What the block keeps with its corner rounded 1, 2 and 3, mm^3: the kernel's stand of the same corner.
const KEPT: f64 = 971.0718;
/// How far the volume may stand from the stand's, mm^3: the stand gave it to four places.
const KEPT_WITHIN: f64 = 1e-3;
/// How far a corner of the patch may stand from where it is worked out, mm.
const AT_WITHIN: f64 = 1e-5;

/// An edge at the corner of the block at the origin and its radius: the axis it runs along and the middle of it.
struct CornerEdge {
    /// The middle of the edge.
    middle: Point3,
    /// Its radius.
    radius: f64,
}

/// The three edges at the corner: along x R1, along y R2, along z R3.
fn corner_edges() -> [CornerEdge; 3] {
    let half = SIDE / 2.0;
    [
        CornerEdge { middle: Point3 { x: half, y: 0.0, z: 0.0 }, radius: 1.0 },
        CornerEdge { middle: Point3 { x: 0.0, y: half, z: 0.0 }, radius: 2.0 },
        CornerEdge { middle: Point3 { x: 0.0, y: 0.0, z: half }, radius: 3.0 },
    ]
}

/// The fillet of the three edges of the corner at their own radii, set back `corner`.
fn rounded(k: &mut Kernel, corner: FilletCorner) -> Result<(), String> {
    let edges: Vec<NameId> = corner_edges().iter().map(|e| k.edge(BLOCK, e.middle)).collect();
    // the edge along x in no set: it takes the default, its radius
    let mut sets = Vec::new();
    for (at, e) in edges.iter().zip(corner_edges()).skip(1) {
        sets.push(EdgeRadius { edges: vec![*at], radius: Length::mm(e.radius) });
    }
    let default = Length::mm(corner_edges()[0].radius);
    let work = Work::Fillet(FilletAsk {
        spans: Vec::new(),
        partial: qymcad_kernel_port::FilletPartial::Whole,
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges },
        radius: FilletRadius::PerEdge { default, sets },
        chain: ChainReach::Tangent,
        corner,
        section: FilletSection::Circular,
        turned: Vec::new(),
    });
    k.apply(Ask::on(Lands { body: OUT, from: BLOCK }, work, Intent::ChangesFaces))
        .map(|_| ())
        .map_err(|refused| format!("{:?}", refused.reason))
}

/// The corners of the patch of the corner set back `d`: on each edge, d along it and its radius from each of its two
/// faces.
fn patch_corners(d: f64) -> Vec<Point3> {
    let [x, y, z] = corner_edges().map(|e| e.radius);
    vec![
        Point3 { x: d, y: x, z: 0.0 },
        Point3 { x: d, y: 0.0, z: x },
        Point3 { x: y, y: d, z: 0.0 },
        Point3 { x: 0.0, y: d, z: y },
        Point3 { x: z, y: 0.0, z: d },
        Point3 { x: 0.0, y: z, z: d },
    ]
}

#[test]
fn a_corner_of_roundings_of_different_radii_meets_in_one_patch_set_back_or_not() {
    let mut faults = Vec::new();
    let mut k = Kernel::new();
    k.block(BLOCK, SIDE, Point3::ORIGIN);
    match rounded(&mut k, FilletCorner::Ball) {
        Ok(()) if (k.volume(OUT) - KEPT).abs() <= KEPT_WITHIN => {}
        Ok(()) => faults.push(format!("met at the corner: {} mm^3 left, not {KEPT}", k.volume(OUT))),
        Err(said) => faults.push(format!("met at the corner: refused {said}")),
    }
    for d in [3.0, 4.0, 5.0] {
        if let Err(said) = rounded(&mut k, FilletCorner::Setback { distance: Length::mm(d) }) {
            faults.push(format!("set back {d}: refused {said}"));
            continue;
        }
        if !matches!(k.ask(&Question::Validity { body: BodyKey::from_bits(OUT) }), Answer::Validity(Validity::Sound)) {
            faults.push(format!("set back {d}: the body is not sound"));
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
    match rounded(&mut k, FilletCorner::Setback { distance: Length::mm(2.0) }) {
        Err(said) if said.starts_with("CornerSetbackNotBuilt") => {}
        other => faults.push(format!("set back 2, under the largest radius: {other:?}")),
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The radii the chain of a line and the arc beside it is asked at, and how far the fillet reaches along tangent edges.
#[derive(Clone, Copy, Debug)]
struct ChainCase {
    /// The radius of the line.
    line: f64,
    /// The radius of the arc.
    arc: f64,
    /// How far the fillet reaches.
    chain: ChainReach,
}

/// TWO RADII ON ONE CHAIN: a block of 10 with its upright edge at (10, 0) rounded R3, then the top front line and the
/// arc of the rounding beside it - edges going on tangent from one another - given R1 and R2 is refused in words,
/// reaching along the chain or not; given R1 both, it builds.
#[test]
fn two_radii_on_one_chain_of_tangent_edges_are_refused_in_words() {
    let cases = [
        ChainCase { line: 1.0, arc: 2.0, chain: ChainReach::Asked },
        ChainCase { line: 1.0, arc: 2.0, chain: ChainReach::Tangent },
        ChainCase { line: 1.0, arc: 1.0, chain: ChainReach::Asked },
    ];
    let mut off = Vec::new();
    for case in cases {
        let mut k = Kernel::new();
        k.block(BLOCK, SIDE, Point3::ORIGIN);
        let upright = k.edge(BLOCK, Point3 { x: SIDE, y: 0.0, z: SIDE / 2.0 });
        let work = Work::Fillet(FilletAsk {
            spans: Vec::new(),
            partial: qymcad_kernel_port::FilletPartial::Whole,
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: EdgeChoice::Named { edges: vec![upright] },
            radius: FilletRadius::Constant { radius: Length::mm(3.0) },
            chain: ChainReach::Asked,
            corner: FilletCorner::Ball,
            section: FilletSection::Circular,
            turned: Vec::new(),
        });
        k.apply(Ask::on(Lands { body: ROUND_EDGED, from: BLOCK }, work, Intent::ChangesFaces))
            .expect("the upright rounded");
        let line = k.edge(ROUND_EDGED, Point3 { x: 3.5, y: 0.0, z: SIDE });
        let half = std::f64::consts::FRAC_1_SQRT_2;
        let arc = k.edge(ROUND_EDGED, Point3 { x: SIDE - 3.0 + 3.0 * half, y: 3.0 - 3.0 * half, z: SIDE });
        let work = Work::Fillet(FilletAsk {
            spans: Vec::new(),
            partial: qymcad_kernel_port::FilletPartial::Whole,
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: EdgeChoice::Named { edges: vec![line, arc] },
            radius: FilletRadius::PerEdge {
                default: Length::mm(case.line),
                sets: vec![
                    EdgeRadius { edges: vec![line], radius: Length::mm(case.line) },
                    EdgeRadius { edges: vec![arc], radius: Length::mm(case.arc) },
                ],
            },
            chain: case.chain,
            corner: FilletCorner::Ball,
            section: FilletSection::Circular,
            turned: Vec::new(),
        });
        let got = k.apply(Ask::on(Lands { body: OUT, from: ROUND_EDGED }, work, Intent::ChangesFaces));
        let refused = got.as_ref().is_err_and(|r| matches!(r.reason, RefusalReason::FilletRadiiAlongOneChain));
        let apart = (case.line - case.arc).abs() > 0.0;
        if refused != apart {
            off.push(format!("{case:?}: {:?}", got.map(|_| ()).map_err(|r| r.reason)));
        }
    }
    assert!(off.is_empty(), "{off:#?}");
}
