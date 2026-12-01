//! A PATTERN ALONG A PATH lays its copies along a chain of curves of the sketch: from the place of the path nearest
//! the source, one spacing apart or spread over the path, either way along it, carried or turned as the path turns.

use qymcad_doc::{EntityKind, EntityRec, Id, PathFill, PathTurn, RowWay, SketchRec};
use qymcad_math::Point2;
use qymcad_ops::{CircleBy, OpRequest, PathLayout, PatternLayout, Shape, SketchOp, SketchPattern, Spot};

use crate::bench::{Bench, curves};
use crate::kit::{Leg, SAME, lines, lit};

/// The path of a case.
#[derive(Clone, Copy, Debug)]
enum PathOf {
    /// A line from (0, 0) to (40, 0).
    Line,
    /// A circle of radius 10 about the origin.
    Circle,
    /// The line from (0, 0) to (40, 0) drawn from its right end.
    LineDrawnBack,
    /// Two lines (0, 0) - (20, 0) and (20, 0) - (40, 0), the path naming the right one first.
    Chain,
}

/// What a case copies.
#[derive(Clone, Copy, Debug)]
enum Copied {
    /// A circle of radius 1 about this place.
    Circle(Point2),
    /// A line of 2 square to the circle of the path at (10, 0): from (10, -1) to (10, 1).
    Tick,
}

/// One case: the path, what is copied, how, and where the copies stand - the centres of the circles, or the ends of
/// the lines but the path's.
#[derive(Clone, Debug)]
struct Case {
    path: PathOf,
    copied: Copied,
    count: f64,
    spacing: f64,
    fill: PathFill,
    turn: PathTurn,
    way: RowWay,
    due: Vec<Point2>,
}

/// The centres of the circles of `sketch` and the ends of its lines but those of the path.
fn places(bench: &Bench, sketch: Id<SketchRec>, path: &[Id<EntityRec>]) -> Vec<Point2> {
    let held = bench.sketch_held(sketch);
    held.entities
        .iter()
        .filter(|e| !path.contains(&e.id))
        .flat_map(|e| match &e.kind {
            EntityKind::Circle { centre, .. } => held.point_at(*centre).into_iter().collect::<Vec<_>>(),
            EntityKind::Line(line) => [line.start, line.end].iter().filter_map(|p| held.point_at(*p)).collect(),
            EntityKind::Arc(_) | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => Vec::new(),
        })
        .collect()
}

/// Whether `found` holds every place `case` is due at and no other.
fn holds_due(found: &[Point2], case: &Case) -> bool {
    found.len() == case.due.len() && case.due.iter().all(|d| found.iter().any(|f| f.distance(*d) < SAME))
}

/// A circle of radius `radius` about `centre` drawn in `sketch`.
fn circle(bench: &mut Bench, sketch: Id<SketchRec>, centre: Point2, radius: f64) -> Id<EntityRec> {
    let rim = Point2 { x: centre.x + radius, y: centre.y };
    curves(&bench.draw(sketch, Shape::Circle(CircleBy::Centre { centre: Spot::At(centre), rim })))[0]
}

/// A quarter of the length of the circle of the path, 2 pi 10 / 4.
const QUARTER_OF_THE_PATH: f64 = 15.707_963_267_948_966;

/// The cases of the table: a path of each kind, then the ways the person sees.
fn cases() -> Vec<Case> {
    let mut cases = vec![
        Case {
            path: PathOf::Line,
            copied: Copied::Circle(Point2 { x: 0.0, y: 5.0 }),
            count: 3.0,
            spacing: 10.0,
            fill: PathFill::Spacing,
            turn: PathTurn::Kept,
            way: RowWay::Along,
            due: vec![Point2 { x: 0.0, y: 5.0 }, Point2 { x: 10.0, y: 5.0 }, Point2 { x: 20.0, y: 5.0 }],
        },
        Case {
            path: PathOf::Line,
            copied: Copied::Circle(Point2 { x: 0.0, y: 5.0 }),
            count: 5.0,
            spacing: 0.0,
            fill: PathFill::Whole,
            turn: PathTurn::Kept,
            way: RowWay::Along,
            due: vec![
                Point2 { x: 0.0, y: 5.0 },
                Point2 { x: 10.0, y: 5.0 },
                Point2 { x: 20.0, y: 5.0 },
                Point2 { x: 30.0, y: 5.0 },
                Point2 { x: 40.0, y: 5.0 },
            ],
        },
        Case {
            path: PathOf::Line,
            copied: Copied::Circle(Point2 { x: 40.0, y: 5.0 }),
            count: 3.0,
            spacing: 10.0,
            fill: PathFill::Spacing,
            turn: PathTurn::Kept,
            // from the end nearer the source, (40, 0), to the far end
            way: RowWay::Along,
            due: vec![Point2 { x: 40.0, y: 5.0 }, Point2 { x: 30.0, y: 5.0 }, Point2 { x: 20.0, y: 5.0 }],
        },
        Case {
            path: PathOf::Line,
            copied: Copied::Circle(Point2 { x: 30.0, y: 5.0 }),
            count: 3.0,
            spacing: 10.0,
            fill: PathFill::Spacing,
            turn: PathTurn::Kept,
            way: RowWay::Along,
            due: vec![Point2 { x: 30.0, y: 5.0 }, Point2 { x: 20.0, y: 5.0 }, Point2 { x: 10.0, y: 5.0 }],
        },
        Case {
            path: PathOf::Circle,
            copied: Copied::Circle(Point2 { x: 10.0, y: 0.0 }),
            count: 4.0,
            spacing: 0.0,
            fill: PathFill::Whole,
            turn: PathTurn::AlongPath,
            way: RowWay::Along,
            due: vec![
                Point2 { x: 10.0, y: 0.0 },
                Point2 { x: 0.0, y: 10.0 },
                Point2 { x: -10.0, y: 0.0 },
                Point2 { x: 0.0, y: -10.0 },
            ],
        },
        Case {
            path: PathOf::Circle,
            copied: Copied::Tick,
            count: 2.0,
            spacing: 0.0,
            fill: PathFill::Whole,
            turn: PathTurn::AlongPath,
            way: RowWay::Along,
            // turned with the circle: the tick stands square to it at the far side too
            due: vec![
                Point2 { x: 10.0, y: -1.0 },
                Point2 { x: 10.0, y: 1.0 },
                Point2 { x: -10.0, y: 1.0 },
                Point2 { x: -10.0, y: -1.0 },
            ],
        },
        Case {
            path: PathOf::Circle,
            copied: Copied::Tick,
            count: 2.0,
            spacing: 0.0,
            fill: PathFill::Whole,
            turn: PathTurn::Kept,
            way: RowWay::Along,
            // carried: the tick stands upright at the far side
            due: vec![
                Point2 { x: 10.0, y: -1.0 },
                Point2 { x: 10.0, y: 1.0 },
                Point2 { x: -10.0, y: -1.0 },
                Point2 { x: -10.0, y: 1.0 },
            ],
        },
    ];
    cases.extend(seen_ways());
    cases
}

/// The cases of the way along a path the person sees: a line drawn back, a chain named from its far end, a circle run
/// both ways, spaced past a whole turn, and a single instance.
fn seen_ways() -> Vec<Case> {
    vec![
        Case {
            path: PathOf::Line,
            copied: Copied::Circle(Point2 { x: 30.0, y: 5.0 }),
            count: 3.0,
            spacing: 10.0,
            fill: PathFill::Spacing,
            turn: PathTurn::Kept,
            way: RowWay::Against,
            // flipped toward the near end: the third would stand past the end of the line and is not laid
            due: vec![Point2 { x: 30.0, y: 5.0 }, Point2 { x: 40.0, y: 5.0 }],
        },
        // the way is the one the person sees, not the one the line was drawn in
        Case {
            path: PathOf::LineDrawnBack,
            copied: Copied::Circle(Point2 { x: 0.0, y: 5.0 }),
            count: 3.0,
            spacing: 10.0,
            fill: PathFill::Spacing,
            turn: PathTurn::Kept,
            way: RowWay::Along,
            due: vec![Point2 { x: 0.0, y: 5.0 }, Point2 { x: 10.0, y: 5.0 }, Point2 { x: 20.0, y: 5.0 }],
        },
        Case {
            path: PathOf::Chain,
            copied: Copied::Circle(Point2 { x: 0.0, y: 5.0 }),
            count: 5.0,
            spacing: 0.0,
            fill: PathFill::Whole,
            turn: PathTurn::Kept,
            way: RowWay::Along,
            due: vec![
                Point2 { x: 0.0, y: 5.0 },
                Point2 { x: 10.0, y: 5.0 },
                Point2 { x: 20.0, y: 5.0 },
                Point2 { x: 30.0, y: 5.0 },
                Point2 { x: 40.0, y: 5.0 },
            ],
        },
        // a closed path runs counter-clockwise, and against it clockwise: a quarter of the circle of the path apart
        Case {
            path: PathOf::Circle,
            copied: Copied::Circle(Point2 { x: 10.0, y: 0.0 }),
            count: 2.0,
            spacing: QUARTER_OF_THE_PATH,
            fill: PathFill::Spacing,
            turn: PathTurn::AlongPath,
            way: RowWay::Along,
            due: vec![Point2 { x: 10.0, y: 0.0 }, Point2 { x: 0.0, y: 10.0 }],
        },
        Case {
            path: PathOf::Circle,
            copied: Copied::Circle(Point2 { x: 10.0, y: 0.0 }),
            count: 2.0,
            spacing: QUARTER_OF_THE_PATH,
            fill: PathFill::Spacing,
            turn: PathTurn::AlongPath,
            way: RowWay::Against,
            due: vec![Point2 { x: 10.0, y: 0.0 }, Point2 { x: 0.0, y: -10.0 }],
        },
        // spaced past a whole turn: no copy lands on another
        Case {
            path: PathOf::Circle,
            copied: Copied::Circle(Point2 { x: 10.0, y: 0.0 }),
            count: 9.0,
            spacing: QUARTER_OF_THE_PATH,
            fill: PathFill::Spacing,
            turn: PathTurn::Kept,
            way: RowWay::Along,
            due: vec![
                Point2 { x: 10.0, y: 0.0 },
                Point2 { x: 0.0, y: 10.0 },
                Point2 { x: -10.0, y: 0.0 },
                Point2 { x: 0.0, y: -10.0 },
            ],
        },
        Case {
            path: PathOf::Line,
            copied: Copied::Circle(Point2 { x: 0.0, y: 5.0 }),
            count: 1.0,
            spacing: 10.0,
            fill: PathFill::Whole,
            turn: PathTurn::Kept,
            way: RowWay::Along,
            due: vec![Point2 { x: 0.0, y: 5.0 }],
        },
    ]
}

/// EVERY WAY A PATTERN RUNS ALONG A PATH LAYS ITS COPIES WHERE THEY ARE DUE: a table over a line and a circle for the
/// path, one spacing apart or over the whole path, along and against it, carried and turned.
#[test]
fn every_way_a_pattern_runs_along_a_path_lays_its_copies_where_they_are_due() {
    let mut faults = Vec::new();
    for case in cases() {
        let mut bench = Bench::new("along-path");
        let sketch = bench.sketch();
        let path = match case.path {
            PathOf::Line => {
                lines(&mut bench, sketch, &[Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 40.0, y: 0.0 } }])
            }
            PathOf::Circle => vec![circle(&mut bench, sketch, Point2::ORIGIN, 10.0)],
            PathOf::LineDrawnBack => {
                lines(&mut bench, sketch, &[Leg { from: Point2 { x: 40.0, y: 0.0 }, to: Point2 { x: 0.0, y: 0.0 } }])
            }
            PathOf::Chain => {
                let legs = [
                    Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 20.0, y: 0.0 } },
                    Leg { from: Point2 { x: 20.0, y: 0.0 }, to: Point2 { x: 40.0, y: 0.0 } },
                ];
                lines(&mut bench, sketch, &legs).into_iter().rev().collect()
            }
        };
        let source = match case.copied {
            Copied::Circle(at) => vec![circle(&mut bench, sketch, at, 1.0)],
            Copied::Tick => {
                lines(&mut bench, sketch, &[Leg { from: Point2 { x: 10.0, y: -1.0 }, to: Point2 { x: 10.0, y: 1.0 } }])
            }
        };
        let layout = PathLayout {
            path: path.clone(),
            count: lit(case.count),
            spacing: lit(case.spacing),
            fill: case.fill,
            turn: case.turn,
            way: case.way,
        };
        let _laid = bench.run(&OpRequest::Sketch(SketchOp::Pattern(SketchPattern {
            sketch,
            pattern: None,
            source,
            points: Vec::new(),
            layout: PatternLayout::Path(layout),
        })));
        bench.settle();
        let found = places(&bench, sketch, &path);
        if !holds_due(&found, &case) {
            faults.push(format!("{case:?}: found {found:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A CURVE OF THE PATH DELETED TAKES THE PATTERN AND ITS COPIES, AND UNDO BRINGS THEM BACK: a circle laid 3 times over
/// a path of two lines; either line deleted - the pattern and its two copies go, the circle and the other line stay;
/// undone - the pattern and its copies stand again.
#[test]
fn a_curve_of_the_path_deleted_takes_the_pattern_and_undo_brings_it_back() {
    let mut faults = Vec::new();
    for gone in [0, 1] {
        let mut bench = Bench::new("along-path-deleted");
        let sketch = bench.sketch();
        let legs = [
            Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 20.0, y: 0.0 } },
            Leg { from: Point2 { x: 20.0, y: 0.0 }, to: Point2 { x: 40.0, y: 0.0 } },
        ];
        let path = lines(&mut bench, sketch, &legs);
        let source = circle(&mut bench, sketch, Point2 { x: 0.0, y: 5.0 }, 1.0);
        let layout = PathLayout {
            path: path.clone(),
            count: lit(3.0),
            spacing: lit(0.0),
            fill: PathFill::Whole,
            turn: PathTurn::Kept,
            way: RowWay::Along,
        };
        let _laid = bench.run(&OpRequest::Sketch(SketchOp::Pattern(SketchPattern {
            sketch,
            pattern: None,
            source: vec![source],
            points: Vec::new(),
            layout: PatternLayout::Path(layout),
        })));
        bench.settle();
        let laid = places(&bench, sketch, &path).len();
        let items = qymcad_ops::SketchItems { entities: vec![path[gone]], ..qymcad_ops::SketchItems::default() };
        let _deleted = bench.run(&OpRequest::Sketch(SketchOp::DeleteItems(qymcad_ops::DeleteItems { sketch, items })));
        bench.settle();
        let after = bench.sketch_held(sketch);
        let patterns = after.patterns.len();
        let circles = places(&bench, sketch, &path).len();
        if laid != 3 || patterns != 0 || circles != 1 || !after.entities.contains(source) {
            faults.push(format!("line {gone} deleted: {laid} laid, {patterns} patterns and {circles} circles after"));
        }
        bench.undo_steps(1);
        bench.settle();
        let back = bench.sketch_held(sketch).patterns.len();
        if back != 1 || places(&bench, sketch, &path).len() != 3 {
            faults.push(format!("line {gone} deleted and undone: {back} patterns"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
