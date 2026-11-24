//! AN OUTCOME OF A BLEND IS KEPT BY THE STATE OF ITS BODY, AND WHAT IS KNOWN OF A BODY DIES WITH IT.
//!
//! A rounding R3 of the long top front edge of a block 40 x 30 x 10, asked again on another session of the factory
//! (the window's trial, holding the block loaded from its bytes) lands the body the first ask landed; the same edge by
//! its name on a block 2 higher is built afresh, of its own volume. Each holds 40 x 30 x high less a rounding of
//! (9 - 9 pi / 4) mm^2 along 40 mm. A rounding along the seam of a round face, which the kernel builds with the seam
//! moved off and the moved lines glued back, lands a body checked sound as it stands after the glue, and holds no
//! faces made of the body before the glue.
//!
//! The check every blend passes before it lands reads boxes of the result: of the rounding R3 of the block 40 x 30 x 10
//! the box of its poles and the box of the faces it made or trimmed - the surface of R3 and the top and the front it
//! cut back - span the whole block; the block itself, made of its profile, has every face made. A body standing 590 mm
//! past the block is refused as a blend of it, its distance said; the block against itself is taken.
//!
//! `ops/kept.rs::the_store_holds_bodies_within_its_bytes` is not here: the budget of the memory is a constant of
//! `src/memo.rs` with no door to a smaller one.

use std::f64::consts::PI;

use qymcad_kernel_port::{
    Answer, BodyKey, BodyMarks, BoxReading, Combine, Intent, MadeFaces, NameId, PrimitiveShape, Question,
    RefusalReason, Validity, Work,
};
use qymcad_math::Box3;
use qymcad_math::{Length, Point3, Vec3};

use crate::contract::bodies::primitive;
use crate::contract::fixture::block_at;
use crate::contract::fixture::{Ask, Kernel, Lands};
use crate::contract::invariant::Held;
use crate::contract::matrix::fillet;

/// The block.
const BLOCK: u64 = 1;
/// The rounding.
const ROUNDED: u64 = 2;

/// How far two volumes of one rounding may stand apart, as a share.
const SAME_SHARE: f64 = 1e-6;

/// A block 40 x 30 x `high` at the origin landed as `BLOCK`.
fn block(k: &mut Kernel, high: f64) {
    let work = block_at(Vec3 { x: 40.0, y: 30.0, z: high }, Point3::ORIGIN, Combine::NewBody);
    k.apply(Ask::new_body(BLOCK, work)).expect("the block");
}

/// The name of the long top front edge of the block `high` high.
fn top_front(k: &Kernel, high: f64) -> NameId {
    k.edge(BLOCK, Point3 { x: 20.0, y: 0.0, z: high })
}

/// A rounding R3 of the long top front edge of the block `high` high, by its name.
fn rounding(k: &Kernel, high: f64) -> Work {
    fillet(vec![top_front(k, high)], 3.0)
}

/// What a block 40 x 30 x `high` holds with its long top front edge rounded R3, mm^3.
fn rounded_volume(high: f64) -> f64 {
    40.0 * 30.0 * high - (9.0 - PI * 9.0 / 4.0) * 40.0
}

/// What a rounding landed as, as compared: the bits of its volume and the names of its faces in the order of the mesh.
#[derive(Debug, PartialEq)]
struct Outcome {
    /// The bits of the exact volume.
    volume: u64,
    /// The face names.
    faces: Vec<NameId>,
}

/// The rounding of the block `high` high on `k`, landed, and what it came to.
fn rounded(k: &mut Kernel, high: f64) -> Outcome {
    let work = rounding(k, high);
    let landed = k
        .apply(Ask::on(Lands { body: ROUNDED, from: BLOCK }, work, Intent::ChangesFaces))
        .unwrap_or_else(|r| panic!("R3 on the block {high} high refused {:?}", r.reason));
    let faces = landed.built.faces().iter().map(|f| f.name).collect();
    Outcome { volume: k.volume(ROUNDED).to_bits(), faces }
}

#[test]
fn a_rounding_asked_again_of_the_same_block_lands_as_it_came_and_of_a_higher_one_afresh() {
    let mut found = Vec::new();
    let mut document = Kernel::new();
    block(&mut document, 10.0);
    let edge = top_front(&document, 10.0);
    let first = rounded(&mut document, 10.0);
    let want = rounded_volume(10.0);
    let volume = f64::from_bits(first.volume);
    if (volume - want).abs() > SAME_SHARE * want {
        found.push(format!("the rounding holds {volume}, not {want}"));
    }
    // another session of the factory, the block carried through its bytes: as a trial hands it to a build
    let mut trial = document.beside();
    let saved = document.session().save_bodies(&[BodyKey::from_bits(BLOCK)]).expect("the block saved");
    trial.session().load_bodies(&saved).expect("the block loaded");
    let again = rounded(&mut trial, 10.0);
    if again != first {
        found.push(format!("asked again of the same block: {first:?} then {again:?}"));
    }
    // the same edge by its name on a block 2 higher, on the same factory: built afresh
    let mut higher = document.beside();
    block(&mut higher, 12.0);
    let same_name = top_front(&higher, 12.0);
    assert_eq!(same_name, edge, "setup: the edge of the higher block has another name, and the key differs by it");
    let high = rounded(&mut higher, 12.0);
    let want = rounded_volume(12.0);
    let volume = f64::from_bits(high.volume);
    if (volume - want).abs() > SAME_SHARE * want {
        found.push(format!("the rounding of the block 12 high holds {volume}, not {want}: the one 10 high's?"));
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// The cylinder.
const CYLINDER: u64 = 3;
/// The cylinder with a quarter cut out of its foot.
const CUT: u64 = 4;
/// The rounding of the edge of the cut.
const ALONG: u64 = 5;

/// Where the quarter is cut out of the foot.
#[derive(Clone, Copy, Debug)]
enum Quarter {
    /// x 0..10, y -10..0: the upright edge of the cut at (5, 0) stands on the seam line of the round face, the seam
    /// running up from its top.
    AtTheSeam,
    /// The same quarter turned half a turn about the axis, x -10..0, y 0..10: its edge at (-5, 0), far from the seam.
    TurnedHalfATurn,
}

impl Quarter {
    /// The least corner of the block that takes the quarter out, 10 x 10 x 4.
    fn corner(self) -> Point3 {
        match self {
            Quarter::AtTheSeam => Point3 { x: 0.0, y: -10.0, z: 0.0 },
            Quarter::TurnedHalfATurn => Point3 { x: -10.0, y: 0.0, z: 0.0 },
        }
    }

    /// Where the upright edge of the cut on the round face stands along X.
    fn edge_x(self) -> f64 {
        match self {
            Quarter::AtTheSeam => 5.0,
            Quarter::TurnedHalfATurn => -5.0,
        }
    }
}

/// A cylinder R5, 6 high, with `quarter` cut out of its foot 4 high, and the upright edge of the cut on the round face
/// rounded R1: whether the rounding is sound as it stands, and its volume; or what went wrong.
fn rounded_beside_the_seam(quarter: Quarter) -> Result<f64, String> {
    let mut k = Kernel::new();
    let shape = PrimitiveShape::Cylinder { radius: Length::mm(5.0), height: Length::mm(6.0) };
    k.apply(Ask::new_body(CYLINDER, primitive(shape))).map_err(|r| format!("the cylinder: {:?}", r.reason))?;
    let tool = block_at(Vec3 { x: 10.0, y: 10.0, z: 4.0 }, quarter.corner(), Combine::Cut);
    k.apply(Ask::on(Lands { body: CUT, from: CYLINDER }, tool, Intent::RemovesVolumeInside))
        .map_err(|r| format!("the quarter cut: {:?}", r.reason))?;
    let x = quarter.edge_x();
    let edge = k
        .edges(CUT)
        .into_iter()
        .find(|e| {
            !e.edge.is_circular()
                && e.polyline.iter().all(|p| (p.x - x).abs() < 1e-3 && p.y.abs() < 1e-3 && p.z < 4.001)
        })
        .map(|e| e.edge.name)
        .ok_or_else(|| format!("setup: no upright edge of the cut stands at ({x}, 0)"))?;
    let held = Held::read(&mut k, &[CUT]);
    let work = fillet(vec![edge], 1.0);
    k.apply(Ask::on(Lands { body: ALONG, from: CUT }, work, Intent::ChangesFaces))
        .map_err(|r| format!("R1 along the edge refused {:?}", r.reason))?;
    if let Some(changed) = held.changed(&mut k) {
        return Err(changed);
    }
    // asked before the validity question, which marks the body itself
    if let Quarter::AtTheSeam = quarter {
        let want = BodyMarks { checked: Some(Validity::Sound), made_faces: MadeFaces::Unknown };
        let found = k.ask(&Question::Marks { body: BodyKey::from_bits(ALONG) });
        if !matches!(found, Answer::Marks(marks) if marks == want) {
            return Err(format!("the rounding glued after its seam moved holds {found:?}, not {want:?}"));
        }
    }
    match k.ask(&Question::Validity { body: BodyKey::from_bits(ALONG) }) {
        Answer::Validity(Validity::Sound) => Ok(k.volume(ALONG)),
        other @ (Answer::Clashes(_)
        | Answer::FaceAxis(_)
        | Answer::Edges(_)
        | Answer::FaceEdges(_)
        | Answer::BlendChain(_)
        | Answer::EdgeCurvature(_)
        | Answer::BlendRibbon(_)
        | Answer::ChamferLegs(_)
        | Answer::Validity(_)
        | Answer::Volume(_)
        | Answer::Solids(_)
        | Answer::SolidCount(_)
        | Answer::Tolerance(_)
        | Answer::Faces(_)
        | Answer::Kind(_)
        | Answer::Bounds(_)
        | Answer::BlendKept
        | Answer::Marks(_)
        | Answer::ExportMesh(_)) => Err(format!("the rounding, glued, is not sound as it stands: {other:?}")),
    }
}

#[test]
fn a_rounding_along_a_seam_lands_sound_as_it_stands_after_the_glue() {
    let at = rounded_beside_the_seam(Quarter::AtTheSeam);
    let away = rounded_beside_the_seam(Quarter::TurnedHalfATurn);
    match (at, away) {
        (Ok(at), Ok(away)) => {
            assert!((at - away).abs() <= SAME_SHARE * away, "{at} mm^3 at the seam, {away} turned away");
        }
        (at, away) => panic!("at the seam {at:?}; turned away {away:?}"),
    }
}

/// A body standing 590 mm past the block.
const FAR: u64 = 6;

/// A box asked of a body, and what it is the box of.
struct BoxAsked {
    /// What the box is of, as a fault says it.
    what: &'static str,
    /// The body.
    body: u64,
    /// How the box is read.
    reading: BoxReading,
}

/// Whether `found` spans the block 40 x 30 x 10 at the origin within 1e-3 mm.
fn spans_the_block(found: &Answer) -> bool {
    let Answer::Bounds(Box3::Spanned(span)) = found else { return false };
    span.min.distance(Point3::ORIGIN) < 1e-3 && span.max.distance(Point3 { x: 40.0, y: 30.0, z: 10.0 }) < 1e-3
}

#[test]
fn the_boxes_a_blend_is_checked_by_span_the_faces_it_made_and_a_body_far_past_is_refused() {
    let mut k = Kernel::new();
    block(&mut k, 10.0);
    let work = rounding(&k, 10.0);
    k.apply(Ask::on(Lands { body: ROUNDED, from: BLOCK }, work, Intent::ChangesFaces)).expect("R3 on the block");
    let mut faults = Vec::new();
    let boxes = [
        BoxAsked { what: "the faces the rounding made or trimmed", body: ROUNDED, reading: BoxReading::MadeFaces },
        BoxAsked { what: "the poles of the rounding", body: ROUNDED, reading: BoxReading::Poles },
        BoxAsked { what: "the faces the block made", body: BLOCK, reading: BoxReading::MadeFaces },
    ];
    for asked in boxes {
        let found = k.ask(&Question::Bounds { body: BodyKey::from_bits(asked.body), reading: asked.reading });
        if !spans_the_block(&found) {
            faults.push(format!("the box of {} is {found:?}, not the block", asked.what));
        }
    }
    let far = block_at(Vec3 { x: 40.0, y: 30.0, z: 10.0 }, Point3 { x: 590.0, y: 0.0, z: 0.0 }, Combine::NewBody);
    k.apply(Ask::new_body(FAR, far)).expect("setup: the block 590 mm away");
    let kept = |made: u64| Question::BlendKept {
        source: BodyKey::from_bits(BLOCK),
        made: BodyKey::from_bits(made),
        reach: Length::mm(3.0),
    };
    match k.session().ask(&kept(FAR)) {
        Err(refusal) if matches!(refusal.reason, RefusalReason::BlendPastBody { .. }) => {}
        other => faults.push(format!("a body 590 mm past the block, as its blend: {other:?}")),
    }
    if let Err(refusal) = k.session().ask(&kept(BLOCK)) {
        faults.push(format!("the block, as a blend of itself, refused {:?}", refusal.reason));
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
