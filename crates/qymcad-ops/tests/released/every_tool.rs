//! EVERY TOOL OF A SKETCH KEEPS ITS WORK ON A BIG SKETCH: each tool, through the one edit door, on sketches of
//! thousands of shapes - 2 048 separate rectangles, a grid of two patterns of 60, an array of 200 rectangles tied into
//! one part, 2 048 shapes of four kinds - does no more than five settles of that sketch of the work that goes over the
//! whole sketch ([`WHOLE`]), and leaves the contours of its curves pasted into a new sketch. A tool that settles the
//! whole sketch for every element it lays does as many settles as elements, and is caught on any machine: the work is
//! counted ([`qymcad_math::work`]). The settle of a sketch is counted in the same run: a point drawn far from
//! everything. The same holds on the largest sketch of the private sample of the report.
//!
//! Reported behaviour: a line and one across it, each patterned 200 times, and every operation waited 30 s - the
//! pattern laid the sketch again for each of its copies.

use qymcad_math::work::WorkDone;

use qymcad_doc::{
    ConstraintKind, CurveSide, DistanceAxis, EntityKind, EntityRec, EntityUse, Id, LinePoints, RoundSize,
    SketchPointRec, SketchRec, SplineEnds, Turning,
};
use qymcad_math::{Length, Point2, Vec2};
use qymcad_ops::{
    ArcBy, BreakAt, CircleBy, ClipHow, ClipRequest, CornerSet, CornerTool, DeleteItems, EllipseBy, ExtendCurve,
    ExtendEnds, ExtendTill, GeomPick, HeldSize, HeldTie, ItemTransform, LineBy, LinearLayout, MirrorAbout, MirrorItems,
    OffsetItems, OffsetTie, OpRequest, PatternLayout, PolygonBy, PolygonFit, RectBy, SetUse, Shape, SketchItems,
    SketchOp, SketchPattern, SlotBy, SplineBy, Spot, Stitch, TrimAt, stitched_points,
};
use qymcad_session::OpOutcome;

use crate::bench::{Bench, curves, doubling, points};
use crate::by_steps::{Compared, same, seen};
use crate::kit::{Leg, corner_cut, ends, lit, row_by_step, transformed};
use crate::ties::{constrain, dimension};

mod size;

use size::{SETTLES, Size, WHOLE};

/// A big sketch of the probe.
#[derive(Clone, Copy, Debug)]
enum Big {
    Rectangles,
    Grid,
    Array,
    Mixed,
}

const BIGS: [Big; 4] = [Big::Rectangles, Big::Grid, Big::Array, Big::Mixed];

/// What the stitch of a sketch is known to find: points to make one, none, or not known (a sample of a report).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stitches {
    /// Some points within the reach of the stitch.
    Found,
    /// No point within its reach.
    NoneFound,
    /// Not known.
    Unknown,
}

impl Big {
    /// What the stitch of the big sketch finds: the array lays its copies on points of its source; the others hold
    /// no two points within 0.5 mm.
    fn stitches(self) -> Stitches {
        match self {
            Big::Array => Stitches::Found,
            Big::Rectangles | Big::Grid | Big::Mixed => Stitches::NoneFound,
        }
    }
}

/// The sketch copied `doublings` times, across and up in turn, onto a grid of cells `pitch` apart.
fn doubled(bench: &mut Bench, sketch: Id<SketchRec>, doublings: u32, pitch: f64) {
    for k in 0..doublings {
        bench.copy_all(sketch, doubling(k, pitch));
    }
}

fn rect(at: Point2) -> Shape {
    Shape::Rect(RectBy::Corners { first: Spot::At(at), opposite: at + Vec2 { x: 10.0, y: 6.0 } })
}

fn segment(leg: Leg) -> Shape {
    Shape::Line(LineBy { from: Spot::At(leg.from), to: Spot::At(leg.to) })
}

fn circle(centre: Point2, radius: f64) -> Shape {
    Shape::Circle(CircleBy::Centre { centre: Spot::At(centre), rim: centre + Vec2 { x: radius, y: 0.0 } })
}

/// A constraint of `kind` laid in `sketch`, left out where held.
fn laid(bench: &mut Bench, sketch: Id<SketchRec>, kind: ConstraintKind) {
    let _laid = bench.run(&constrain(sketch, kind, HeldTie::LeftOut));
}

/// The curves a pattern of the grid copies, and the step of its copies.
struct Way {
    source: Vec<Id<EntityRec>>,
    step: Vec2,
}

/// The big sketch `big` drawn into `sketch`.
fn drawn(bench: &mut Bench, sketch: Id<SketchRec>, big: Big) {
    match big {
        Big::Rectangles => {
            let _first = bench.draw(sketch, rect(Point2::ORIGIN));
            doubled(bench, sketch, 11, 20.0);
        }
        Big::Grid => {
            let level =
                curves(&bench.draw(
                    sketch,
                    segment(Leg { from: Point2 { x: 0.0, y: -10.0 }, to: Point2 { x: 1200.0, y: -10.0 } }),
                ));
            let upright =
                curves(&bench.draw(
                    sketch,
                    segment(Leg { from: Point2 { x: -10.0, y: 0.0 }, to: Point2 { x: -10.0, y: 1200.0 } }),
                ));
            let ways = [
                Way { source: level, step: Vec2 { x: 0.0, y: 20.0 } },
                Way { source: upright, step: Vec2 { x: 20.0, y: 0.0 } },
            ];
            for Way { source, step } in ways {
                let row = row_by_step(60.0, step);
                let layout = PatternLayout::Linear(Box::new(LinearLayout { first: row, second: None }));
                let _pattern = bench.run(&OpRequest::Sketch(SketchOp::Pattern(SketchPattern {
                    sketch,
                    pattern: None,
                    source,
                    points: Vec::new(),
                    layout,
                })));
            }
        }
        Big::Array => {
            let mut first: Option<LinePoints> = None;
            let mut before: Option<Id<SketchPointRec>> = None;
            for k in 0..200_u32 {
                let at = Point2 { x: f64::from(k) * 20.0, y: 0.0 };
                let drawn = points(&bench.draw(sketch, rect(at)));
                let held = bench.sketch_held(sketch);
                // the corners of the rectangle just drawn, by what the draw made: an earlier rectangle moved by the
                // ties may stand on one of them
                let corner = |want: Point2| {
                    let off = |p: &Id<SketchPointRec>| held.points.get(*p).map_or(f64::MAX, |q| q.at.distance(want));
                    drawn.iter().copied().min_by(|a, b| off(a).total_cmp(&off(b))).expect("a corner")
                };
                let low = LinePoints { start: corner(at), end: corner(at + Vec2 { x: 10.0, y: 0.0 }) };
                if let Some(width) = first {
                    laid(bench, sketch, ConstraintKind::Equal { first: width, second: low });
                } else {
                    let across =
                        ConstraintKind::Distance { first: low.start, second: low.end, axis: DistanceAxis::Aligned };
                    let _width = bench.run(&dimension(sketch, across, 11.0, HeldSize::Refused));
                    first = Some(low);
                }
                if let Some(corner) = before {
                    let step =
                        ConstraintKind::Distance { first: corner, second: low.start, axis: DistanceAxis::Horizontal };
                    let _step = bench.run(&dimension(sketch, step, 21.0, HeldSize::Refused));
                }
                before = Some(low.start);
            }
        }
        Big::Mixed => {
            let _line = bench.draw(sketch, segment(Leg { from: Point2::ORIGIN, to: Point2 { x: 10.0, y: 0.35 } }));
            let _arc = bench.draw(
                sketch,
                Shape::Arc(ArcBy::Centre {
                    centre: Spot::At(Point2 { x: 5.0, y: 10.0 }),
                    start: Spot::At(Point2 { x: 10.0, y: 10.0 }),
                    end: Point2 { x: 0.0, y: 10.2 },
                    turning: Turning::CounterClockwise,
                }),
            );
            let _rect = bench.draw(sketch, rect(Point2 { x: 20.0, y: 0.0 }));
            let _circle = bench.draw(sketch, circle(Point2 { x: 25.0, y: 13.0 }, 4.0));
            doubled(bench, sketch, 9, 40.0);
        }
    }
    bench.settle();
}

/// The curves the tools work on, laid beside the big sketch.
struct Targets {
    rect: Vec<Id<EntityRec>>,
    corners: Vec<Id<SketchPointRec>>,
    chain: Vec<Id<EntityRec>>,
    wall: Id<EntityRec>,
    short: Id<EntityRec>,
    centre: Id<SketchPointRec>,
    one: Id<EntityRec>,
    two: Id<EntityRec>,
    /// Where the targets begin, right of the big sketch.
    x0: f64,
}

fn targets(bench: &mut Bench, sketch: Id<SketchRec>) -> Targets {
    let x0 = bench.sketch_held(sketch).points.iter().map(|p| p.at.x).fold(0.0, f64::max) + 50.0;
    let at = |x: f64, y: f64| Point2 { x: x0 + x, y };
    let made =
        bench.draw(sketch, Shape::Rect(RectBy::Corners { first: Spot::At(at(0.0, 0.0)), opposite: at(40.0, 30.0) }));
    let rect = curves(&made);
    // the corners of the rectangle: the points its sides end at, not the centre the tool draws with it
    let held = bench.sketch_held(sketch);
    let corners: Vec<Id<SketchPointRec>> = points(&made)
        .into_iter()
        .filter(|p| rect.iter().any(|side| held.entities.get(*side).is_some_and(|e| e.kind.points().contains(p))))
        .collect();
    let legs = [
        Leg { from: at(0.0, 50.0), to: at(20.0, 50.0) },
        Leg { from: at(20.0, 50.0), to: at(20.0, 70.0) },
        Leg { from: at(20.0, 70.0), to: at(40.0, 70.0) },
    ];
    let chain = crate::kit::lines(bench, sketch, &legs);
    let wall = curves(&bench.draw(sketch, segment(Leg { from: at(60.0, 0.0), to: at(60.0, 40.0) })))[0];
    let short = curves(&bench.draw(sketch, segment(Leg { from: at(45.0, 20.0), to: at(55.0, 20.0) })))[0];
    let made = bench.draw(sketch, circle(at(90.0, 20.0), 10.0));
    let centre = points(&made).first().copied().expect("the centre");
    let _arc = bench.draw(
        sketch,
        Shape::Arc(ArcBy::Centre {
            centre: Spot::At(at(130.0, 20.0)),
            start: Spot::At(at(140.0, 20.0)),
            end: at(130.0, 30.0),
            turning: Turning::CounterClockwise,
        }),
    );
    let one = curves(&bench.draw(sketch, segment(Leg { from: at(0.0, 100.0), to: at(30.0, 103.0) })))[0];
    let two = curves(&bench.draw(sketch, segment(Leg { from: at(5.0, 110.0), to: at(33.0, 118.0) })))[0];
    bench.settle();
    Targets { rect, corners, chain, wall, short, centre, one, two, x0 }
}

/// A tool that changes curves of the sketch.
#[derive(Clone, Copy, Debug)]
enum Edit {
    LinearPattern,
    PatternChanged,
    CircularPattern,
    Mirrored,
    Copied,
    Pasted,
    Moved,
    Turned,
    Scaled,
    RectOffset,
    ChainOffset,
    Construction,
    Deleted,
    CornersFilleted,
    CornersChamfered,
    EveryCornerFilleted,
    Trimmed,
    Broken,
    Extended,
    Stitched,
}

const EDITS: [Edit; 20] = [
    Edit::LinearPattern,
    Edit::PatternChanged,
    Edit::CircularPattern,
    Edit::Mirrored,
    Edit::Copied,
    Edit::Pasted,
    Edit::Moved,
    Edit::Turned,
    Edit::Scaled,
    Edit::RectOffset,
    Edit::ChainOffset,
    Edit::Construction,
    Edit::Deleted,
    Edit::CornersFilleted,
    Edit::CornersChamfered,
    Edit::EveryCornerFilleted,
    Edit::Trimmed,
    Edit::Broken,
    Edit::Extended,
    Edit::Stitched,
];

/// A tool that draws a shape.
#[derive(Clone, Copy, Debug)]
enum Draw {
    Line,
    Rectangle,
    Circle,
    Arc,
    Ellipse,
    Spline,
    Polygon,
    Slot,
    LineFromAPoint,
}

const DRAWS: [Draw; 9] = [
    Draw::Line,
    Draw::Rectangle,
    Draw::Circle,
    Draw::Arc,
    Draw::Ellipse,
    Draw::Spline,
    Draw::Polygon,
    Draw::Slot,
    Draw::LineFromAPoint,
];

/// A tool that lays a constraint or a dimension.
#[derive(Clone, Copy, Debug)]
enum Tie {
    Horizontal,
    Vertical,
    Parallel,
    Perpendicular,
    Equal,
    Collinear,
    Coincident,
    Midpoint,
    Tangent,
    Symmetric,
    Fixed,
    Distance,
    Angle,
    Diameter,
    Reference,
}

const TIES: [Tie; 15] = [
    Tie::Horizontal,
    Tie::Vertical,
    Tie::Parallel,
    Tie::Perpendicular,
    Tie::Equal,
    Tie::Collinear,
    Tie::Coincident,
    Tie::Midpoint,
    Tie::Tangent,
    Tie::Symmetric,
    Tie::Fixed,
    Tie::Distance,
    Tie::Angle,
    Tie::Diameter,
    Tie::Reference,
];

/// A tool of the sketch.
#[derive(Clone, Copy, Debug)]
enum Tool {
    Edit(Edit),
    Draw(Draw),
    Tie(Tie),
}

/// Every tool, in the order they are tried.
fn tools() -> Vec<Tool> {
    let edits = EDITS.into_iter().map(Tool::Edit);
    let draws = DRAWS.into_iter().map(Tool::Draw);
    edits.chain(draws).chain(TIES.into_iter().map(Tool::Tie)).collect()
}

/// What a tool runs: the steps made before it, untimed, and the step timed.
struct Work {
    before: Vec<OpRequest>,
    timed: Timed,
}

/// The step a tool times.
enum Timed {
    /// This request.
    Run(OpRequest),
    /// The pattern the steps before made, changed to this layout: its id is known once they ran.
    LastPatternTo(PatternLayout),
    /// The stitch of the points within this reach, as the panel asks it: the points it would make one counted first
    /// ([`qymcad_ops::stitched_points`]), the step asked only where there are some; none found, the panel says so and
    /// asks nothing, as the released panel said "no coincident points" and changed nothing.
    Stitch(Length),
}

impl Work {
    fn alone(timed: OpRequest) -> Work {
        Work { before: Vec::new(), timed: Timed::Run(timed) }
    }
}

/// The sketch, its targets and the first 50 lines of the big sketch, as a tool reads them.
struct Ground<'t> {
    sketch: Id<SketchRec>,
    held: SketchRec,
    targets: &'t Targets,
}

impl Ground<'_> {
    fn line(&self, curve: Id<EntityRec>) -> LinePoints {
        ends(&self.held, curve)
    }

    fn lines(&self, count: usize) -> Vec<Id<EntityRec>> {
        self.held.entities.iter().filter(|e| matches!(e.kind, EntityKind::Line(_))).map(|e| e.id).take(count).collect()
    }

    fn transform(&self, how: ItemTransform) -> OpRequest {
        transformed(self.sketch, self.lines(50), how)
    }

    fn tie(&self, kind: ConstraintKind) -> OpRequest {
        constrain(self.sketch, kind, HeldTie::Refused)
    }

    fn draw(&self, shape: Shape) -> OpRequest {
        OpRequest::Sketch(SketchOp::Draw(qymcad_ops::DrawShape {
            sketch: self.sketch,
            shape,
            usage: EntityUse::Geometry,
            ties: qymcad_ops::Ties::None,
        }))
    }

    fn pattern(&self, layout: PatternLayout) -> OpRequest {
        OpRequest::Sketch(SketchOp::Pattern(SketchPattern {
            sketch: self.sketch,
            pattern: None,
            source: vec![self.targets.one],
            points: Vec::new(),
            layout,
        }))
    }

    fn corners(&self, corners: CornerSet, tool: CornerTool) -> OpRequest {
        corner_cut(self.sketch, corners, tool)
    }

    fn offset(&self, entities: Vec<Id<EntityRec>>) -> OpRequest {
        OpRequest::Sketch(SketchOp::Offset(OffsetItems {
            sketch: self.sketch,
            entities,
            distance: lit(2.0),
            side: CurveSide::Left,
            tie: OffsetTie::Tied,
        }))
    }
}

/// A linear layout of `count` copies 3 up and right of each other.
fn row_of(count: f64) -> PatternLayout {
    let first = row_by_step(count, Vec2 { x: 3.0, y: 3.0 });
    PatternLayout::Linear(Box::new(LinearLayout { first, second: None }))
}

/// The work of `tool` on `ground`; `None` for a paste, which goes through the clipboard of the session.
fn work(tool: Tool, ground: &Ground<'_>) -> Option<Work> {
    match tool {
        Tool::Edit(edit) => edit_work(edit, ground),
        Tool::Draw(draw) => Some(draw_work(draw, ground)),
        Tool::Tie(tie) => Some(tie_work(tie, ground)),
    }
}

/// The work of the tool `tool` on `ground`.
fn edit_work(tool: Edit, ground: &Ground<'_>) -> Option<Work> {
    let t = ground.targets;
    let sketch = ground.sketch;
    let far = Point2 { x: t.x0 + 200.0, y: -150.0 };
    let first_side = t.rect[0];
    Some(match tool {
        Edit::LinearPattern => Work::alone(ground.pattern(row_of(10.0))),
        Edit::PatternChanged => {
            Work { before: vec![ground.pattern(row_of(10.0))], timed: Timed::LastPatternTo(row_of(20.0)) }
        }
        Edit::CircularPattern => {
            let centre = ground.held.points.get(t.centre).map_or(Point2::ORIGIN, |p| p.at);
            Work::alone(ground.pattern(PatternLayout::Circular { centre, count: lit(8.0), total_angle: lit(360.0) }))
        }
        Edit::Mirrored => Work::alone(OpRequest::Sketch(SketchOp::Mirror(MirrorItems {
            sketch,
            entities: ground.lines(50),
            points: Vec::new(),
            about: MirrorAbout::Line(t.wall),
            mirror: None,
        }))),
        Edit::Copied => Work::alone(ground.transform(ItemTransform::Copy { by: Vec2 { x: 0.0, y: -200.0 } })),
        Edit::Pasted => return None,
        Edit::Moved => Work::alone(ground.transform(ItemTransform::Move { by: Vec2 { x: 1.0, y: 1.0 } })),
        Edit::Turned => Work::alone(ground.transform(ItemTransform::Rotate { about: Point2::ORIGIN, by: lit(5.0) })),
        Edit::Scaled => Work::alone(ground.transform(ItemTransform::Scale { about: Point2::ORIGIN, factor: 1.1 })),
        Edit::RectOffset => Work::alone(ground.offset(t.rect.clone())),
        Edit::ChainOffset => Work::alone(ground.offset(t.chain.clone())),
        Edit::Construction => Work::alone(OpRequest::Sketch(SketchOp::SetConstruction(SetUse {
            sketch,
            entities: ground.lines(20),
            usage: EntityUse::Construction,
        }))),
        Edit::Deleted => Work::alone(OpRequest::Sketch(SketchOp::DeleteItems(DeleteItems {
            sketch,
            items: SketchItems { entities: ground.lines(50), ..SketchItems::default() },
        }))),
        Edit::CornersFilleted => Work::alone(ground.corners(
            CornerSet::Set { points: t.corners.clone(), crossings: Vec::new() },
            CornerTool::Fillet { radius: lit(2.0) },
        )),
        Edit::CornersChamfered => Work::alone(ground.corners(
            CornerSet::Set { points: t.corners.clone(), crossings: Vec::new() },
            CornerTool::Chamfer { first: lit(2.0), second: lit(2.0) },
        )),
        Edit::EveryCornerFilleted => {
            let curves: Vec<Id<EntityRec>> = t.rect.iter().chain(&t.chain).copied().collect();
            Work::alone(ground.corners(CornerSet::Curves(curves), CornerTool::Fillet { radius: lit(1.0) }))
        }
        Edit::Trimmed => {
            let side = ground.held.entities.get(first_side).and_then(|e| ground.held.curve(e));
            let near = side.map_or(far, |c| c.half_way().point);
            Work::alone(OpRequest::Sketch(SketchOp::Trim(TrimAt { sketch, entity: first_side, near })))
        }
        Edit::Broken => {
            let at =
                ground.held.entities.get(t.one).and_then(|e| ground.held.curve(e)).map_or(far, |c| c.half_way().point);
            Work::alone(OpRequest::Sketch(SketchOp::Break(BreakAt { sketch, entity: t.one, at })))
        }
        Edit::Extended => Work::alone(OpRequest::Sketch(SketchOp::Extend(ExtendCurve {
            sketch,
            entity: t.short,
            near: Point2 { x: t.x0 + 55.0, y: 20.0 },
            ends: ExtendEnds::Nearer,
            till: ExtendTill::Curve(t.wall),
        }))),
        Edit::Stitched => Work { before: Vec::new(), timed: Timed::Stitch(Length::mm(0.5)) },
    })
}

/// The work of the tool `tool` on `ground`.
fn draw_work(tool: Draw, ground: &Ground<'_>) -> Work {
    let t = ground.targets;
    let far = Point2 { x: t.x0 + 200.0, y: -150.0 };
    let one = ground.line(t.one);
    match tool {
        Draw::Line => Work::alone(ground.draw(segment(Leg { from: far, to: far + Vec2 { x: 10.0, y: 0.0 } }))),
        Draw::Rectangle => Work::alone(ground.draw(rect(far))),
        Draw::Circle => Work::alone(ground.draw(circle(far, 5.0))),
        Draw::Arc => Work::alone(ground.draw(Shape::Arc(ArcBy::Centre {
            centre: Spot::At(far),
            start: Spot::At(far + Vec2 { x: 5.0, y: 0.0 }),
            end: far + Vec2 { x: 0.0, y: 5.0 },
            turning: Turning::CounterClockwise,
        }))),
        Draw::Ellipse => Work::alone(ground.draw(Shape::Ellipse(EllipseBy {
            centre: Spot::At(far),
            major: far + Vec2 { x: 8.0, y: 0.0 },
            through: far + Vec2 { x: 0.0, y: 4.0 },
        }))),
        Draw::Spline => Work::alone(ground.draw(Shape::Spline(SplineBy {
            nodes: [far, far + Vec2 { x: 5.0, y: 4.0 }, far + Vec2 { x: 10.0, y: 0.0 }].map(Spot::At).to_vec(),
            ends: SplineEnds::Open,
        }))),
        Draw::Polygon => Work::alone(ground.draw(Shape::Polygon(PolygonBy {
            first: Spot::At(far),
            second: far + Vec2 { x: 5.0, y: 0.0 },
            sides: lit(6.0),
            fit: PolygonFit::Inscribed,
        }))),
        Draw::Slot => Work::alone(ground.draw(Shape::Slot(SlotBy {
            first: Spot::At(far),
            second: far + Vec2 { x: 10.0, y: 0.0 },
            width: lit(4.0),
        }))),
        Draw::LineFromAPoint => {
            Work::alone(ground.draw(Shape::Line(LineBy { from: Spot::On(one.end), to: Spot::At(far) })))
        }
    }
}

/// The work of the tool `tool` on `ground`.
fn tie_work(tool: Tie, ground: &Ground<'_>) -> Work {
    let t = ground.targets;
    let sketch = ground.sketch;
    let one = ground.line(t.one);
    let two = ground.line(t.two);
    match tool {
        Tie::Horizontal => Work::alone(ground.tie(ConstraintKind::Horizontal { first: one.start, second: one.end })),
        Tie::Vertical => Work::alone(ground.tie(ConstraintKind::Vertical { first: two.start, second: two.end })),
        Tie::Parallel => Work::alone(ground.tie(ConstraintKind::Parallel { first: one, second: two })),
        Tie::Perpendicular => Work::alone(ground.tie(ConstraintKind::Perpendicular { first: one, second: two })),
        Tie::Equal => Work::alone(ground.tie(ConstraintKind::Equal { first: one, second: two })),
        Tie::Collinear => Work::alone(ground.tie(ConstraintKind::Collinear { first: one, second: two })),
        Tie::Coincident => Work::alone(ground.tie(ConstraintKind::Coincident { first: one.end, second: two.start })),
        Tie::Midpoint => Work::alone(ground.tie(ConstraintKind::Midpoint { point: two.start, of: one })),
        Tie::Tangent => Work::alone(ground.tie(ConstraintKind::Tangent {
            line: two,
            centre: t.centre,
            fallback_radius: Length::mm(10.0),
        })),
        Tie::Symmetric => {
            Work::alone(ground.tie(ConstraintKind::Symmetric { first: one.start, second: one.end, axis: two }))
        }
        Tie::Fixed => Work::alone(ground.tie(ConstraintKind::Fixed { point: one.start })),
        Tie::Distance => Work::alone(dimension(
            sketch,
            ConstraintKind::Distance { first: one.start, second: one.end, axis: DistanceAxis::Aligned },
            25.0,
            HeldSize::Refused,
        )),
        Tie::Angle => Work::alone(dimension(
            sketch,
            ConstraintKind::AngleLines { first: one, second: two },
            20.0,
            HeldSize::Refused,
        )),
        Tie::Diameter => Work::alone(dimension(
            sketch,
            ConstraintKind::Diameter { centre: t.centre, size: RoundSize::Diameter },
            25.0,
            HeldSize::Refused,
        )),
        Tie::Reference => Work::alone(dimension(
            sketch,
            ConstraintKind::Distance { first: two.start, second: two.end, axis: DistanceAxis::Aligned },
            29.0,
            HeldSize::Reference,
        )),
    }
}

/// The work of one settle of the whole of `sketch`: a circle drawn far from everything, undone, the last of two. A
/// circle and not a point: a point made after every point the problem holds is patched into the problem kept, a step
/// of a few records, and a curve but a line builds the problem whole, the settle this measures by.
fn settle_of(bench: &mut Bench, sketch: Id<SketchRec>) -> WorkDone {
    let far = Point2 { x: -5_000.0, y: -5_000.0 };
    let rim = Point2 { x: -4_990.0, y: -5_000.0 };
    let mut last = WorkDone::default();
    for _ in 0..2 {
        last = crate::bench::work_of(|| {
            let _circle = bench.draw(sketch, Shape::Circle(CircleBy::Centre { centre: Spot::At(far), rim }));
        });
        bench.undo_steps(1);
    }
    last
}

/// The steps [`afresh`] makes: the new sketch and the paste.
const AFRESH_STEPS: usize = 2;

/// The geometry of `sketch` copied and pasted into a new sketch at the same place: the contours found from nothing.
fn afresh(bench: &mut Bench, sketch: Id<SketchRec>) -> Option<Vec<crate::by_steps::Seen>> {
    let held = bench.sketch_held(sketch);
    let entities: Vec<Id<EntityRec>> =
        held.entities.iter().filter(|e| e.usage == EntityUse::Geometry).map(|e| e.id).collect();
    let pick = GeomPick { sketch, entities, base: Point2::ORIGIN, how: ClipHow::Copy };
    let _held = bench.session.clip(ClipRequest::Geometry(pick));
    let fresh = bench.sketch();
    let paste = bench.session.read().clipboard().and_then(|clip| clip.paste_geometry(fresh, Point2::ORIGIN))?;
    let _pasted = bench.run(&paste);
    Some(seen(bench, fresh))
}

/// A sketch the tools are run on: its label and what its stitch is known to find.
#[derive(Clone, Copy)]
struct Sketched<'s> {
    /// The label of what is slow or wrong on it.
    label: &'s str,
    /// What its stitch finds.
    stitches: Stitches,
}

/// Every tool run on `sketch` of `bench` in turn and taken back, each within [`SETTLES`] settles of the sketch of the
/// work over the whole of it: what does more or is wrong, labelled by `on`.
fn tools_on(bench: &mut Bench, sketch: Id<SketchRec>, on: &Sketched<'_>) -> Vec<String> {
    let Sketched { label: on, stitches } = *on;
    let mut failures = Vec::new();
    let laid_out = targets(bench, sketch);
    let settle = settle_of(bench, sketch);
    for tool in tools() {
        let ground = Ground { sketch, held: bench.sketch_held(sketch), targets: &laid_out };
        let label = format!("{on}, {tool:?}");
        let mut steps = 0;
        let did = if let Some(work) = work(tool, &ground) {
            for request in &work.before {
                let _before = bench.run(request);
                steps += 1;
            }
            let mut count = WorkDone::default();
            let timed = match work.timed {
                Timed::Run(request) => Some(request),
                Timed::LastPatternTo(layout) => {
                    let held = bench.sketch_held(sketch);
                    let pattern = held.patterns.iter().map(|p| p.id).max();
                    Some(OpRequest::Sketch(SketchOp::Pattern(SketchPattern {
                        sketch,
                        pattern,
                        source: vec![laid_out.one],
                        points: Vec::new(),
                        layout,
                    })))
                }
                Timed::Stitch(within) => {
                    // the count is the panel's before it asks the step: it is part of the tool's work
                    let read = bench.session.read();
                    let counted = qymcad_math::work::counted(|| {
                        stitched_points(&ground.held, within, &read.head().evaluation, &read.trials())
                    });
                    let found = counted.answer;
                    count = counted.work;
                    let finds = if found > 0 { Stitches::Found } else { Stitches::NoneFound };
                    if stitches != Stitches::Unknown && finds != stitches {
                        failures.push(format!("{label}: the stitch counts {found} points, the sketch {stitches:?}"));
                    }
                    (found > 0).then_some(OpRequest::Sketch(SketchOp::Stitch(Stitch { sketch, within })))
                }
            };
            match timed {
                None => count,
                Some(timed) => {
                    let ran = qymcad_math::work::counted(|| bench.outcome(&timed));
                    let outcome = ran.answer;
                    if !matches!(outcome, OpOutcome::Done { .. }) {
                        failures.push(format!("{label}: {outcome:?}"));
                        bench.undo_steps(steps);
                        continue;
                    }
                    steps += 1;
                    ran.work.plus(count)
                }
            }
        } else {
            let pick = GeomPick { sketch, entities: ground.lines(50), base: Point2::ORIGIN, how: ClipHow::Copy };
            let _copied = bench.session.clip(ClipRequest::Geometry(pick));
            let at = Point2 { x: laid_out.x0 + 300.0, y: -300.0 };
            let paste = bench.session.read().clipboard().and_then(|clip| clip.paste_geometry(sketch, at));
            let Some(paste) = paste else {
                failures.push(format!("{label}: nothing to paste"));
                continue;
            };
            let pasted = crate::bench::work_of(|| {
                let _pasted = bench.run(&paste);
            });
            steps += 1;
            pasted
        };
        let size = Size::of_sketch(&ground.held);
        let grown: Vec<_> = did
            .grown_past(settle, SETTLES)
            .into_iter()
            .filter(|g| WHOLE.contains(&g.work) && g.larger > SETTLES.saturating_mul(g.smaller.max(size.of(g.work))))
            .collect();
        if !grown.is_empty() {
            failures.push(format!("{label}: past {SETTLES} settles of the sketch: {grown:?}"));
        }
        let made = seen(bench, sketch);
        match afresh(bench, sketch) {
            Some(fresh) => {
                if !same(&Compared { made: &made, fresh: &fresh }) {
                    failures.push(format!(
                        "{label}: {} contours, {} of its curves pasted afresh",
                        made.len(),
                        fresh.len()
                    ));
                }
                steps += AFRESH_STEPS;
            }
            None => failures.push(format!("{label}: the curves could not be pasted afresh")),
        }
        bench.undo_steps(steps);
    }
    failures
}

#[test]
fn every_tool_costs_a_few_settles_of_a_big_sketch_and_leaves_its_contours() {
    let mut failures = Vec::new();
    for big in BIGS {
        let mut bench = Bench::new(&format!("ported-every-tool-{big:?}"));
        let sketch = bench.sketch();
        drawn(&mut bench, sketch, big);
        let label = format!("{big:?}");
        failures.extend(tools_on(&mut bench, sketch, &Sketched { label: &label, stitches: big.stitches() }));
    }
    assert!(failures.is_empty(), "tools past their work or wrong on a big sketch:\n{}", failures.join("\n"));
}

/// EVERY TOOL KEEPS ITS WORK ON THE SKETCH OF THE REPORT: the private sample `pref_sketch`, its largest sketch of some
/// 26 000 loops, every tool run on it in turn does no more than five settles of that sketch of the work over the whole
/// of it and leaves the contours its curves give pasted afresh. Where the sample is not, it says so and passes over.
#[test]
fn every_tool_keeps_its_work_on_the_sketch_of_the_report() {
    let mut bench = Bench::new("ported-every-tool-report");
    if !bench.sample_opened("pref_sketch.qcad") {
        return;
    }
    let sketch = bench
        .doc(|doc| doc.sketches().iter().max_by_key(|s| s.entities.len()).map(|s| s.id))
        .expect("the sample holds its sketch");
    let failures =
        tools_on(&mut bench, sketch, &Sketched { label: "the sketch of the report", stitches: Stitches::Unknown });
    assert!(
        failures.is_empty(),
        "tools past their work or wrong on the sketch of the report:\n{}",
        failures.join("\n")
    );
}
