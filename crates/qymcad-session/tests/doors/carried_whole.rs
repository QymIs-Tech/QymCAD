//! A DRAWING DRAGGED WHOLE, OR A PART OF IT NOTHING TIES TO THE REST, IS CARRIED AND WRITTEN ONCE: while a drag moves
//! it, a frame writes, solves and finds nothing, and says how far it went; let go, the sketch is the one the same drag
//! run at once leaves, in one step. What is held or tied is dragged as ever, frame by frame.

use qymcad_doc::{
    ConstraintKind, EntityKind, EntityRec, Id, PathFill, PathTurn, RowFrom, RowWay, SketchPointRec, SketchRec,
    UndoOutcome, ValueInput,
};
use qymcad_math::work::WorkKind;
use qymcad_math::{Point2, Vec2};
use qymcad_ops::{
    AddConstraint, DragPoints, HeldTie, LineBy, LinearLayout, OffsetItems, OffsetTie, OpRequest, PathLayout,
    PatternLayout, PatternRowBy, RectBy, RowDirectionBy, Shape, SketchOp, SketchPattern, Spot,
};
use qymcad_session::{GestureStep, OpOutcome};

use crate::bench::{Bench, work_of};
use crate::held::loops_of;
use crate::remembered::{Drawn, drawn, own_points};

/// How far the drags of these checks lead the drawing.
const BY: Vec2 = Vec2 { x: 37.5, y: -12.25 };
/// The frames of a drag.
const FRAMES: u32 = 5;
/// Two places closer than this are one, mm: the rounding of a point moved at once against one moved by a solve.
const SAME: f64 = 1e-9;

/// The points a drag grips and where the first of them stands.
struct Grip {
    points: Vec<Id<SketchPointRec>>,
    from: Point2,
}

impl Grip {
    /// `points` of the sketch of `drawn`.
    fn of(drawn: &Drawn, points: Vec<Id<SketchPointRec>>) -> Grip {
        let from = drawn.bench.sketch_held(drawn.sketch).point_at(points[0]).expect("the point gripped");
        Grip { points, from }
    }

    /// The request that leads them by `by`.
    fn led(&self, drawn: &Drawn, by: Vec2) -> OpRequest {
        let grip = self.points.clone();
        OpRequest::Sketch(SketchOp::DragPoints(DragPoints { sketch: drawn.sketch, grip, to: self.from + by }))
    }
}

/// The frames of a drag by [`BY`], the button still down.
fn frames(drawn: &mut Drawn, grip: &Grip) {
    for k in 1..=FRAMES {
        let request = grip.led(drawn, BY * (f64::from(k) / f64::from(FRAMES)));
        let step = if k == 1 { GestureStep::Begin(request) } else { GestureStep::Update(request) };
        let framed = drawn.bench.session.gesture(step);
        assert!(!matches!(framed, OpOutcome::Refused(_)), "frame {k}: {framed:?}");
    }
}

/// How far the session says the drag has carried the sketch.
fn carried(drawn: &Drawn) -> Option<Vec2> {
    let read = drawn.bench.session.read();
    read.carried_sketch().filter(|carried| carried.sketch == drawn.sketch).map(|carried| carried.by)
}

impl Drawn {
    /// The farthest a point of this sketch stands from the same point of the `other`; endless for other points or
    /// loops. The ids of the contours are told apart by nothing: a frame that found a region takes an id for it.
    fn apart(&self, other: &Drawn) -> f64 {
        let (a, b) = (self.bench.sketch_held(self.sketch), other.bench.sketch_held(other.sketch));
        if loops_of(&a) != loops_of(&b) || !a.points.ids().eq(b.points.ids()) {
            return f64::INFINITY;
        }
        a.points.iter().zip(b.points.iter()).map(|(p, q)| p.at.distance(q.at)).fold(0.0, f64::max)
    }
}

/// The sketch of `make` after the drag of `grip` run at once, through the door of every run.
fn run_at_once(make: &dyn Fn(&str) -> Drawn, points: &dyn Fn(&Drawn) -> Vec<Id<SketchPointRec>>) -> Drawn {
    let mut once = make("carried-once");
    let grip = Grip::of(&once, points(&once));
    let request = grip.led(&once, BY);
    let _outcome = once.bench.outcome(&request);
    once.bench.settle();
    once
}

#[test]
fn a_drag_of_the_whole_drawing_writes_nothing_until_it_is_let_go() {
    let mut whole = drawn("carried-whole");
    let grip = Grip::of(&whole, own_points(&whole));
    let was = whole.bench.sketch_held(whole.sketch);
    let steps = whole.bench.session.read().names().undo.len();
    let work = work_of(|| frames(&mut whole, &grip));
    for kind in [WorkKind::PartWorked, WorkKind::PairTried, WorkKind::CurveArranged, WorkKind::PointPosed] {
        assert_eq!(work.of(kind), 0, "{kind:?} while the drawing is carried");
    }
    assert_eq!(carried(&whole), Some(BY), "how far the drawing is carried");
    assert_eq!(whole.bench.sketch_held(whole.sketch), was, "the sketch while it is carried");

    let finished = whole.bench.session.gesture(GestureStep::Finish);
    assert!(matches!(finished, OpOutcome::Done { .. }), "{finished:?}");
    whole.bench.settle();
    assert_eq!(carried(&whole), None, "let go, nothing is carried");
    assert_eq!(whole.bench.session.read().names().undo.len(), steps + 1, "one step");
    let once = run_at_once(&drawn, &own_points);
    let far = whole.apart(&once);
    assert!(far < SAME, "the drawing let go stands {far} mm from the drag run at once");
    assert!(matches!(whole.bench.session.undo(), UndoOutcome::Undone { .. }), "undone");
    assert_eq!(whole.bench.sketch_held(whole.sketch), was, "undone, the drawing stands where it stood");
}

#[test]
fn a_carried_drawing_given_up_stands_where_it_stood_and_one_brought_back_makes_no_step() {
    let mut whole = drawn("carried-given-up");
    let grip = Grip::of(&whole, own_points(&whole));
    let was = whole.bench.sketch_held(whole.sketch);
    let steps = whole.bench.session.read().names().undo.len();
    frames(&mut whole, &grip);
    let _given_up = whole.bench.session.gesture(GestureStep::Cancel);
    assert_eq!(carried(&whole), None, "given up, nothing is carried");
    assert_eq!(whole.bench.sketch_held(whole.sketch), was, "given up");

    frames(&mut whole, &grip);
    let back = grip.led(&whole, Vec2::ZERO);
    let _back = whole.bench.session.gesture(GestureStep::Update(back));
    let finished = whole.bench.session.gesture(GestureStep::Finish);
    assert!(matches!(finished, OpOutcome::Unchanged), "brought back where it stood: {finished:?}");
    assert_eq!(whole.bench.sketch_held(whole.sketch), was, "brought back");
    assert_eq!(whole.bench.session.read().names().undo.len(), steps, "no step");
}

#[test]
fn a_drag_whose_grip_changes_on_the_way_writes_how_far_the_drawing_went_first() {
    let mut whole = drawn("carried-regripped");
    let grip = Grip::of(&whole, own_points(&whole));
    let was = whole.bench.sketch_held(whole.sketch);
    frames(&mut whole, &grip);
    let last = *grip.points.last().expect("a point");
    let stood = was.point_at(last).expect("the last point");
    let further = stood + BY + Vec2 { x: 0.5, y: 0.5 };
    let one = DragPoints { sketch: whole.sketch, grip: vec![last], to: further };
    let _framed = whole.bench.session.gesture(GestureStep::Update(OpRequest::Sketch(SketchOp::DragPoints(one))));
    assert_eq!(carried(&whole), None, "another grip: the frames are written");
    let _finished = whole.bench.session.gesture(GestureStep::Finish);
    whole.bench.settle();
    let now = whole.bench.sketch_held(whole.sketch);
    let led = now.point_at(last).expect("the last point");
    assert!(led.distance(further) < 1e-6, "the point gripped last stands at {led:?}, led to {further:?}");
    let first = grip.points[0];
    let went = now.point_at(first).zip(was.point_at(first)).map(|(now, was)| now.distance(was + BY));
    assert!(went.is_some_and(|off| off < 1e-6), "the rest of the drawing stands {went:?} from where it was carried");
}

/// The points of the last line, circle and arc of the chain: three curves nothing ties to the rest.
fn three_apart(drawn: &Drawn) -> Vec<Id<SketchPointRec>> {
    let held = drawn.bench.sketch_held(drawn.sketch);
    let curves: Vec<_> = held.entities.iter().collect();
    let line = curves.iter().rfind(|curve| matches!(curve.kind, EntityKind::Line(_)));
    let last = curves.iter().rev().take(2);
    line.into_iter().chain(last).flat_map(|curve| curve.kind.points()).collect()
}

/// The points of the first of the chain's last circles and of its last line drawn: what stands before any copy of them.
fn line_and_circle(drawn: &Drawn) -> Vec<Id<SketchPointRec>> {
    let held = drawn.bench.sketch_held(drawn.sketch);
    let line = held.entities.iter().filter(|curve| matches!(curve.kind, EntityKind::Line(_))).nth(71);
    let circle = held.entities.iter().find(|curve| matches!(curve.kind, EntityKind::Circle { .. }));
    line.into_iter().chain(circle).flat_map(|curve| curve.kind.points()).collect()
}

/// A PART OF A DRAWING NOTHING TIES TO THE REST IS CARRIED AS THE WHOLE IS. Reported behaviour: of two copies of a
/// drawing of 3 236 curves one selected and dragged would cost a frame every curve of both.
#[test]
fn a_part_nothing_ties_to_the_rest_is_carried_and_the_rest_stands() {
    let mut part = drawn("carried-part");
    let grip = Grip::of(&part, three_apart(&part));
    let was = part.bench.sketch_held(part.sketch);
    let work = work_of(|| frames(&mut part, &grip));
    for kind in [WorkKind::PartWorked, WorkKind::PairTried, WorkKind::CurveArranged, WorkKind::PointPosed] {
        assert_eq!(work.of(kind), 0, "{kind:?} while the part is carried");
    }
    assert_eq!(carried(&part), Some(BY), "how far the part is carried");
    assert_eq!(part.bench.sketch_held(part.sketch), was, "the sketch while its part is carried");
    let shown = part.bench.session.read().carried_sketch().map(|carried| carried.shown(&was)).expect("carried");

    let finished = part.bench.session.gesture(GestureStep::Finish);
    assert!(matches!(finished, OpOutcome::Done { .. }), "{finished:?}");
    part.bench.settle();
    let now = part.bench.sketch_held(part.sketch);
    for point in was.points.iter() {
        let by = if grip.points.contains(&point.id) { BY } else { Vec2::ZERO };
        for (what, sketch) in [("shown", &shown), ("let go", &now)] {
            let at = sketch.point_at(point.id).expect("the point stands");
            assert!(at.distance(point.at + by) < SAME, "{what}: a point of {:?} stands at {at:?}", point.at);
        }
    }
    let once = run_at_once(&drawn, &three_apart);
    let far = part.apart(&once);
    assert!(far < SAME, "the part let go stands {far} mm from the drag run at once");
}

/// Where a drag of frames leaves what it leads.
#[derive(Clone, Copy)]
enum Lands {
    /// Where the same drag run at once does: the ties leave one place.
    AsAtOnce,
    /// At the pointer: what no tie holds to a point that stays stands as the frames led it, one from another.
    AtThePointer,
}

/// A sketch a drag does not carry whole, and why.
struct Held {
    why: &'static str,
    make: fn(&str) -> Drawn,
    grip: fn(&Drawn) -> Vec<Id<SketchPointRec>>,
    lands: Lands,
}

/// The sketch of the chain with `tie` of its points laid.
fn tied(name: &str, tie: impl Fn(&Drawn) -> ConstraintKind) -> Drawn {
    let mut made = drawn(name);
    let kind = tie(&made);
    let sketch = made.sketch;
    let add = AddConstraint { sketch, kind, if_held: HeldTie::Refused };
    let _tied = made.bench.run(&OpRequest::Sketch(SketchOp::Constrain(add)));
    made.bench.settle();
    made
}

/// The line of [`three_apart`].
fn last_line(drawn: &Drawn) -> Id<EntityRec> {
    let held = drawn.bench.sketch_held(drawn.sketch);
    let lines = held.entities.iter().filter(|curve| matches!(curve.kind, EntityKind::Line(_)));
    lines.last().expect("a line").id
}

/// The sketch of the chain with the last line laid out in a row of two, or an offset of it laid.
fn copied(name: &str, how: impl Fn(&Drawn) -> SketchOp) -> Drawn {
    let mut made = drawn(name);
    let op = how(&made);
    let _copied = made.bench.run(&OpRequest::Sketch(op));
    made.bench.settle();
    made
}

/// The last line in a row of two, 9 mm apart.
fn in_a_row(drawn: &Drawn) -> SketchOp {
    let number = ValueInput::Literal;
    let direction = RowDirectionBy { from: RowFrom::AxisX, angle: number(20.0), way: RowWay::Along };
    let first = PatternRowBy { count: number(2.0), spacing: number(9.0), direction };
    SketchOp::Pattern(SketchPattern {
        sketch: drawn.sketch,
        pattern: None,
        source: vec![last_line(drawn)],
        points: Vec::new(),
        layout: PatternLayout::Linear(Box::new(LinearLayout { first, second: None })),
    })
}

/// The last line offset by 2 mm and held at it.
fn offset_held(drawn: &Drawn) -> SketchOp {
    SketchOp::Offset(OffsetItems {
        sketch: drawn.sketch,
        entities: vec![last_line(drawn)],
        distance: ValueInput::Literal(2.0),
        side: qymcad_doc::CurveSide::Left,
        tie: OffsetTie::Tied,
    })
}

/// The last curve in a row of two along the last line.
fn along_a_path(drawn: &Drawn) -> SketchOp {
    let held = drawn.bench.sketch_held(drawn.sketch);
    let number = ValueInput::Literal;
    SketchOp::Pattern(SketchPattern {
        sketch: drawn.sketch,
        pattern: None,
        source: held.entities.iter().last().map(|curve| curve.id).into_iter().collect(),
        points: Vec::new(),
        layout: PatternLayout::Path(PathLayout {
            path: vec![last_line(drawn)],
            count: number(2.0),
            spacing: number(5.0),
            fill: PathFill::Spacing,
            turn: PathTurn::Kept,
            way: RowWay::Along,
        }),
    })
}

/// The points of the copy of a row and of a circle.
fn copy_and_circle(drawn: &Drawn) -> Vec<Id<SketchPointRec>> {
    let held = drawn.bench.sketch_held(drawn.sketch);
    let copies = held.patterns.iter().flat_map(|row| row.copies.iter().filter_map(|copy| held.entities.get(*copy)));
    let circle = held.entities.iter().find(|curve| matches!(curve.kind, EntityKind::Circle { .. }));
    copies.chain(circle).flat_map(|curve| curve.kind.points()).collect()
}

/// The chain with a rectangle beside it.
fn with_a_rectangle(name: &str) -> Drawn {
    let mut made = drawn(name);
    let first = Spot::At(Point2 { x: 200.0, y: 200.0 });
    let corners = RectBy::Corners { first, opposite: Point2 { x: 230.0, y: 215.0 } };
    let _sides = made.bench.draw(made.sketch, Shape::Rect(corners));
    made.bench.settle();
    made
}

/// The points of a side of the rectangle of [`with_a_rectangle`] and of a circle.
fn side_and_circle(drawn: &Drawn) -> Vec<Id<SketchPointRec>> {
    let held = drawn.bench.sketch_held(drawn.sketch);
    let circle = held.entities.iter().find(|curve| matches!(curve.kind, EntityKind::Circle { .. }));
    let side = held.entities.get(last_line(drawn));
    side.into_iter().chain(circle).flat_map(|curve| curve.kind.points()).collect()
}

/// Whether a constraint of `sketch` ties `point` to a point that is not `gripped`.
fn tied_to_what_stays(sketch: &SketchRec, point: Id<SketchPointRec>, gripped: &[Id<SketchPointRec>]) -> bool {
    sketch.constraints.iter().any(|one| {
        let mut points = Vec::new();
        one.kind.each_point(&mut |named| points.push(named));
        points.contains(&point) && points.iter().any(|named| !gripped.contains(named))
    })
}

/// A sketch of one line.
fn one_line(name: &str) -> Drawn {
    let mut bench = Bench::new(name);
    let sketch = bench.sketch();
    let line = LineBy { from: Spot::At(Point2 { x: 3.0, y: 4.0 }), to: Spot::At(Point2 { x: 20.0, y: 9.0 }) };
    let _line = bench.draw(sketch, Shape::Line(line));
    bench.settle();
    Drawn { bench, sketch }
}

#[test]
fn a_sketch_held_somewhere_is_dragged_frame_by_frame_to_where_it_is_led() {
    let all_but_one = |drawn: &Drawn| own_points(drawn).into_iter().skip(1).collect::<Vec<_>>();
    let cases = [
        Held {
            why: "a point held fixed",
            make: |name| tied(name, |drawn| ConstraintKind::Fixed { point: own_points(drawn)[9] }),
            grip: own_points,
            lands: Lands::AsAtOnce,
        },
        Held {
            why: "a point level with the origin",
            make: |name| {
                tied(name, |drawn| {
                    let held = drawn.bench.sketch_held(drawn.sketch);
                    let origin = held.frame.points().next().expect("the origin of the sketch");
                    ConstraintKind::Horizontal { first: origin, second: own_points(drawn)[64] }
                })
            },
            grip: own_points,
            lands: Lands::AsAtOnce,
        },
        Held { why: "one line", make: one_line, grip: own_points, lands: Lands::AsAtOnce },
        Held { why: "a point left out of the grip", make: drawn, grip: all_but_one, lands: Lands::AtThePointer },
        Held {
            why: "a line a row of copies is laid from",
            make: |name| copied(name, in_a_row),
            grip: line_and_circle,
            lands: Lands::AsAtOnce,
        },
        Held {
            why: "a line an offset is held at",
            make: |name| copied(name, offset_held),
            grip: line_and_circle,
            lands: Lands::AsAtOnce,
        },
        Held {
            why: "a line that is the path of a row",
            make: |name| copied(name, along_a_path),
            grip: line_and_circle,
            lands: Lands::AsAtOnce,
        },
        Held {
            why: "the copy of a row",
            make: |name| copied(name, in_a_row),
            grip: copy_and_circle,
            lands: Lands::AsAtOnce,
        },
        Held {
            why: "a side of a rectangle",
            make: with_a_rectangle,
            grip: side_and_circle,
            lands: Lands::AtThePointer,
        },
        Held {
            why: "a part level with a curve that stays",
            make: |name| {
                tied(name, |drawn| ConstraintKind::Horizontal {
                    first: own_points(drawn)[0],
                    second: three_apart(drawn)[0],
                })
            },
            grip: three_apart,
            lands: Lands::AtThePointer,
        },
    ];
    let mut faults = Vec::new();
    for Held { why, make, grip, lands } in cases {
        let mut framed = make("carried-held");
        let gripped = Grip::of(&framed, grip(&framed));
        let was = framed.bench.sketch_held(framed.sketch);
        frames(&mut framed, &gripped);
        if let Some(by) = carried(&framed) {
            faults.push(format!("{why}: carried whole by {by:?}"));
        }
        let _finished = framed.bench.session.gesture(GestureStep::Finish);
        framed.bench.settle();
        let far = match lands {
            Lands::AsAtOnce => framed.apart(&run_at_once(&make, &grip)),
            Lands::AtThePointer => {
                let now = framed.bench.sketch_held(framed.sketch);
                let off = |id: &Id<SketchPointRec>| Some(now.point_at(*id)?.distance(was.point_at(*id)? + BY));
                let free = gripped.points.iter().filter(|id| !tied_to_what_stays(&now, **id, &gripped.points));
                free.map(|id| off(id).unwrap_or(f64::INFINITY)).fold(0.0, f64::max)
            }
        };
        if far > 1e-6 {
            faults.push(format!("{why}: dragged frame by frame it stands {far} mm from where it is led"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A FRAME REFUSED LETS NOTHING GO THAT THE DRAG HAS CARRIED: led by another grip to a place that is no number, the
/// drawing is still carried as far as the frame before left it, and let go it stands there.
#[test]
fn a_frame_refused_leaves_the_drawing_carried_where_the_frame_before_did() {
    let mut whole = drawn("carried-refused");
    let grip = Grip::of(&whole, own_points(&whole));
    let was = whole.bench.sketch_held(whole.sketch);
    frames(&mut whole, &grip);
    let to = Point2 { x: f64::NAN, y: 0.0 };
    let nowhere = DragPoints { sketch: whole.sketch, grip: grip.points[..1].to_vec(), to };
    let refused = whole.bench.session.gesture(GestureStep::Update(OpRequest::Sketch(SketchOp::DragPoints(nowhere))));
    assert!(matches!(refused, OpOutcome::Refused(_)), "GUARD: the frame is refused: {refused:?}");
    assert_eq!(carried(&whole), Some(BY), "carried after the frame refused");
    let _finished = whole.bench.session.gesture(GestureStep::Finish);
    whole.bench.settle();
    let now = whole.bench.sketch_held(whole.sketch);
    for point in &grip.points {
        let went = was.point_at(*point).zip(now.point_at(*point)).map(|(from, to)| to.distance(from + BY));
        assert!(went.is_some_and(|off| off < SAME), "a point let go stands {went:?} from where it was carried");
    }
}
