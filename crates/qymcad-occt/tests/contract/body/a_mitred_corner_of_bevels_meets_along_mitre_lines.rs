//! A MITRED CORNER OF BEVELS MEETS ALONG MITRE LINES: the three edges of a block of 10 meeting at its corner (10, 10,
//! 10) bevelled with their corner mitred leave no patch there - each bevel runs on until the plane of another cuts it,
//! nine plane faces in all, the body sound. Equal legs d take 1.5 d^2 L - 0.75 d^3 off, the apex of the mitre d / 2
//! in from the corner each way; two legs and a leg with an angle leave the volumes the cut of the three bevels carried
//! past the vertex gives (a stand of the bevels built as prisms, each alone equal to the kernel's bevel of its edge).
//! At every convex corner of three edges the mitre keeps the patch's tetrahedron the flat corner takes off - more
//! left, one face fewer; where no three edges asked meet at a corner, mitred and flat are one chamfer - two edges at a
//! reflex corner too. Curved edges mitre as straight ones do: the arc of a rim turns its bevel on past the corner, on a
//! convex and on a concave round face. At an inner corner the edge going the other way keeps its length and the two
//! others end on its bevel: the inside corner of an L, a step, the floor of a pocket each leave the volume of the stand
//! built by hand. Each case is measured against the kernel's flat corner of the same edges.

use qymcad_kernel_port::{
    Answer, BodyKey, ChainReach, ChamferAsk, ChamferCorner, ChamferSize, Combine, EdgeChoice, Intent, Question,
    ReferenceFace, RefusalReason, Validity, Work,
};
use qymcad_math::{Angle, Length, Point3, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands, Rod, block_at, rod_at};

/// The body bevelled.
const BODY: u64 = 1;
/// A body between.
const BETWEEN: u64 = 3;
/// The body bevelled lands as.
const OUT: u64 = 2;
/// The side of the block.
const SIDE: f64 = 10.0;

/// The middles of the three edges of the block meeting at its corner (10, 10, 10).
const AT_THE_CORNER: [Point3; 3] =
    [Point3 { x: 5.0, y: 10.0, z: 10.0 }, Point3 { x: 10.0, y: 5.0, z: 10.0 }, Point3 { x: 10.0, y: 10.0, z: 5.0 }];

/// A body to bevel: the block of 10, a block of 20 x 20 x 10 with a quarter of 10 x 10 cut out (an L), the block of 10
/// cut by the plane x + z = 17 (a wedge corner), a block of 20 kept within a cylinder R25 on the origin (a convex round
/// face), a block of 20 with a cylinder R8 on its corner (20, 20) cut out (a concave one), a block of 20 x 20 x 10 with
/// a block of 10 standing on its corner at the origin (a step), or a block of 30 x 30 x 20 with a pocket of 10 x 10 x
/// 10 from (10, 10, 10), a block of 20 with a boss R4 5 high on the middle of its top, or a block of 20 with its
/// upright edge at (20, 20) rounded R5, or the block within the cylinder 40 high.
#[derive(Clone, Copy, Debug)]
enum Body {
    Bossed,
    Rounded,
    RoundOutTall,
    Block,
    El,
    Wedge,
    RoundOut,
    RoundIn,
    Step,
    Pocket,
}

/// The block `size` at `at` landed as [`BETWEEN`], met by `tool` landed as [`BODY`].
fn worked(k: &mut Kernel, size: Vec3, tool: Work, intent: Intent) {
    k.apply(Ask::new_body(BETWEEN, block_at(size, Point3::ORIGIN, Combine::NewBody))).expect("the block");
    k.apply(Ask::on(Lands { body: BODY, from: BETWEEN }, tool, intent)).expect("the body");
}

/// The body `body` landed as [`BODY`].
fn made(k: &mut Kernel, body: Body) {
    match body {
        Body::Block => k.block(BODY, SIDE, Point3::ORIGIN),
        Body::El => {
            k.apply(Ask::new_body(
                BETWEEN,
                block_at(Vec3 { x: 20.0, y: 20.0, z: 10.0 }, Point3::ORIGIN, Combine::NewBody),
            ))
            .expect("the block of the L");
            let cut = block_at(Vec3 { x: 10.0, y: 10.0, z: 10.0 }, Point3 { x: 10.0, y: 10.0, z: 0.0 }, Combine::Cut);
            k.apply(Ask::on(Lands { body: BODY, from: BETWEEN }, cut, Intent::RemovesVolumeInside)).expect("the L");
        }
        Body::Wedge => {
            k.block(BETWEEN, SIDE, Point3::ORIGIN);
            let plane = qymcad_math::Plane {
                origin: Point3 { x: 10.0, y: 0.0, z: 7.0 },
                normal: Vec3 { x: 1.0, y: 0.0, z: 1.0 }.unit().expect("the normal"),
            };
            let split = Work::SplitBody(qymcad_kernel_port::SplitAsk { plane });
            let pieces = Intent::SplitsInto { pieces: qymcad_kernel_port::PieceCount::of(2) };
            k.apply(Ask::on(Lands { body: 4, from: BETWEEN }, split, pieces)).expect("the split");
            let lower = Work::TakeSolid(qymcad_kernel_port::TakeSolidAsk {
                solid: qymcad_kernel_port::SolidIndex { index: 0 },
                pieces: qymcad_kernel_port::PiecesTaken::AsCarried,
            });
            k.apply(Ask::on(Lands { body: BODY, from: 4 }, lower, Intent::ChangesFaces)).expect("the wedge");
        }
        Body::RoundOut => worked(
            k,
            Vec3 { x: 20.0, y: 20.0, z: 20.0 },
            rod_at(Rod { radius: 25.0, height: 22.0 }, Point3 { x: 0.0, y: 0.0, z: -1.0 }, Combine::Intersect),
            Intent::KeepsVolumeInside,
        ),
        Body::RoundOutTall => worked(
            k,
            Vec3 { x: 20.0, y: 20.0, z: 40.0 },
            rod_at(Rod { radius: 25.0, height: 42.0 }, Point3 { x: 0.0, y: 0.0, z: -1.0 }, Combine::Intersect),
            Intent::KeepsVolumeInside,
        ),
        Body::RoundIn => worked(
            k,
            Vec3 { x: 20.0, y: 20.0, z: 20.0 },
            rod_at(Rod { radius: 8.0, height: 22.0 }, Point3 { x: 20.0, y: 20.0, z: -1.0 }, Combine::Cut),
            Intent::RemovesVolumeInside,
        ),
        Body::Step => worked(
            k,
            Vec3 { x: 20.0, y: 20.0, z: 10.0 },
            block_at(Vec3 { x: 10.0, y: 10.0, z: 10.0 }, Point3 { x: 0.0, y: 0.0, z: 10.0 }, Combine::Add),
            Intent::AddsVolume,
        ),
        Body::Bossed => worked(
            k,
            Vec3 { x: 20.0, y: 20.0, z: 20.0 },
            rod_at(Rod { radius: 4.0, height: 5.0 }, Point3 { x: 10.0, y: 10.0, z: 20.0 }, Combine::Add),
            Intent::AddsVolume,
        ),
        Body::Rounded => {
            let block = block_at(Vec3 { x: 20.0, y: 20.0, z: 20.0 }, Point3::ORIGIN, Combine::NewBody);
            k.apply(Ask::new_body(BETWEEN, block)).expect("the block");
            let upright = k.edge(BETWEEN, Point3 { x: 20.0, y: 20.0, z: 10.0 });
            let round = crate::contract::matrix::fillet(vec![upright], 5.0);
            k.apply(Ask::on(Lands { body: BODY, from: BETWEEN }, round, Intent::ChangesFaces)).expect("the rounding");
        }
        Body::Pocket => worked(
            k,
            Vec3 { x: 30.0, y: 30.0, z: 20.0 },
            block_at(Vec3 { x: 10.0, y: 10.0, z: 11.0 }, Point3 { x: 10.0, y: 10.0, z: 10.0 }, Combine::Cut),
            Intent::RemovesVolumeInside,
        ),
    }
}

/// What a bevel came to: the volume left, the faces, whether sound, the names its faces carry, the ends of its edges.
#[derive(Debug)]
struct Came {
    left: f64,
    faces: usize,
    sound: bool,
    names: usize,
    ends: Vec<Point3>,
}

/// A bevel asked: the body, the edges nearest the points, the size and how its corner meets.
struct Bevel<'a> {
    body: Body,
    at: &'a [Point3],
    size: ChamferSize,
    corner: ChamferCorner,
}

/// A refusal of a bevel and what the kernel noted of it.
struct Said {
    /// Why it was refused.
    reason: RefusalReason,
    /// What the kernel noted.
    notes: Vec<qymcad_kernel_port::Diagnostic>,
}

impl std::fmt::Debug for Said {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let said: Vec<&str> = self.notes.iter().map(|n| n.detail.as_str()).collect();
        write!(f, "{:?} ({})", self.reason, said.join("; "))
    }
}

/// What `bevel` came to reaching along the tangent chain, or the refusal.
fn bevelled(bevel: &Bevel<'_>) -> Result<Came, Said> {
    bevelled_along(bevel, ChainReach::Tangent)
}

/// What `bevel` came to reaching by `chain`, or the refusal.
fn bevelled_along(bevel: &Bevel<'_>, chain: ChainReach) -> Result<Came, Said> {
    let mut k = Kernel::new();
    made(&mut k, bevel.body);
    let edges = bevel.at.iter().map(|at| k.edge(BODY, *at)).collect();
    let work = Work::Chamfer(ChamferAsk {
        overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
        edges: EdgeChoice::Named { edges },
        size: bevel.size,
        sets: Vec::new(),
        turned: Vec::new(),
        chain,
        corner: bevel.corner,
        partial: qymcad_kernel_port::FilletPartial::Whole,
        spans: Vec::new(),
    });
    k.apply(Ask::on(Lands { body: OUT, from: BODY }, work, Intent::ChangesFaces))
        .map_err(|refused| Said { reason: refused.reason, notes: k.notes() })?;
    let sound =
        matches!(k.ask(&Question::Validity { body: BodyKey::from_bits(OUT) }), Answer::Validity(Validity::Sound));
    let ends = k.edges(OUT).iter().flat_map(|e| [e.edge.start, e.edge.end]).collect();
    let faces = k.faces(OUT);
    let names: std::collections::HashSet<_> = faces.iter().map(|f| f.name).collect();
    Ok(Came { left: k.volume(OUT), faces: faces.len(), sound, names: names.len(), ends })
}

/// Equal legs of `d`.
fn equal(d: f64) -> ChamferSize {
    ChamferSize::Equal { leg: Length::mm(d) }
}

/// EQUAL LEGS OF 3: 1000 - (1.5 x 9 x 10 - 0.75 x 27) = 885.25 left, the apex at (8.5, 8.5, 8.5).
#[test]
fn equal_legs_mitred_at_a_corner_take_their_three_prisms_and_meet_at_one_apex() {
    let d = 3.0;
    let want = SIDE * SIDE * SIDE - (1.5 * d * d * SIDE - 0.75 * d * d * d);
    let apex = Point3 { x: SIDE - d / 2.0, y: SIDE - d / 2.0, z: SIDE - d / 2.0 };
    let came = bevelled(&Bevel { body: Body::Block, at: &AT_THE_CORNER, size: equal(d), corner: ChamferCorner::Mitre });
    assert!(
        came.as_ref().is_ok_and(|c| c.sound
            && c.faces == 9
            && (c.left - want).abs() < 1e-6
            && c.ends.iter().any(|p| p.distance(apex) < 1e-6)),
        "three edges bevelled {d} mitred came to {came:?}, not {want} left, 9 faces, the apex at {apex:?}"
    );
}

/// A size of the bevel and the volume its mitred corner leaves.
struct Row {
    size: ChamferSize,
    left: f64,
}

/// TWO LEGS AND A LEG WITH AN ANGLE: every size mitred lands sound in nine faces, leaving the volume of the cut of its
/// three bevels carried past the vertex.
#[test]
fn every_size_of_a_bevel_mitred_at_a_corner_lands_sound_in_nine_faces() {
    let two = |first: f64, second: f64| ChamferSize::TwoLegs {
        first: Length::mm(first),
        second: Length::mm(second),
        from: ReferenceFace::FirstSide,
    };
    let angled = |leg: f64, deg: f64| ChamferSize::LegAndAngle {
        leg: Length::mm(leg),
        angle: Angle::degrees(deg),
        from: ReferenceFace::FirstSide,
    };
    let rows = [
        Row { size: two(1.0, 2.0), left: 972.222_222 },
        Row { size: two(3.0, 1.5), left: 940.0 },
        Row { size: two(0.5, 4.0), left: 973.148_148 },
        Row { size: angled(2.0, 30.0), left: 968.069_2 },
        Row { size: angled(1.0, 80.0), left: 928.345_9 },
    ];
    let mut off = Vec::new();
    for row in rows {
        let came =
            bevelled(&Bevel { body: Body::Block, at: &AT_THE_CORNER, size: row.size, corner: ChamferCorner::Mitre });
        match came {
            Ok(c) if c.sound && c.faces == 9 && (c.left - row.left).abs() < 1e-3 => {}
            other => off.push(format!("{:?}: {other:?}, not {} left", row.size, row.left)),
        }
    }
    assert!(off.is_empty(), "{}", off.join("\n"));
}

/// AT EVERY CONVEX CORNER OF THREE EDGES the mitre keeps what the flat patch takes off: more left, one face fewer - on
/// the block's corner and on the corner of a wedge whose top meets a slope at 135 deg, at sizes 1 and 2.
#[test]
fn a_mitred_corner_keeps_what_the_flat_patch_takes_off_at_every_convex_corner() {
    let wedge =
        [Point3 { x: 3.0, y: 10.0, z: 10.0 }, Point3 { x: 8.5, y: 10.0, z: 8.5 }, Point3 { x: 7.0, y: 5.0, z: 10.0 }];
    let mut off = Vec::new();
    for (body, at) in [(Body::Block, &AT_THE_CORNER[..]), (Body::Wedge, &wedge[..])] {
        for d in [1.0, 2.0] {
            let flat = bevelled(&Bevel { body, at, size: equal(d), corner: ChamferCorner::Flat });
            let mitre = bevelled(&Bevel { body, at, size: equal(d), corner: ChamferCorner::Mitre });
            match (&flat, &mitre) {
                (Ok(f), Ok(m)) if m.sound && m.left > f.left + 1e-6 && m.faces + 1 == f.faces => {}
                _ => off.push(format!("{body:?} at {d}: flat {flat:?}, mitred {mitre:?}")),
            }
        }
    }
    assert!(off.is_empty(), "{}", off.join("\n"));
}

/// WHERE NO CORNER IS MITRED the mitred chamfer is the flat one: one edge alone, and two of the three edges at the
/// corner - a vertex of two edges asked, whose bevels meet along the mitre the kernel's flat corner lays too.
#[test]
fn a_mitred_chamfer_with_no_corner_of_three_is_the_flat_one() {
    let mut off = Vec::new();
    for at in [&AT_THE_CORNER[..1], &AT_THE_CORNER[..2]] {
        let flat = bevelled(&Bevel { body: Body::Block, at, size: equal(2.0), corner: ChamferCorner::Flat });
        let mitre = bevelled(&Bevel { body: Body::Block, at, size: equal(2.0), corner: ChamferCorner::Mitre });
        match (&flat, &mitre) {
            (Ok(f), Ok(m)) if m.sound && (m.left - f.left).abs() < 1e-6 && m.faces == f.faces => {}
            _ => off.push(format!("{} edges: flat {flat:?}, mitred {mitre:?}", at.len())),
        }
    }
    assert!(off.is_empty(), "{}", off.join("\n"));
}

/// AT A REFLEX CORNER OF TWO EDGES - the inner corner of an L, where two top edges meet going in - the mitre is the
/// kernel's chamfer: its two bevels meet along their mitre line there.
#[test]
fn a_mitre_of_two_edges_at_a_reflex_corner_is_the_flat_one() {
    let inner = [Point3 { x: 15.0, y: 10.0, z: 10.0 }, Point3 { x: 10.0, y: 15.0, z: 10.0 }];
    let mitre = bevelled(&Bevel { body: Body::El, at: &inner, size: equal(1.0), corner: ChamferCorner::Mitre });
    let flat = bevelled(&Bevel { body: Body::El, at: &inner, size: equal(1.0), corner: ChamferCorner::Flat });
    assert!(
        matches!((&mitre, &flat), (Ok(m), Ok(f)) if m.sound && (m.left - f.left).abs() < 1e-6 && m.faces == f.faces),
        "the inner corner of the L: mitred {mitre:?}, flat {flat:?}"
    );
}

/// A corner mitred against the kernel's flat corner of the same three edges: the body, the middles of its edges, the
/// leg, and what the mitre leaves more than the flat corner and how many faces it has fewer.
struct Against {
    body: Body,
    at: [Point3; 3],
    leg: f64,
    more: f64,
    fewer: usize,
}

/// The middles of the three edges at (20, 15, 20) of the block within the cylinder R25: the top edge on x = 20, the arc
/// of the rim, the upright edge where the side x = 20 meets the round face.
const ROUND_OUT: [Point3; 3] = [
    Point3 { x: 20.0, y: 7.5, z: 20.0 },
    Point3 { x: 17.677_67, y: 17.677_67, z: 20.0 },
    Point3 { x: 20.0, y: 15.0, z: 10.0 },
];

/// The middles of the three edges at (12, 20, 20) of the block with the cylinder R8 cut out: the top edge on y = 20,
/// the arc of the rim of the hole, the upright edge where the side y = 20 meets the hole.
const ROUND_IN: [Point3; 3] = [
    Point3 { x: 6.0, y: 20.0, z: 20.0 },
    Point3 { x: 14.343_146, y: 14.343_146, z: 20.0 },
    Point3 { x: 12.0, y: 20.0, z: 10.0 },
];

/// The middles of the three edges at (10, 10, 10) of the L: the two top edges going in, the upright inner edge.
const EL_INNER: [Point3; 3] =
    [Point3 { x: 15.0, y: 10.0, z: 10.0 }, Point3 { x: 10.0, y: 15.0, z: 10.0 }, Point3 { x: 10.0, y: 10.0, z: 5.0 }];

/// The middles of the three edges at (10, 10, 10) of the step: the two edges at its foot, the upright edge above.
const STEP_FOOT: [Point3; 3] =
    [Point3 { x: 5.0, y: 10.0, z: 10.0 }, Point3 { x: 10.0, y: 5.0, z: 10.0 }, Point3 { x: 10.0, y: 10.0, z: 15.0 }];

/// The middles of the three edges at (10, 10, 10) of the pocket: the two edges of its floor, the upright edge above.
const POCKET_FLOOR: [Point3; 3] =
    [Point3 { x: 15.0, y: 10.0, z: 10.0 }, Point3 { x: 10.0, y: 15.0, z: 10.0 }, Point3 { x: 10.0, y: 10.0, z: 15.0 }];

/// EVERY CORNER OF CURVED EDGES AND EVERY INNER CORNER, mitred, lands sound, leaving what the stand of its tools built
/// by hand leaves more than the kernel's flat corner: the block within the cylinder 0.1824 and 1.4650 at the legs 1
/// and 2, one face fewer; the block with the hole 0.0818 and 0.6447; the L d^3 more, one face fewer; the step d^3 less,
/// one face fewer; the pocket d^3 / 12 less, one face fewer. No two faces of a mitre share a name.
#[test]
fn every_corner_of_curved_and_inner_edges_mitred_leaves_what_its_stand_leaves() {
    let rows = [
        Against { body: Body::RoundOut, at: ROUND_OUT, leg: 1.0, more: 0.1824, fewer: 1 },
        Against { body: Body::RoundOut, at: ROUND_OUT, leg: 2.0, more: 1.4650, fewer: 1 },
        Against { body: Body::RoundIn, at: ROUND_IN, leg: 1.0, more: 0.0818, fewer: 1 },
        Against { body: Body::RoundIn, at: ROUND_IN, leg: 2.0, more: 0.6447, fewer: 1 },
        Against { body: Body::El, at: EL_INNER, leg: 1.0, more: 1.0, fewer: 1 },
        Against { body: Body::El, at: EL_INNER, leg: 2.0, more: 8.0, fewer: 1 },
        Against { body: Body::Step, at: STEP_FOOT, leg: 1.0, more: -1.0, fewer: 1 },
        Against { body: Body::Step, at: STEP_FOOT, leg: 2.0, more: -8.0, fewer: 1 },
        Against { body: Body::Pocket, at: POCKET_FLOOR, leg: 1.0, more: -1.0 / 12.0, fewer: 1 },
        Against { body: Body::Pocket, at: POCKET_FLOOR, leg: 2.0, more: -8.0 / 12.0, fewer: 1 },
    ];
    let mut off = Vec::new();
    for row in rows {
        let ask = |corner| Bevel { body: row.body, at: &row.at, size: equal(row.leg), corner };
        let flat = bevelled(&ask(ChamferCorner::Flat));
        let mitre = bevelled(&ask(ChamferCorner::Mitre));
        match (&flat, &mitre) {
            (Ok(f), Ok(m))
                if m.sound
                    && m.names == m.faces
                    && (m.left - f.left - row.more).abs() < 1e-3
                    && m.faces + row.fewer == f.faces => {}
            _ => off
                .push(format!("{:?} at {}: flat {flat:?}, mitred {mitre:?}, not {} more", row.body, row.leg, row.more)),
        }
    }
    assert!(off.is_empty(), "{}", off.join("\n"));
}

/// Edges asked beside a corner of three: the body, the body the corner is measured alone on (the same corner, nothing
/// near it), the three edges of the corner, the others asked beside them, the reach.
struct Beside {
    body: Body,
    alone_on: Body,
    corner: [Point3; 3],
    others: &'static [Point3],
    chain: ChainReach,
}

/// WHAT IS ASKED BESIDE A MITRED CORNER CHANGES NOTHING AT IT: the mitre of the corner's three edges with others asked
/// beside it keeps as much more than the kernel's flat corner, and as many faces fewer, as the mitre of the three
/// alone - a whole circle of the foot of a boss, which has no corner; an edge meeting the corner's edge at a convex
/// corner of two, and two at the reflex corner of an L, where two bevels meet on their mitre line as the kernel's do;
/// an arc rounding an upright edge, going on tangent from the lines on either side of it, against the same corner of a
/// block with no rounding (alone, the line going on into the rounding ends square there).
#[test]
fn edges_asked_beside_a_mitred_corner_leave_the_corner_as_it_is() {
    let rows = [
        Beside {
            body: Body::Bossed,
            alone_on: Body::Bossed,
            corner: [
                Point3 { x: 10.0, y: 20.0, z: 20.0 },
                Point3 { x: 20.0, y: 10.0, z: 20.0 },
                Point3 { x: 20.0, y: 20.0, z: 10.0 },
            ],
            others: &[Point3 { x: 10.0, y: 10.0, z: 20.0 }],
            chain: ChainReach::Tangent,
        },
        Beside {
            body: Body::Block,
            alone_on: Body::Block,
            corner: AT_THE_CORNER,
            others: &[Point3 { x: 5.0, y: 0.0, z: 10.0 }],
            chain: ChainReach::Tangent,
        },
        Beside {
            body: Body::El,
            alone_on: Body::El,
            corner: [
                Point3 { x: 10.0, y: 0.0, z: 10.0 },
                Point3 { x: 0.0, y: 10.0, z: 10.0 },
                Point3 { x: 0.0, y: 0.0, z: 5.0 },
            ],
            others: &[Point3 { x: 15.0, y: 10.0, z: 10.0 }, Point3 { x: 10.0, y: 15.0, z: 10.0 }],
            chain: ChainReach::Tangent,
        },
        Beside {
            body: Body::Rounded,
            alone_on: Body::Bossed,
            corner: [
                Point3 { x: 7.5, y: 20.0, z: 20.0 },
                Point3 { x: 0.0, y: 10.0, z: 20.0 },
                Point3 { x: 0.0, y: 20.0, z: 10.0 },
            ],
            others: &[Point3 { x: 18.535_534, y: 18.535_534, z: 20.0 }, Point3 { x: 20.0, y: 7.5, z: 20.0 }],
            chain: ChainReach::Asked,
        },
    ];
    let mut off = Vec::new();
    for row in &rows {
        let all: Vec<Point3> = row.corner.iter().chain(row.others).copied().collect();
        let came =
            |body, at: &[Point3], corner| bevelled_along(&Bevel { body, at, size: equal(1.0), corner }, row.chain);
        let alone = (
            came(row.alone_on, &row.corner, ChamferCorner::Flat),
            came(row.alone_on, &row.corner, ChamferCorner::Mitre),
        );
        let with = (came(row.body, &all, ChamferCorner::Flat), came(row.body, &all, ChamferCorner::Mitre));
        match (&alone, &with) {
            ((Ok(fa), Ok(ma)), (Ok(fw), Ok(mw)))
                if mw.sound
                    && mw.names == mw.faces
                    && ((mw.left - fw.left) - (ma.left - fa.left)).abs() < 1e-4
                    && fw.faces + ma.faces == fa.faces + mw.faces => {}
            _ => off.push(format!("{:?}: alone {alone:?}, with the edges beside {with:?}", row.body)),
        }
    }
    assert!(off.is_empty(), "{}", off.join("\n"));
}

/// The middles of the three edges at (20, 15, 40) of the block within the cylinder 40 high.
const ROUND_OUT_TALL: [Point3; 3] = [
    Point3 { x: 20.0, y: 7.5, z: 40.0 },
    Point3 { x: 17.677_67, y: 17.677_67, z: 40.0 },
    Point3 { x: 20.0, y: 15.0, z: 20.0 },
];

/// EVERY SIZE ON ROUND FACES: two legs either way round and a leg with an angle of 20 and 30 deg (the kernel opens the
/// round block past 36.9) mitred at the corner of the block within the cylinder land sound with one face fewer than
/// the kernel's flat corner, no two faces sharing a name, and keep over it what the corner alone keeps: as much on the
/// block 40 high as on the block 20 high, so every bevel runs its edge as the kernel's does (the angle read at the
/// first leg instead of at the edge put a bevel of the upright edge 0.08 mm^3 a mm off the kernel's).
#[test]
fn every_size_of_a_bevel_mitred_on_round_faces_differs_from_the_flat_one_at_its_corner_alone() {
    let two = |first: f64, second: f64| ChamferSize::TwoLegs {
        first: Length::mm(first),
        second: Length::mm(second),
        from: ReferenceFace::FirstSide,
    };
    let angled = |leg: f64, deg: f64| ChamferSize::LegAndAngle {
        leg: Length::mm(leg),
        angle: Angle::degrees(deg),
        from: ReferenceFace::FirstSide,
    };
    let mut off = Vec::new();
    for size in [two(1.0, 2.0), two(2.0, 1.0), angled(1.0, 20.0), angled(1.0, 30.0)] {
        let kept = |body, at: &[Point3]| {
            let flat = bevelled(&Bevel { body, at, size, corner: ChamferCorner::Flat });
            let mitre = bevelled(&Bevel { body, at, size, corner: ChamferCorner::Mitre });
            match (&flat, &mitre) {
                (Ok(f), Ok(m)) if m.sound && m.names == m.faces && m.faces + 1 == f.faces => Ok(m.left - f.left),
                _ => Err(format!("{body:?} at {size:?}: flat {flat:?}, mitred {mitre:?}")),
            }
        };
        match (kept(Body::RoundOut, &ROUND_OUT), kept(Body::RoundOutTall, &ROUND_OUT_TALL)) {
            (Ok(short), Ok(tall)) if (short - tall).abs() < 1e-4 => {}
            other => off.push(format!("{size:?}: {other:?}")),
        }
    }
    assert!(off.is_empty(), "{}", off.join("\n"));
}

/// A convex and a concave edge asked alone at a corner of three sharp edges: the body, the lone edge of the corner (the
/// one going the other way from the two others, asked or not), the other edge asked, the leg.
struct Pair {
    body: Body,
    lone: Point3,
    other: Point3,
    leg: f64,
}

/// The volume left by the kernel's flat bevels of `pair`, the lone edge bevelled first, then the other.
fn one_after_the_other(pair: &Pair) -> Result<f64, Said> {
    let mut k = Kernel::new();
    made(&mut k, pair.body);
    let bevel = |edge| {
        Work::Chamfer(ChamferAsk {
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: EdgeChoice::Named { edges: vec![edge] },
            size: equal(pair.leg),
            sets: Vec::new(),
            turned: Vec::new(),
            chain: ChainReach::Tangent,
            corner: ChamferCorner::Flat,
            partial: qymcad_kernel_port::FilletPartial::Whole,
            spans: Vec::new(),
        })
    };
    let lone = bevel(k.edge(BODY, pair.lone));
    k.apply(Ask::on(Lands { body: BETWEEN, from: BODY }, lone, Intent::ChangesFaces))
        .map_err(|refused| Said { reason: refused.reason, notes: k.notes() })?;
    let other = bevel(k.edge(BETWEEN, pair.other));
    k.apply(Ask::on(Lands { body: OUT, from: BETWEEN }, other, Intent::ChangesFaces))
        .map_err(|refused| Said { reason: refused.reason, notes: k.notes() })?;
    Ok(k.volume(OUT))
}

/// A CONVEX AND A CONCAVE EDGE ALONE AT A CORNER, mitred, are the two bevelled one after the other, the lone edge of
/// the corner first: it keeps its length, the other ends on its bevel - at the foot of the inside corner of an L (the
/// lone edge the concave upright one) and at the foot of a step (the lone edge the convex upright one), at legs of 0.5,
/// 1 and 2; the body sound, no two faces sharing a name. The kernel's flat corner of the pair lands sound too: a corner
/// of bevels held in position read the stripe of the third edge, which has none, and crashed.
#[test]
fn a_convex_and_a_concave_edge_alone_at_a_corner_mitre_as_bevelled_one_after_the_other() {
    let mut off = Vec::new();
    for leg in [0.5, 1.0, 2.0] {
        let pairs = [
            Pair {
                body: Body::El,
                lone: Point3 { x: 10.0, y: 10.0, z: 5.0 },
                other: Point3 { x: 15.0, y: 10.0, z: 0.0 },
                leg,
            },
            Pair {
                body: Body::Step,
                lone: Point3 { x: 10.0, y: 10.0, z: 15.0 },
                other: Point3 { x: 5.0, y: 10.0, z: 10.0 },
                leg,
            },
        ];
        for pair in &pairs {
            let mitre = bevelled(&Bevel {
                body: pair.body,
                at: &[pair.lone, pair.other],
                size: equal(leg),
                corner: ChamferCorner::Mitre,
            });
            let flat = bevelled(&Bevel {
                body: pair.body,
                at: &[pair.lone, pair.other],
                size: equal(leg),
                corner: ChamferCorner::Flat,
            });
            let stand = one_after_the_other(pair);
            match (&mitre, &stand, &flat) {
                (Ok(m), Ok(s), Ok(f)) if m.sound && m.names == m.faces && (m.left - s).abs() < 1e-4 && f.sound => {}
                _ => off.push(format!(
                    "{:?} at {leg}: mitred {mitre:?}, one after the other {stand:?}, flat {flat:?}",
                    pair.body
                )),
            }
        }
    }
    assert!(off.is_empty(), "{}", off.join("\n"));
}

/// A BLENDED CORNER STANDS BACK AND MEETS THE BEVELS SMOOTHLY: the three edges at the corner of the block of 10
/// bevelled 2, the corner blended standing back 2.5, 4, 6 and 9 - each sound, no two faces sharing a name, with as many
/// faces as the flat corner (the patch takes the triangle's place), leaving less the farther it stands back, every one
/// less than the flat corner (945.33 mm^3); standing back no farther than the leg (2), no farther than the leg an angle
/// makes on the other face (1.5 under 1.73 of a leg of 1 at 60 deg), or past the edges (11), refused in words with the
/// setback.
#[test]
fn a_blended_corner_stands_back_as_asked_and_is_refused_in_words_short_of_the_leg_or_past_the_edges() {
    let flat =
        bevelled(&Bevel { body: Body::Block, at: &AT_THE_CORNER, size: equal(2.0), corner: ChamferCorner::Flat });
    let blended = |setback: f64| {
        bevelled(&Bevel {
            body: Body::Block,
            at: &AT_THE_CORNER,
            size: equal(2.0),
            corner: ChamferCorner::Blend { setback: Length::mm(setback) },
        })
    };
    let mut off = Vec::new();
    let Ok(flat) = flat else { panic!("the flat corner of the block: {flat:?}") };
    let mut before = flat.left;
    for setback in [2.5, 4.0, 6.0, 9.0] {
        match blended(setback) {
            Ok(b) if b.sound && b.names == b.faces && b.faces == flat.faces && b.left < before => before = b.left,
            other => off.push(format!("standing back {setback}: {other:?}, flat {flat:?}")),
        }
    }
    // a leg of 1 at 60 deg reaches 1.73 across the other face: standing back 1.5 is past the leg, short of the reach
    let angled = bevelled(&Bevel {
        body: Body::Block,
        at: &AT_THE_CORNER,
        size: ChamferSize::LegAndAngle {
            leg: Length::mm(1.0),
            angle: Angle::degrees(60.0),
            from: ReferenceFace::FirstSide,
        },
        corner: ChamferCorner::Blend { setback: Length::mm(1.5) },
    });
    if !matches!(angled, Err(Said { reason: RefusalReason::CornerSetbackNotBuilt { .. }, .. })) {
        off.push(format!("a leg of 1 at 60 deg standing back 1.5: {angled:?}, not refused with the setback"));
    }
    for setback in [2.0, 11.0] {
        match blended(setback) {
            Err(Said { reason: RefusalReason::CornerSetbackNotBuilt { setback: said }, .. })
                if (said.mm - setback).abs() < 1e-9 => {}
            other => off.push(format!("standing back {setback}: {other:?}, not refused with the setback")),
        }
    }
    assert!(off.is_empty(), "{}", off.join("\n"));
}
