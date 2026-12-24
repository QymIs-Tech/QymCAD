//! A ROUNDING WHOSE EDGES EACH TAKE THE RADIUS ALONE AND NOT TOGETHER, its faces not measured, leaves out the edges
//! that do not take together and lands the rest, the edges left out said in yellow: every edge of a plate 40 x 40 x 10
//! with a tube 20 across and 2 thick standing on it rounded R1.2 and R1.6 - the roundings of the two rims of the tube
//! cross across its wall - asked by name and as every edge: fewer than half the edges left out, the rest a sound body.
//! Where half or more would have to go - the two rims of the tube alone - it is refused, no edge offered. (A plate of 2
//! rounded on every edge is no case: its flat faces are measured, and the largest radius they share is said.)

use qymcad_kernel_port::{Combine, EdgeChoice, Intent, Junction, LandingNote, NameId, Work};
use qymcad_math::{Point3, Vec3};

use crate::contract::cross_shapes::fillet;
use crate::contract::fixture::{Ask, Kernel, Lands, Rod, block_at, rod_at};

/// The body rounded.
const BODY: u64 = 1;
/// The rounding.
const OUT: u64 = 2;

/// How the edges are asked.
#[derive(Clone, Copy, Debug)]
enum Asked {
    /// Every edge of the body.
    Every,
    /// Every edge of the body, by name.
    ByName,
}

/// What a row comes to.
#[derive(Clone, Copy, Debug)]
enum Comes {
    /// Lands with some edges left out, fewer than half.
    LeavesOut,
    /// Refused.
    Refused,
}

/// The body a row rounds.
#[derive(Clone, Copy, Debug)]
enum Body {
    /// The plate with the tube on it, every edge.
    Tubed,
    /// The same, the two rims of the tube only.
    Rims,
}

/// One row: the body, the radius, how the edges are asked, what it comes to.
#[derive(Clone, Copy, Debug)]
struct Row {
    body: Body,
    radius: f64,
    asked: Asked,
    comes: Comes,
}

/// The rows.
const ROWS: [Row; 5] = [
    Row { body: Body::Tubed, radius: 1.2, asked: Asked::ByName, comes: Comes::LeavesOut },
    Row { body: Body::Tubed, radius: 1.6, asked: Asked::ByName, comes: Comes::LeavesOut },
    Row { body: Body::Tubed, radius: 1.2, asked: Asked::Every, comes: Comes::LeavesOut },
    Row { body: Body::Tubed, radius: 1.6, asked: Asked::Every, comes: Comes::LeavesOut },
    Row { body: Body::Rims, radius: 1.2, asked: Asked::ByName, comes: Comes::Refused },
];

/// The plate 40 x 40 x 10 on the origin with a tube of R10 and R8 standing 5 on its middle, landed as [`BODY`].
fn tubed(k: &mut Kernel) {
    let plate = block_at(Vec3 { x: 40.0, y: 40.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody);
    k.apply(Ask::new_body(3, plate)).expect("the plate");
    let at = Point3 { x: 20.0, y: 20.0, z: 10.0 };
    let outer = rod_at(Rod { radius: 10.0, height: 5.0 }, at, Combine::Add);
    k.apply(Ask::on(Lands { body: 4, from: 3 }, outer, Intent::AddsVolume)).expect("the boss");
    let inner = rod_at(Rod { radius: 8.0, height: 5.0 }, at, Combine::Cut);
    k.apply(Ask::on(Lands { body: BODY, from: 4 }, inner, Intent::RemovesVolumeInside)).expect("the bore");
}

#[test]
fn a_rounding_the_kernel_builds_unsound_leaves_out_fewer_than_half_its_edges_and_lands_the_rest() {
    let mut faults = Vec::new();
    for row in ROWS {
        let mut k = Kernel::new();
        tubed(&mut k);
        let all: Vec<NameId> = match row.body {
            Body::Tubed => {
                k.edges(BODY).into_iter().filter(|e| e.junction != Junction::Seam).map(|e| e.edge.name).collect()
            }
            Body::Rims => vec![
                k.edge(BODY, Point3 { x: 10.0, y: 20.0, z: 15.0 }),
                k.edge(BODY, Point3 { x: 12.0, y: 20.0, z: 15.0 }),
            ],
        };
        let edges = match row.asked {
            Asked::Every => EdgeChoice::Every,
            Asked::ByName => EdgeChoice::Named { edges: all.clone() },
        };
        let work: Work = fillet(edges, row.radius);
        let got = k.apply(Ask::on(Lands { body: OUT, from: BODY }, work, Intent::ChangesFaces));
        match (row.comes, got) {
            (Comes::LeavesOut, Ok(landed)) => {
                let dropped: Vec<NameId> = landed
                    .notes
                    .iter()
                    .filter_map(|note| match note {
                        LandingNote::EdgesDropped { dropped, .. } => Some(dropped.clone()),
                        LandingNote::SteppedBack { .. }
                        | LandingNote::RanOut { .. }
                        | LandingNote::KeptAsItCame { .. }
                        | LandingNote::InnerRoundingSharp { .. }
                        | LandingNote::KeptOnSurface { .. }
                        | LandingNote::CutLeftOpen { .. }
                        | LandingNote::LeftOpen { .. } => None,
                    })
                    .flatten()
                    .collect();
                if dropped.is_empty() || 2 * dropped.len() >= all.len() {
                    faults.push(format!("{row:?}: {} of {} edges left out", dropped.len(), all.len()));
                }
                if dropped.iter().any(|edge| !all.contains(edge)) {
                    faults.push(format!("{row:?}: an edge left out that was not asked"));
                }
                let sound = k
                    .ask(&qymcad_kernel_port::Question::Validity { body: qymcad_kernel_port::BodyKey::from_bits(OUT) });
                if !matches!(sound, qymcad_kernel_port::Answer::Validity(qymcad_kernel_port::Validity::Sound)) {
                    faults.push(format!("{row:?}: the rest landed {sound:?}"));
                }
                // the rest is rounded: the body lost volume, the edges kept rounded
                if k.volume(OUT) >= k.volume(BODY) - 1e-6 {
                    faults.push(format!("{row:?}: the rest took nothing off"));
                }
            }
            (Comes::Refused, Err(refused))
                if matches!(refused.reason, qymcad_kernel_port::RefusalReason::FilletEdgesOneByOne { .. }) => {}
            (comes, got) => {
                faults.push(format!("{row:?}: {comes:?} wanted, came {:?}", got.map(|l| l.notes)));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
