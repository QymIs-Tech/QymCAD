//! A BLEND THE KERNEL DOES NOT BUILD NAMES THE EDGES IT STOPPED AT, each with its cause, and those edges only. Every
//! edge of a plate 20 x 20 x 2 rounded R2.1 kept on its surface, past its thickness: the top and the bottom edges
//! are cut by the face beyond, every stripe starts, and every edge is named at the corners of three. Refusals of no
//! start on the faces: every edge of a cylinder 5 x 10 rounded R12 (its edges in the top and the bottom), the top
//! front edge of a block of 10 bevelled 12 x 1, and bevelled 12 alike, which says its leg; bevelled 12 with the
//! bottom back edge bevelled 1 beside, only the top front edge is named. Roundings of neighbouring edges crossing
//! are named by the kernel too (its own test); on the plate they cross only at R1.05 to R1.3, where the kernel
//! builds them and the body is refused for its tolerance, and from R1.6 the body comes out not sound, no edge named.

use std::collections::HashSet;

use qymcad_kernel_port::{
    BlendEdgeFault, BlendStage, ChainReach, ChamferAsk, ChamferCorner, ChamferSize, EdgeChoice, FilletAsk,
    FilletCorner, FilletRadius, FilletSection, Intent, Junction, NameId, ReferenceFace, RefusalReason, Work,
};
use qymcad_math::{Length, Point3, Vec3, tol};

use crate::contract::fixture::{Ask, Kernel, Lands, block_at};

/// The body every blend is asked of.
const ASKED: u64 = 1;
/// The body a blend would land as.
const OUT: u64 = 2;

/// The body a case is asked of.
#[derive(Clone, Copy, Debug)]
enum Body {
    /// A plate 20 x 20 x 2 on the origin.
    Plate,
    /// A cylinder of radius 5 and height 10 on the origin.
    Cylinder,
    /// A block of 10 on the origin.
    Block,
}

/// The blend a case asks.
#[derive(Clone, Copy, Debug)]
enum Blend {
    /// Every edge rounded at this radius, the edges named those of `named`.
    EveryEdge { radius: f64, named: Named },
    /// The top front edge bevelled with one leg and the bottom back edge with another, the top front one named.
    FrontAndBack { front: f64, back: f64 },
    /// The top front edge bevelled with these legs.
    TopFront { first: f64, second: f64 },
    /// The top front edge bevelled with one leg.
    TopFrontEqual { leg: f64 },
}

/// Which edges of a blend of every edge the kernel names.
#[derive(Clone, Copy, Debug)]
enum Named {
    /// The edges lying in the top and the bottom of the body.
    Lying,
    /// Every edge.
    Every,
}

/// One refusal of the table: the body, the blend, and the cause every edge named is to carry.
#[derive(Clone, Copy, Debug)]
struct Case {
    body: Body,
    blend: Blend,
    why: BlendStage,
}

/// The refusals over the causes the kernel tells.
const CASES: [Case; 5] = [
    // the top and the bottom edges of the plate, wider than its sides, are cut by the face beyond their far edge on
    // their surface and every stripe starts: the corners of three fail, every edge named there
    Case { body: Body::Plate, blend: Blend::EveryEdge { radius: 2.1, named: Named::Every }, why: BlendStage::Corner },
    Case {
        body: Body::Cylinder,
        blend: Blend::EveryEdge { radius: 12.0, named: Named::Lying },
        why: BlendStage::NoStart,
    },
    Case { body: Body::Block, blend: Blend::TopFront { first: 12.0, second: 1.0 }, why: BlendStage::NoStart },
    Case { body: Body::Block, blend: Blend::TopFrontEqual { leg: 12.0 }, why: BlendStage::NoStart },
    // the edge far from it bevelled within its faces is asked and not named: those edges only
    Case { body: Body::Block, blend: Blend::FrontAndBack { front: 12.0, back: 1.0 }, why: BlendStage::NoStart },
];

/// The body of `body` landed as [`ASKED`].
fn land(k: &mut Kernel, body: Body) {
    match body {
        Body::Plate => {
            let plate =
                block_at(Vec3 { x: 20.0, y: 20.0, z: 2.0 }, Point3::ORIGIN, qymcad_kernel_port::Combine::NewBody);
            k.apply(Ask::new_body(ASKED, plate)).expect("the plate");
        }
        Body::Cylinder => k.cylinder(ASKED),
        Body::Block => k.block(ASKED, 10.0, Point3::ORIGIN),
    }
}

/// A blend asked: the work, and the edges the kernel is to name of it.
struct Asked {
    work: Work,
    named: Vec<NameId>,
}

/// The edges of the body landed that lie in its top or its bottom: no seam, their middle at its least or its most z.
fn lying(k: &Kernel) -> Vec<NameId> {
    let edges: Vec<_> = k.edges(ASKED).into_iter().filter(|e| e.junction != Junction::Seam).collect();
    let top = edges.iter().map(|e| e.edge.middle.z).fold(f64::NEG_INFINITY, f64::max);
    edges
        .into_iter()
        .filter(|e| e.edge.middle.z.abs() < tol::SAME_POINT.mm || (e.edge.middle.z - top).abs() < tol::SAME_POINT.mm)
        .map(|e| e.edge.name)
        .collect()
}

/// The work of `blend` on the body landed, and the edges it asks.
fn work_of(k: &Kernel, blend: Blend) -> Asked {
    let top_front = || k.edge(ASKED, Point3 { x: 5.0, y: 0.0, z: 10.0 });
    let chamfer = |edge: NameId, size: ChamferSize, sets: Vec<qymcad_kernel_port::EdgeChamfer>| {
        Work::Chamfer(ChamferAsk {
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: EdgeChoice::Named { edges: vec![edge] },
            size,
            sets,
            turned: Vec::new(),
            chain: ChainReach::Tangent,
            corner: ChamferCorner::Flat,
            partial: qymcad_kernel_port::FilletPartial::Whole,
            spans: Vec::new(),
        })
    };
    match blend {
        Blend::EveryEdge { radius, named } => {
            let work = Work::Fillet(FilletAsk {
                spans: Vec::new(),
                partial: qymcad_kernel_port::FilletPartial::Whole,
                // kept on their surface: kept on its edge a rounding wider than its face rolls on its far edge
                overflow: qymcad_kernel_port::BlendOverflow::KeepSurface,
                edges: EdgeChoice::Every,
                radius: FilletRadius::Constant { radius: Length::mm(radius) },
                chain: ChainReach::Tangent,
                corner: FilletCorner::Ball,
                section: FilletSection::Circular,
                turned: Vec::new(),
            });
            let named = match named {
                Named::Lying => lying(k),
                Named::Every => {
                    k.edges(ASKED).into_iter().filter(|e| e.junction != Junction::Seam).map(|e| e.edge.name).collect()
                }
            };
            Asked { work, named }
        }
        Blend::TopFront { first, second } => {
            let edge = top_front();
            let size = ChamferSize::TwoLegs {
                first: Length::mm(first),
                second: Length::mm(second),
                from: ReferenceFace::FirstSide,
            };
            Asked { work: chamfer(edge, size, Vec::new()), named: vec![edge] }
        }
        Blend::FrontAndBack { front, back } => {
            let edge = top_front();
            let far = k.edge(ASKED, Point3 { x: 5.0, y: 10.0, z: 0.0 });
            let sets = vec![qymcad_kernel_port::EdgeChamfer {
                edges: vec![far],
                size: ChamferSize::Equal { leg: Length::mm(back) },
            }];
            Asked { work: chamfer(edge, ChamferSize::Equal { leg: Length::mm(front) }, sets), named: vec![edge] }
        }
        Blend::TopFrontEqual { leg } => {
            let edge = top_front();
            Asked { work: chamfer(edge, ChamferSize::Equal { leg: Length::mm(leg) }, Vec::new()), named: vec![edge] }
        }
    }
}

#[test]
fn a_blend_the_kernel_does_not_build_names_the_edges_it_stopped_at_with_their_cause() {
    let mut faults = Vec::new();
    for case in CASES {
        let mut k = Kernel::new();
        land(&mut k, case.body);
        let Asked { work, named: wanted } = work_of(&k, case.blend);
        let refused = match k.apply(Ask::on(Lands { body: OUT, from: ASKED }, work, Intent::ChangesFaces)) {
            Err(refused) => refused,
            Ok(made) => {
                faults.push(format!("{case:?}: built {made:?}"));
                continue;
            }
        };
        let named: Vec<BlendEdgeFault> = if let RefusalReason::BlendNotBuilt { faults: named, .. }
        | RefusalReason::ChamferTooBig { faults: named, .. } = refused.reason
        {
            named
        } else {
            faults.push(format!("{case:?}: refused {:?}, not a blend not built", refused.reason));
            continue;
        };
        let got: HashSet<NameId> = named.iter().map(|f| f.edge).collect();
        let wanted: HashSet<NameId> = wanted.into_iter().collect();
        if got != wanted {
            faults.push(format!("{case:?}: named {} edges, not the {} wanted", got.len(), wanted.len()));
        }
        for one in &named {
            if one.why != case.why {
                faults.push(format!("{case:?}: {:?} named {:?}, not {:?}", one.edge, one.why, case.why));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A ROUNDING THE KERNEL BUILDS AND THE BODY REFUSES STILL NAMES ITS EDGES: every edge of the plate 20 x 20 x 2 rounded
/// R1.1, where the roundings of neighbouring edges cross and the body is left past the ceiling of its tolerance, and
/// R1.6, where it comes out not sound - refused, it names edges of the plate by the faces of their roundings at fault,
/// or the edges past what their faces hold with the largest each takes (half the thickness, 1); landed, it names the
/// edges it left out. Red: the body refused for its tolerance or not sound named no edge.
#[test]
fn a_rounding_built_and_refused_for_its_body_names_the_edges_whose_faces_are_at_fault() {
    let mut faults = Vec::new();
    for radius in [1.1, 1.6] {
        let mut k = Kernel::new();
        land(&mut k, Body::Plate);
        let Asked { work, .. } = work_of(&k, Blend::EveryEdge { radius, named: Named::Lying });
        let on_plate: HashSet<NameId> = k.edges(ASKED).into_iter().map(|e| e.edge.name).collect();
        let named: Vec<NameId> = match k.apply(Ask::on(Lands { body: OUT, from: ASKED }, work, Intent::ChangesFaces)) {
            Err(refused) => {
                if let RefusalReason::BlendNotBuilt { faults: named, .. } = &refused.reason {
                    named.iter().map(|f| f.edge).collect()
                } else if let RefusalReason::FilletRadiusTooBig { issues, .. } = &refused.reason {
                    // the edges measured past what their faces hold, each with the largest it takes: half the
                    // thickness
                    let off_half = issues.iter().any(|issue| match issue.takes {
                        qymcad_kernel_port::EdgeTakes::UpTo { radius } => (radius.mm - 1.0).abs() > 1e-6,
                        qymcad_kernel_port::EdgeTakes::Nothing { .. } => true,
                    });
                    if off_half {
                        faults.push(format!("R{radius}: an edge not said to take half the thickness: {issues:?}"));
                    }
                    issues.iter().map(|issue| issue.edge).collect()
                } else {
                    faults.push(format!("R{radius}: refused {:?}, naming no edge", refused.reason));
                    continue;
                }
            }
            Ok(landed) => landed
                .notes
                .iter()
                .find_map(|note| {
                    if let qymcad_kernel_port::LandingNote::EdgesDropped { dropped, .. } = note {
                        Some(dropped.clone())
                    } else {
                        None
                    }
                })
                .unwrap_or_default(),
        };
        if named.is_empty() {
            faults.push(format!("R{radius}: no edge named"));
        }
        if let Some(stray) = named.iter().find(|edge| !on_plate.contains(edge)) {
            faults.push(format!("R{radius}: named {stray:?}, not an edge of the plate"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
