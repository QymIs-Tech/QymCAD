//! THE LEGS OF A BEVEL OF TWO LEGS FOLLOW THE AXES: the first leg lies on the face of an edge nearest the Z axis, then
//! the Y axis, then the X axis - the four edges of the top of a block bevelled 1 x 3 from their first side lay the leg
//! of 1 on the top and the leg of 3 down each side, every face of the bevel standing its middle 1.5 below the top.
//! Reported behaviour: by the walk of the body the four edges took their legs in no order, the diagonal ones alike and
//! the neighbours swapped.

use qymcad_kernel_port::{ChainReach, ChamferAsk, ChamferSize, EdgeChoice, Intent, ReferenceFace, Work};
use qymcad_math::{Length, Point3};

use crate::contract::fixture::{Ask, Kernel, Lands};

/// The block, a cube of 10 from the origin.
const BLOCK: u64 = 1;
/// The block bevelled.
const BEVELLED: u64 = 2;

/// The middles of the four top edges of the block.
const TOP: [Point3; 4] = [
    Point3 { x: 5.0, y: 0.0, z: 10.0 },
    Point3 { x: 10.0, y: 5.0, z: 10.0 },
    Point3 { x: 5.0, y: 10.0, z: 10.0 },
    Point3 { x: 0.0, y: 5.0, z: 10.0 },
];

/// The faces of `body` that lean, neither upright nor level: the bevels of the edges that border a level face.
fn leaning(k: &Kernel, body: u64) -> Vec<qymcad_kernel_port::FaceInfo> {
    k.faces(body)
        .into_iter()
        .filter(|face| {
            let n = face.normal.get();
            n.z.abs() > 1e-6 && n.z.abs() < 1.0 - 1e-6
        })
        .collect()
}

/// The heights of the middles of the faces of the bevel `size` of the edges at `picks` of the block, mm: the faces
/// that lean, neither upright nor level.
fn bevelled(picks: &[Point3], size: ChamferSize) -> Vec<f64> {
    let mut k = Kernel::new();
    k.block(BLOCK, 10.0, Point3::ORIGIN);
    let edges = picks.iter().map(|at| k.edge(BLOCK, *at)).collect();
    let bevel = Work::Chamfer(ChamferAsk {
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges },
        size,
        sets: Vec::new(),
        turned: Vec::new(),
        chain: ChainReach::Tangent,
        corner: qymcad_kernel_port::ChamferCorner::Flat,
        partial: qymcad_kernel_port::FilletPartial::Whole,
        spans: Vec::new(),
    });
    k.apply(Ask::on(Lands { body: BEVELLED, from: BLOCK }, bevel, Intent::ChangesFaces)).expect("the bevel");
    leaning(&k, BEVELLED).iter().map(|face| face.at.z).collect()
}

/// Whether `heights` are `count` heights, each at `at`.
fn all_at(heights: &[f64], count: usize, at: f64) -> bool {
    heights.len() == count && heights.iter().all(|z| (z - at).abs() < 1e-6)
}

#[test]
fn the_four_edges_of_the_top_of_a_block_lay_their_first_leg_on_the_top() {
    let size = ChamferSize::TwoLegs { first: Length::mm(1.0), second: Length::mm(3.0), from: ReferenceFace::FirstSide };
    let leaning = bevelled(&TOP, size);
    assert!(
        all_at(&leaning, 4, 8.5),
        "the faces of the bevel stand their middles at heights {leaning:?}, not four at 8.5"
    );
}

/// THE BEVEL AT ITS LIMIT LAYS ITS LEGS BY THE SAME AXES: one top edge of the block bevelled 1 x 10 from its first
/// side, the leg of 10 the whole height of the side, is built by the exact construction of a blend at its limit; the
/// leg of 1 lies on the top as in the bevel below its limit, the face of the bevel standing its middle at z = 5.
#[test]
fn a_bevel_at_its_limit_lays_its_first_leg_on_the_top() {
    let size =
        ChamferSize::TwoLegs { first: Length::mm(1.0), second: Length::mm(10.0), from: ReferenceFace::FirstSide };
    let leaning = bevelled(&TOP[..1], size);
    assert!(
        all_at(&leaning, 1, 5.0),
        "the face of the bevel at its limit stands its middle at heights {leaning:?}, not one at 5"
    );
}

/// A BEVEL OF A RELEASED FILE KEEPS THE WALK: the four top edges of the block bevelled 1 x 3 from their first side by
/// the walk of the body, as a chamfer of a file of schema 2 with no face chosen is asked, lay the leg of 1 down each
/// side as the released program did, every face of the bevel standing its middle at 9.5.
#[test]
fn a_bevel_of_a_released_file_lays_its_legs_by_the_walk() {
    let size =
        ChamferSize::TwoLegs { first: Length::mm(1.0), second: Length::mm(3.0), from: ReferenceFace::FirstByWalk };
    let leaning = bevelled(&TOP, size);
    assert!(
        all_at(&leaning, 4, 9.5),
        "the faces of the bevel by the walk stand their middles at heights {leaning:?}, not four at 9.5"
    );
}

/// The body of the long block, 10 x 20 x 30, every edge of which is bevelled.
const LONG: u64 = 3;
/// The long block bevelled.
const LONG_BEVELLED: u64 = 4;

/// What a bevel of the long block left: its volume, and the heights of the middles of the bevels of the two top edges
/// along X - the top face (Z) takes the first leg from the first side, so a bevel's middle stands a half of the other
/// leg below the top.
#[derive(Clone, Debug)]
struct Bevelled {
    volume: f64,
    leaning_at: Vec<f64>,
}

/// Every edge of the block 10 x 20 x 30 bevelled by `size`, chosen as `choice`.
fn long_bevelled(size: ChamferSize, choice: Choice) -> Bevelled {
    let mut k = Kernel::new();
    let block = crate::contract::fixture::block_at(
        qymcad_math::Vec3 { x: 10.0, y: 20.0, z: 30.0 },
        Point3::ORIGIN,
        qymcad_kernel_port::Combine::NewBody,
    );
    k.apply(Ask::new_body(LONG, block)).expect("the long block");
    let edges = match choice {
        Choice::Every => EdgeChoice::Every,
        Choice::EachNamed => EdgeChoice::Named { edges: k.edges(LONG).iter().map(|e| e.edge.name).collect() },
    };
    let bevel = Work::Chamfer(ChamferAsk {
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges,
        size,
        sets: Vec::new(),
        turned: Vec::new(),
        chain: ChainReach::Tangent,
        corner: qymcad_kernel_port::ChamferCorner::Flat,
        partial: qymcad_kernel_port::FilletPartial::Whole,
        spans: Vec::new(),
    });
    k.apply(Ask::on(Lands { body: LONG_BEVELLED, from: LONG }, bevel, Intent::ChangesFaces)).expect("the bevel");
    // the bevels of the top edges along X lean between Y and Z, their middles below the top at z = 30
    let leaning_at = leaning(&k, LONG_BEVELLED)
        .iter()
        .filter(|face| {
            let n = face.normal.get();
            n.x.abs() < 1e-6 && n.z > 0.0
        })
        .map(|face| face.at.z)
        .collect();
    Bevelled { volume: k.volume(LONG_BEVELLED), leaning_at }
}

/// How the edges of the long block are asked.
#[derive(Clone, Copy, Debug)]
enum Choice {
    /// Every edge of the body.
    Every,
    /// Each sharp edge named.
    EachNamed,
}

/// A BEVEL OF TWO LEGS OF EVERY EDGE IS THE BEVEL OF EACH EDGE NAMED: every edge of a block 10 x 20 x 30 bevelled 1 x 2
/// and 1 x 3, from the first side and from the second, lays its legs by the axes as the same bevel of its twelve
/// edges named, to a millionth of a cubic millimetre; and the legs swapped stand the other way: the bevel of a top
/// edge along X stands a half of the leg on its side below the top (29 from the first side of 1 x 2, 29.5 from the
/// second). The volume does not tell the sides apart: swapping the legs of every edge is swapping the axes x and z, and
/// with the corners flat triangles both leave 6000 - 240 + 8 x 2 = 5776 mm^3 of the block bevelled 1 x 2.
#[test]
fn a_bevel_of_two_legs_of_every_edge_is_the_bevel_of_each_edge_named() {
    let block = 10.0 * 20.0 * 30.0;
    for second in [2.0, 3.0] {
        let mut tops = Vec::new();
        for from in [ReferenceFace::FirstSide, ReferenceFace::SecondSide] {
            let size = ChamferSize::TwoLegs { first: Length::mm(1.0), second: Length::mm(second), from };
            let every = long_bevelled(size, Choice::Every);
            let named = long_bevelled(size, Choice::EachNamed);
            assert!(
                (every.volume - named.volume).abs() < 1e-6,
                "1 x {second} from {from:?}: every edge left {} mm^3, each edge named {} mm^3",
                every.volume,
                named.volume
            );
            assert!(every.volume < block, "1 x {second} from {from:?} took nothing off the block: {every:?}");
            tops.push(every.leaning_at);
        }
        let want = [30.0 - second / 2.0, 30.0 - 0.5];
        assert!(
            all_at(&tops[0], 2, want[0]) && all_at(&tops[1], 2, want[1]),
            "1 x {second}: the top bevels stand at {tops:?}, not two at {want:?} (first side, second)"
        );
    }
}

/// What the bevel 1 x 3 of the top front edge of the long block comes to measured from the face whose normal is
/// `normal` near `near`: the heights of the middles of its leaning faces, or the refusal said.
fn from_face(normal: qymcad_math::Vec3, near: Point3) -> Result<Vec<f64>, String> {
    let mut k = Kernel::new();
    let block = crate::contract::fixture::block_at(
        qymcad_math::Vec3 { x: 30.0, y: 10.0, z: 10.0 },
        Point3::ORIGIN,
        qymcad_kernel_port::Combine::NewBody,
    );
    k.apply(Ask::new_body(LONG, block)).expect("the long block");
    let edge = k.edge(LONG, Point3 { x: 15.0, y: 0.0, z: 10.0 });
    let face = k.face(LONG, normal, near);
    let size =
        ChamferSize::TwoLegs { first: Length::mm(1.0), second: Length::mm(3.0), from: ReferenceFace::Face { face } };
    let bevel = Work::Chamfer(ChamferAsk {
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges: vec![edge] },
        size,
        sets: Vec::new(),
        turned: Vec::new(),
        chain: ChainReach::Tangent,
        corner: qymcad_kernel_port::ChamferCorner::Flat,
        partial: qymcad_kernel_port::FilletPartial::Whole,
        spans: Vec::new(),
    });
    match k.apply(Ask::on(Lands { body: LONG_BEVELLED, from: LONG }, bevel, Intent::ChangesFaces)) {
        Ok(_) => Ok(leaning(&k, LONG_BEVELLED).iter().map(|face| face.at.z).collect()),
        Err(refusal) => Err(format!("{:?}", refusal.reason)),
    }
}

/// A face of the long block: its normal and a point near its middle.
#[derive(Clone, Copy, Debug)]
struct Side {
    normal: qymcad_math::Vec3,
    near: Point3,
}

/// THE REFERENCE FACE OF A BEVEL BORDERS ITS EDGE: the top front edge of a block 30 x 10 x 10 bevelled 1 x 3 from the
/// top lays the leg of 1 on the top (the bevel's middle at 8.5), from the front lays it on the front (9.5); from the
/// bottom, the back or an end - an end meets the edge at a vertex only - it is refused in words, where the kernel laid
/// it by the axes and said nothing.
#[test]
fn a_bevel_from_a_face_beside_its_edge_lays_its_first_leg_there_and_from_a_face_apart_is_refused() {
    use qymcad_math::Vec3;
    let top = from_face(Vec3 { x: 0.0, y: 0.0, z: 1.0 }, Point3 { x: 15.0, y: 5.0, z: 10.0 });
    assert!(top.as_ref().is_ok_and(|h| all_at(h, 1, 8.5)), "from the top: {top:?}, not one face at 8.5");
    let front = from_face(Vec3 { x: 0.0, y: -1.0, z: 0.0 }, Point3 { x: 15.0, y: 0.0, z: 5.0 });
    assert!(front.as_ref().is_ok_and(|h| all_at(h, 1, 9.5)), "from the front: {front:?}, not one face at 9.5");
    let apart = [
        Side { normal: Vec3 { x: 0.0, y: 0.0, z: -1.0 }, near: Point3 { x: 15.0, y: 5.0, z: 0.0 } },
        Side { normal: Vec3 { x: 0.0, y: 1.0, z: 0.0 }, near: Point3 { x: 15.0, y: 10.0, z: 5.0 } },
        Side { normal: Vec3 { x: -1.0, y: 0.0, z: 0.0 }, near: Point3 { x: 0.0, y: 5.0, z: 5.0 } },
    ];
    for Side { normal, near } in apart {
        let got = from_face(normal, near);
        assert!(
            got.as_ref().is_err_and(|reason| reason.starts_with("ChamferReferenceApart")),
            "from the face of normal {normal:?}: {got:?}, not refused apart"
        );
    }
}
