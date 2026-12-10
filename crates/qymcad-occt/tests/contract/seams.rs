//! THE SEAM ROUND TRIP: a quarter cut out of a round body next to the seam of its round faces leaves an edge of the cut
//! lying on the seam, the seam running on from its end; the same quarter turned half a turn about the axis leaves its
//! edge far from the seam. The two bodies are one body turned, so every blend of that edge answers alike on both:
//! built, of one volume. Every round surface (cylinder, cone, sphere, torus, a tube revolved from a rectangle, a ring
//! revolved from a circle - a surface of revolution closed round both of its parameters) x every
//! blend (a rounding, a bevel of one leg and of two, a rounding of every edge).
//!
//! Reported behaviour: of eight edges of a symmetric part one would not take any radius, the seam of the round corner
//! beside it running up from its end.

use std::f64::consts::TAU;

use qymcad_curve2::wire::encode_curves;
use qymcad_curve2::{Arc2, Curve, Sweep};
use qymcad_kernel_port::{
    Answer, BodyKey, ChamferAsk, ChamferSize, Combine, EdgeChoice, FilletAsk, FilletRadius, Intent, NameId,
    PrimitiveAsk, PrimitiveShape, Profiles, Question, ReferenceFace, RevolveAsk, RevolveTurn, Validity, Way, Work,
};
use qymcad_math::{Angle, AxisLine, Frame3, Length, Placement, Point2, Point3, Span2, Unit3};

use super::fixture::{Ask, Kernel, Lands, rectangle};
use super::invariant::Held;

/// The round body.
const ROUND: u64 = 1;
/// The body with its quarter cut out.
const CUT: u64 = 2;
/// The blend.
const BLENDED: u64 = 3;

/// How far the two blends of one edge may stand apart, as a share of the volume: they are one body turned.
pub(crate) const SAME_VOLUME: f64 = 1e-6;
/// How far two blends that meet three at a corner may stand apart, as a share of the volume: the kernel fills such a
/// corner with a patch whose shape follows the order of its three sides, and the order follows where the seam and the
/// edges stand. Every edge of the cone rounded R0.3, laid eight ways about its axis, spanned 1.59e-3 of 229.42 mm^3
/// (6.9e-6), on corner patches of 0.58 mm^2 in all; the long strips of the same bodies agreed to 1e-6.
pub(crate) const CORNER_FILL: f64 = 1e-5;

/// Where the quarter is cut out.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Quarter {
    /// x > 0, y < 0: its face in the plane y = 0 lies on the seam.
    AtTheSeam,
    /// x < 0, y > 0: the same quarter turned half a turn, far from the seam.
    TurnedHalfATurn,
}

impl Quarter {
    /// The way along X the edge of the cut on the line y = 0 runs from the axis.
    pub(crate) fn sign(self) -> f64 {
        match self {
            Quarter::AtTheSeam => 1.0,
            Quarter::TurnedHalfATurn => -1.0,
        }
    }

    /// The least corner of the block that takes the quarter out, a block of 40 x 40 x 80.
    pub(crate) fn corner(self) -> Point3 {
        match self {
            Quarter::AtTheSeam => Point3 { x: 0.0, y: -40.0, z: -40.0 },
            Quarter::TurnedHalfATurn => Point3 { x: -40.0, y: 0.0, z: -40.0 },
        }
    }
}

/// A round body about the world Z axis.
pub(crate) struct Round {
    /// The name a fault is told under.
    pub(crate) name: &'static str,
    /// The shape.
    pub(crate) work: fn() -> Work,
}

/// A primitive at the origin.
fn primitive(shape: PrimitiveShape) -> Work {
    Work::Primitive(PrimitiveAsk { shape, placement: Placement::IDENTITY, combine: Combine::NewBody })
}

/// The bodies.
pub(crate) fn rounds() -> Vec<Round> {
    vec![
        Round {
            name: "a cylinder",
            work: || primitive(PrimitiveShape::Cylinder { radius: Length::mm(5.0), height: Length::mm(6.0) }),
        },
        Round {
            name: "a cone",
            work: || {
                primitive(PrimitiveShape::Cone {
                    bottom: Length::mm(5.0),
                    top: Length::mm(3.0),
                    height: Length::mm(6.0),
                })
            },
        },
        Round { name: "a sphere", work: || primitive(PrimitiveShape::Sphere { radius: Length::mm(5.0) }) },
        Round {
            name: "a torus",
            work: || primitive(PrimitiveShape::Torus { ring: Length::mm(10.0), tube: Length::mm(3.0) }),
        },
        Round {
            name: "a tube revolved from a rectangle",
            work: || {
                let side = Frame3 { origin: Point3::ORIGIN, x: Unit3::X, y: Unit3::Z };
                let ring = rectangle(Span2 { min: Point2 { x: 2.0, y: 0.0 }, max: Point2 { x: 5.0, y: 6.0 } });
                Work::Revolve(RevolveAsk {
                    profiles: Profiles { plane: side, regions: vec![ring] },
                    axis: AxisLine { origin: Point3::ORIGIN, direction: Unit3::Z },
                    turn: RevolveTurn { angle: Angle::radians(TAU), way: Way::Forward },
                    combine: Combine::NewBody,
                })
            },
        },
        Round {
            name: "a ring revolved from a circle",
            work: || {
                let side = Frame3 { origin: Point3::ORIGIN, x: Unit3::X, y: Unit3::Z };
                let circle = Curve::Round(Arc2 {
                    centre: Point2 { x: 10.0, y: 0.0 },
                    radius: 3.0,
                    start: Angle::ZERO,
                    sweep: Sweep::Whole,
                });
                Work::Revolve(RevolveAsk {
                    profiles: Profiles { plane: side, regions: vec![encode_curves(&[circle])] },
                    axis: AxisLine { origin: Point3::ORIGIN, direction: Unit3::Z },
                    turn: RevolveTurn { angle: Angle::radians(TAU), way: Way::Forward },
                    combine: Combine::NewBody,
                })
            },
        },
    ]
}

/// A blend of the edge on the line of the cut.
pub(crate) struct Blend {
    /// The name a fault is told under.
    pub(crate) name: &'static str,
    /// The work on the edge.
    pub(crate) work: fn(NameId) -> Work,
    /// How far the blend at the seam and turned away may stand apart, as a share of the volume.
    pub(crate) same: f64,
}

/// The blends.
pub(crate) fn blends() -> Vec<Blend> {
    vec![
        Blend {
            name: "a rounding R0.5",
            work: |edge| {
                Work::Fillet(FilletAsk {
                    spans: Vec::new(),
                    partial: qymcad_kernel_port::FilletPartial::Whole,
                    overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                    edges: EdgeChoice::Named { edges: vec![edge] },
                    radius: FilletRadius::Constant { radius: Length::mm(0.5) },
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::FilletCorner::Ball,
                    section: qymcad_kernel_port::FilletSection::Circular,
                    turned: Vec::new(),
                })
            },
            same: SAME_VOLUME,
        },
        Blend {
            name: "a bevel of 0.5",
            work: |edge| {
                Work::Chamfer(ChamferAsk {
                    overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                    edges: EdgeChoice::Named { edges: vec![edge] },
                    size: ChamferSize::Equal { leg: Length::mm(0.5) },
                    sets: Vec::new(),
                    turned: Vec::new(),
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::ChamferCorner::Flat,
                    partial: qymcad_kernel_port::FilletPartial::Whole,
                    spans: Vec::new(),
                })
            },
            same: SAME_VOLUME,
        },
        Blend {
            name: "a bevel of 0.5 by 0.3",
            work: |edge| {
                Work::Chamfer(ChamferAsk {
                    overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                    edges: EdgeChoice::Named { edges: vec![edge] },
                    size: ChamferSize::TwoLegs {
                        first: Length::mm(0.5),
                        second: Length::mm(0.3),
                        from: ReferenceFace::FirstSide,
                    },
                    sets: Vec::new(),
                    turned: Vec::new(),
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::ChamferCorner::Flat,
                    partial: qymcad_kernel_port::FilletPartial::Whole,
                    spans: Vec::new(),
                })
            },
            same: SAME_VOLUME,
        },
        Blend {
            name: "every edge rounded R0.3",
            work: |_| {
                Work::Fillet(FilletAsk {
                    spans: Vec::new(),
                    partial: qymcad_kernel_port::FilletPartial::Whole,
                    overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                    edges: EdgeChoice::Every,
                    radius: FilletRadius::Constant { radius: Length::mm(0.3) },
                    chain: qymcad_kernel_port::ChainReach::Tangent,
                    corner: qymcad_kernel_port::FilletCorner::Ball,
                    section: qymcad_kernel_port::FilletSection::Circular,
                    turned: Vec::new(),
                })
            },
            same: CORNER_FILL,
        },
    ]
}

/// What a blend made of a body: its volume, how many faces it has, and whether the kernel finds it sound. Its edges are
/// not counted: the round face of the body turned holds its seam as an edge of its own, the face cut at the seam does
/// not.
#[derive(Debug, Clone, Copy)]
struct Made {
    volume: f64,
    faces: usize,
    sound: bool,
}

/// What `blend` makes of `round` with `quarter` cut out, or why not.
fn blended(round: &Round, quarter: Quarter, blend: &Blend) -> Result<Made, String> {
    let mut k = Kernel::new();
    k.apply(Ask::new_body(ROUND, (round.work)())).map_err(|r| format!("not built: {:?}", r.reason))?;
    let tool = crate::contract::fixture::block_at(
        qymcad_math::Vec3 { x: 40.0, y: 40.0, z: 80.0 },
        quarter.corner(),
        Combine::Cut,
    );
    k.apply(Ask::on(Lands { body: CUT, from: ROUND }, tool, Intent::RemovesVolumeInside))
        .map_err(|r| format!("the quarter was not cut: {:?}", r.reason))?;
    let sign = quarter.sign();
    let edge = k
        .edges(CUT)
        .into_iter()
        .filter(|e| e.edge.middle.y.abs() < 1e-3 && sign * e.edge.middle.x > 0.1)
        .max_by(|a, b| (sign * a.edge.middle.x).total_cmp(&(sign * b.edge.middle.x)))
        .map(|e| e.edge.name)
        .ok_or_else(|| String::from("no edge of the cut on the line y = 0"))?;
    let held = Held::read(&mut k, &[CUT]);
    let blended = k
        .apply(Ask::on(Lands { body: BLENDED, from: CUT }, (blend.work)(edge), Intent::ChangesFaces))
        .map_err(|r| format!("refused {:?}; noted {:?}", r.reason, k.notes()));
    // the seam is moved on a copy: the body the blend read stays byte for byte, whether it built or not
    if let Some(changed) = held.changed(&mut k) {
        return Err(changed);
    }
    blended?;
    let validity = k.ask(&Question::Validity { body: BodyKey::from_bits(BLENDED) });
    Ok(Made {
        volume: k.volume(BLENDED),
        faces: k.faces(BLENDED).len(),
        sound: matches!(validity, Answer::Validity(Validity::Sound)),
    })
}

/// The blend at the seam and the same blend on the body turned away from it.
struct TwoWays {
    at: Made,
    away: Made,
}

/// What is wrong of the blend at the seam against the one turned away: their volumes differ past `same` of it, the
/// pieces a moved seam cut a face into are not glued back (more faces than the body turned has), or one is not
/// sound.
fn told_apart(both: &TwoWays, same: f64) -> Option<String> {
    let TwoWays { at, away } = both;
    let volume = (at.volume - away.volume).abs() > same * away.volume.abs();
    let pieces = at.faces != away.faces;
    (volume || pieces || !at.sound || !away.sound).then(|| format!("at the seam {at:?}, turned away {away:?}"))
}

/// Every blend on the seam answers as on the body turned half a turn: of one volume, of as many faces - the pieces the
/// seam moved to blend cut its face into are glued back - and sound.
#[test]
fn every_blend_on_the_seam_of_every_round_surface_answers_as_the_same_blend_turned_half_a_turn() {
    let mut faults = Vec::new();
    for round in rounds() {
        for blend in blends() {
            let what = format!("{}, {}", round.name, blend.name);
            let at = blended(&round, Quarter::AtTheSeam, &blend);
            let away = blended(&round, Quarter::TurnedHalfATurn, &blend);
            match at.and_then(|at| away.map(|away| told_apart(&TwoWays { at, away }, blend.same))) {
                Ok(None) => {}
                Ok(Some(fault)) => faults.push(format!("{what}: {fault}")),
                Err(why) => faults.push(format!("{what}: {why}")),
            }
        }
    }
    assert!(faults.is_empty(), "blends on the seam that answer otherwise than turned away:\n{}", faults.join("\n"));
}
