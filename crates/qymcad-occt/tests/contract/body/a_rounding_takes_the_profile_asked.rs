//! A ROUNDING TAKES THE PROFILE ASKED: the top front edge of a block of 10 rounded R2 with each curve across it - the
//! arc, a conic of shoulder 0.3, 0.5 and 0.7, and the curve continuous in curvature - lands sound, takes off the
//! square of its radius times the share its curve cuts off the corner, and bends across the line where it meets the
//! top face by that curve's own curvature at its end: 1/R for the arc, 1 / (2 w^2 R) for a conic of middle weight
//! w = rho / (1 - rho), nothing for the curve continuous in curvature - the face flows into it with no step. One
//! kernel builds the whole table: its memory of blends answers no curve with the body another built.

use std::f64::consts::PI;

use qymcad_kernel_port::{
    Answer, BodyKey, ChainReach, Combine, EdgeChoice, FilletAsk, FilletCorner, FilletRadius, FilletSection, Intent,
    LandingNote, PieceCount, PiecesTaken, PrimitiveAsk, PrimitiveShape, Question, RadiusAt, SolidIndex, SplitAsk,
    TakeSolidAsk, Validity, Work,
};
use qymcad_math::{Length, Placement, Plane, Point3, Relative, Unit3, Vec3};

use super::super::measure::the_curvature_across_an_edge_is_each_faces_own::across_edge;
use crate::contract::fixture::{Ask, Kernel, Lands, Rod, TeeAt, block_at, rod_at, tee};

/// The block.
const BODY: u64 = 1;
/// The block rounded.
const ROUNDED: u64 = 2;
/// The radius of the rounding.
const RADIUS: f64 = 2.0;
/// The side of the block.
const SIDE: f64 = 10.0;
/// How far the volume of a rounding may stand from the area of its curve swept along the edge, mm^3: the surface
/// across the edge is the exact curve, its run along the edge an approximation (measured within 3e-5 on NURBS faces).
const VOLUME_WITHIN: f64 = 1e-4;
/// How far the curvature across the line of touch may stand from the curve's own at its end, 1/mm.
const BEND_WITHIN: f64 = 1e-4;

/// A curve across the rounding, with the share of the square of the radius it cuts off a right-angled corner and its
/// curvature at its ends for a radius of one.
struct Profile {
    /// The curve asked.
    section: FilletSection,
    /// The area between the corner and the curve of unit legs (the conics: closed form; the quartic: its Green
    /// integral, 0.854829 / 4 at R2 by the stand of the fork's section).
    share: f64,
    /// The curvature at its ends times the radius.
    bend: f64,
}

/// The middle weight of a conic of shoulder `rho`.
fn weight(rho: f64) -> f64 {
    rho / (1.0 - rho)
}

/// The area between the corner and a conic of unit legs at a right angle and middle weight `w`: the triangle of the
/// legs, a half, less the segment between the chord and the conic - a half of w / (1 - w^2) (acos w / sqrt (1 - w^2) -
/// w) under 1 (the arc, w = 0.7071: pi/4 - 1/2), two thirds of the triangle at 1 (the parabola), the same with acosh
/// and the signs turned over it.
fn conic_share(w: f64) -> f64 {
    let segment = if (w - 1.0).abs() < 1e-12 {
        1.0 / 3.0
    } else if w < 1.0 {
        let s = (1.0 - w * w).sqrt();
        0.5 * w / (1.0 - w * w) * (w.acos() / s - w)
    } else {
        let s = (w * w - 1.0).sqrt();
        0.5 * w / (w * w - 1.0) * (w - w.acosh() / s)
    };
    0.5 - segment
}

/// The profiles of the table.
fn profiles() -> Vec<Profile> {
    let conic = |rho: f64| Profile {
        section: FilletSection::Conic { rho: Relative { share: rho } },
        share: conic_share(weight(rho)),
        bend: 1.0 / (2.0 * weight(rho) * weight(rho)),
    };
    vec![
        Profile { section: FilletSection::Circular, share: 1.0 - PI / 4.0, bend: 1.0 },
        conic(0.3),
        conic(0.5),
        conic(0.7),
        Profile { section: FilletSection::CurvatureContinuous, share: 0.854_829 / 4.0, bend: 0.0 },
    ]
}

#[test]
fn a_rounding_takes_the_profile_asked_its_volume_and_its_bend_at_the_faces() {
    let mut off = Vec::new();
    // one kernel for the whole table: the memory of blends it keeps across the profiles must not answer one curve with
    // the body another built on the same edge at the same radius
    let mut k = Kernel::new();
    k.block(BODY, SIDE, Point3::ORIGIN);
    let edge = k.edge(BODY, Point3 { x: 5.0, y: 0.0, z: SIDE });
    for profile in profiles() {
        let work = Work::Fillet(FilletAsk {
            edges: EdgeChoice::Named { edges: vec![edge] },
            radius: FilletRadius::Constant { radius: Length::mm(RADIUS) },
            chain: ChainReach::Asked,
            corner: FilletCorner::Ball,
            section: profile.section,
        });
        if let Err(refused) = k.apply(Ask::on(Lands { body: ROUNDED, from: BODY }, work, Intent::ChangesFaces)) {
            off.push(format!("{:?}: refused {:?}", profile.section, refused.reason));
            continue;
        }
        let sound = matches!(
            k.ask(&Question::Validity { body: BodyKey::from_bits(ROUNDED) }),
            Answer::Validity(Validity::Sound)
        );
        let want = SIDE * SIDE * SIDE - SIDE * RADIUS * RADIUS * profile.share;
        let got = k.volume(ROUNDED);
        // the line where the rounding meets the top face, its radius in from the front
        let line = k.edge(ROUNDED, Point3 { x: 5.0, y: RADIUS, z: SIDE });
        let bends: Vec<f64> = across_edge(&k, ROUNDED, line)
            .iter()
            .map(|s| if s.first.curvature.abs() > s.second.curvature.abs() { s.first } else { s.second })
            .map(|face| face.curvature.abs())
            .collect();
        let bend = profile.bend / RADIUS;
        if !sound
            || (got - want).abs() > VOLUME_WITHIN
            || bends.is_empty()
            || bends.iter().any(|b| (b - bend).abs() > BEND_WITHIN)
        {
            off.push(format!(
                "{:?}: sound {sound}, {got} mm^3 not {want}, bends {bends:?} not {bend}",
                profile.section
            ));
        }
    }
    assert!(off.is_empty(), "the roundings did not take their profiles: {off:#?}");
}

/// A way a rounding is sized, for [`a_rounding_keeps_its_profile_on_every_way_it_is_sized`].
#[derive(Clone, Copy, Debug)]
enum Sized {
    /// A chord across the right angle of the block, the width of the rounding of [`RADIUS`].
    Chord,
    /// [`RADIUS`] set at both ends of the edge: a law of the radius, constant.
    AtVertices,
}

/// The curves of the ways' table: the parabola and the curve continuous in curvature.
fn sized_profiles() -> Vec<Profile> {
    profiles().into_iter().filter(|p| !matches!(p.section, FilletSection::Circular)).collect()
}

/// EVERY WAY A ROUNDING IS SIZED KEEPS ITS PROFILE: the top front edge of the block rounded with a conic and with the
/// curve continuous in curvature, sized by a chord of 2 sqrt 2 across its right angle and by a radius of 2 at both its
/// ends, takes off what the same curve at the radius takes; an edge of a tee of two cylinders of R5 rounded R2 with
/// either curve runs out where the crossing goes on from it and lands sound.
#[test]
fn a_rounding_keeps_its_profile_on_every_way_it_is_sized() {
    let mut off = Vec::new();
    let mut k = Kernel::new();
    k.block(BODY, SIDE, Point3::ORIGIN);
    let edge = k.edge(BODY, Point3 { x: 5.0, y: 0.0, z: SIDE });
    for profile in sized_profiles() {
        for sized in [Sized::Chord, Sized::AtVertices] {
            let radius = match sized {
                Sized::Chord => FilletRadius::Chord { width: Length::mm(RADIUS * std::f64::consts::SQRT_2) },
                Sized::AtVertices => FilletRadius::AtVertices {
                    default: Length::mm(RADIUS),
                    at: [0.0, SIDE]
                        .iter()
                        .map(|x| RadiusAt { at: Point3 { x: *x, y: 0.0, z: SIDE }, radius: Length::mm(RADIUS) })
                        .collect(),
                },
            };
            let work = Work::Fillet(FilletAsk {
                edges: EdgeChoice::Named { edges: vec![edge] },
                radius,
                chain: ChainReach::Asked,
                corner: FilletCorner::Ball,
                section: profile.section,
            });
            let want = SIDE * SIDE * SIDE - SIDE * RADIUS * RADIUS * profile.share;
            match k.apply(Ask::on(Lands { body: ROUNDED, from: BODY }, work, Intent::ChangesFaces)) {
                Ok(_) if (k.volume(ROUNDED) - want).abs() <= VOLUME_WITHIN => {}
                Ok(_) => off.push(format!("{:?} {sized:?}: {} mm^3 not {want}", profile.section, k.volume(ROUNDED))),
                Err(refused) => off.push(format!("{:?} {sized:?}: refused {:?}", profile.section, refused.reason)),
            }
        }
        let mut t = Kernel::new();
        let at = tee(&mut t, TeeAt { upright: BODY + 10, tee: BODY });
        let work = Work::Fillet(FilletAsk {
            edges: EdgeChoice::Named { edges: vec![t.edge(BODY, at)] },
            radius: FilletRadius::Constant { radius: Length::mm(RADIUS) },
            chain: ChainReach::Asked,
            corner: FilletCorner::Ball,
            section: profile.section,
        });
        match t.apply(Ask::on(Lands { body: ROUNDED, from: BODY }, work, Intent::ChangesFaces)) {
            Ok(landed) if landed.notes.iter().any(|n| matches!(n, LandingNote::RanOut { .. })) => {
                let sound = matches!(
                    t.ask(&Question::Validity { body: BodyKey::from_bits(ROUNDED) }),
                    Answer::Validity(Validity::Sound)
                );
                if !sound {
                    off.push(format!("{:?} on the tee: run out, not sound", profile.section));
                }
            }
            other => off.push(format!(
                "{:?} on the tee: {:?}, not run out",
                profile.section,
                other.map(|l| l.notes).map_err(|r| r.reason)
            )),
        }
    }
    assert!(off.is_empty(), "the roundings did not keep their profiles: {off:#?}");
}

/// A curve across the rounding of the boss and the material the kernel's stand of the same body adds with it, mm^3.
struct Stood {
    /// The curve.
    section: FilletSection,
    /// What it adds.
    adds: f64,
}

/// How far the material a rounding of the boss adds may stand from the stand's, mm^3: the stand measures to 1e-9 of
/// the volume, the door face by face; the two met within 2e-4.
const STAND_WITHIN: f64 = 1e-3;

/// The plate under the boss.
const PLATE: u64 = 20;
/// The plate with its boss.
const BOSSED: u64 = 21;

/// ONTO AN EDGE OF THE BODY: a boss of R5 on a plate 40 x 40 x 5 stands 1 in from the plate's front edge; its base
/// rounded R2 runs onto that edge, where the rounding rolls along the edge instead of the plate's top. Every curve lands
/// sound there and adds the material the kernel's own build of the same body adds - measured on its stand: the conic
/// of 0.3 37.4112 mm^3, the arc 28.0975, the conics of 0.5 22.1516 and of 0.7 10.4334, the curve continuous in
/// curvature 27.9873 - the order of their shoulders as across a right angle.
#[test]
fn a_rounding_running_onto_an_edge_keeps_its_profile() {
    let mut k = Kernel::new();
    k.apply(Ask::new_body(PLATE, block_at(Vec3 { x: 40.0, y: 40.0, z: 5.0 }, Point3::ORIGIN, Combine::NewBody)))
        .expect("the plate");
    let boss = rod_at(Rod { radius: 5.0, height: 10.0 }, Point3 { x: 20.0, y: 6.0, z: 5.0 }, Combine::Add);
    k.apply(Ask::on(Lands { body: BOSSED, from: PLATE }, boss, Intent::AddsVolume)).expect("the boss");
    // the base circle at the back of the boss, away from its seam, whose end is on the circle at (25, 6, 5) too
    let base = k.edge(BOSSED, Point3 { x: 20.0, y: 11.0, z: 5.0 });
    let before = k.volume(BOSSED);
    let mut off = Vec::new();
    let sections = [
        Stood { section: FilletSection::Conic { rho: Relative { share: 0.3 } }, adds: 37.4112 },
        Stood { section: FilletSection::Circular, adds: 28.0975 },
        Stood { section: FilletSection::Conic { rho: Relative { share: 0.5 } }, adds: 22.1516 },
        Stood { section: FilletSection::Conic { rho: Relative { share: 0.7 } }, adds: 10.4334 },
        Stood { section: FilletSection::CurvatureContinuous, adds: 27.9873 },
    ];
    for Stood { section, adds } in sections {
        let work = Work::Fillet(FilletAsk {
            edges: EdgeChoice::Named { edges: vec![base] },
            radius: FilletRadius::Constant { radius: Length::mm(RADIUS) },
            chain: ChainReach::Asked,
            corner: FilletCorner::Ball,
            section,
        });
        match k.apply(Ask::on(Lands { body: ROUNDED, from: BOSSED }, work, Intent::ChangesFaces)) {
            Ok(_) => {
                let sound = matches!(
                    k.ask(&Question::Validity { body: BodyKey::from_bits(ROUNDED) }),
                    Answer::Validity(Validity::Sound)
                );
                if !sound {
                    off.push(format!("{section:?}: not sound"));
                }
                let got = k.volume(ROUNDED) - before;
                if (got - adds).abs() > STAND_WITHIN {
                    off.push(format!("{section:?}: adds {got} mm^3, not {adds}"));
                }
            }
            Err(refused) => off.push(format!("{section:?}: refused {:?}", refused.reason)),
        }
    }
    assert!(off.is_empty(), "the roundings onto the plate's edge: {off:#?}");
}

/// The ball the half ball is cut from.
const BALL: u64 = 30;
/// The halves of the ball.
const HALVES: u64 = 31;
/// The half ball.
const HALF: u64 = 32;
/// The radius of the ball.
const BALL_RADIUS: f64 = 5.0;
/// How far the bend of a rounding continuous in curvature may stand from its curved face's across their line of
/// touch, 1/mm: the approximation of the rounding along its edge, measured within 3e-8 on this ball.
const FACE_BEND_WITHIN: f64 = 1e-4;

/// A curve across the rounding of the half ball and its bend where it meets the ball, 1/mm.
struct AtTheBall {
    /// The curve.
    section: FilletSection,
    /// Its bend at the ball.
    bend: f64,
}

/// A CURVE CONTINUOUS IN CURVATURE BENDS AS ITS CURVED FACE DOES: the equator of half a ball of R5 rounded R1 meets
/// the ball along a circle where the ball bends 1/5 across it; the curve continuous in curvature bends there by the
/// same 1/5, the arc by its own 1/1 - the step the curve continuous in curvature takes away.
#[test]
fn a_rounding_continuous_in_curvature_bends_as_its_curved_face_does() {
    let mut off = Vec::new();
    let rows = [
        AtTheBall { section: FilletSection::CurvatureContinuous, bend: 1.0 / BALL_RADIUS },
        AtTheBall { section: FilletSection::Circular, bend: 1.0 },
    ];
    for AtTheBall { section, bend: want } in rows {
        let mut k = Kernel::new();
        let ball = PrimitiveShape::Sphere { radius: Length::mm(BALL_RADIUS) };
        k.apply(Ask::new_body(
            BALL,
            Work::Primitive(PrimitiveAsk { shape: ball, placement: Placement::IDENTITY, combine: Combine::NewBody }),
        ))
        .expect("the ball");
        let split = Work::SplitBody(SplitAsk { plane: Plane { origin: Point3::ORIGIN, normal: Unit3::Z } });
        k.apply(Ask::on(Lands { body: HALVES, from: BALL }, split, Intent::SplitsInto { pieces: PieceCount::of(2) }))
            .expect("the split");
        let half = Work::TakeSolid(TakeSolidAsk { solid: SolidIndex { index: 0 }, pieces: PiecesTaken::AsCarried });
        k.apply(Ask::on(Lands { body: HALF, from: HALVES }, half, Intent::ChangesFaces)).expect("the half");
        let equator = k.edge(HALF, Point3 { x: 0.0, y: -BALL_RADIUS, z: 0.0 });
        let work = Work::Fillet(FilletAsk {
            edges: EdgeChoice::Named { edges: vec![equator] },
            radius: FilletRadius::Constant { radius: Length::mm(1.0) },
            chain: ChainReach::Asked,
            corner: FilletCorner::Ball,
            section,
        });
        if let Err(refused) = k.apply(Ask::on(Lands { body: ROUNDED, from: HALF }, work, Intent::ChangesFaces)) {
            off.push(format!("{section:?}: refused {:?}", refused.reason));
            continue;
        }
        // the line where the rounding meets the ball: of its edges, the one whose one face bends 1/5 across it
        let bends: Vec<f64> = k
            .edges(ROUNDED)
            .iter()
            .flat_map(|edge| across_edge(&k, ROUNDED, edge.edge.name))
            .filter_map(|s| {
                let on_the_ball = |k: f64| (k.abs() - 1.0 / BALL_RADIUS).abs() < FACE_BEND_WITHIN;
                if on_the_ball(s.first.curvature) {
                    Some(s.second.curvature.abs())
                } else if on_the_ball(s.second.curvature) {
                    Some(s.first.curvature.abs())
                } else {
                    None
                }
            })
            .collect();
        if bends.is_empty() || bends.iter().any(|b| (b - want).abs() > FACE_BEND_WITHIN.max(1e-3 * want)) {
            off.push(format!("{section:?}: the rounding bends {bends:?} at the ball, not {want}"));
        }
    }
    assert!(off.is_empty(), "{off:#?}");
}
