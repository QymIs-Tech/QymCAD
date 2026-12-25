//! THE RADIUS TOLD TO THE CONTROLLER (`G41`/`G42` ... `G40`). A contour whose radius is left to the controller is
//! told the line of the part, and the controller offsetting that line by the radius - its convex joints rounded - lays
//! the centre the program lays itself, over seeded outlines, sides, directions, stocks, leads and entries; a contour
//! told the wear alone is told its centre, on the side its cut keeps the wall, the inverse wear on the other; every
//! span goes on and off along a straight fed move and holds no rapid; a contour compensated in the program tells
//! nothing; tabs are crossed forward only, the line told rising and going down where the centre does and no tab told
//! shorter than asked; a corner arc of a hair - a stock of a hair, or a bend of a hair under a usual stock - is no
//! piece the controller loses; and every refusal of compensation, of the profile and of the writer, is reached by its
//! input and says its own key.

use proptest::prelude::*;
use qymcad_curve2::{Contour, Winding};
use qymcad_math::{Length, Point2, Point3, Vec2, tol};
use qymcad_phrase::{Said, Tone};
use qymcad_toolpath::{
    ArcTo, CompSide, Compensation, Direction, Entry, EntrySlope, FeedRef, InnerCorners, Lead, Leads, Motion, Move,
    MoveKind, MoveRefusal, ProfileJob, ProfileRefusal, Side, SpindleTurn, Tabs, TabsSpec, ToldStep, Toolpath,
    ToolpathWriter,
};

#[path = "common/control.rs"]
mod control;
#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
use control::{
    LeadShape, TOLD, centre_stretches, leads, places, spans_go_forward, spans_hold, the_controller_lays_the_centre,
    told_the_centre,
};
use kit::{Hand, feeds, job, polygon, rounded_rectangle, shapes, sided, square, wanted};

/// A seeded outline: a convex polygon of 3 to 8 corners on a circle of 20 to 40, or a rounded rectangle whose corners
/// stay wider than the 6 mm cutter with the most stock left inside them, so the controller keeps every piece of it.
fn outline() -> impl Strategy<Value = Contour<usize>> {
    let convex = (3_u32..=8, 20.0..40.0_f64, 0.0..1.0_f64).prop_map(|seed| {
        let (count, ring, turn) = seed;
        let step = core::f64::consts::TAU / f64::from(count);
        let corner = |k: u32| {
            let angle = turn + step * f64::from(k);
            Point2 { x: ring * angle.cos(), y: ring * angle.sin() }
        };
        polygon(&(0..count).map(corner).collect::<Vec<Point2>>())
    });
    let rounded = (34.0..60.0_f64, 24.0..40.0_f64, 5.0..9.0_f64).prop_map(|seed| {
        let (width, height, corner) = seed;
        rounded_rectangle(Vec2 { x: width, y: height }, corner)
    });
    prop_oneof![convex, rounded]
}

/// A stock of a hair, 1e-7 to 1e-2 mm, alike at every power of ten: the arc it rounds a corner of the line told by is
/// as short.
fn hair() -> impl Strategy<Value = f64> {
    (-7.0..-2.0_f64).prop_map(|power| 10.0_f64.powf(power))
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    #[test]
    fn the_controller_offsetting_the_line_told_lays_the_centre_the_program_lays(
        chain in outline(),
        side in prop_oneof![Just(Side::Outside), Just(Side::Inside)],
        direction in prop_oneof![Just(Direction::Climb), Just(Direction::Conventional)],
        stock in prop_oneof![3 => -0.3..0.8_f64, 1 => hair()],
        lead in 1.5..4.0_f64,
        shape in prop_oneof![Just(LeadShape::Straight), Just(LeadShape::Arc)],
        entry in prop_oneof![Just(Entry::Plunge), Just(Entry::Ramp(EntrySlope::DEFAULT))],
    ) {
        let chains = sided(&[chain], side);
        let asked = job(&chains, direction, leads(lead, shape));
        let base = ProfileJob { stock_to_leave: Length::mm(stock), entry, ..asked };
        // the wear lays the centre with the run-up an arc lead takes under compensation, so the two are alike
        let Ok(wear) = ProfileJob { compensation: Compensation::Wear, ..base }.toolpath() else {
            return Err(TestCaseError::reject("the centre itself is refused"));
        };
        let told = ProfileJob { compensation: Compensation::InControl, ..base }.toolpath();
        let control = match told {
            Ok(control) => control,
            // a line told below a stock under zero keeps the sharp corners of the part, which the controller rounds
            // by the whole radius: refused as a gouge, never told
            Err(ProfileRefusal::CompensationGouges { .. }) if stock < 0.0 => return Ok(()),
            Err(refusal) => return Err(TestCaseError::fail(format!("told the line: {refusal:?}"))),
        };
        prop_assert_eq!(control.moves(), wear.moves(), "the centre laid differs by what the controller is told");
        prop_assert_eq!(places(&control), places(&wear), "the spans differ by what the controller is told");
        spans_hold(&control);
        spans_hold(&wear);
        told_the_centre(&wear);
        the_controller_lays_the_centre(&control);
    }
}

/// Reported behaviour: a contour of sound corners was refused as one the controller gouges. The side of a square bent
/// outward at its middle, from 0.02 to 1 deg, under stocks from 0.02 to 0.5 mm rounds the bend of the line told by an
/// arc from 7e-6 to 9e-3 mm long; begun at the bend, that arc is parted in two. Begun across from the bend, the
/// controller lays the centre over it; begun at it, a start-up onto a sharp corner ends square to the first side.
#[test]
fn a_bend_of_a_hair_under_any_stock_is_told_to_the_controller_wherever_the_contour_begins() {
    for bend in [0.02_f64, 0.05, 0.1, 0.2, 0.5, 1.0] {
        let sag = 20.0 * (0.5 * bend).to_radians().tan();
        let corners = [
            Point2 { x: -20.0, y: 0.0 },
            Point2 { x: 0.0, y: -sag },
            Point2 { x: 20.0, y: 0.0 },
            Point2 { x: 20.0, y: 40.0 },
            Point2 { x: -20.0, y: 40.0 },
        ];
        let chains = sided(&[polygon(&corners)], Side::Outside);
        for stock in [0.0, 0.02, 0.05, 0.1, 0.2, 0.3, 0.5] {
            let across = Point2 { x: 0.0, y: 80.0 };
            for start in [Point2 { x: 0.0, y: -30.0 }, across] {
                let straight = leads(1.5, LeadShape::Straight);
                let path = ProfileJob {
                    compensation: Compensation::InControl,
                    stock_to_leave: Length::mm(stock),
                    start: Some(start),
                    ..job(&chains, Direction::Climb, straight)
                }
                .toolpath();
                let path = path.unwrap_or_else(|refusal| panic!("{bend} deg, {stock} mm, {start:?}: {refusal:?}"));
                spans_hold(&path);
                if start == across {
                    the_controller_lays_the_centre(&path);
                }
            }
        }
    }
}

/// The same square bent inward, the line told below a stock under zero: the bend becomes an arc the cutter stands
/// inside of, 1.7e-4 to 1.7e-3 mm long and tighter than the cutter, and a controller stops on it.
#[test]
fn a_bend_inward_told_as_an_arc_tighter_than_the_cutter_is_refused_however_short() {
    for bend in [0.5_f64, 1.0, 2.0] {
        let dent = 20.0 * (0.5 * bend).to_radians().tan();
        let corners = [
            Point2 { x: -20.0, y: 0.0 },
            Point2 { x: 0.0, y: dent },
            Point2 { x: 20.0, y: 0.0 },
            Point2 { x: 20.0, y: 40.0 },
            Point2 { x: -20.0, y: 40.0 },
        ];
        let chains = sided(&[polygon(&corners)], Side::Outside);
        for stock in [-0.02, -0.05] {
            let base = ProfileJob {
                stock_to_leave: Length::mm(stock),
                start: Some(Point2 { x: 0.0, y: 80.0 }),
                ..job(&chains, Direction::Climb, leads(1.5, LeadShape::Straight))
            };
            assert!(base.toolpath().is_ok(), "{bend} deg, {stock} mm: the centre is laid");
            let told = ProfileJob { compensation: Compensation::InControl, ..base }.toolpath();
            let gouges = ProfileRefusal::CompensationGouges { chain: 0, diameter: Length::mm(6.0) };
            assert_eq!(told, Err(gouges), "{bend} deg, {stock} mm");
        }
    }
}

#[test]
fn every_way_of_compensating_tells_the_side_its_cut_keeps_the_wall_on_every_shape() {
    let laid_leads = [leads(2.0, LeadShape::Straight), leads(1.5, LeadShape::Arc)];
    for shape in shapes() {
        for side in [Side::Outside, Side::Inside] {
            let chains = sided(std::slice::from_ref(&shape.chain), side);
            for direction in [Direction::Climb, Direction::Conventional] {
                for spindle in [SpindleTurn::Clockwise, SpindleTurn::CounterClockwise] {
                    for lead in laid_leads {
                        let case = format!("{} {side:?} {direction:?} {spindle:?} {lead:?}", shape.name);
                        let made = |compensation| {
                            ProfileJob { compensation, spindle, ..job(&chains, direction, lead) }
                                .toolpath()
                                .unwrap_or_else(|refusal| panic!("{case} {compensation:?}: {refusal:?}"))
                        };
                        // the wall on the right of the motion: the cutter on its left
                        let kept = match wanted(direction, spindle) {
                            Hand::Right => CompSide::Left,
                            Hand::Left => CompSide::Right,
                        };
                        let centre = made(Compensation::InComputer);
                        assert!(centre.spans().is_empty(), "{case}: compensated in the program, a span told");
                        told_the_centre(&centre);
                        for compensation in [Compensation::InControl, Compensation::Wear, Compensation::InverseWear] {
                            let path = made(compensation);
                            let side_told = if compensation == Compensation::InverseWear { kept.other() } else { kept };
                            assert_eq!(path.spans().len(), 4, "{case} {compensation:?}: a span a pass, four passes");
                            for span in path.spans() {
                                assert_eq!(span.side(), side_told, "{case} {compensation:?}: the side told");
                            }
                            spans_hold(&path);
                            match compensation {
                                Compensation::InControl => the_controller_lays_the_centre(&path),
                                Compensation::Wear | Compensation::InverseWear => told_the_centre(&path),
                                Compensation::InComputer => {}
                            }
                            if matches!(lead.lead_in, Lead::Straight(_)) {
                                assert_eq!(path.moves(), centre.moves(), "{case} {compensation:?}: not the centre");
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn a_contour_compensated_in_the_program_tells_the_controller_nothing() {
    for shape in shapes() {
        for side in [Side::Outside, Side::Inside] {
            let chains = sided(std::slice::from_ref(&shape.chain), side);
            for lead in kit::every_lead() {
                for direction in [Direction::Climb, Direction::Conventional] {
                    let path = job(&chains, direction, lead.leads).toolpath();
                    let path = path.unwrap_or_else(|refusal| panic!("{} {}: {refusal:?}", shape.name, lead.name));
                    assert!(path.spans().is_empty(), "{} {}: a span told", shape.name, lead.name);
                    assert_eq!(path.told().len(), path.moves().len(), "{}: a word told", shape.name);
                    told_the_centre(&path);
                }
            }
        }
    }
}

/// The tabs of `spec` along each loop.
fn tabs(spec: TabsSpec) -> Tabs {
    Tabs::new(spec).expect("tabs")
}

/// A CONTOUR TOLD TO THE CONTROLLER GOES OVER ITS TABS FORWARD ONLY: in control, by the wear and by the inverse wear,
/// outside and inside, down a ramp and straight down, every span goes on and off as its law says and its moves never
/// turn back nor stand still in the plane twice in a row - up onto each of four tabs fed, down past it once - and in
/// control the line of the part told rises where the centre rises.
#[test]
fn a_contour_told_to_the_controller_goes_over_its_tabs_forward_never_turning_back_nor_still_twice() {
    for compensation in TOLD.iter().copied() {
        for side in [Side::Outside, Side::Inside] {
            let chains = sided(&[square(40.0)], side);
            for entry in [Entry::Ramp(EntrySlope::DEFAULT), Entry::Plunge] {
                let what = format!("{compensation:?} {side:?} {entry:?}");
                let base = job(&chains, Direction::Climb, leads(2.0, LeadShape::Straight));
                let path = ProfileJob {
                    compensation,
                    tabs: Some(tabs(TabsSpec { count: 4, width: Length::mm(6.0), height: Length::mm(1.5) })),
                    entry,
                    ..base
                }
                .toolpath();
                let path = path.unwrap_or_else(|refusal| panic!("{what}: {refusal:?}"));
                assert_eq!(path.spans().len(), 4, "{what}: a span a pass");
                spans_hold(&path);
                spans_go_forward(&path, &what);
                let last = path.spans().last().expect("a span");
                assert_eq!(centre_stretches(&path, last).len(), 9, "{what}: four tabs part the last pass in nine");
                if compensation == Compensation::InControl {
                    the_controller_lays_the_centre(&path);
                }
            }
        }
    }
}

/// How long the centre of `path` runs over the tabs whose tops stand at `top`, mm.
fn over_tabs_of(path: &Toolpath, top: f64) -> f64 {
    let runs = path.spans().iter().flat_map(|span| centre_stretches(path, span));
    let over = runs.filter(|run| (run.level - top).abs() <= tol::SAME_POINT.mm);
    over.flat_map(|run| run.curves).map(|curve| curve.length()).sum()
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, ..ProptestConfig::default() })]

    /// Sharp corners and round ones, tabs on the straight stretches and over the corners: an edge of a tab over a sharp
    /// corner of the line told is carried off it, so the tabs told in control are never shorter than those of the wear.
    #[test]
    fn the_controller_offsetting_the_line_told_over_tabs_lays_the_centre_the_program_lays(
        chain in outline(),
        side in prop_oneof![Just(Side::Outside), Just(Side::Inside)],
        direction in prop_oneof![Just(Direction::Climb), Just(Direction::Conventional)],
        stock in prop_oneof![Just(0.0), 0.0..0.8_f64, hair()],
        lead in 1.5..4.0_f64,
        shape in prop_oneof![Just(LeadShape::Straight), Just(LeadShape::Arc)],
        count in 1_u16..=6,
        width in 0.5..12.0_f64,
        height in 0.5..4.5_f64,
    ) {
        let chains = sided(&[chain], side);
        let asked = job(&chains, direction, leads(lead, shape));
        let held = tabs(TabsSpec { count, width: Length::mm(width), height: Length::mm(height) });
        let base = ProfileJob { stock_to_leave: Length::mm(stock), tabs: Some(held), ..asked };
        let Ok(wear) = ProfileJob { compensation: Compensation::Wear, ..base }.toolpath() else {
            return Err(TestCaseError::reject("the centre itself is refused"));
        };
        let control = ProfileJob { compensation: Compensation::InControl, ..base }.toolpath();
        let control = control.map_err(|refusal| TestCaseError::fail(format!("told over tabs: {refusal:?}")))?;
        spans_hold(&control);
        spans_go_forward(&control, "in control");
        the_controller_lays_the_centre(&control);
        let top = height - 7.0;
        let long = Lengths { control: over_tabs_of(&control, top), wear: over_tabs_of(&wear, top) };
        prop_assert!(long.wear > 0.0 && long.control >= long.wear - tol::OFFSET.mm, "a tab told shorter: {:?}", long);
    }
}

/// How long the centre runs over the tabs, mm.
#[derive(Clone, Copy, Debug)]
struct Lengths {
    /// Told the line of the part.
    control: f64,
    /// Told the wear alone.
    wear: f64,
}

/// One refusal of compensation: the input that reaches it under a way of compensating, the refusal, the key it says
/// itself by, and the ways of compensating it is reached under; under every other the same input is laid.
struct Refused {
    /// What is refused, for the message of a failed probe.
    what: &'static str,
    /// The input under a way of compensating.
    input: fn(Compensation) -> Result<Toolpath, ProfileRefusal>,
    /// The refusal.
    refusal: ProfileRefusal,
    /// Its key.
    key: &'static str,
    /// The ways it is reached under.
    under: &'static [Compensation],
}

/// The 30 mm square cut on `side` with `leads`, compensated by `compensation`.
fn square_job(side: Side, leads: Leads, compensation: Compensation) -> Result<Toolpath, ProfileRefusal> {
    let chains = sided(&[square(30.0)], side);
    ProfileJob { compensation, ..job(&chains, Direction::Climb, leads) }.toolpath()
}

/// Every refusal of compensation of the profile.
const REFUSED: [Refused; 5] = [
    Refused {
        what: "a cutter on the chain",
        input: |compensation| square_job(Side::On, kit::direct(), compensation),
        refusal: ProfileRefusal::CompensationOnCentreline,
        key: "toolpath-profile-compensation-on-centreline",
        under: TOLD,
    },
    Refused {
        what: "no lead in or out",
        input: |compensation| square_job(Side::Outside, kit::direct(), compensation),
        refusal: ProfileRefusal::CompensationNeedsLead,
        key: "toolpath-profile-compensation-needs-lead",
        under: TOLD,
    },
    Refused {
        what: "the inner corners relieved",
        input: |compensation| {
            let chains = sided(&[square(30.0)], Side::Inside);
            let straight = leads(2.0, LeadShape::Straight);
            let relieved = ProfileJob { corners: InnerCorners::Relieved, ..job(&chains, Direction::Climb, straight) };
            ProfileJob { compensation, ..relieved }.toolpath()
        },
        refusal: ProfileRefusal::CompensationWithRelief,
        key: "toolpath-profile-compensation-with-relief",
        under: TOLD,
    },
    Refused {
        what: "a tab over the corner the contour begins at",
        input: |compensation| {
            // the first of three tabs on a triangle of 6 begins 0.05 before the end of the corner arc it starts on
            let far = 6.0 / 3.0_f64.sqrt();
            let half = 0.5 * far;
            let corners = [Point2 { x: 0.0, y: far }, Point2 { x: -3.0, y: -half }, Point2 { x: 3.0, y: -half }];
            let chains = sided(&[polygon(&corners)], Side::Outside);
            let base = job(&chains, Direction::Climb, leads(2.0, LeadShape::Straight));
            let start = Some(Point2 { x: 0.0, y: 20.0 });
            ProfileJob {
                compensation,
                start,
                tabs: Some(tabs(TabsSpec { count: 3, width: Length::mm(0.1), height: Length::mm(1.0) })),
                ..base
            }
            .toolpath()
        },
        refusal: ProfileRefusal::CompensationWithTabs,
        key: "toolpath-profile-compensation-with-tabs",
        under: &[Compensation::InControl],
    },
    Refused {
        what: "an inner corner of 1.5 the line of the part keeps, tighter than the 6 mm cutter",
        input: |compensation| {
            let chains = sided(&[rounded_rectangle(Vec2 { x: 40.0, y: 30.0 }, 1.5)], Side::Inside);
            let straight = leads(2.0, LeadShape::Straight);
            ProfileJob { compensation, ..job(&chains, Direction::Climb, straight) }.toolpath()
        },
        refusal: ProfileRefusal::CompensationGouges { chain: 0, diameter: Length::mm(6.0) },
        key: "toolpath-profile-compensation-gouges",
        under: &[Compensation::InControl],
    },
];

#[test]
fn every_refusal_of_compensation_is_reached_by_its_input_under_the_ways_that_ask_it_alone() {
    for row in &REFUSED {
        for compensation in Compensation::ALL {
            let made = (row.input)(compensation);
            if row.under.contains(&compensation) {
                let refused = made.expect_err(row.what);
                assert_eq!(refused, row.refusal, "{} under {compensation:?}", row.what);
                assert_eq!(refused.phrase().key.text(), row.key, "the key of {}", row.what);
                assert_eq!(refused.tone(), Tone::Refusal, "the tone of {}", row.what);
            } else {
                let laid = made.unwrap_or_else(|refusal| panic!("{} under {compensation:?}: {refusal:?}", row.what));
                assert_eq!(laid.spans().is_empty(), compensation == Compensation::InComputer, "{}", row.what);
            }
        }
    }
}

/// A rapid to `to`.
fn rapid(to: Point3) -> Move {
    Move::new(MoveKind::Rapid, Motion::Rapid { to }).expect("a rapid")
}

/// A straight cut to `to`.
fn line(to: Point3) -> Move {
    Move::new(MoveKind::Cut, Motion::Line { to, feed: FeedRef::Cut }).expect("a line")
}

/// A half turn cut to `to` about `centre`, counter-clockwise.
fn arc(to: Point3, centre: Point2) -> Move {
    let arc = ArcTo { to, centre, turn: Winding::CounterClockwise };
    Move::new(MoveKind::Cut, Motion::Arc { arc, feed: FeedRef::Cut }).expect("an arc")
}

/// A writer standing at the origin after its first rapid.
fn at_origin() -> ToolpathWriter {
    let mut writer = ToolpathWriter::new(feeds());
    writer.push(rapid(Point3::ORIGIN)).expect("a rapid from nowhere");
    writer
}

/// Ten mm along X from the origin.
const TEN: Point3 = Point3 { x: 10.0, y: 0.0, z: 0.0 };

/// One refusal of the writer: what is refused, the refusal reached by the steps of the case, its key.
struct WriterCase {
    /// What is refused.
    what: &'static str,
    /// The refusal the steps reach.
    reached: Result<(), MoveRefusal>,
    /// The refusal asked.
    refusal: MoveRefusal,
    /// Its key.
    key: &'static str,
}

/// Every refusal of compensation of the writer, each reached by its steps.
fn writer_cases() -> Vec<WriterCase> {
    let twice = {
        let mut writer = at_origin();
        writer.compensate(CompSide::Left).and_then(|()| writer.compensate(CompSide::Right))
    };
    let not_on = at_origin().cancel();
    let on_an_arc = {
        let mut writer = at_origin();
        writer.compensate(CompSide::Left).and_then(|()| writer.push(arc(TEN, Point2 { x: 5.0, y: 0.0 })))
    };
    let off_an_arc = {
        let mut writer = at_origin();
        let far = Point3 { x: 20.0, y: 0.0, z: 0.0 };
        writer
            .compensate(CompSide::Left)
            .and_then(|()| writer.push(line(TEN)))
            .and_then(|()| writer.cancel())
            .and_then(|()| writer.push(arc(far, Point2 { x: 15.0, y: 0.0 })))
    };
    let rapid_on = {
        let mut writer = at_origin();
        let up = Point3 { x: 10.0, y: 0.0, z: 5.0 };
        writer.compensate(CompSide::Right).and_then(|()| writer.push(line(TEN))).and_then(|()| writer.push(rapid(up)))
    };
    let up = |z| Point3 { z, ..TEN };
    let laid_still_twice = {
        let mut writer = at_origin();
        writer
            .compensate(CompSide::Left)
            .and_then(|()| writer.push(line(TEN)))
            .and_then(|()| writer.push(line(up(1.0))))
            .and_then(|()| writer.push(line(up(2.0))))
    };
    let told_still_twice = {
        let mut writer = at_origin();
        let far = Point3 { x: 20.0, y: 0.0, z: 0.0 };
        writer
            .compensate(CompSide::Left)
            .and_then(|()| writer.push(line(TEN)))
            .and_then(|()| writer.cancel())
            .and_then(|()| writer.push(line(far)))
            .and_then(|()| writer.tell(vec![line(TEN), line(up(1.0)), line(up(0.0)), line(far)]))
    };
    let told_with_no_span = at_origin().tell(vec![line(TEN)]);
    let told_elsewhere = {
        let mut writer = at_origin();
        let far = Point3 { x: 20.0, y: 0.0, z: 0.0 };
        writer
            .compensate(CompSide::Left)
            .and_then(|()| writer.push(line(TEN)))
            .and_then(|()| writer.cancel())
            .and_then(|()| writer.push(line(far)))
            .and_then(|()| writer.tell(vec![line(TEN)]))
    };
    let off = |kind| MoveRefusal::CompensationOffStraight { kind };
    let case = |what, reached, refusal, key| WriterCase { what, reached, refusal, key };
    vec![
        case("on twice", twice, MoveRefusal::CompensationTwice, "toolpath-move-compensation-twice"),
        case("off while off", not_on, MoveRefusal::CompensationNotOn, "toolpath-move-compensation-not-on"),
        case("on along an arc", on_an_arc, off(MoveKind::Cut), "toolpath-move-compensation-off-straight"),
        case("off along an arc", off_an_arc, off(MoveKind::Cut), "toolpath-move-compensation-off-straight"),
        case("a rapid while on", rapid_on, MoveRefusal::RapidCompensated, "toolpath-move-rapid-compensated"),
        case("still twice in a row", laid_still_twice, MoveRefusal::ZStillTwice, "toolpath-move-z-still-twice"),
        case("told still twice in a row", told_still_twice, MoveRefusal::ZStillTwice, "toolpath-move-z-still-twice"),
        case("a line told for no span", told_with_no_span, MoveRefusal::ToldOffSpan, "toolpath-move-told-off-span"),
        case("a line told ending elsewhere", told_elsewhere, MoveRefusal::ToldOffSpan, "toolpath-move-told-off-span"),
    ]
}

#[test]
fn every_refusal_of_compensation_of_the_writer_is_reached_by_its_steps_and_says_its_own_key() {
    for case in writer_cases() {
        assert_eq!(case.reached, Err(case.refusal), "{}", case.what);
        assert_eq!(case.refusal.phrase().key.text(), case.key, "the key of {}", case.what);
        assert_eq!(case.refusal.tone(), Tone::Error, "the tone of {}", case.what);
    }
}

#[test]
fn a_span_written_on_and_off_is_told_on_before_its_first_move_and_off_before_its_last() {
    for side in [CompSide::Left, CompSide::Right] {
        let mut writer = at_origin();
        let corner = Point3 { x: 10.0, y: 10.0, z: 0.0 };
        writer.compensate(side).expect("on");
        writer.push(line(TEN)).expect("on along a line");
        writer.push(line(corner)).expect("a line");
        writer.cancel().expect("off");
        writer.push(line(Point3::ORIGIN)).expect("off along a line");
        let path = writer.finish();
        let span = path.spans().first().expect("one span");
        assert_eq!(path.spans().len(), 1);
        assert_eq!(span.first(), 1);
        assert_eq!(span.last(), 3);
        assert_eq!(span.side(), side);
        let moves = path.moves();
        let expected = vec![
            ToldStep::Move(&moves[0]),
            ToldStep::On(side),
            ToldStep::Move(&moves[1]),
            ToldStep::Move(&moves[2]),
            ToldStep::Off,
            ToldStep::Move(&moves[3]),
        ];
        assert_eq!(path.told(), expected, "{side:?}");
        spans_hold(&path);
    }
}
