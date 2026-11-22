//! A MITRED CORNER OF BEVELS MEETS ALONG MITRE LINES: the three edges of a block of 10 meeting at its corner (10, 10,
//! 10) bevelled with their corner mitred leave no patch there - each bevel runs on until the plane of another cuts it,
//! nine plane faces in all, the body sound. Equal legs d take 1.5 d^2 L - 0.75 d^3 off, the apex of the mitre d / 2
//! in from the corner each way; two legs and a leg with an angle leave the volumes the cut of the three bevels carried
//! past the vertex gives (a stand of the bevels built as prisms, each alone equal to the kernel's bevel of its edge).
//! At every convex corner of three edges the mitre keeps the patch's tetrahedron the flat corner takes off - more
//! left, one face fewer; where the edges asked do not meet at a corner, mitred and flat are one chamfer; at a reflex
//! corner the mitre is refused in words.

use qymcad_kernel_port::{
    Answer, BodyKey, ChainReach, ChamferAsk, ChamferCorner, ChamferSize, Combine, EdgeChoice, Intent, Question,
    ReferenceFace, RefusalReason, Validity, Work,
};
use qymcad_math::{Angle, Length, Point3, Vec3};

use crate::contract::fixture::{Ask, Kernel, Lands, block_at};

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

/// A body to bevel: the block of 10, a block of 20 x 20 x 10 with a quarter of 10 x 10 cut out (an L), or the block
/// of 10 cut by the plane x + z = 17 (a wedge corner).
#[derive(Clone, Copy, Debug)]
enum Body {
    Block,
    El,
    Wedge,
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
    }
}

/// What a bevel came to: the volume left, the faces, whether sound, the ends of its edges.
#[derive(Debug)]
struct Came {
    left: f64,
    faces: usize,
    sound: bool,
    ends: Vec<Point3>,
}

/// A bevel asked: the body, the edges nearest the points, the size and how its corner meets.
struct Bevel<'a> {
    body: Body,
    at: &'a [Point3],
    size: ChamferSize,
    corner: ChamferCorner,
}

/// What `bevel` came to, or the refusal.
fn bevelled(bevel: &Bevel<'_>) -> Result<Came, RefusalReason> {
    let mut k = Kernel::new();
    made(&mut k, bevel.body);
    let edges = bevel.at.iter().map(|at| k.edge(BODY, *at)).collect();
    let work = Work::Chamfer(ChamferAsk {
        edges: EdgeChoice::Named { edges },
        size: bevel.size,
        chain: ChainReach::Tangent,
        corner: bevel.corner,
    });
    k.apply(Ask::on(Lands { body: OUT, from: BODY }, work, Intent::ChangesFaces)).map_err(|refused| refused.reason)?;
    let sound =
        matches!(k.ask(&Question::Validity { body: BodyKey::from_bits(OUT) }), Answer::Validity(Validity::Sound));
    let ends = k.edges(OUT).iter().flat_map(|e| [e.edge.start, e.edge.end]).collect();
    Ok(Came { left: k.volume(OUT), faces: k.faces(OUT).len(), sound, ends })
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

/// AT A REFLEX CORNER - the inner corner of an L, where two top edges meet going in - a mitre is not laid: refused in
/// words, while the flat chamfer of the same edges builds.
#[test]
fn a_mitre_at_a_reflex_corner_is_refused_in_words() {
    let inner = [Point3 { x: 15.0, y: 10.0, z: 10.0 }, Point3 { x: 10.0, y: 15.0, z: 10.0 }];
    let mitre = bevelled(&Bevel { body: Body::El, at: &inner, size: equal(1.0), corner: ChamferCorner::Mitre });
    let flat = bevelled(&Bevel { body: Body::El, at: &inner, size: equal(1.0), corner: ChamferCorner::Flat });
    assert!(
        matches!(mitre, Err(RefusalReason::ChamferMitreNotBuilt)) && flat.as_ref().is_ok_and(|f| f.sound),
        "the inner corner of the L: mitred {mitre:?}, flat {flat:?}"
    );
}
