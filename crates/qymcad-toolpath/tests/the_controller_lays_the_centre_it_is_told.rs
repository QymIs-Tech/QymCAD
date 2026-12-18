//! THE RADIUS TOLD TO THE CONTROLLER (`G41`/`G42` ... `G40`). A contour whose radius is left to the controller is
//! told the line of the part, and the controller offsetting that line by the radius - its convex joints rounded - lays
//! the centre the program lays itself, over seeded outlines, sides, directions, stocks, leads and entries; a contour
//! told the wear alone is told its centre, on the side its cut keeps the wall, the inverse wear on the other; every
//! span goes on and off along a straight fed move and holds no rapid; a contour compensated in the program tells
//! nothing; and every refusal of compensation, of the profile and of the writer, is reached by its input and says its
//! own key.

use proptest::prelude::*;
use qymcad_curve2::{Contour, Curve, LineJoints, Offset, OffsetSide, TaggedEdge, Winding};
use qymcad_math::{Length, Point2, Point3, Vec2, tol};
use qymcad_phrase::{Said, Tone};
use qymcad_toolpath::{
    ArcTo, CompSide, CompSpan, Compensation, Direction, Entry, EntrySlope, FeedRef, InnerCorners, Lead, LeadSize,
    Leads, Leg, Motion, Move, MoveKind, MoveRefusal, ProfileJob, ProfileRefusal, Side, SpindleTurn, Start, Tabs,
    TabsSpec, ToldStep, Toolpath, ToolpathWriter,
};

#[expect(dead_code, reason = "each probe of the toolpath takes what it needs of the shared kit")]
#[path = "common/kit.rs"]
mod kit;
use kit::{Hand, feeds, gap, job, mill_6, polygon, rounded_rectangle, seen_from_above, shapes, sided, square, wanted};

/// The shape of a lead.
#[derive(Clone, Copy, Debug)]
enum LeadShape {
    /// A straight lead.
    Straight,
    /// An arc lead.
    Arc,
}

/// Leads in and out of `length` mm, of `shape`.
fn leads(length: f64, shape: LeadShape) -> Leads {
    let size = LeadSize::new(Length::mm(length)).expect("a lead");
    let lead = match shape {
        LeadShape::Straight => Lead::Straight(size),
        LeadShape::Arc => Lead::Arc(size),
    };
    Leads { lead_in: lead, lead_out: lead }
}

/// The radius of the 6 mm cutter of the kit, mm.
fn radius() -> f64 {
    mill_6().radius().mm
}

/// The fed moves of the centre within `span`, each seen from above.
fn centre_of(path: &Toolpath, span: &CompSpan) -> Vec<Curve> {
    let count = span.last() + 1 - span.first();
    let legs = path.legs().skip(span.first()).take(count);
    legs.map(|leg| seen_from_above(&leg).expect("a fed move of a span")).collect()
}

/// The moves told in place of the moves of `span`, each seen from above, the first from where the centre's begins.
fn told_of(path: &Toolpath, span: &CompSpan) -> Vec<Curve> {
    let mut from = path.moves()[span.first() - 1].to();
    let mut out = Vec::new();
    for step in span.told() {
        out.push(seen_from_above(&Leg { start: Start::At(from), step }).expect("a fed move told"));
        from = step.to();
    }
    out
}

/// The curves between the first and the last of `curves`: what runs while compensation is wholly on.
fn between(curves: &[Curve]) -> &[Curve] {
    curves.get(1..curves.len().saturating_sub(1)).unwrap_or_default()
}

/// The one chain of `curves`, end to end.
fn chain_of(curves: &[Curve]) -> Contour<usize> {
    let edges = curves.iter().enumerate().map(|piece| TaggedEdge { curve: piece.1.clone(), tag: piece.0 }).collect();
    Contour::new(edges).expect("the moves of a span run end to end")
}

/// THE CONTROL MODEL: where a controller runs the centre of a cutter told `line` on `side` - each move offset by the
/// radius to that side, met with its neighbours: trimmed where a concave joint crosses, joined by an arc where a
/// convex one opens. A controller looks one move ahead and one behind: it never trims the run against a far piece of
/// itself, as a lead out coming back over the place of the lead in does, so each move is offset with its two
/// neighbours and only its own pieces kept.
fn offset_by_controller(line: &[Curve], side: CompSide) -> Vec<Contour<usize>> {
    let side = match side {
        CompSide::Left => OffsetSide::Left,
        CompSide::Right => OffsetSide::Right,
    };
    let by = Offset { distance: Length::mm(radius()), side };
    let mut kept = Vec::new();
    for at in 0..line.len() {
        let first = at.saturating_sub(1);
        let window = &line[first..(at + 2).min(line.len())];
        let own = at - first;
        let offset = chain_of(window).offset_joined(by, LineJoints::Rounded).expect("the controller offsets a move");
        for edge in offset.iter().flat_map(Contour::edges).filter(|edge| edge.tag == own) {
            kept.push(Contour::new(vec![edge.clone()]).expect("a piece of the centre"));
        }
    }
    kept
}

/// The farthest any of nine places along each of `curves` stands from the nearest of `chains`, seen from above.
fn farthest(curves: &[Curve], chains: &[Contour<usize>]) -> f64 {
    let places = curves.iter().flat_map(|curve| (0..=8).map(move |k| curve.at(f64::from(k) / 8.0)));
    places.map(|at| gap(chains, Point3::at(at, 0.0))).fold(0.0, f64::max)
}

/// Whether `step` is a straight fed move.
fn straight(step: &Move) -> bool {
    matches!(step.motion(), Motion::Line { .. })
}

/// Whether the step told is a straight fed move.
fn straight_told(step: &ToldStep<'_>) -> bool {
    match step {
        ToldStep::Move(step) => straight(step),
        ToldStep::On(_) | ToldStep::Off => false,
    }
}

/// THE SPANS OF `path` HOLD THEIR LAW: in order and apart, each going on and off along a straight fed move of the
/// centre and holding no rapid; and what the program tells turns compensation on and off in turn, once a span, each
/// time along a straight fed move.
fn spans_hold(path: &Toolpath) {
    let moves = path.moves();
    let mut after = 0;
    for span in path.spans() {
        assert!(span.first() >= after && span.first() < span.last(), "the spans are in order and apart: {span:?}");
        assert!(straight(&moves[span.first()]), "on along a straight fed move: {:?}", moves[span.first()]);
        assert!(straight(&moves[span.last()]), "off along a straight fed move: {:?}", moves[span.last()]);
        let within = &moves[span.first()..=span.last()];
        assert!(within.iter().all(|step| step.kind() != MoveKind::Rapid), "a rapid compensated in {span:?}");
        after = span.last() + 1;
    }
    let told = path.told();
    let mut on = false;
    let mut turned_on = 0;
    for pair in told.windows(2) {
        let [step, next] = pair else { continue };
        match step {
            ToldStep::On(_) => {
                assert!(!on, "compensation goes on while it is on");
                assert!(straight_told(next), "on before {next:?}");
                on = true;
                turned_on += 1;
            }
            ToldStep::Off => {
                assert!(on, "compensation goes off while it is off");
                assert!(straight_told(next), "off before {next:?}");
                on = false;
            }
            ToldStep::Move(step) => assert!(!on || step.kind() != MoveKind::Rapid, "a rapid told compensated"),
        }
    }
    assert!(matches!(told.last(), Some(ToldStep::Move(_)) | None), "the program ends on a move");
    assert!(!on, "compensation is left on at the end");
    assert_eq!(turned_on, path.spans().len(), "compensation goes on once a span");
}

/// The program of `path` is its centre: every span told by its own moves, the moves told one by one as laid.
fn told_the_centre(path: &Toolpath) {
    assert!(path.spans().iter().all(|span| span.told().is_empty()), "a line told in place of the centre");
    let told: Vec<&Move> = path
        .told()
        .into_iter()
        .filter_map(|step| match step {
            ToldStep::Move(step) => Some(step),
            ToldStep::On(_) | ToldStep::Off => None,
        })
        .collect();
    let laid: Vec<&Move> = path.moves().iter().collect();
    assert_eq!(told, laid, "the moves told are not the centre");
}

/// THE CONTROLLER OF `path` LAYS ITS CENTRE: in every span the line told, offset by the radius to the side told, runs
/// where the centre runs between the move compensation goes on along and the one it goes off along - each within an
/// offset of the other - at the level of the span; and the start-up ends square to the line, the radius off it.
fn the_controller_lays_the_centre(path: &Toolpath) {
    assert!(!path.spans().is_empty(), "no span told to the controller");
    let within = tol::OFFSET.mm;
    for span in path.spans() {
        assert!(!span.told().is_empty(), "the centre told in place of the line of the part: {span:?}");
        let level = path.moves()[span.first()].to().z;
        let flat = span.told().iter().all(|step| (step.to().z - level).abs() <= tol::SAME_POINT.mm);
        assert!(flat, "the line told leaves the level of its span {level}");
        let told = told_of(path, span);
        let centre = centre_of(path, span);
        let by_controller = offset_by_controller(between(&told), span.side());
        let laid = [chain_of(between(&centre))];
        let run: Vec<Curve> = by_controller.iter().flat_map(Contour::edges).map(|edge| edge.curve.clone()).collect();
        let off = farthest(between(&centre), &by_controller);
        assert!(off <= within, "the centre laid stands {off} off the controller's in {span:?}");
        let off = farthest(&run, &laid);
        assert!(off <= within, "the controller's centre stands {off} off the one laid in {span:?}");
        let started = span.told()[0].to().flat().distance(path.moves()[span.first()].to().flat());
        assert!((started - radius()).abs() <= within, "the start-up ends {started} off the line, not the radius");
    }
}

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

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    #[test]
    fn the_controller_offsetting_the_line_told_lays_the_centre_the_program_lays(
        chain in outline(),
        side in prop_oneof![Just(Side::Outside), Just(Side::Inside)],
        direction in prop_oneof![Just(Direction::Climb), Just(Direction::Conventional)],
        stock in -0.3..0.8_f64,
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

/// Where a span goes on and off, and on which side: a span with the line it tells left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SpanAt {
    /// The place of the move it goes on along.
    first: usize,
    /// The place of the move it goes off along.
    last: usize,
    /// The side told.
    side: CompSide,
}

/// Where every span of `path` goes on and off, and on which side.
fn places(path: &Toolpath) -> Vec<SpanAt> {
    path.spans().iter().map(|span| SpanAt { first: span.first(), last: span.last(), side: span.side() }).collect()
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

/// THE MOVES OF EVERY SPAN OF `path` GO FORWARD: no straight move turns back on the one before it - a controller
/// offsets a reversed move to the other side of it - and no two moves along Z alone stand in a row - a controller
/// looks one move ahead in the plane. `what` names the case.
fn spans_go_forward(path: &Toolpath, what: &str) {
    let moves = path.moves();
    for span in path.spans() {
        let mut at = moves[span.first().saturating_sub(1)].motion().to();
        let mut way_before: Option<Vec2> = None;
        let mut still_before = false;
        for step in &moves[span.first()..=span.last()] {
            let to = step.motion().to();
            let flat = Vec2 { x: to.x - at.x, y: to.y - at.y };
            let still = flat.length() <= tol::SAME_POINT.mm;
            assert!(!(still && still_before), "{what}: two moves along Z alone in a row, the second to {to:?}");
            if !still && straight(step) {
                let way = flat * (1.0 / flat.length());
                if let Some(before) = way_before {
                    assert!(before.dot(way) > -0.5, "{what}: the motion turns back at {at:?} in {span:?}");
                }
                way_before = Some(way);
            } else if !still {
                way_before = None;
            }
            still_before = still;
            at = to;
        }
    }
}

/// A CONTOUR TOLD THE WEAR GOES OVER ITS TABS FORWARD ONLY: under the wear and the inverse wear, outside and inside,
/// down a ramp, straight down and with no lead length to spare, every span goes on and off as its law says and its
/// moves never turn back nor stand still in the plane twice in a row - up onto each tab fed, down past it once.
#[test]
fn a_contour_told_the_wear_goes_over_its_tabs_forward_never_turning_back_nor_still_twice() {
    let spec = TabsSpec { count: 4, width: Length::mm(6.0), height: Length::mm(1.0) };
    let tabs = Some(Tabs::new(spec).expect("tabs"));
    for compensation in [Compensation::Wear, Compensation::InverseWear] {
        for side in [Side::Outside, Side::Inside] {
            let chains = sided(&[square(40.0)], side);
            for entry in [Entry::Ramp(EntrySlope::DEFAULT), Entry::Plunge] {
                let what = format!("{compensation:?} {side:?} {entry:?}");
                let base = job(&chains, Direction::Climb, leads(2.0, LeadShape::Straight));
                let path = ProfileJob { compensation, tabs, entry, ..base }.toolpath();
                let path = path.unwrap_or_else(|refusal| panic!("{what}: {refusal:?}"));
                assert!(!path.spans().is_empty(), "{what}: no span told");
                spans_hold(&path);
                spans_go_forward(&path, &what);
            }
        }
    }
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

/// The ways that tell the controller anything.
const TOLD: &[Compensation] = &[Compensation::InControl, Compensation::Wear, Compensation::InverseWear];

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
        what: "tabs under the line of the part",
        input: |compensation| {
            let chains = sided(&[square(30.0)], Side::Outside);
            let spec = TabsSpec { count: 4, width: Length::mm(6.0), height: Length::mm(1.0) };
            let tabs = Some(Tabs::new(spec).expect("tabs"));
            let straight = leads(2.0, LeadShape::Straight);
            ProfileJob { compensation, tabs, ..job(&chains, Direction::Climb, straight) }.toolpath()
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
