//! A STEP IN A BIG SKETCH DOES ABOUT THE WORK IT DOES IN A SMALL ONE, as the released time probes held the sketch to
//! its time. Each step is counted in the same run on a sketch of many shapes and on one of few - the points posed to
//! the solver, the parts it worked, the curves handed to the contours, the pairs of their boxes tried, the records
//! walked by a pass over the sketch ([`qymcad_math::work`]) - so the check reads the same on any machine; work growing
//! with the sketch where it should not grows as many times as the sketch is bigger.
//!
//! The steps: a frame of a drag, a constraint and a dimension laid, a curve deleted, a width tried while typed and a
//! rectangle's size tried again in its box, among 4 096 separate lines, arcs, rectangles or circles against 16; the
//! contours of the copies of a copy step; a pattern laid across a pattern; a drawing of 40 000 segments landed; a line
//! of a connected grid dragged and moved; a spline of 30 nodes and a large spline with its offset dragged.

use std::time::{Duration, Instant};

use qymcad_math::work::WorkDone;

use qymcad_curve2::{BSpline, Closure, Curve, Segment2, SplineThrough};
use qymcad_doc::{
    AnyId, BasePlane, ConstraintKind, CurveSide, DimLabel, DimMode, DimensionValue, DistanceAxis, EntityKind,
    EntityRec, FigureRec, FigureShape, Id, LabelAlong, LabelStand, SketchPointRec, SketchRec, SplineEnds, Turning,
    ValueInput, ValueKey,
};
use qymcad_math::{Point2, Vec2};
use qymcad_ops::{
    AddConstraint, AddDimension, ArcBy, CircleBy, DeleteItems, DragPoints, DrawingCurves, FigureSize, HeldSize,
    HeldTie, ItemTransform, LandDrawing, LandOp, LineBy, LinearLayout, OffsetItems, OffsetTie, OpRequest,
    PatternLayout, PatternRowBy, RectBy, SetFigure, SetValue, Shape, SketchItems, SketchOp, SketchPattern, SketchSeat,
    SourceFile, SplineBy, Spot, TransformItems, ValueOp,
};
use qymcad_session::{GestureStep, OpOutcome};

use crate::bench::{Among, Bench, curves, doubling, point_at, work_of};

/// How many times the work of a step among many shapes may be the work of the same step among few.
const AT_MOST: u64 = 10;

/// How many times each step is run; the work of the last is kept, what a step remembers laid by the runs before it.
const TRIES: u32 = 3;

/// How many times a node of a spline is dragged; the fastest is kept.
const DRAGS: u32 = 3;

/// A kind of separate shape.
#[derive(Clone, Copy, Debug)]
enum Kind {
    Lines,
    Arcs,
    Rectangles,
    Circles,
}

const KINDS: [Kind; 4] = [Kind::Lines, Kind::Arcs, Kind::Rectangles, Kind::Circles];

/// A step a person makes on a sketch.
#[derive(Clone, Copy, Debug)]
enum Step {
    /// A frame of a drag of a point after the first.
    Frame,
    /// An upright laid between the first point and the last.
    Tie,
    /// A distance of 15 laid between the first shape and the one beside it, 20 apart: inside the sketch, for one that
    /// grows it is solved whole at its new size; and short, for a corner drawn far stretches its rectangle over the
    /// grid, and every contour it lies round is written with it.
    Dimension,
    /// The first curve deleted.
    Delete,
}

const STEPS: [Step; 4] = [Step::Frame, Step::Tie, Step::Dimension, Step::Delete];

/// The shape of `kind` drawn in the first cell, 2 deg off level where it has a way.
fn shape(kind: Kind) -> Shape {
    match kind {
        Kind::Lines => {
            Shape::Line(LineBy { from: Spot::At(Point2::ORIGIN), to: Spot::At(Point2 { x: 10.0, y: 0.35 }) })
        }
        Kind::Arcs => Shape::Arc(ArcBy::Centre {
            centre: Spot::At(Point2 { x: 5.0, y: 0.0 }),
            start: Spot::At(Point2 { x: 10.0, y: 0.0 }),
            end: Point2 { x: 0.0, y: 0.2 },
            turning: Turning::CounterClockwise,
        }),
        Kind::Rectangles => {
            Shape::Rect(RectBy::Corners { first: Spot::At(Point2::ORIGIN), opposite: Point2 { x: 10.0, y: 6.0 } })
        }
        Kind::Circles => Shape::Circle(CircleBy::Centre {
            centre: Spot::At(Point2 { x: 5.0, y: 5.0 }),
            rim: Point2 { x: 9.0, y: 5.0 },
        }),
    }
}

/// Every curve of `sketch` copied by `by`, the copies free of the curves they were copied from; answers the work it
/// did.
fn copied(bench: &mut Bench, sketch: Id<SketchRec>, by: Vec2) -> WorkDone {
    work_of(|| bench.copy_all(sketch, by))
}

/// `2^doublings` separate shapes of `kind` on a grid 20 mm apart, each laid by copying all the sketch held; answers
/// the work of the last copy.
fn spread(bench: &mut Bench, sketch: Id<SketchRec>, kind: Kind, doublings: u32) -> WorkDone {
    let _first = bench.draw(sketch, shape(kind));
    let mut last = WorkDone::default();
    for k in 0..doublings {
        last = copied(bench, sketch, doubling(k, 20.0));
    }
    bench.settle();
    last
}

/// The first point of `sketch` a curve stands on, the point of the shape beside it alike, and the last.
struct Ends {
    first: Id<SketchPointRec>,
    beside: Id<SketchPointRec>,
    last: Id<SketchPointRec>,
}

fn ends_of(bench: &Bench, sketch: Id<SketchRec>) -> Ends {
    let held = bench.sketch_held(sketch);
    let own: Vec<Id<SketchPointRec>> = held.points.ids().filter(|p| !held.frame.holds(*p)).collect();
    let beside = held.point_at(own[0]).and_then(|at| point_at(&held, at + doubling(0, 20.0)));
    Ends { first: own[0], beside: beside.expect("the shape beside the first"), last: own[own.len() - 1] }
}

/// The time of one run of `request`, undone after; `None` where it is not done.
fn timed(bench: &mut Bench, request: &OpRequest) -> Option<Duration> {
    let started = Instant::now();
    let outcome = bench.outcome(request);
    let took = started.elapsed();
    matches!(outcome, OpOutcome::Done { .. }).then(|| {
        bench.undo_steps(1);
        took
    })
}

/// The work of one run of `request`, undone after; `None` where it is not done.
fn ran(bench: &mut Bench, request: &OpRequest) -> Option<WorkDone> {
    let mut outcome = None;
    let work = work_of(|| outcome = Some(bench.outcome(request)));
    matches!(outcome, Some(OpOutcome::Done { .. })).then(|| {
        bench.undo_steps(1);
        work
    })
}

/// The work of the last of [`TRIES`] runs of `request`, each undone after.
fn ran_again(bench: &mut Bench, request: &OpRequest) -> Option<WorkDone> {
    (0..TRIES).map(|_| ran(bench, request)).last().flatten()
}

/// The work of the last of [`TRIES`] frames of a drag of `point` after the first; the drag undone after.
fn frame_of(bench: &mut Bench, sketch: Id<SketchRec>, point: Id<SketchPointRec>) -> Option<WorkDone> {
    let from = bench.sketch_held(sketch).point_at(point)?;
    let drag = |to: Point2| OpRequest::Sketch(SketchOp::DragPoints(DragPoints { sketch, grip: vec![point], to }));
    let _first = bench.session.gesture(GestureStep::Begin(drag(from + Vec2 { x: 0.5, y: 0.5 })));
    let last = (1..=TRIES)
        .map(|k| {
            work_of(|| {
                let _frame =
                    bench.session.gesture(GestureStep::Update(drag(from + Vec2 { x: 1.0, y: 1.0 } * f64::from(k))));
            })
        })
        .last();
    let done = bench.session.gesture(GestureStep::Finish);
    if matches!(done, OpOutcome::Done { .. }) {
        bench.undo_steps(1);
    }
    last
}

/// The work of `step` on `sketch`, the last of [`TRIES`] runs.
fn measured(bench: &mut Bench, sketch: Id<SketchRec>, step: Step) -> Option<WorkDone> {
    let Ends { first, beside, last } = ends_of(bench, sketch);
    let dimension = AddDimension {
        sketch,
        kind: ConstraintKind::Distance { first, second: beside, axis: DistanceAxis::Aligned },
        value: ValueInput::Literal(15.0),
        mode: DimMode::Driving,
        label: DimLabel { stand: LabelStand::Default, along: LabelAlong::Default },
        name: None,
        if_held: HeldSize::Refused,
    };
    let curve = bench.sketch_held(sketch).entities.ids().next()?;
    let request = match step {
        Step::Frame => return frame_of(bench, sketch, first),
        Step::Tie => OpRequest::Sketch(SketchOp::Constrain(AddConstraint {
            sketch,
            kind: ConstraintKind::Vertical { first, second: last },
            if_held: HeldTie::Refused,
        })),
        Step::Dimension => OpRequest::Sketch(SketchOp::Dimension(dimension)),
        Step::Delete => OpRequest::Sketch(SketchOp::DeleteItems(DeleteItems {
            sketch,
            items: SketchItems { entities: vec![curve], ..SketchItems::default() },
        })),
    };
    ran_again(bench, &request)
}

/// A sketch of separate shapes in a bench of its own.
struct Spread {
    bench: Bench,
    sketch: Id<SketchRec>,
    /// The work of the last copy step.
    last_copy: WorkDone,
}

fn spread_of(kind: Kind, doublings: u32) -> Spread {
    let mut bench = Bench::new(&format!("scale-{kind:?}-{doublings}"));
    let sketch = bench.sketch();
    let last_copy = spread(&mut bench, sketch, kind, doublings);
    Spread { bench, sketch, last_copy }
}

/// A STEP AMONG MANY SHAPES COSTS WHAT IT COSTS AMONG FEW: every step on 4 096 separate shapes of each kind does no
/// more than ten times the work of the same step on 16, of every kind counted. Reported behaviour: a constraint or a
/// dimension laid in a sketch of 300 lines took seconds to minutes; a frame of a drag among 70 000 lines took 0.43 s
/// rebuilt whole.
#[test]
fn a_step_among_many_shapes_costs_what_it_costs_among_few() {
    let mut failures = Vec::new();
    for kind in KINDS {
        let mut many = spread_of(kind, 12);
        let mut few = spread_of(kind, 4);
        for step in STEPS {
            let among_many = measured(&mut many.bench, many.sketch, step);
            let among_few = measured(&mut few.bench, few.sketch, step);
            let Some((many, few)) = among_many.zip(among_few) else {
                failures.push(format!("{kind:?}, {step:?}: not done among 4 096 ({among_many:?}) or among 16"));
                continue;
            };
            let grown = Among { many, few }.grown(AT_MOST);
            if !grown.is_empty() {
                failures.push(format!("{kind:?}, {step:?}: {}", grown.join("; ")));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// THE CONTOURS OF SEPARATE SHAPES ARE FOUND WITHOUT A PASS OF ALL PAIRS: the copy that takes 2 048 shapes to 4 096
/// does no more than three times 256 times the work of the copy that takes 8 to 16, as work in proportion to the shapes
/// laid does; every curve met with every other would be 65 536 times. Measured before in the released program: the
/// contours of 10 000 separate lines 3 s in a release build.
#[test]
fn the_contours_of_separate_shapes_are_found_without_a_pass_of_all_pairs() {
    let mut failures = Vec::new();
    for kind in [Kind::Lines, Kind::Rectangles, Kind::Circles] {
        let many = spread_of(kind, 12);
        let few = spread_of(kind, 4);
        let grown = Among { many: many.last_copy, few: few.last_copy }.grown(3 * 256);
        if !grown.is_empty() {
            failures.push(format!("{kind:?}: 2 048 copies against 8: {}", grown.join("; ")));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The width of a rectangle: the key of its dimension and the corners it is laid between.
struct Width {
    key: ValueKey,
    first: Id<SketchPointRec>,
    second: Id<SketchPointRec>,
}

/// The width of the rectangle `figure` of `sketch`: the dimension its size laid between its first two corners. Found by
/// the corners of the figure and not by where points stand: the points of the frame of the sketch stand nearer.
fn width_of(bench: &Bench, sketch: Id<SketchRec>, figure: Id<FigureRec>) -> Width {
    let held = bench.sketch_held(sketch);
    let corners = match held.figures.get(figure).map(|f| &f.shape) {
        Some(FigureShape::Rectangle(frame)) => frame.corners,
        other => panic!("a rectangle: {other:?}"),
    };
    let between = |kind: &ConstraintKind| {
        let ConstraintKind::Distance { first, second, .. } = kind else { return false };
        (*first == corners.first && *second == corners.second) || (*first == corners.second && *second == corners.first)
    };
    let laid = held.constraints.iter().find(|c| c.dimension.is_some() && between(&c.kind)).expect("the width");
    let key = ValueKey::Dimension(DimensionValue { sketch, constraint: laid.id });
    Width { key, first: corners.first, second: corners.second }
}

/// The work of the figures of one value typed, `last` the one it ends at: `typed` is the request of a figure typed so
/// far.
fn figures(bench: &mut Bench, last: f64, typed: &dyn Fn(f64) -> OpRequest) -> Figures {
    let first = work_of(|| {
        let _first = bench.session.gesture(GestureStep::Begin(typed(1.0)));
    });
    let later = work_of(|| {
        for value in [12.0, 30.0, last] {
            let _tried = bench.session.gesture(GestureStep::Update(typed(value)));
        }
    });
    let _finished = bench.session.gesture(GestureStep::Finish);
    bench.settle();
    Figures { first, later }
}

/// The work of the figures of one value typed: the first, which opens the value, and the three after it together.
#[derive(Clone, Copy, Debug)]
struct Figures {
    first: WorkDone,
    later: WorkDone,
}

/// A VALUE TRIED WHILE TYPED TOUCHES ONLY THE PART IT SIZES: the width of the first of 4 096 rectangles typed figure by
/// figure, and its size tried again in the box of the rectangle, do no more than ten times the work of the same among
/// 16 - the first figure, which opens the value, and those after it; the width typed to 90 and applied stands at 90 between the corners.
/// Every figure tried took the whole document back and solved the whole sketch: 79-104 ms a figure among 10 000 lines
/// in a test build of the released program, against 1.2 ms the part alone.
#[test]
fn a_value_tried_while_typed_touches_only_the_part_it_sizes() {
    let mut costs = Vec::new();
    for doublings in [12, 4] {
        let Spread { mut bench, sketch, .. } = spread_of(Kind::Rectangles, doublings);
        let figure = bench.sketch_held(sketch).figures.iter().find_map(|f| match f.shape {
            FigureShape::Rectangle(_) => Some(f.id),
            FigureShape::Polygon(_) | FigureShape::Slot => None,
        });
        let figure = figure.expect("a rectangle");
        let resized = |width: f64| {
            OpRequest::Sketch(SketchOp::SetFigure(SetFigure {
                sketch,
                figure,
                size: FigureSize::Rect { width: ValueInput::Literal(width), height: ValueInput::Literal(6.0) },
                references: Vec::new(),
            }))
        };
        let reopened = figures(&mut bench, 125.0, &resized);
        let Width { key, first, second } = width_of(&bench, sketch, figure);
        let typed = |width: f64| {
            OpRequest::Value(ValueOp::SetValue(SetValue { key: key.clone(), input: ValueInput::Literal(width) }))
        };
        let width = figures(&mut bench, 90.0, &typed);
        let held = bench.sketch_held(sketch);
        let at = |point| held.points.get(point).map(|p| p.at);
        let apart = at(first).zip(at(second)).map(|(a, b)| a.distance(b));
        assert!(apart.is_some_and(|w| (w - 90.0).abs() < 1e-6), "the width typed to 90 stands at {apart:?}");
        costs.push(Tried { width, reopened });
    }
    let many = &costs[0];
    let few = &costs[1];
    let rows = [
        Paid { what: "the first figure of a width", work: Among { many: many.width.first, few: few.width.first } },
        Paid { what: "the later figures of a width", work: Among { many: many.width.later, few: few.width.later } },
        Paid {
            what: "the first figure of a rectangle reopened",
            work: Among { many: many.reopened.first, few: few.reopened.first },
        },
        Paid {
            what: "the later figures of a rectangle reopened",
            work: Among { many: many.reopened.later, few: few.reopened.later },
        },
    ];
    let faults: Vec<String> = rows
        .iter()
        .filter_map(|row| {
            let grown = row.work.grown(AT_MOST);
            (!grown.is_empty()).then(|| format!("{}: {}", row.what, grown.join("; ")))
        })
        .collect();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The work of one kind of figure among many shapes and among few.
struct Paid {
    what: &'static str,
    work: Among,
}

/// What the figures of a value tried cost: a width typed, and a rectangle's size tried again in its box.
struct Tried {
    width: Figures,
    reopened: Figures,
}

/// The line `by` drawn into `sketch`; answers the curve.
fn line(bench: &mut Bench, sketch: Id<SketchRec>, by: LineBy) -> Id<EntityRec> {
    curves(&bench.draw(sketch, Shape::Line(by)))[0]
}

/// A row of a pattern: `count` copies `step` apart.
fn row(count: u32, step: Vec2) -> PatternRowBy {
    PatternRowBy {
        count: ValueInput::Literal(f64::from(count)),
        spacing: ValueInput::Literal(step.length()),
        direction: qymcad_ops::RowDirectionBy {
            from: qymcad_doc::RowFrom::AxisX,
            angle: ValueInput::Literal(step.heading().to_degrees()),
            way: qymcad_doc::RowWay::Along,
        },
    }
}

/// A pattern of `count` copies of `curve` `step` apart.
fn patterned(sketch: Id<SketchRec>, curve: Id<EntityRec>, layout: PatternRowBy) -> OpRequest {
    OpRequest::Sketch(SketchOp::Pattern(SketchPattern {
        sketch,
        pattern: None,
        source: vec![curve],
        points: Vec::new(),
        layout: PatternLayout::Linear(Box::new(LinearLayout { first: layout, second: None })),
    }))
}

/// A grid of `n` level lines patterned across `n` upright ones: the work of the second pattern, and the contours left.
struct Crossed {
    work: WorkDone,
    contours: usize,
}

fn crossed(n: u32) -> Crossed {
    let mut bench = Bench::new(&format!("scale-crossed-{n}"));
    let sketch = bench.sketch();
    let long = 20.0 * f64::from(n);
    let across = LineBy { from: Spot::At(Point2 { x: 0.0, y: -10.0 }), to: Spot::At(Point2 { x: long, y: -10.0 }) };
    let up = LineBy { from: Spot::At(Point2 { x: -10.0, y: 0.0 }), to: Spot::At(Point2 { x: -10.0, y: long }) };
    let level = line(&mut bench, sketch, across);
    let upright = line(&mut bench, sketch, up);
    let _rows = bench.run(&patterned(sketch, level, row(n, Vec2 { x: 0.0, y: 20.0 })));
    let work = work_of(|| {
        let _columns = bench.run(&patterned(sketch, upright, row(n, Vec2 { x: 20.0, y: 0.0 })));
    });
    Crossed { work, contours: bench.sketch_held(sketch).contours.len() }
}

/// A PATTERN ACROSS A PATTERN LAYS ITS COPIES WITH ONE PASS: 100 level lines patterned, then 100 upright ones across
/// them - a grid of 9 604 cells, the first line of each way crossing none - does no more than three times 100 times the
/// work of the same grid of 10 by 10, as work in proportion to the cells does. Reported behaviour: each copy of the
/// second pattern laid the contours of the growing grid again, 29 s for a grid of 200 in a release build.
#[test]
fn a_pattern_across_a_pattern_lays_its_copies_with_one_pass() {
    let many = crossed(100);
    let few = crossed(10);
    assert!(many.contours > 9_000, "the grid of 100 holds {} contours, not its cells", many.contours);
    let grown = Among { many: many.work, few: few.work }.grown(300);
    assert!(grown.is_empty(), "the grid of 100 against the grid of 10: {}", grown.join("; "));
}

/// The work of scaling the whole of a sketch of `2^doublings` separate rectangles, each held by its width and height.
fn scaled_whole(doublings: u32) -> WorkDone {
    let mut bench = Bench::new(&format!("scale-whole-{doublings}"));
    let sketch = bench.sketch();
    let _drawn = bench.draw(sketch, shape(Kind::Rectangles));
    let figure = bench.sketch_held(sketch).figures.ids().next().expect("a rectangle");
    let _sized = bench.run(&OpRequest::Sketch(SketchOp::SetFigure(SetFigure {
        sketch,
        figure,
        size: FigureSize::Rect { width: ValueInput::Literal(10.0), height: ValueInput::Literal(6.0) },
        references: Vec::new(),
    })));
    for k in 0..doublings {
        let _copied = copied(&mut bench, sketch, doubling(k, 20.0));
    }
    bench.settle();
    let entities = bench.sketch_held(sketch).entities.ids().collect();
    let scale = OpRequest::Sketch(SketchOp::Transform(TransformItems {
        sketch,
        entities,
        texts: Vec::new(),
        points: Vec::new(),
        how: ItemTransform::Scale { about: Point2::ORIGIN, factor: ValueInput::Literal(1.5) },
    }));
    let sizes = |bench: &Bench| bench.sketch_held(sketch).constraints.iter().filter(|c| c.dimension.is_some()).count();
    assert!(sizes(&bench) == 2 << doublings, "each rectangle holds its width and its height: {} sizes", sizes(&bench));
    ran(&mut bench, &scale).expect("the whole sketch scaled")
}

/// A SKETCH SCALED WHOLE IS READ ONCE FOR ALL ITS SIZES: every size of 128 rectangles moved at once does no more than
/// twice 8 times the work of the same among 16, as work in proportion to the shapes does. Which cut of a corner a
/// size belongs to is looked for by its points; looked for over all the constraints for every curve beside every size
/// it grew as the square of the drawing, and a scale of a big one took minutes.
#[test]
fn a_sketch_scaled_whole_is_read_once_for_all_its_sizes() {
    let grown = Among { many: scaled_whole(7), few: scaled_whole(4) }.grown(2 * 8);
    assert!(grown.is_empty(), "128 rectangles against 16: {}", grown.join("; "));
}

/// A drawing landed as a sketch in a bench of its own: the work of the landing, and how many points and curves of the
/// drawing the sketch holds.
pub(crate) struct Landed {
    pub(crate) bench: Bench,
    pub(crate) sketch: Id<SketchRec>,
    work: WorkDone,
    points: usize,
    curves: usize,
}

/// A drawing of `n` rectangles 10 x 6 on a grid 20 apart, each four segments, landed.
fn rectangles_landed(n: u32) -> Landed {
    let mut side = 1;
    while side * side < n {
        side += 1;
    }
    let mut segments = Vec::new();
    for k in 0..n {
        let at = Point2 { x: f64::from(k % side) * 20.0, y: f64::from(k / side) * 20.0 };
        let corners = [at, at + Vec2 { x: 10.0, y: 0.0 }, at + Vec2 { x: 10.0, y: 6.0 }, at + Vec2 { x: 0.0, y: 6.0 }];
        for i in 0..4 {
            segments.push(Curve::Line(Segment2 { from: corners[i], to: corners[(i + 1) % 4] }));
        }
    }
    landed(&format!("scale-drawing-{n}"), segments)
}

/// A drawing of `plates` round plates 100 apart in a row, sixteen letters on each - closed splines of six nodes - and
/// one frame round them all, landed: curves inside curves of every size, as a stencil or an emblem is drawn.
fn letters_landed(plates: u32) -> Landed {
    let across = f64::from(plates) * 100.0;
    let frame = [
        Point2 { x: -60.0, y: -60.0 },
        Point2 { x: across, y: -60.0 },
        Point2 { x: across, y: 60.0 },
        Point2 { x: -60.0, y: 60.0 },
    ];
    let mut drawn: Vec<Curve> =
        (0..4).map(|k| Curve::Line(Segment2 { from: frame[k], to: frame[(k + 1) % 4] })).collect();
    let round = |centre: Point2, radius: f64, nodes: u32| {
        let turn = std::f64::consts::TAU / f64::from(nodes);
        let nodes = (0..nodes).map(|k| {
            // every other node drawn in, so the letter is no circle
            let out = if k % 2 == 0 { radius } else { radius * 0.8 };
            centre + Vec2 { x: out * (turn * f64::from(k)).cos(), y: out * (turn * f64::from(k)).sin() }
        });
        let through = SplineThrough { nodes: nodes.collect(), handles: Vec::new(), closure: Closure::Closed };
        Curve::Spline(BSpline::through(&through).expect("a closed spline"))
    };
    for plate in 0..plates {
        let middle = Point2 { x: f64::from(plate) * 100.0, y: 0.0 };
        drawn.push(round(middle, 45.0, 12));
        for letter in 0..16_u32 {
            let off = Vec2 { x: f64::from(letter % 4) * 12.0 - 18.0, y: f64::from(letter / 4) * 12.0 - 18.0 };
            drawn.push(round(middle + off, 4.0, 6));
        }
    }
    landed(&format!("scale-letters-{plates}"), drawn)
}

/// `drawn` landed as a sketch in a bench named `name`.
pub(crate) fn landed(name: &str, drawn: Vec<Curve>) -> Landed {
    let mut bench = Bench::new(name);
    let land = LandDrawing {
        curves: DrawingCurves::of(drawn),
        source: SourceFile {
            file_name: "drawing.dxf".to_owned(),
            extension: "dxf".to_owned(),
            bytes: Vec::new().into(),
            side: Vec::new(),
        },
        seat: SketchSeat::World(BasePlane::Xy),
        part: bench.part(),
    };
    let mut made = Vec::new();
    let work = work_of(|| made = bench.run(&OpRequest::Land(LandOp::Drawing(land))));
    let sketch = made.iter().find_map(|id| if let AnyId::Sketch(s) = id { Some(*s) } else { None });
    let sketch = sketch.expect("the sketch of the drawing");
    let held = bench.sketch_held(sketch);
    let points = held.points.ids().filter(|p| !held.frame.holds(*p)).count();
    let curves = held.entities.len();
    Landed { bench, sketch, work, points, curves }
}

/// A DRAWING OF FORTY THOUSAND SEGMENTS COMES IN WHOLE: 10 000 rectangles of four segments land as 40 000 lines on
/// 40 000 points - each corner one point shared by its two sides - for no more than three times 100 times the work of
/// 100 rectangles. Measured through the window of the released program: 70 000 segments took 5.3 s to land, every end
/// looked for among every point made before it.
#[test]
fn a_drawing_of_forty_thousand_segments_comes_in_whole() {
    let many = rectangles_landed(10_000);
    let few = rectangles_landed(100);
    assert_eq!(many.points, 40_000, "every rectangle is four points, its corners shared by its sides");
    assert_eq!(many.curves, 40_000, "every segment is a line of the sketch");
    let grown = Among { many: many.work, few: few.work }.grown(300);
    assert!(grown.is_empty(), "40 000 segments against 400: {}", grown.join("; "));
}

/// A DRAWING IS BROUGHT IN AND MOVED WHOLE IN PROPORTION TO ITS CURVES: letters on plates inside one frame, eight times
/// the plates, land and are moved, every curve of them, for no more than two times eight times the work. Reported
/// behaviour: a drawing of three thousand splines held the window for tens of seconds when it was moved.
#[test]
fn a_drawing_of_letters_lands_and_moves_whole_in_proportion_to_its_curves() {
    let steps = |plates: u32| {
        let mut landed = letters_landed(plates);
        let count = usize::try_from(plates).expect("a count of plates");
        assert_eq!(landed.curves, 4 + 17 * count, "the curves of {plates} plates");
        let held = landed.bench.sketch_held(landed.sketch);
        assert_eq!(held.contours.len(), 1 + 17 * count, "every letter, every plate and the frame bound a contour");
        let every = OpRequest::Sketch(SketchOp::Transform(TransformItems {
            sketch: landed.sketch,
            entities: held.entities.ids().collect(),
            texts: Vec::new(),
            points: Vec::new(),
            how: ItemTransform::Move { by: Vec2 { x: 3.0, y: -2.0 } },
        }));
        let moved = ran_again(&mut landed.bench, &every).expect("the drawing moved");
        DrawingSteps { landed: landed.work, moved }
    };
    let (many, few) = (steps(32), steps(4));
    let landed = Among { many: many.landed, few: few.landed }.grown(16);
    let moved = Among { many: many.moved, few: few.moved }.grown(16);
    assert!(landed.is_empty() && moved.is_empty(), "32 plates against 4: landed {landed:?}, moved {moved:?}");
}

/// The work of a drawing landed and of all of it moved.
struct DrawingSteps {
    landed: WorkDone,
    moved: WorkDone,
}

/// A connected grid of `2^doublings` level lines and as many upright ones 20 apart, each laid by copying the lines of
/// its way; answers the level line in the middle.
fn copied_grid(bench: &mut Bench, sketch: Id<SketchRec>, doublings: u32) -> Id<EntityRec> {
    let n = 1_u32 << doublings;
    let long = 20.0 * f64::from(n);
    let _first = line(
        bench,
        sketch,
        LineBy { from: Spot::At(Point2 { x: 0.0, y: -10.0 }), to: Spot::At(Point2 { x: long, y: -10.0 }) },
    );
    for k in 0..doublings {
        let _took = copied(bench, sketch, Vec2 { x: 0.0, y: 20.0 * f64::from(1_u32 << k) });
    }
    let rows: Vec<Id<EntityRec>> = bench.sketch_held(sketch).entities.ids().collect();
    let column = LineBy { from: Spot::At(Point2 { x: -10.0, y: 0.0 }), to: Spot::At(Point2 { x: -10.0, y: long }) };
    let _upright = line(bench, sketch, column);
    for k in 0..doublings {
        let ups: Vec<Id<EntityRec>> = bench.sketch_held(sketch).entities.ids().filter(|e| !rows.contains(e)).collect();
        let request = OpRequest::Sketch(SketchOp::Transform(TransformItems {
            sketch,
            entities: ups,
            texts: Vec::new(),
            points: Vec::new(),
            how: ItemTransform::Copy { by: Vec2 { x: 20.0 * f64::from(1_u32 << k), y: 0.0 } },
        }));
        let _copies = bench.run(&request);
    }
    bench.settle();
    let middle = -10.0 + 20.0 * f64::from(n / 2);
    let held = bench.sketch_held(sketch);
    let at = |id| held.point_at(id);
    let found = rows.iter().copied().find(|e| match held.entities.get(*e).map(|r| &r.kind) {
        Some(EntityKind::Line(ends)) => at(ends.start).is_some_and(|p| (p.y - middle).abs() < 1e-6),
        _ => false,
    });
    found.expect("the row in the middle")
}

/// The work of a frame of a drag of the end of the middle row of a grid and of a move of that row.
struct GridSteps {
    frame: WorkDone,
    moved: WorkDone,
}

fn grid_steps(doublings: u32) -> GridSteps {
    let mut bench = Bench::new(&format!("scale-grid-{doublings}"));
    let sketch = bench.sketch();
    let middle = copied_grid(&mut bench, sketch, doublings);
    let end = match bench.sketch_held(sketch).entities.get(middle).map(|e| e.kind.clone()) {
        Some(EntityKind::Line(ends)) => ends.end,
        other => panic!("a line: {other:?}"),
    };
    let frame = frame_of(&mut bench, sketch, end).expect("a frame");
    let move_up = OpRequest::Sketch(SketchOp::Transform(TransformItems {
        sketch,
        entities: vec![middle],
        texts: Vec::new(),
        points: Vec::new(),
        how: ItemTransform::Move { by: Vec2 { x: 0.0, y: 7.0 } },
    }));
    let moved = ran_again(&mut bench, &move_up).expect("the row moved");
    GridSteps { frame, moved }
}

/// A LINE OF A CONNECTED GRID IS DRAGGED AND MOVED IN A FRAME: in a grid of 128 by 128, every line crossing the lines
/// across it, a frame of a drag of the end of the middle row and a move of that row do no more than three times eight
/// times the work of the same in a grid of 16, as work in proportion to the cells round the line does. Reported
/// behaviour: in a grid of 200 every drag and every edit waited, 0.7 s a frame in a release build.
#[test]
fn a_line_of_a_connected_grid_is_dragged_and_moved_in_a_frame() {
    let many = grid_steps(7);
    let few = grid_steps(4);
    let frame = Among { many: many.frame, few: few.frame }.grown(24);
    let moved = Among { many: many.moved, few: few.moved }.grown(24);
    assert!(frame.is_empty() && moved.is_empty(), "a grid of 128 against 16: frame {frame:?}, move {moved:?}");
}

/// The time of a drag of the node at `place` of the spline `curve` of `sketch` by 1 mm, each run of it undone, the
/// fastest of [`DRAGS`].
fn node_dragged(bench: &mut Bench, sketch: Id<SketchRec>, curve: Id<EntityRec>, place: usize) -> Duration {
    let node = match bench.sketch_held(sketch).entities.get(curve).map(|e| e.kind.clone()) {
        Some(EntityKind::Spline { nodes, .. }) => nodes[place].point,
        other => panic!("a spline: {other:?}"),
    };
    let from = bench.sketch_held(sketch).point_at(node).expect("the node");
    let to = from + Vec2 { x: 1.0, y: 1.0 };
    let drag = OpRequest::Sketch(SketchOp::DragPoints(DragPoints { sketch, grip: vec![node], to }));
    (0..DRAGS).filter_map(|_| timed(bench, &drag)).min().expect("the node dragged")
}

/// A SKETCH WITH A SPLINE OF THIRTY NODES IS DRAGGED QUICKLY: a node of an open spline zigzagging through 30 nodes led
/// 1 mm, the sketch solved and its contours laid again, within 250 ms in the tier of time of a release build
/// ([`qymcad_math::work::measures_time`]): the layout of a spline is not counted. Every search of a place along a
/// spline laid the spline out to the sag afresh: 1.0 s a rebuild at 30 nodes in the released program.
#[test]
fn a_sketch_with_a_spline_of_thirty_nodes_is_dragged_quickly() {
    let mut bench = Bench::new("scale-spline-30");
    let sketch = bench.sketch();
    let nodes = (0..30_u32)
        .map(|k| Spot::At(Point2 { x: f64::from(k) * 3.0, y: if k % 2 == 0 { 0.0 } else { 6.0 } }))
        .collect();
    let spline = curves(&bench.draw(sketch, Shape::Spline(SplineBy { nodes, ends: SplineEnds::Open })))[0];
    let took = node_dragged(&mut bench, sketch, spline, 15);
    let budget = Duration::from_millis(250);
    assert!(
        !qymcad_math::work::measures_time() || took < budget,
        "a node of a spline of 30 nodes dragged took {took:?}, budget {budget:?}"
    );
}

/// The nodes of the large closed spline of the released probe, some 650 mm across.
const LARGE: [Point2; 39] = [
    Point2 { x: -62.0, y: 202.0 },
    Point2 { x: -125.0, y: 161.0 },
    Point2 { x: -159.0, y: 115.0 },
    Point2 { x: -85.0, y: 98.0 },
    Point2 { x: -163.0, y: 58.0 },
    Point2 { x: -256.0, y: 59.0 },
    Point2 { x: -228.0, y: -7.0 },
    Point2 { x: -139.0, y: 39.0 },
    Point2 { x: -136.0, y: -32.0 },
    Point2 { x: -167.0, y: -95.0 },
    Point2 { x: -83.0, y: -127.0 },
    Point2 { x: -66.0, y: -64.0 },
    Point2 { x: -26.0, y: -117.0 },
    Point2 { x: 88.0, y: -88.0 },
    Point2 { x: 48.0, y: -52.0 },
    Point2 { x: 131.0, y: -41.0 },
    Point2 { x: 158.0, y: -85.0 },
    Point2 { x: 229.0, y: -24.0 },
    Point2 { x: 132.0, y: 18.0 },
    Point2 { x: 181.0, y: 55.0 },
    Point2 { x: 112.0, y: 147.0 },
    Point2 { x: 62.0, y: 105.0 },
    Point2 { x: 60.0, y: 164.0 },
    Point2 { x: 155.0, y: 186.0 },
    Point2 { x: 83.0, y: 231.0 },
    Point2 { x: 27.0, y: 182.0 },
    Point2 { x: 21.0, y: 238.0 },
    Point2 { x: -58.0, y: 240.0 },
    Point2 { x: -174.0, y: 267.0 },
    Point2 { x: -299.0, y: 247.0 },
    Point2 { x: -422.0, y: 161.0 },
    Point2 { x: -378.0, y: 85.0 },
    Point2 { x: -304.0, y: 161.0 },
    Point2 { x: -284.0, y: 212.0 },
    Point2 { x: -197.0, y: 177.0 },
    Point2 { x: -277.0, y: 112.0 },
    Point2 { x: -196.0, y: 123.0 },
    Point2 { x: -169.0, y: 191.0 },
    Point2 { x: -98.0, y: 215.0 },
];

/// A SKETCH OF A LARGE SPLINE AND ITS OFFSET IS DRAGGED WITHIN A FRAME: a closed spline of 39 nodes some 650 mm across
/// and its copy offset by 3, a node of the spline led 1 mm and the two laid again, within 400 ms in the tier of time of
/// a release build ([`qymcad_math::work::measures_time`]). Every rebuild of it took 1.34 s in the released program -
/// the place of each segment sought along the whole curve, each point of one loop tried against every edge of the
/// other.
#[test]
fn a_sketch_of_a_large_spline_and_its_offset_is_dragged_within_a_frame() {
    let mut bench = Bench::new("scale-spline-offset");
    let sketch = bench.sketch();
    let nodes = LARGE.iter().map(|p| Spot::At(*p)).collect();
    let spline = curves(&bench.draw(sketch, Shape::Spline(SplineBy { nodes, ends: SplineEnds::Closed })))[0];
    let offset = OffsetItems {
        sketch,
        entities: vec![spline],
        distance: ValueInput::Literal(3.0),
        side: CurveSide::Left,
        tie: OffsetTie::Tied,
    };
    let copies = bench.run(&OpRequest::Sketch(SketchOp::Offset(offset)));
    assert!(!curves(&copies).is_empty(), "GUARD: the spline is offset");
    let took = node_dragged(&mut bench, sketch, spline, 20);
    let budget = Duration::from_millis(400);
    assert!(
        !qymcad_math::work::measures_time() || took < budget,
        "a node of the large spline with its offset dragged took {took:?}, budget {budget:?}"
    );
}
