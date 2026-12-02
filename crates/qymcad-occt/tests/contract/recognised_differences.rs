//! THE BODY BEFORE A CUT AND AFTER IT SHARE ALL BUT THE HOLE, on a cylinder of radius 8 and height 20 made as a
//! primitive and on the same cylinder recognised from its mesh: the common part of the body and a copy of it is the
//! whole body, the body before less the body after is the hole the cut took, and the body after less the body before is
//! nothing. A pattern of features reads what a feature changed through these two differences, so a kernel that sees the
//! two bodies apart refuses the pattern. The cylinder stands turned about its axis by angles that put the seam of its
//! mesh anywhere round it: the band recognised is laid with its seam straight at the zero of its surface's turn.

use std::f64::consts::FRAC_1_SQRT_2;

use qymcad_kernel_port::{
    Answer, BodyKey, BooleanAsk, Combine, Intent, Joining, KernelRefusal, PrimitiveShape, Question, RefusalReason,
    Validity, Work,
};
use qymcad_math::{Angle, Length, Placement, Point3, Rotation3, Unit3, Vec3};

use crate::contract::bodies::recognised;
use crate::contract::fixture::{Ask, Kernel, Lands, block_at};

/// The body before the cut.
const BEFORE: u64 = 1;
/// The cube cut from it.
const CUBE: u64 = 2;
/// The body after the cut.
const AFTER: u64 = 3;
/// The common part of the body before and a copy of it.
const COMMON: u64 = 4;
/// The body before less the body after.
const REMOVED: u64 = 5;
/// The body after less the body before.
const ADDED: u64 = 6;
/// The primitive the recognised body is meshed from.
const MESHED: u64 = 7;

/// The radius of the cylinder, mm.
const RADIUS: f64 = 8.0;
/// The height of the cylinder, mm.
const HEIGHT: f64 = 20.0;

/// The side of the cube centred on the surface, mm: it takes about 4 mm^3 of a body of 4021 mm^3.
const SIDE: f64 = 2.0;

/// How near a measured volume must come to the one it should be, as a share of the body: 0.4 mm^3 here, a tenth of
/// the hole.
const NEAR: f64 = 1e-4;

/// How the cylinder is made.
#[derive(Clone, Copy, Debug)]
enum Made {
    /// As a primitive of the kernel.
    Primitive,
    /// Recognised from the display mesh of that primitive.
    Recognised,
}

/// Where the cube is centred, half of it in the body.
#[derive(Clone, Copy, Debug)]
enum Site {
    /// The middle of the top.
    Top,
    /// The wall at mid-height, on the diagonal between world X and Y.
    Wall,
}

impl Site {
    /// The centre of the cube.
    fn centre(self) -> Point3 {
        match self {
            Site::Top => Point3 { x: 0.0, y: 0.0, z: HEIGHT },
            Site::Wall => Point3 { x: RADIUS * FRAC_1_SQRT_2, y: RADIUS * FRAC_1_SQRT_2, z: HEIGHT / 2.0 },
        }
    }
}

/// What was measured of one cut, mm^3.
#[derive(Debug)]
struct Measured {
    before: f64,
    after: f64,
    sound_before: Validity,
    sound_after: Validity,
    /// The common part of the body before and a copy of it.
    common: f64,
    /// The body before less the body after.
    removed: f64,
    /// The body after less the body before.
    added: f64,
}

/// The words of a refusal of `what`.
fn said(what: &'static str) -> impl Fn(KernelRefusal) -> String {
    move |refusal| format!("{what} refused: {:?}", refusal.reason)
}

/// The turns of the cylinder about its axis, deg: the seam of its mesh at the X axis, a little and far round from it.
const TURNS: [f64; 4] = [0.0, 37.0, 151.0, 263.0];

/// The cylinder turned `turn` deg about its axis.
fn cylinder(turn: f64) -> Work {
    let placement = Placement { rotation: Rotation3::about(Unit3::Z, Angle::degrees(turn)), shift: Vec3::ZERO };
    Work::Primitive(qymcad_kernel_port::PrimitiveAsk {
        shape: PrimitiveShape::Cylinder { radius: Length::mm(RADIUS), height: Length::mm(HEIGHT) },
        placement,
        combine: Combine::NewBody,
    })
}

/// How the cylinder is made and how far it is turned.
#[derive(Clone, Copy, Debug)]
struct Case {
    made: Made,
    turn: f64,
    site: Site,
}

/// The cylinder landed as [`BEFORE`], made and turned as `case` says.
fn made_as(k: &mut Kernel, case: Case) -> Result<(), String> {
    match case.made {
        Made::Primitive => k.apply(Ask::new_body(BEFORE, cylinder(case.turn))).map(drop).map_err(said("the cylinder")),
        Made::Recognised => {
            let landed = k.apply(Ask::new_body(MESHED, cylinder(case.turn))).map_err(said("the cylinder"))?;
            let mesh = landed.built.mesh().clone();
            k.apply(Ask { intent: Intent::ChangesFaces, ..Ask::new_body(BEFORE, recognised(mesh)) })
                .map(drop)
                .map_err(said("the recognition"))
        }
    }
}

/// The volume a boolean of `lands.from` with `tool` left, mm^3; refused as empty or as nothing in common, nought.
fn left(k: &mut Kernel, lands: Lands, tool: u64, joining: Joining) -> Result<f64, String> {
    let work = Work::Boolean(BooleanAsk { tool: BodyKey::from_bits(tool), joining, carry: Placement::IDENTITY });
    match k.apply(Ask::on(lands, work, Intent::ChangesFaces)) {
        Ok(_) => Ok(k.volume(lands.body)),
        Err(refusal) if matches!(refusal.reason, RefusalReason::EmptyResult | RefusalReason::NothingInCommon) => {
            Ok(0.0)
        }
        Err(refusal) => Err(format!("a boolean {joining:?} refused: {:?}", refusal.reason)),
    }
}

/// Whether `body` is sound.
fn validity(k: &Kernel, body: u64) -> Result<Validity, String> {
    let answer = k.ask(&Question::Validity { body: BodyKey::from_bits(body) });
    if let Answer::Validity(v) = answer { Ok(v) } else { Err(format!("a validity question answered {answer:?}")) }
}

/// The cylinder made and turned as `case` says, the cube at its site cut from it, and the three booleans measured.
fn measure(k: &mut Kernel, case: Case) -> Result<Measured, String> {
    made_as(k, case)?;
    let half = SIDE / 2.0;
    let corner = case.site.centre() - Vec3 { x: half, y: half, z: half };
    let cube = block_at(Vec3 { x: SIDE, y: SIDE, z: SIDE }, corner, Combine::NewBody);
    k.apply(Ask::new_body(CUBE, cube)).map_err(said("the cube"))?;
    let cut =
        Work::Boolean(BooleanAsk { tool: BodyKey::from_bits(CUBE), joining: Joining::Cut, carry: Placement::IDENTITY });
    k.apply(Ask::on(Lands { body: AFTER, from: BEFORE }, cut, Intent::RemovesVolumeInside)).map_err(said("the cut"))?;
    Ok(Measured {
        before: k.volume(BEFORE),
        after: k.volume(AFTER),
        sound_before: validity(k, BEFORE)?,
        sound_after: validity(k, AFTER)?,
        common: left(k, Lands { body: COMMON, from: BEFORE }, BEFORE, Joining::Intersect)?,
        removed: left(k, Lands { body: REMOVED, from: BEFORE }, AFTER, Joining::Cut)?,
        added: left(k, Lands { body: ADDED, from: AFTER }, BEFORE, Joining::Cut)?,
    })
}

/// What is wrong with `m`.
fn wrong(m: &Measured) -> Vec<String> {
    let room = NEAR * m.before;
    let hole = m.before - m.after;
    let mut faults = Vec::new();
    if m.sound_before != Validity::Sound || m.sound_after != Validity::Sound {
        faults.push(format!("the body before is {:?}, after {:?}", m.sound_before, m.sound_after));
    }
    if (m.common - m.before).abs() > room {
        faults.push(format!("the body and its copy share {:.4} of {:.4} mm^3", m.common, m.before));
    }
    if (m.removed - hole).abs() > room {
        faults.push(format!("before less after is {:.4} mm^3, the hole {hole:.4}", m.removed));
    }
    if m.added > room {
        faults.push(format!("after less before is {:.4} mm^3 of {:.4}, not nothing", m.added, m.after));
    }
    faults
}

#[test]
fn the_body_before_a_cut_and_after_it_share_all_but_the_hole_made_as_a_primitive_or_recognised_from_a_mesh() {
    let mut faults = Vec::new();
    for made in [Made::Primitive, Made::Recognised] {
        for turn in TURNS {
            for site in [Site::Top, Site::Wall] {
                let case = Case { made, turn, site };
                let mut k = Kernel::new();
                match measure(&mut k, case) {
                    Ok(m) => faults.extend(wrong(&m).into_iter().map(|why| format!("{case:?}: {why}; {m:?}"))),
                    Err(why) => faults.push(format!("{case:?}: {why}")),
                }
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
