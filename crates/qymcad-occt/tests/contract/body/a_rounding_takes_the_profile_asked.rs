//! A ROUNDING TAKES THE PROFILE ASKED: the top front edge of a block of 10 rounded R2 with each curve across it - the
//! arc, a conic of shoulder 0.3, 0.5 and 0.7, and the curve continuous in curvature - lands sound, takes off the
//! square of its radius times the share its curve cuts off the corner, and bends across the line where it meets the
//! top face by that curve's own curvature at its end: 1/R for the arc, 1 / (2 w^2 R) for a conic of middle weight
//! w = rho / (1 - rho), nothing for the curve continuous in curvature - the face flows into it with no step. One
//! kernel builds the whole table: its memory of blends answers no curve with the body another built.

use std::f64::consts::PI;

use qymcad_kernel_port::{
    Answer, BodyKey, ChainReach, Combine, EdgeChoice, FilletAsk, FilletCorner, FilletRadius, FilletSection, Intent,
    PrimitiveAsk, PrimitiveShape, Question, RadiusAt, Validity, Work,
};
use qymcad_math::{Length, Placement, Point3, Relative, Vec3};

use super::super::measure::the_curvature_across_an_edge_is_each_faces_own::across_edge;
use crate::contract::fixture::{Ask, HalfBallAt, Kernel, Lands, Rod, TeeAt, block_at, half_ball, rod_at, tee};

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
/// The curve continuous in curvature at the weight of its tangency the kernel lays of itself.
const G2: FilletSection = FilletSection::CurvatureContinuous { weight: Relative { share: 1.0 } };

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
        Profile { section: G2, share: 0.854_829 / 4.0, bend: 0.0 },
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
            spans: Vec::new(),
            partial: qymcad_kernel_port::FilletPartial::Whole,
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: EdgeChoice::Named { edges: vec![edge] },
            radius: FilletRadius::Constant { radius: Length::mm(RADIUS) },
            chain: ChainReach::Asked,
            corner: FilletCorner::Ball,
            section: profile.section,
            turned: Vec::new(),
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
/// either curve lands sound at its radius to where the crossing goes on from it, saying nothing.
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
                Sized::AtVertices => FilletRadius::Varied {
                    default: Length::mm(RADIUS),
                    at: [0.0, SIDE]
                        .iter()
                        .map(|x| RadiusAt { at: Point3 { x: *x, y: 0.0, z: SIDE }, radius: Length::mm(RADIUS) })
                        .collect(),
                    along: Vec::new(),
                    transition: qymcad_kernel_port::RadiusTransition::Smooth,
                },
            };
            let work = Work::Fillet(FilletAsk {
                spans: Vec::new(),
                partial: qymcad_kernel_port::FilletPartial::Whole,
                overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
                edges: EdgeChoice::Named { edges: vec![edge] },
                radius,
                chain: ChainReach::Asked,
                corner: FilletCorner::Ball,
                section: profile.section,
                turned: Vec::new(),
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
            spans: Vec::new(),
            partial: qymcad_kernel_port::FilletPartial::Whole,
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: EdgeChoice::Named { edges: vec![t.edge(BODY, at)] },
            radius: FilletRadius::Constant { radius: Length::mm(RADIUS) },
            chain: ChainReach::Asked,
            corner: FilletCorner::Ball,
            section: profile.section,
            turned: Vec::new(),
        });
        match t.apply(Ask::on(Lands { body: ROUNDED, from: BODY }, work, Intent::ChangesFaces)) {
            Ok(landed) if landed.notes.is_empty() => {
                let sound = matches!(
                    t.ask(&Question::Validity { body: BodyKey::from_bits(ROUNDED) }),
                    Answer::Validity(Validity::Sound)
                );
                if !sound {
                    off.push(format!("{:?} on the tee: not sound", profile.section));
                }
            }
            other => off.push(format!(
                "{:?} on the tee: {:?}, not landed as asked",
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
/// of 0.3 37.2696 mm^3, the arc 28.0975, the curve continuous in curvature 27.9848, the conics of 0.5 21.8041 and of
/// 0.7 9.4802 - the order of their shoulders as across a right angle. Along the edge a curve other than the arc is
/// the piece of itself laid to where the arc would touch the plate carried past its edge.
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
    // the volumes as the ball rolled on the plate's edge builds them: the ball through the edge, its section in the
    // plane of its radii (a circle in the plane of the guide stood off the envelope where the edge runs off the guide)
    let sections = [
        Stood { section: FilletSection::Conic { rho: Relative { share: 0.3 } }, adds: 37.2924 },
        Stood { section: FilletSection::Circular, adds: 28.1067 },
        Stood { section: FilletSection::Conic { rho: Relative { share: 0.5 } }, adds: 21.8082 },
        Stood { section: FilletSection::Conic { rho: Relative { share: 0.7 } }, adds: 9.4831 },
        Stood { section: G2, adds: 27.9936 },
    ];
    for Stood { section, adds } in sections {
        let work = Work::Fillet(FilletAsk {
            spans: Vec::new(),
            partial: qymcad_kernel_port::FilletPartial::Whole,
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: EdgeChoice::Named { edges: vec![base] },
            radius: FilletRadius::Constant { radius: Length::mm(RADIUS) },
            chain: ChainReach::Asked,
            corner: FilletCorner::Ball,
            section,
            turned: Vec::new(),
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

/// The plate the ball stands on.
const PLATE_UNDER: u64 = 40;
/// The plate with the ball on it.
const BALLED: u64 = 41;
/// The ball rounded at its foot.
const FOOTED: u64 = 42;

/// The middles of the edges where the faces of `body` meet at an angle, not tangent.
fn sharp_edges(k: &Kernel, body: u64) -> Vec<Point3> {
    k.edges(body).iter().filter(|e| e.junction.is_sharp()).map(|e| e.edge.middle).collect()
}

/// ONTO AN EDGE WITHOUT A FOLD: a ball R10 centred 11 short of the edge x = 20 of a plate 40 x 40 x 15, its foot rounded
/// R2 - the rounding rolls onto the plate's edge there. Every curve meets itself across the line where it leaves the
/// plate's top for the edge as the arc does, tangent: as many sharp edges as the arc's body. Laid to the edge itself, a
/// conic folded there (2.0 to 9.9 deg at the shoulders 0.3, 0.5 and 0.7, the curve continuous in curvature 0.1 to
/// 0.2 deg) and the line was a sharp edge.
#[test]
fn a_rounding_running_onto_an_edge_meets_itself_tangent_where_it_leaves_the_face() {
    let mut k = Kernel::new();
    let plate = block_at(Vec3 { x: 40.0, y: 40.0, z: 15.0 }, Point3 { x: -20.0, y: -20.0, z: -15.0 }, Combine::NewBody);
    k.apply(Ask::new_body(PLATE_UNDER, plate)).expect("the plate");
    let ball = Work::Primitive(PrimitiveAsk {
        shape: PrimitiveShape::Sphere { radius: Length::mm(10.0) },
        placement: Placement::shift(Vec3 { x: 9.0, y: 0.0, z: 0.0 }),
        combine: Combine::Add,
    });
    k.apply(Ask::on(Lands { body: BALLED, from: PLATE_UNDER }, ball, Intent::AddsVolume)).expect("the ball");
    // the foot of the ball, its circle of 10 on the plate's top, away from the plate's edge
    let foot = k.edge(BALLED, Point3 { x: -1.0, y: 0.0, z: 0.0 });
    let footed = |k: &mut Kernel, section| {
        let work = Work::Fillet(FilletAsk {
            spans: Vec::new(),
            partial: qymcad_kernel_port::FilletPartial::Whole,
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: EdgeChoice::Named { edges: vec![foot] },
            radius: FilletRadius::Constant { radius: Length::mm(RADIUS) },
            chain: ChainReach::Tangent,
            corner: FilletCorner::Ball,
            section,
            turned: Vec::new(),
        });
        k.apply(Ask::on(Lands { body: FOOTED, from: BALLED }, work, Intent::ChangesFaces))
            .map(|_| sharp_edges(k, FOOTED))
    };
    let arc = footed(&mut k, FilletSection::Circular).expect("the arc at the foot");
    let mut off = Vec::new();
    for section in [
        FilletSection::Conic { rho: Relative { share: 0.3 } },
        FilletSection::Conic { rho: Relative { share: 0.5 } },
        FilletSection::Conic { rho: Relative { share: 0.7 } },
        G2,
    ] {
        match footed(&mut k, section) {
            Ok(sharp) if sharp.len() == arc.len() => {}
            other => off.push(format!("{section:?}: {other:?} sharp edges, the arc's body {arc:?}")),
        }
    }
    assert!(off.is_empty(), "the roundings onto the plate's edge folded: {off:#?}");
}

/// The ball the half ball is cut from, and the block the bowl is cut in.
const BALL: u64 = 30;
/// The halves of the ball.
const HALVES: u64 = 31;
/// The half ball, and the block with its bowl.
const CURVED: u64 = 32;
/// The radius of the ball and of the bowl.
const BALL_RADIUS: f64 = 5.0;
/// How far the bend of a rounding may stand from the bend its curve asks at its curved face across their line of
/// touch, 1/mm: the approximation of the rounding along its edge, measured within 3e-8 on the ball.
const FACE_BEND_WITHIN: f64 = 1e-4;
/// How near a face's bend must stand to the ball's 1/5 for its edge to be taken as a line where the rounding touches
/// the ball, 1/mm: the ball is exact, and the faces beside it - the flat, the rounding - stand 0.2 off at the least.
const ON_THE_BALL: f64 = 1e-6;

/// The curved face a rounding of the table meets.
#[derive(Clone, Copy, Debug)]
enum Curved {
    /// The equator of half a ball, convex: the ball bends 1/5 away across it.
    Ball,
    /// The rim of a bowl - a ball cut out of the top of a block - concave: the bowl bends 1/5 toward it.
    Bowl,
}

/// A row of the table of curved faces: the face, the radius of the rounding, its curve, and its bend where it meets
/// the face, 1/mm.
struct AtTheBall {
    /// The face.
    curved: Curved,
    /// The radius of the rounding.
    radius: f64,
    /// The curve.
    section: FilletSection,
    /// Its bend at the curved face.
    bend: f64,
}

/// The body with the curved face of `curved` landed as [`CURVED`], and a point of the edge to round.
fn curved_body(k: &mut Kernel, curved: Curved) -> Point3 {
    match curved {
        Curved::Ball => {
            half_ball(k, HalfBallAt { ball: BALL, halves: HALVES, half: CURVED }, BALL_RADIUS);
            Point3 { x: 0.0, y: -BALL_RADIUS, z: 0.0 }
        }
        Curved::Bowl => {
            let side = 4.0 * BALL_RADIUS;
            let block = block_at(
                Vec3 { x: side, y: side, z: side / 2.0 },
                Point3 { x: -side / 2.0, y: -side / 2.0, z: 0.0 },
                Combine::NewBody,
            );
            k.apply(Ask::new_body(BALL, block)).expect("the block");
            let ball = Work::Primitive(PrimitiveAsk {
                shape: PrimitiveShape::Sphere { radius: Length::mm(BALL_RADIUS) },
                placement: Placement::shift(Vec3 { x: 0.0, y: 0.0, z: side / 2.0 }),
                combine: Combine::Cut,
            });
            k.apply(Ask::on(Lands { body: CURVED, from: BALL }, ball, Intent::RemovesVolumeInside)).expect("the bowl");
            // the rim at its middle, opposite its start at +X: nearer than the middle of the block's top edges
            Point3 { x: -BALL_RADIUS, y: 0.0, z: side / 2.0 }
        }
    }
}

/// A CURVE CONTINUOUS IN CURVATURE BENDS AS ITS CURVED FACE DOES: the equator of half a ball of R5 rounded R1 and R0.5
/// (convex) and the rim of a bowl of R5 rounded R1 (concave) meet the ball along a circle where it bends 1/5 across
/// it; the curve continuous in curvature bends there by the same 1/5, the arc by its own 1/R - the step the curve
/// continuous in curvature takes away.
#[test]
fn a_rounding_continuous_in_curvature_bends_as_its_curved_face_does() {
    let g2 = G2;
    let rows = [
        AtTheBall { curved: Curved::Ball, radius: 1.0, section: g2, bend: 1.0 / BALL_RADIUS },
        AtTheBall { curved: Curved::Ball, radius: 0.5, section: g2, bend: 1.0 / BALL_RADIUS },
        AtTheBall { curved: Curved::Bowl, radius: 1.0, section: g2, bend: 1.0 / BALL_RADIUS },
        AtTheBall { curved: Curved::Ball, radius: 1.0, section: FilletSection::Circular, bend: 1.0 },
        AtTheBall { curved: Curved::Bowl, radius: 1.0, section: FilletSection::Circular, bend: 1.0 },
    ];
    let mut off = Vec::new();
    for AtTheBall { curved, radius, section, bend: want } in rows {
        let mut k = Kernel::new();
        let at = curved_body(&mut k, curved);
        let edge = k.edge(CURVED, at);
        let work = Work::Fillet(FilletAsk {
            spans: Vec::new(),
            partial: qymcad_kernel_port::FilletPartial::Whole,
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: EdgeChoice::Named { edges: vec![edge] },
            radius: FilletRadius::Constant { radius: Length::mm(radius) },
            chain: ChainReach::Asked,
            corner: FilletCorner::Ball,
            section,
            turned: Vec::new(),
        });
        if let Err(refused) = k.apply(Ask::on(Lands { body: ROUNDED, from: CURVED }, work, Intent::ChangesFaces)) {
            off.push(format!("{curved:?} R{radius} {section:?}: refused {:?}", refused.reason));
            continue;
        }
        // the line where the rounding meets the ball: of its edges, the one whose one face bends 1/5 across it
        let bends: Vec<f64> = k
            .edges(ROUNDED)
            .iter()
            .flat_map(|edge| across_edge(&k, ROUNDED, edge.edge.name))
            .filter_map(|s| {
                let on_the_ball = |b: f64| (b.abs() - 1.0 / BALL_RADIUS).abs() < ON_THE_BALL;
                if on_the_ball(s.first.curvature) {
                    Some(s.second.curvature.abs())
                } else if on_the_ball(s.second.curvature) {
                    Some(s.first.curvature.abs())
                } else {
                    None
                }
            })
            .collect();
        let want = want / if matches!(section, FilletSection::Circular) { radius } else { 1.0 };
        if bends.is_empty() || bends.iter().any(|b| (b - want).abs() > FACE_BEND_WITHIN) {
            off.push(format!("{curved:?} R{radius} {section:?}: the rounding bends {bends:?} at the ball, not {want}"));
        }
    }
    assert!(off.is_empty(), "{off:#?}");
}

/// THE WEIGHT OF THE TANGENCY OF A CURVE CONTINUOUS IN CURVATURE: the top front edge of a block of 10 rounded R2 by
/// the curve continuous in curvature at the weights 0.25, 0.5, 1, 2 and 3 - each lands sound, and the weight moves the
/// curve: what it takes off runs one way with the
/// weight, every weight apart from the next by more than the volume is read to, and the weight 1 takes off what the
/// curve the kernel lays of itself takes.
#[test]
fn the_weight_of_the_tangency_moves_the_curve_continuous_in_curvature() {
    let mut off = Vec::new();
    let mut taken = Vec::new();
    for weight in [0.25, 0.5, 1.0, 2.0, 3.0] {
        let mut k = Kernel::new();
        k.block(BODY, SIDE, Point3::ORIGIN);
        let edge = k.edge(BODY, Point3 { x: 5.0, y: 0.0, z: SIDE });
        let section = FilletSection::CurvatureContinuous { weight: Relative { share: weight } };
        let work = Work::Fillet(FilletAsk {
            spans: Vec::new(),
            partial: qymcad_kernel_port::FilletPartial::Whole,
            overflow: qymcad_kernel_port::BlendOverflow::KeepEdge,
            edges: EdgeChoice::Named { edges: vec![edge] },
            radius: FilletRadius::Constant { radius: Length::mm(RADIUS) },
            chain: ChainReach::Asked,
            corner: FilletCorner::Ball,
            section,
            turned: Vec::new(),
        });
        if let Err(refused) = k.apply(Ask::on(Lands { body: ROUNDED, from: BODY }, work, Intent::ChangesFaces)) {
            off.push(format!("weight {weight}: refused {:?}", refused.reason));
            continue;
        }
        let sound = matches!(
            k.ask(&Question::Validity { body: BodyKey::from_bits(ROUNDED) }),
            Answer::Validity(Validity::Sound)
        );
        if !sound {
            off.push(format!("weight {weight}: not sound"));
        }
        taken.push(k.volume(BODY) - k.volume(ROUNDED));
    }
    // weight 1: the share of the square of the radius the kernel's own curve takes off along the edge
    let own = SIDE * RADIUS * RADIUS * 0.854_829 / 4.0;
    if taken.get(2).is_none_or(|at_one| (at_one - own).abs() > VOLUME_WITHIN) {
        off.push(format!("weight 1 took {:?} off, not {own}", taken.get(2)));
    }
    let rising = taken.windows(2).all(|two| two.first() < two.last());
    let falling = taken.windows(2).all(|two| two.first() > two.last());
    let apart = taken.windows(2).all(|two| match two {
        [a, b] => (a - b).abs() > 10.0 * VOLUME_WITHIN,
        _ => false,
    });
    if taken.len() != 5 || !(rising || falling) || !apart {
        off.push(format!("what the weights 0.25, 0.5, 1, 2, 3 take off: {taken:?}"));
    }
    assert!(off.is_empty(), "{off:#?}");
}
