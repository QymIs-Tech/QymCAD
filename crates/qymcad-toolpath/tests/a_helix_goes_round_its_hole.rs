//! THE CUTS ROUND A HOLE ON A HELIX hold their hole over the whole range of their inputs: a boring ([`BoreJob`]) never
//! leaves its hole nor goes below its bottom, and reaches both, whatever the corner of its cutter, a ball too, whose
//! rings leave the floor flat to within a twentieth of a millimetre; a thread milling ([`ThreadMillJob`]) never goes
//! past the major diameter nor below the bottom of its thread, reaches both, rises or falls a pitch a turn the way its
//! hand and its direction ask, and a mill of several rows turns once a step of as many pitches. Either cut with the
//! spindle turning counter-clockwise goes as with it clockwise and the other direction: the hand of a thread is kept.

use proptest::prelude::*;
use qymcad_curve2::thread::{Hand, ThreadSide};
use qymcad_math::{Angle, Length, Point2, Point3};
use qymcad_toolpath::{
    BoreClear, BoreJob, BoreRefusal, Direction, EndMill, FlatEndMillSize, HoleLevels, Leg, Motion, MoveKind, RoundAt,
    RoundEnd, SpindleTurn, Start, ThreadAt, ThreadMill, ThreadMillForm, ThreadMillJob, ThreadMillSize, Toolpath,
};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
use kit::{FED, feeds, samples};

/// How near a length is taken as reached.
const NEAR: f64 = 1e-6;
/// Where the axis of every hole stands.
const AXIS: Point2 = Point2 { x: 10.0, y: 5.0 };

/// The levels over a hole whose mouth is at zero: across at 10, down fast to 2.
fn levels() -> HoleLevels {
    HoleLevels { clearance: 10.0, retract: 2.0, feeds: feeds(), from: Point2 { x: 0.0, y: 0.0 } }
}

/// Either way round.
fn directions() -> impl Strategy<Value = Direction> {
    prop_oneof![Just(Direction::Climb), Just(Direction::Conventional)]
}

/// Either way of the spindle.
fn turns() -> impl Strategy<Value = SpindleTurn> {
    prop_oneof![Just(SpindleTurn::Clockwise), Just(SpindleTurn::CounterClockwise)]
}

/// A direction and a way of the spindle asked together.
#[derive(Clone, Copy, Debug)]
struct Asked {
    direction: Direction,
    spindle: SpindleTurn,
}

impl Asked {
    /// The other direction with the spindle turning the other way: the pair that cuts the same.
    fn mirrored(self) -> Asked {
        let direction = match self.direction {
            Direction::Climb => Direction::Conventional,
            Direction::Conventional => Direction::Climb,
        };
        let spindle = match self.spindle {
            SpindleTurn::Clockwise => SpindleTurn::CounterClockwise,
            SpindleTurn::CounterClockwise => SpindleTurn::Clockwise,
        };
        Asked { direction, spindle }
    }
}

/// Either hand.
fn hands() -> impl Strategy<Value = Hand> {
    prop_oneof![Just(Hand::Right), Just(Hand::Left)]
}

/// The farthest every fed move of `path` goes from the axis and the lowest it goes.
struct Reach {
    out: f64,
    low: f64,
}

/// How far out and how low the fed moves of `path` go.
fn reach(path: &Toolpath) -> Reach {
    let points = samples(path, &FED);
    let out = points.iter().map(|point| point.flat().distance(AXIS)).fold(0.0, f64::max);
    let low = points.iter().map(|point| point.z).fold(f64::INFINITY, f64::min);
    Reach { out, low }
}

proptest! {
    #[test]
    fn a_boring_stays_in_its_hole_above_its_bottom_and_reaches_both(
        diameter in 8.0..40.0f64,
        depth in 2.0..20.0f64,
        pitch in 0.3..1.0f64,
        whole in any::<bool>(),
        direction in directions(),
        spindle in turns(),
        finish in any::<bool>(),
        corner in prop_oneof![Just(None), Just(Some(1.0)), Just(Some(3.0))],
    ) {
        let tool = EndMill::new(FlatEndMillSize {
            diameter: Length::mm(6.0),
            flutes: 2,
            flute_length: Length::mm(30.0),
        })
        .expect("an end mill");
        // a flat end, a rounded corner, a ball
        let tool = corner.map_or(tool, |corner: f64| tool.with_corner(Length::mm(corner)).expect("a corner"));
        let radius = Length::mm(diameter / 2.0);
        let hole = RoundAt { centre: AXIS, radius, top: 0.0, bottom: -depth, end: RoundEnd::Through };
        let holes = [hole];
        let job = |asked: Asked| BoreJob {
            holes: &holes,
            tool,
            pitch: Length::mm(pitch),
            clear: if whole { BoreClear::Whole } else { BoreClear::Wall },
            direction: asked.direction,
            spindle: asked.spindle,
            finish: finish.then_some(Length::mm(0.2)),
            levels: levels(),
        };
        let asked = Asked { direction, spindle };
        let path = job(asked).toolpath().expect("a boring");
        let other = job(asked.mirrored()).toolpath().expect("a boring");
        prop_assert_eq!(path.moves(), other.moves(), "{:?} is not cut as {:?}", asked, asked.mirrored());
        let turned = Asked { spindle: asked.mirrored().spindle, ..asked };
        let round = job(turned).toolpath().expect("a boring");
        prop_assert_ne!(path.moves(), round.moves(), "{:?} goes round as {:?}", asked, turned);
        let Reach { out, low } = reach(&path);
        let wall = diameter / 2.0 - 3.0;
        prop_assert!((out - wall).abs() < NEAR, "the centre goes {out} out, the wall asks {wall}");
        prop_assert!((low + depth).abs() < NEAR, "the lowest is {low}, the bottom {}", -depth);
    }

    #[test]
    fn a_ball_bores_the_floor_of_a_blind_hole_flat_to_a_twentieth_of_a_millimetre(
        diameter in 8.0..40.0f64,
        ball in 1.0..6.0f64,
    ) {
        let radius = ball / 2.0;
        let size = FlatEndMillSize { diameter: Length::mm(ball), flutes: 2, flute_length: Length::mm(30.0) };
        let tool = EndMill::new(size).expect("an end mill").with_corner(Length::mm(radius)).expect("a ball");
        let hole = RoundAt {
            centre: AXIS,
            radius: Length::mm(diameter / 2.0),
            top: 0.0,
            bottom: -5.0,
            end: RoundEnd::Blind,
        };
        let holes = [hole];
        let job = BoreJob {
            holes: &holes,
            tool,
            pitch: Length::mm(ball / 10.0),
            clear: BoreClear::Whole,
            direction: Direction::Climb,
            spindle: SpindleTurn::Clockwise,
            finish: None,
            levels: levels(),
        };
        let core = BoreJob { clear: BoreClear::Wall, ..job }.toolpath();
        prop_assert!(matches!(core, Err(BoreRefusal::CoreStands { .. })), "a core left on the floor: {core:?}");
        let path = job.toolpath().expect("a boring with a ball");
        let mut rings: Vec<f64> =
            samples(&path, &[MoveKind::Cut]).iter().map(|point| point.flat().distance(AXIS)).collect();
        rings.sort_by(f64::total_cmp);
        rings.dedup_by(|one, other| (*one - *other).abs() < NEAR);
        // the floor stands highest at the axis and halfway between two rings
        let halves = rings.windows(2).map(|pair| (pair[1] - pair[0]) / 2.0);
        let farthest = halves.chain(rings.first().copied()).fold(0.0, f64::max);
        let ridge = radius - (radius * radius - farthest * farthest).max(0.0).sqrt();
        prop_assert!(ridge < 0.05 + NEAR, "a ridge of {ridge} is left on the floor by the rings {rings:?}");
    }

    #[test]
    fn a_thread_milling_stays_in_its_major_above_its_bottom_and_goes_a_pitch_a_turn_as_its_hand_asks(
        major in 6.0..24.0f64,
        length in 2.0..15.0f64,
        passes in 1u32..=4,
        tip in 0.0..1.5f64,
        hand in hands(),
        direction in directions(),
        spindle in turns(),
    ) {
        let pitch = 1.0;
        let blank = major - pitch;
        let tool = ThreadMill::new(ThreadMillSize {
            diameter: Length::mm(0.6 * blank),
            included: Angle::degrees(60.0),
            form: ThreadMillForm::SinglePoint,
            flute_length: Length::mm(30.0),
            flutes: 3,
            tip: Length::mm(tip),
        })
        .expect("a thread mill");
        let threads = [ThreadAt {
            side: ThreadSide::Internal,
            centre: AXIS,
            tips: Length::mm(major),
            blank: Length::mm(blank),
            top: 0.0,
            bottom: -length,
        }];
        let job = |asked: Asked| ThreadMillJob {
            threads: &threads,
            tool,
            pitch: Length::mm(pitch),
            hand,
            direction: asked.direction,
            spindle: asked.spindle,
            passes,
            levels: levels(),
        };
        let asked = Asked { direction, spindle };
        let path = job(asked).toolpath().expect("a thread milling");
        let other = job(asked.mirrored()).toolpath().expect("a thread milling");
        prop_assert_eq!(path.moves(), other.moves(), "{:?} is not cut as {:?}", asked, asked.mirrored());
        let Reach { out, low } = reach(&path);
        let full = major / 2.0 - 0.3 * blank;
        prop_assert!((out - full).abs() < NEAR, "the centre goes {out} out, the major asks {full}");
        prop_assert!(low >= -length - NEAR, "the end of the cutter goes to {low} under the bottom {}", -length);
        prop_assert!(low <= -length + pitch + NEAR, "the end of the cutter stops at {low}, short of the bottom");
        // a right-hand thread climbed by a clockwise spindle goes up, conventional down; a left-hand one, or a spindle
        // turning the other way, the other way round
        let climbs_counter = (direction == Direction::Climb) == (spindle == SpindleTurn::Clockwise);
        let up = (hand == Hand::Right) == climbs_counter;
        for rise in cut_rises(&path) {
            let wanted = if up { pitch / 2.0 } else { -pitch / 2.0 };
            prop_assert!((rise - wanted).abs() < NEAR, "a half turn rises {rise}, not {wanted}");
        }
    }

    #[test]
    fn a_thread_on_a_rod_is_cut_from_outside_to_its_minor_and_goes_a_pitch_a_turn_as_its_hand_asks(
        rod in 5.0..40.0f64,
        cutter in 2.0..12.0f64,
        length in 2.0..15.0f64,
        passes in 1u32..=4,
        hand in hands(),
        direction in directions(),
        spindle in turns(),
    ) {
        let (pitch, minor) = (1.0, rod - 1.2);
        let tool = ThreadMill::new(ThreadMillSize {
            diameter: Length::mm(cutter),
            included: Angle::degrees(60.0),
            form: ThreadMillForm::SinglePoint,
            flute_length: Length::mm(30.0),
            flutes: 3,
            tip: Length::mm(0.0),
        })
        .expect("a thread mill");
        let thread = ThreadAt {
            side: ThreadSide::External,
            centre: AXIS,
            tips: Length::mm(minor),
            blank: Length::mm(rod),
            top: 0.0,
            bottom: -length,
        };
        let job = ThreadMillJob {
            threads: &[thread],
            tool,
            pitch: Length::mm(pitch),
            hand,
            direction,
            spindle,
            passes,
            levels: levels(),
        };
        let path = job.toolpath().expect("a thread on a rod");
        let every = [MoveKind::Cut, MoveKind::LeadIn, MoveKind::LeadOut, MoveKind::Plunge];
        let off = |kinds: &[MoveKind]| {
            samples(&path, kinds).iter().map(|point| point.flat().distance(AXIS)).fold(f64::INFINITY, f64::min)
        };
        let nearest = f64::midpoint(minor, cutter);
        prop_assert!((off(&every) - nearest).abs() < NEAR, "the centre comes {} near, not {nearest}", off(&every));
        let down = off(&[MoveKind::Plunge]);
        prop_assert!(down > f64::midpoint(rod, cutter) + 0.5, "it goes down {down} off the axis, at the rod");
        // from outside climb goes round clockwise with a clockwise spindle, and a right-hand thread falls that way
        let climbs_clockwise = (direction == Direction::Climb) == (spindle == SpindleTurn::Clockwise);
        let up = (hand == Hand::Right) != climbs_clockwise;
        for rise in cut_rises(&path) {
            let wanted = if up { pitch / 2.0 } else { -pitch / 2.0 };
            prop_assert!((rise - wanted).abs() < NEAR, "a half turn rises {rise}, not {wanted}");
        }
        // a lead meets the circle along it: no corner where the cut begins
        let legs: Vec<Leg<'_>> = path.legs().collect();
        let meets: Vec<f64> = legs
            .windows(2)
            .filter(|two| two[0].step.kind() == MoveKind::LeadIn && two[1].step.kind() == MoveKind::Cut)
            .filter_map(|two| {
                let (lead, cut) = (two[0].course()?, two[1].course()?);
                let (into, out) = ((lead.to() - lead.at(0.99)).unit()?, (cut.at(0.001) - lead.to()).unit()?);
                Some(into.get().dot(out.get()))
            })
            .collect();
        prop_assert!(!meets.is_empty(), "no lead goes onto the thread");
        let sharpest = meets.into_iter().fold(1.0, f64::min);
        prop_assert!(sharpest > 0.9, "the way onto the thread turns by a corner: {sharpest}");
    }

    #[test]
    fn a_mill_of_rows_turns_once_a_step_of_as_many_pitches(
        length in 2.0..15.0f64,
        rows in 1u32..=5,
        tip in 0.0..1.5f64,
    ) {
        let tool = ThreadMill::new(ThreadMillSize {
            diameter: Length::mm(6.0),
            included: Angle::degrees(60.0),
            form: ThreadMillForm::MultiForm { pitch: Length::mm(1.0), rows },
            flute_length: Length::mm(30.0),
            flutes: 3,
            tip: Length::mm(tip),
        })
        .expect("a thread mill");
        let major = Length::mm(10.0);
        let thread = ThreadAt {
            side: ThreadSide::Internal,
            centre: AXIS,
            tips: major,
            blank: Length::mm(8.5),
            top: 0.0,
            bottom: -length,
        };
        let job = ThreadMillJob {
            threads: &[thread],
            tool,
            pitch: Length::mm(1.0),
            hand: Hand::Right,
            direction: Direction::Climb,
            spindle: SpindleTurn::Clockwise,
            passes: 1,
            levels: levels(),
        };
        let path = job.toolpath().expect("a thread milling");
        let halves = f64::from(u32::try_from(cut_rises(&path).len()).expect("a count"));
        // the thread runs from the lowest tooth, the tip over the end of the cutter, up to the mouth
        let steps = ((length - tip) / f64::from(rows) - NEAR).ceil();
        prop_assert!((halves - 2.0 * steps).abs() < NEAR, "{} half turns for {} steps", halves, steps);
    }
}

/// How far each cut of `path` goes along the axis.
fn cut_rises(path: &Toolpath) -> Vec<f64> {
    path.legs()
        .filter(|leg| leg.step.kind() == MoveKind::Cut)
        .filter_map(|leg| {
            let Start::At(from) = leg.start else { return None };
            let to: Point3 = match leg.step.motion() {
                Motion::Rapid { to } | Motion::Line { to, .. } => *to,
                Motion::Arc { arc, .. } => arc.to,
            };
            Some(to.z - from.z)
        })
        .collect()
}
