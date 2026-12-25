//! A set of corners is cut whole or not at all, and as the same corners cut one by one; the preview of a corner is what
//! the cut lays; the point of a corner stays as the sharp both shortened sides are held through; a point where four
//! lines meet is cut in the corner of the two lines named; a rounding is shown as the arc it leaves; every corner at
//! the crossing of two circles, a circle and an arc, a line and a circle and two lines is shown and cut in the quarter
//! it was named in; two lines are cut
//! where they cross, and two that only meet or never cross are not; a rounding in one quarter of a crossing drops the
//! halves beyond it.

use qymcad_doc::{ConstraintKind, DistanceAxis, EntityKind, EntityRec, Id, SketchPointRec, SketchRec};
use qymcad_math::Point2;
use qymcad_ops::{
    CircleBy, CornerCut, CornerSet, CornerSize, CornerTool, HeldSize, OpRequest, RectBy, Shape, SheetLine, SketchOp,
    Spot, corner_lines,
};

use crate::bench::{Bench, at};
use crate::corner_pairs::CROSS;
use crate::kit::{Leg, SAME, corner_cut, ends, kinds, lines, lit, point_at};
use crate::ties::dimension;

/// A quadrilateral with a short left side and a long right one: (0, 0), (40, 0), (40, 50), (0, 30).
const QUAD: [Leg; 4] = [
    Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 40.0, y: 0.0 } },
    Leg { from: Point2 { x: 40.0, y: 0.0 }, to: Point2 { x: 40.0, y: 50.0 } },
    Leg { from: Point2 { x: 40.0, y: 50.0 }, to: Point2 { x: 0.0, y: 30.0 } },
    Leg { from: Point2 { x: 0.0, y: 30.0 }, to: Point2 { x: 0.0, y: 0.0 } },
];

/// The two corners of the base of the quadrilateral, each led by the base: legs of 3 on the base and `side` on the
/// side. A side of 35 the right side of 50 takes and the left one of 30 does not; a side of 20 both take.
struct Legs {
    side: f64,
    cut: bool,
}

#[test]
fn a_set_one_corner_of_which_does_not_take_the_cut_is_not_cut_and_one_every_corner_takes_is_cut_whole() {
    let rows = [Legs { side: 35.0, cut: false }, Legs { side: 20.0, cut: true }];
    let mut faults = Vec::new();
    for row in rows {
        let mut bench = Bench::new(&format!("ported-corner-whole-{}", row.side));
        let sketch = bench.sketch();
        let l = lines(&mut bench, sketch, &QUAD);
        // the base first: its start pairs with the left side, its end with the right one, the base leading both
        let request = corner_cut(
            sketch,
            CornerSet::Curves(vec![l[0], l[1], l[3]]),
            CornerTool::Chamfer { first: lit(3.0), second: lit(row.side) },
        );
        let before = bench.sketch_held(sketch);
        if row.cut {
            bench.run(&request);
            let now = kinds(&bench.sketch_held(sketch));
            if now.lines != 6 {
                faults.push(format!("legs 3 and {}: {} lines, not four sides and two cuts", row.side, now.lines));
            }
        } else {
            let _refused = bench.refused(&request);
            if bench.sketch_held(sketch) != before {
                faults.push(format!("legs 3 and {}: the sketch changed under a set that was not cut", row.side));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The sketch as text: its points with their places, its curves and its constraints.
fn state(sketch: &SketchRec) -> String {
    let points: Vec<String> =
        sketch.points.iter().map(|p| format!("{:?} ({:.9}, {:.9})", p.id, p.at.x, p.at.y)).collect();
    let curves: Vec<&EntityRec> = sketch.entities.iter().collect();
    let ties: Vec<String> = sketch.constraints.iter().map(|c| format!("{c:?}")).collect();
    format!("{points:?}\n{curves:?}\n{ties:?}")
}

/// Three rectangles apart: twelve corners of two lines each.
fn rectangles(bench: &mut Bench) -> Id<SketchRec> {
    let sketch = bench.sketch();
    for step in 0..3 {
        let x = 50.0 * f64::from(step);
        bench.draw(
            sketch,
            Shape::Rect(RectBy::Corners {
                first: Spot::At(Point2 { x, y: 0.0 }),
                opposite: Point2 { x: x + 30.0, y: 20.0 },
            }),
        );
    }
    sketch
}

/// A cut of every corner and what it is called.
struct Tool {
    name: &'static str,
    tool: CornerTool,
}

#[test]
fn a_set_of_corners_leaves_the_sketch_the_corners_cut_one_by_one_leave() {
    let tools = [
        Tool { name: "a rounding", tool: CornerTool::Fillet { radius: lit(1.0) } },
        Tool { name: "an equal bevel", tool: CornerTool::ChamferEqual { cut: lit(1.0) } },
        Tool { name: "a bevel of two legs", tool: CornerTool::Chamfer { first: lit(1.0), second: lit(1.5) } },
        Tool {
            name: "a bevel of a leg and an angle",
            tool: CornerTool::ChamferAngle { leg: lit(1.0), angle: lit(40.0) },
        },
    ];
    let mut faults = Vec::new();
    for tool in tools {
        let mut whole = Bench::new(&format!("ported-corner-set-{}", tool.name));
        let a = rectangles(&mut whole);
        let corners: Vec<Id<SketchPointRec>> = {
            let s = whole.sketch_held(a);
            s.points.iter().filter(|p| !s.frame.holds(p.id) && corner_of(&s, p.id)).map(|p| p.id).collect()
        };
        whole.run(&corner_cut(a, CornerSet::Set { points: corners.clone(), crossings: Vec::new() }, tool.tool.clone()));
        let mut single = Bench::new(&format!("ported-corner-one-{}", tool.name));
        let b = rectangles(&mut single);
        for corner in &corners {
            single.run(&corner_cut(b, CornerSet::Vertex(*corner), tool.tool.clone()));
        }
        if corners.len() != 12 {
            faults.push(format!("{}: {} corners, not twelve", tool.name, corners.len()));
        } else if state(&whole.sketch_held(a)) != state(&single.sketch_held(b)) {
            faults.push(format!("{}: the set differs from the corners cut one by one", tool.name));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Whether exactly two curves of `sketch` end at `point`.
fn corner_of(sketch: &SketchRec, point: Id<SketchPointRec>) -> bool {
    let ending = sketch
        .entities
        .iter()
        .filter(|e| matches!(&e.kind, EntityKind::Line(l) if l.start == point || l.end == point))
        .count();
    ending == 2
}

/// An L of two lines meeting at (20, 0): from (0, 0) and up to (20, 20).
const ANGLE: [Leg; 2] = [
    Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 20.0, y: 0.0 } },
    Leg { from: Point2 { x: 20.0, y: 0.0 }, to: Point2 { x: 20.0, y: 20.0 } },
];

/// The two ends of a cut: where it meets the first side and the second.
#[derive(Clone, Copy, Debug)]
struct Ends {
    first: Point2,
    second: Point2,
}

impl Ends {
    /// Whether `other` stands at the same two places, in either order.
    fn same(self, other: Ends) -> bool {
        let near = |x: Point2, y: Point2| x.distance(y) < SAME;
        (near(self.first, other.first) && near(self.second, other.second))
            || (near(self.first, other.second) && near(self.second, other.first))
    }
}

/// The two ends of a line of a ghost.
fn ends_of(line: &SheetLine) -> Option<Ends> {
    let ends = line.ends()?;
    Some(Ends { first: ends.start, second: ends.end })
}

/// A preview of the corner of the L and what it shows: the ends of the cut, or nothing.
struct Shown {
    name: &'static str,
    tool: CornerTool,
    ends: Option<Ends>,
}

/// A sketch before a cut and after it.
#[derive(Clone, Copy)]
struct Cut<'a> {
    before: &'a SketchRec,
    after: &'a SketchRec,
}

/// The ends of the curve the cut laid in `after`, a curve `before` did not hold, standing nearest one another: a cut
/// at a crossing breaks the curves crossing there into pieces new too, a piece of a circle of R10 running from its
/// other crossing at (14, 12), and the corner is the short one between them.
fn laid_ends(cut: Cut<'_>) -> Option<Ends> {
    let Cut { before, after } = cut;
    after
        .entities
        .iter()
        .filter(|e| before.entities.get(e.id).is_none())
        .filter_map(|e| {
            let place = |p| after.point_at(p);
            match &e.kind {
                EntityKind::Line(l) => Some(Ends { first: place(l.start)?, second: place(l.end)? }),
                EntityKind::Arc(a) => Some(Ends { first: place(a.start)?, second: place(a.end)? }),
                EntityKind::Ellipse { span: Some(span), .. } => {
                    Some(Ends { first: place(span.from)?, second: place(span.to)? })
                }
                EntityKind::Circle { .. } | EntityKind::Ellipse { span: None, .. } | EntityKind::Spline { .. } => None,
            }
        })
        .min_by(|a, b| a.first.distance(a.second).total_cmp(&b.first.distance(b.second)))
}

#[test]
fn the_corner_is_shown_where_the_cut_lays_it_and_a_size_it_cannot_take_shows_nothing() {
    let five = Ends { first: Point2 { x: 15.0, y: 0.0 }, second: Point2 { x: 20.0, y: 5.0 } };
    let legs = |leg: f64| CornerTool::Chamfer { first: lit(leg), second: lit(leg) };
    let rows = [
        Shown { name: "a bevel of legs 5", tool: legs(5.0), ends: Some(five) },
        Shown { name: "a rounding of 5", tool: CornerTool::Fillet { radius: lit(5.0) }, ends: Some(five) },
        Shown {
            name: "a rounding of two distances 5 and 3",
            tool: CornerTool::FilletTwo { first: lit(5.0), second: lit(3.0) },
            ends: Some(Ends { first: Point2 { x: 15.0, y: 0.0 }, second: Point2 { x: 20.0, y: 3.0 } }),
        },
        Shown { name: "a bevel of legs 25", tool: legs(25.0), ends: None },
        Shown { name: "a rounding of 25", tool: CornerTool::Fillet { radius: lit(25.0) }, ends: None },
        Shown { name: "a bevel of legs 0", tool: legs(0.0), ends: None },
        Shown {
            name: "a bevel of legs 19.9",
            tool: legs(19.9),
            ends: Some(Ends { first: Point2 { x: 0.1, y: 0.0 }, second: Point2 { x: 20.0, y: 19.9 } }),
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let rounding = matches!(row.tool, CornerTool::Fillet { .. });
        let mut bench = Bench::new(&format!("ported-corner-shown-{}", row.name));
        let sketch = bench.sketch();
        let l = lines(&mut bench, sketch, &ANGLE);
        let corner = CornerCut {
            sketch,
            corners: CornerSet::Pair { first: l[0], second: l[1], near: Point2 { x: 19.0, y: 1.0 } },
            tool: row.tool,
        };
        let before = bench.sketch_held(sketch);
        let shown = bench.doc(|doc| corner_lines(doc, &before, &corner));
        if bench.sketch_held(sketch) != before {
            faults.push(format!("{}: the preview changed the drawing", row.name));
        }
        let Some(want) = row.ends else {
            if !shown.is_empty() {
                faults.push(format!("{}: shown {shown:?}, not nothing", row.name));
            }
            continue;
        };
        let got = match shown.as_slice() {
            [line] => ends_of(line),
            _ => None,
        };
        if !got.is_some_and(|got| got.same(want)) {
            faults.push(format!("{}: shown {shown:?}, not ending at {want:?}", row.name));
            continue;
        }
        // a rounding is shown as the arc it leaves, every point of it on the circle of R5 about (15, 5)
        if rounding {
            let points = shown.first().map(crate::kit::points_of).unwrap_or_default();
            let off = points.iter().map(|p| (p.distance(Point2 { x: 15.0, y: 5.0 }) - 5.0).abs()).fold(0.0, f64::max);
            if points.len() < 3 || off > 1e-3 {
                faults.push(format!(
                    "{}: shown as {} points standing up to {off:.4} off the arc",
                    row.name,
                    points.len()
                ));
            }
        }
        faults.extend(crate::kit::off_the_oval(&corner.tool, shown.first()));
        // the cut lays what was shown: its new curve ends where the ghost ends
        bench.run(&OpRequest::Sketch(SketchOp::Corner(corner)));
        let laid = laid_ends(Cut { before: &before, after: &bench.sketch_held(sketch) });
        if !laid.is_some_and(|laid| laid.same(want)) {
            faults.push(format!("{}: shown ending at {want:?}, laid at {laid:?}", row.name));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_pair_that_is_no_corner_is_shown_as_nothing() {
    let mut bench = Bench::new("ported-corner-no-pair");
    let sketch = bench.sketch();
    let l = lines(&mut bench, sketch, &ANGLE);
    let far =
        lines(&mut bench, sketch, &[Leg { from: Point2 { x: 60.0, y: 60.0 }, to: Point2 { x: 80.0, y: 60.0 } }])[0];
    let s = bench.sketch_held(sketch);
    let corner = CornerCut {
        sketch,
        corners: CornerSet::Pair { first: l[0], second: far, near: Point2 { x: 19.0, y: 1.0 } },
        tool: CornerTool::Chamfer { first: lit(5.0), second: lit(5.0) },
    };
    assert!(bench.doc(|doc| corner_lines(doc, &s, &corner)).is_empty(), "a preview between lines that meet nowhere");
}

/// How many constraints hold `point` on a curve of `sketch`.
fn held_on_curves(sketch: &SketchRec, point: Id<SketchPointRec>) -> usize {
    sketch
        .constraints
        .iter()
        .filter(|c| match &c.kind {
            ConstraintKind::PointOnLine { point: p, .. } | ConstraintKind::PointOnCurve { point: p, .. } => *p == point,
            ConstraintKind::Fixed { .. }
            | ConstraintKind::FixedRadius { .. }
            | ConstraintKind::Horizontal { .. }
            | ConstraintKind::Vertical { .. }
            | ConstraintKind::Orientation { .. }
            | ConstraintKind::Coincident { .. }
            | ConstraintKind::Distance { .. }
            | ConstraintKind::Parallel { .. }
            | ConstraintKind::Perpendicular { .. }
            | ConstraintKind::Equal { .. }
            | ConstraintKind::Angle { .. }
            | ConstraintKind::Collinear { .. }
            | ConstraintKind::Midpoint { .. }
            | ConstraintKind::MidpointOnArc { .. }
            | ConstraintKind::Tangent { .. }
            | ConstraintKind::CircleTangent { .. }
            | ConstraintKind::Symmetric { .. }
            | ConstraintKind::EqualRadius { .. }
            | ConstraintKind::PointOnCircle { .. }
            | ConstraintKind::PointOnEllipse { .. }
            | ConstraintKind::TangentCurves { .. }
            | ConstraintKind::Concentric { .. }
            | ConstraintKind::AngleLines { .. }
            | ConstraintKind::Diameter { .. }
            | ConstraintKind::DistancePL { .. }
            | ConstraintKind::EdgeDistance { .. }
            | ConstraintKind::CurveDistance { .. }
            | ConstraintKind::ArcLength { .. } => false,
        })
        .count()
}

#[test]
fn the_point_of_a_rounded_or_bevelled_corner_stays_as_the_sharp_held_on_both_sides() {
    let tools = [
        Tool { name: "rounding", tool: CornerTool::Fillet { radius: lit(5.0) } },
        Tool { name: "bevel", tool: CornerTool::ChamferEqual { cut: lit(5.0) } },
    ];
    let mut faults = Vec::new();
    for Tool { name, tool } in tools {
        let mut bench = Bench::new(&format!("ported-corner-sharp-{name}"));
        let sketch = bench.sketch();
        let _l = lines(&mut bench, sketch, &ANGLE);
        let corner = point_at(&bench.sketch_held(sketch), Point2 { x: 20.0, y: 0.0 }).expect("the corner");
        bench.run(&corner_cut(sketch, CornerSet::Vertex(corner), tool));
        let s = bench.sketch_held(sketch);
        if s.points.get(corner).is_none() {
            faults.push(format!("{name}: the point of the corner went with it"));
        } else if held_on_curves(&s, corner) != 2 {
            faults.push(format!("{name}: the sharp is held on {} curves, not both sides", held_on_curves(&s, corner)));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_dimension_to_a_rounded_corner_stays_on_the_sharp_at_every_radius() {
    let mut bench = Bench::new("ported-corner-dimension");
    let sketch = bench.sketch();
    let _l = lines(&mut bench, sketch, &ANGLE);
    let s = bench.sketch_held(sketch);
    let corner = point_at(&s, Point2 { x: 20.0, y: 0.0 }).expect("the corner");
    let far = point_at(&s, Point2 { x: 0.0, y: 0.0 }).expect("the far end");
    bench.run(&dimension(
        sketch,
        ConstraintKind::Distance { first: corner, second: far, axis: DistanceAxis::Aligned },
        20.0,
        HeldSize::Refused,
    ));
    bench.run(&corner_cut(sketch, CornerSet::Vertex(corner), CornerTool::Fillet { radius: lit(5.0) }));
    let span = |bench: &Bench| at(bench, sketch, corner).distance(at(bench, sketch, far));
    let s = bench.sketch_held(sketch);
    let kept = s
        .constraints
        .iter()
        .any(|c| matches!(c.kind, ConstraintKind::Distance { first, second, .. } if [first, second] == [corner, far]));
    assert!(kept, "the dimension to the corner went with it");
    assert_eq!(held_on_curves(&s, corner), 2, "the sharp is not held on both sides");
    assert!((span(&bench) - 20.0).abs() < SAME, "the sharp stands {} from the far end, not 20", span(&bench));
    let arc = s.entities.iter().find(|e| matches!(e.kind, EntityKind::Arc(_))).map(|e| e.id).expect("the rounding");
    bench.run(&OpRequest::Sketch(SketchOp::SetCornerSize(CornerSize {
        sketch,
        corner: arc,
        tool: CornerTool::Fillet { radius: lit(8.0) },
    })));
    assert!((span(&bench) - 20.0).abs() < SAME, "at a radius of 8 the sharp stands {} off", span(&bench));
}

#[test]
fn a_point_of_four_lines_is_cut_in_the_corner_of_the_two_named_and_never_by_itself() {
    let mut bench = Bench::new("ported-corner-cross");
    let sketch = bench.sketch();
    let l = lines(&mut bench, sketch, &CROSS);
    let s = bench.sketch_held(sketch);
    let shared = point_at(&s, Point2 { x: 20.0, y: 20.0 }).expect("the point the squares share");
    let down = l[1];
    let left = l[2];
    let right = l[4];
    let up = l[7];
    for line in [down, left, right, up] {
        assert!([ends(&s, line).start, ends(&s, line).end].contains(&shared), "setup: four lines on the point");
    }
    // the point alone names none of its four corners
    let bevel = || CornerTool::Chamfer { first: lit(5.0), second: lit(5.0) };
    let _alone = bench.refused(&corner_cut(sketch, CornerSet::Vertex(shared), bevel()));
    // the near corner, its two lines named: cut 5 from the point on each, the far square left whole
    let near = CornerSet::Pair { first: left, second: down, near: Point2 { x: 19.0, y: 19.0 } };
    bench.run(&corner_cut(sketch, near, bevel()));
    let s = bench.sketch_held(sketch);
    for place in [Point2 { x: 15.0, y: 20.0 }, Point2 { x: 20.0, y: 15.0 }] {
        assert!(point_at(&s, place).is_some(), "the cut of 5 does not meet the near square at {place:?}");
    }
    for place in [Point2 { x: 40.0, y: 20.0 }, Point2 { x: 20.0, y: 40.0 }] {
        assert!(point_at(&s, place).is_some(), "the far square lost its corner {place:?}");
    }
    // the far corner, rounded by its two lines: one arc meeting the upright side 5 from the point
    let far = CornerSet::Pair { first: right, second: up, near: Point2 { x: 21.0, y: 21.0 } };
    bench.run(&corner_cut(sketch, far, CornerTool::Fillet { radius: lit(5.0) }));
    let s = bench.sketch_held(sketch);
    assert_eq!(kinds(&s).arcs, 1, "the far corner is not one arc");
    assert!(point_at(&s, Point2 { x: 20.0, y: 25.0 }).is_some(), "the arc does not meet the upright side at 25");
}

#[test]
fn two_halves_of_one_straight_are_cut_by_neither_tool() {
    let mut bench = Bench::new("ported-corner-straight");
    let sketch = bench.sketch();
    let l = lines(
        &mut bench,
        sketch,
        &[
            Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 20.0, y: 0.0 } },
            Leg { from: Point2 { x: 20.0, y: 0.0 }, to: Point2 { x: 40.0, y: 0.0 } },
        ],
    );
    let mid = point_at(&bench.sketch_held(sketch), Point2 { x: 20.0, y: 0.0 }).expect("the joint");
    let near = Point2 { x: 25.0, y: 5.0 };
    for tool in [CornerTool::ChamferEqual { cut: lit(5.0) }, CornerTool::Fillet { radius: lit(5.0) }] {
        let _vertex = bench.refused(&corner_cut(sketch, CornerSet::Vertex(mid), tool.clone()));
        let _pair = bench.refused(&corner_cut(sketch, CornerSet::Pair { first: l[0], second: l[1], near }, tool));
    }
}

/// A CORNER WHERE A LINE CROSSES A CIRCLE IS ROUNDED AT THE CROSSING NAMED: an upright line through the origin and a
/// circle of R10 about it, the corner inside the circle right of the line at the crossing (0, 10) rounded by 2, lays
/// an arc of R2 touching both, its centre 2 right of the line and 8 from the centre of the circle, at (2, 7.746).
#[test]
fn a_corner_where_a_line_crosses_a_circle_is_rounded_at_the_crossing_named() {
    let mut bench = Bench::new("ported-corner-line-circle");
    let sketch = bench.sketch();
    let line =
        lines(&mut bench, sketch, &[Leg { from: Point2 { x: 0.0, y: -20.0 }, to: Point2 { x: 0.0, y: 20.0 } }])[0];
    let circle = crate::bench::curves(&bench.draw(
        sketch,
        Shape::Circle(CircleBy::Centre { centre: Spot::At(Point2::ORIGIN), rim: Point2 { x: 10.0, y: 0.0 } }),
    ))[0];
    let request = corner_cut(
        sketch,
        CornerSet::Pair { first: line, second: circle, near: Point2 { x: 1.0, y: 9.0 } },
        CornerTool::Fillet { radius: lit(2.0) },
    );
    bench.run(&request);
    let held = bench.sketch_held(sketch);
    let centre = Point2 { x: 2.0, y: 60.0_f64.sqrt() };
    let rounded = held.entities.iter().filter_map(|e| held.curve(e)).any(|curve| match curve {
        qymcad_curve2::Curve::Round(arc) => (arc.radius - 2.0).abs() < 1e-6 && arc.centre.distance(centre) < 1e-6,
        qymcad_curve2::Curve::Line(_) | qymcad_curve2::Curve::Oval(_) | qymcad_curve2::Curve::Spline(_) => false,
    });
    assert!(rounded, "no arc of R2 about {centre:?} rounds the corner of the line and the circle");
}

/// ONE ROUNDING IS ONE SIZE: the corner of the angle rounded by its radius, by its chord and by its arc lays one
/// dimension each time - the size it was given, never a radius beside a chord.
#[test]
fn one_rounding_of_a_corner_lays_one_size() {
    let tools = [
        Tool { name: "by its radius", tool: CornerTool::Fillet { radius: lit(5.0) } },
        Tool { name: "by its chord", tool: CornerTool::FilletChord { chord: lit(5.0) } },
        Tool { name: "by its arc", tool: CornerTool::FilletArc { length: lit(5.0) } },
    ];
    let mut faults = Vec::new();
    for Tool { name, tool } in tools {
        let mut bench = Bench::new("ported-corner-one-size");
        let sketch = bench.sketch();
        let _l = lines(&mut bench, sketch, &ANGLE);
        let before = bench.sketch_held(sketch).constraints.iter().filter(|c| c.dimension().is_some()).count();
        let corner = point_at(&bench.sketch_held(sketch), Point2 { x: 20.0, y: 0.0 }).expect("the corner");
        bench.run(&corner_cut(sketch, CornerSet::Vertex(corner), tool));
        let sizes = bench.sketch_held(sketch).constraints.iter().filter(|c| c.dimension().is_some()).count() - before;
        if sizes != 1 {
            faults.push(format!("{name}: the rounding laid {sizes} sizes, not one"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The curves of a crossing of the matrix.
#[derive(Clone, Copy, Debug)]
enum Crossed {
    /// The circles about (20, 20) and (32, 20), both of R10: they cross at (26, 28).
    Circles,
    /// The circle about (20, 20) and the left half of the circle about (32, 20), from (32, 30) round to (32, 10).
    CircleAndArc,
    /// The circle about (20, 20) and a line from (10, 34) to (40, 22) across it.
    LineAndCircle,
    /// Lines from (10, 28) to (40, 28) and from (20, 14) to (32, 42): they cross at (26, 28).
    Lines,
}

/// The two curves of a crossing drawn, and where they cross.
struct Crossing {
    curves: Vec<Id<EntityRec>>,
    at: Point2,
}

/// The curves of `crossed` drawn into `sketch`, and where they cross near (26, 29).
fn crossed_drawn(bench: &mut Bench, sketch: Id<SketchRec>, crossed: Crossed) -> Crossing {
    let circle = |centre: Point2| {
        Shape::Circle(CircleBy::Centre { centre: Spot::At(centre), rim: Point2 { x: centre.x + 10.0, y: centre.y } })
    };
    let line = |leg: Leg| Shape::Line(qymcad_ops::LineBy { from: Spot::At(leg.from), to: Spot::At(leg.to) });
    let left = Point2 { x: 20.0, y: 20.0 };
    let shapes = match crossed {
        Crossed::Circles => vec![circle(left), circle(Point2 { x: 32.0, y: 20.0 })],
        Crossed::CircleAndArc => vec![
            circle(left),
            Shape::Arc(qymcad_ops::ArcBy::Centre {
                centre: Spot::At(Point2 { x: 32.0, y: 20.0 }),
                start: Spot::At(Point2 { x: 32.0, y: 30.0 }),
                end: Point2 { x: 32.0, y: 10.0 },
                turning: qymcad_doc::Turning::CounterClockwise,
            }),
        ],
        Crossed::LineAndCircle => {
            vec![circle(left), line(Leg { from: Point2 { x: 10.0, y: 34.0 }, to: Point2 { x: 40.0, y: 22.0 } })]
        }
        Crossed::Lines => vec![
            line(Leg { from: Point2 { x: 10.0, y: 28.0 }, to: Point2 { x: 40.0, y: 28.0 } }),
            line(Leg { from: Point2 { x: 20.0, y: 14.0 }, to: Point2 { x: 32.0, y: 42.0 } }),
        ],
    };
    let mut drawn = Vec::new();
    for shape in shapes {
        drawn.extend(crate::bench::curves(&bench.draw(sketch, shape)));
    }
    let at = match crossed {
        Crossed::Circles | Crossed::CircleAndArc | Crossed::Lines => Point2 { x: 26.0, y: 28.0 },
        Crossed::LineAndCircle => {
            // the line y = 38 - 0.4 x meets the circle (x - 20)^2 + (y - 20)^2 = 100 where 1.16 x^2 - 54.4 x + 624 = 0:
            // at the top of the circle, x = 20, and at x = 780 / 29, the root nearer (26, 29)
            let x = 780.0 / 29.0;
            Point2 { x, y: 34.0 - 0.4 * (x - 10.0) }
        }
    };
    Crossing { curves: drawn, at }
}

#[test]
fn every_corner_at_a_crossing_is_shown_and_cut_in_the_quarter_it_was_named_in() {
    let mut faults = Vec::new();
    for crossed in [Crossed::Circles, Crossed::CircleAndArc, Crossed::LineAndCircle, Crossed::Lines] {
        for quarter in [1.0_f64, 3.0, 5.0, 7.0] {
            for tool in
                [CornerTool::Fillet { radius: lit(1.0) }, CornerTool::Chamfer { first: lit(1.0), second: lit(1.0) }]
            {
                let name =
                    format!("{crossed:?} in the quarter {quarter} {}", matches!(tool, CornerTool::Fillet { .. }));
                let mut bench = Bench::new(&format!(
                    "ported-crossing-{crossed:?}-{quarter}-{}",
                    matches!(tool, CornerTool::Fillet { .. })
                ));
                let sketch = bench.sketch();
                let Crossing { curves: drawn, at } = crossed_drawn(&mut bench, sketch, crossed);
                let turn = quarter * std::f64::consts::FRAC_PI_4;
                let near = Point2 { x: at.x + 1.5 * turn.cos(), y: at.y + 1.5 * turn.sin() };
                let corner =
                    CornerCut { sketch, corners: CornerSet::Pair { first: drawn[0], second: drawn[1], near }, tool };
                let before = bench.sketch_held(sketch);
                let shown = bench.doc(|doc| corner_lines(doc, &before, &corner));
                let Some(want) = (match shown.as_slice() {
                    [line] => ends_of(line),
                    _ => None,
                }) else {
                    faults.push(format!("{name}: shown {} lines before the cut", shown.len()));
                    continue;
                };
                bench.run(&OpRequest::Sketch(SketchOp::Corner(corner)));
                let laid = laid_ends(Cut { before: &before, after: &bench.sketch_held(sketch) });
                if !laid.is_some_and(|laid| laid.same(want)) {
                    faults.push(format!("{name}: shown ending at {want:?}, laid at {laid:?}"));
                }
            }
        }
    }
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

/// Two lines of a row of the crossings: their legs, where the cut is asked, and how many lines end at the cut.
struct CrossingRow {
    name: &'static str,
    one: Leg,
    other: Leg,
    near: Point2,
    ending: Option<usize>,
}

#[test]
fn two_lines_are_cut_where_they_cross_and_not_where_they_only_meet() {
    let rows = [
        CrossingRow {
            name: "a cross off the origin",
            one: Leg { from: Point2 { x: -15.0, y: 10.0 }, to: Point2 { x: 25.0, y: 10.0 } },
            other: Leg { from: Point2 { x: 5.0, y: -10.0 }, to: Point2 { x: 5.0, y: 30.0 } },
            near: Point2 { x: 6.0, y: 11.0 },
            ending: Some(4),
        },
        CrossingRow {
            name: "a cross on the origin",
            one: Leg { from: Point2 { x: -20.0, y: 0.0 }, to: Point2 { x: 20.0, y: 0.0 } },
            other: Leg { from: Point2 { x: 0.0, y: -20.0 }, to: Point2 { x: 0.0, y: 20.0 } },
            near: Point2 { x: 1.0, y: 1.0 },
            ending: Some(4),
        },
        CrossingRow {
            name: "a T",
            one: Leg { from: Point2 { x: -20.0, y: 0.0 }, to: Point2 { x: 20.0, y: 0.0 } },
            other: Leg { from: Point2 { x: 5.0, y: 0.0 }, to: Point2 { x: 5.0, y: 20.0 } },
            near: Point2 { x: 6.0, y: 1.0 },
            ending: Some(3),
        },
        CrossingRow {
            name: "a slanted cross",
            one: Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 30.0, y: 10.0 } },
            other: Leg { from: Point2 { x: 0.0, y: 10.0 }, to: Point2 { x: 30.0, y: 0.0 } },
            near: Point2 { x: 15.0, y: 6.0 },
            ending: Some(4),
        },
        CrossingRow {
            name: "two parallel lines",
            one: Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 30.0, y: 0.0 } },
            other: Leg { from: Point2 { x: 0.0, y: 1.0 }, to: Point2 { x: 30.0, y: 1.0 } },
            near: Point2 { x: 15.0, y: 0.5 },
            ending: None,
        },
        CrossingRow {
            name: "a corner",
            one: Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 30.0, y: 0.0 } },
            other: Leg { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 0.0, y: 30.0 } },
            near: Point2 { x: 1.0, y: 1.0 },
            ending: None,
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let mut bench = Bench::new(&format!("ported-crossing-cut-{}", row.name));
        let sketch = bench.sketch();
        let mut drawn = Vec::new();
        for one in [row.one, row.other] {
            drawn.extend(crate::bench::curves(
                &bench.draw(sketch, Shape::Line(qymcad_ops::LineBy { from: Spot::At(one.from), to: Spot::At(one.to) })),
            ));
        }
        let at = qymcad_ops::CrossingAt { sketch, first: drawn[0], second: drawn[1], near: row.near };
        let outcome = bench.outcome(&OpRequest::Sketch(SketchOp::CutAtCrossing(at)));
        let s = bench.sketch_held(sketch);
        let ending = s
            .points
            .iter()
            .filter(|p| !s.frame.holds(p.id))
            .map(|p| {
                s.entities
                    .iter()
                    .filter(|e| matches!(&e.kind, EntityKind::Line(l) if l.start == p.id || l.end == p.id))
                    .count()
            })
            .max();
        let cut = matches!(outcome, qymcad_session::OpOutcome::Done { .. });
        let got = cut.then_some(ending).flatten();
        if got != row.ending {
            faults.push(format!("{}: {got:?} lines end at the cut, not {:?} ({outcome:?})", row.name, row.ending));
        }
        if cut
            && s.points
                .iter()
                .any(|p| s.frame.holds(p.id) && s.entities.iter().any(|e| e.kind.stands_on(|on| on == p.id)))
        {
            faults.push(format!("{}: the cut stands on a point of the frame", row.name));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_rounding_in_one_quarter_of_a_crossing_drops_the_halves_beyond_it() {
    let mut bench = Bench::new("ported-crossing-beyond");
    let sketch = bench.sketch();
    let mut drawn = Vec::new();
    for one in [
        Leg { from: Point2 { x: -15.0, y: 10.0 }, to: Point2 { x: 25.0, y: 10.0 } },
        Leg { from: Point2 { x: 5.0, y: -10.0 }, to: Point2 { x: 5.0, y: 30.0 } },
    ] {
        drawn.extend(crate::bench::curves(
            &bench.draw(sketch, Shape::Line(qymcad_ops::LineBy { from: Spot::At(one.from), to: Spot::At(one.to) })),
        ));
    }
    let corner = CornerSet::Pair { first: drawn[0], second: drawn[1], near: Point2 { x: 4.0, y: 9.0 } };
    bench.run(&corner_cut(sketch, corner, CornerTool::Fillet { radius: lit(3.0) }));
    let s = bench.sketch_held(sketch);
    let k = kinds(&s);
    let beyond: Vec<Point2> =
        s.points.iter().filter(|p| !s.frame.holds(p.id)).map(|p| p.at).filter(|p| p.x > 5.5 || p.y > 10.5).collect();
    assert!(
        k.lines == 2 && k.arcs == 1 && beyond.is_empty(),
        "{} lines and {} arcs left, points beyond the crossing at {beyond:?}",
        k.lines,
        k.arcs
    );
}

/// The centres of the arcs of `sketch`, by x.
fn arc_centres(bench: &Bench, sketch: Id<SketchRec>) -> Vec<Point2> {
    let s = bench.sketch_held(sketch);
    let mut centres: Vec<Point2> = s
        .entities
        .iter()
        .filter_map(|e| match e.kind {
            EntityKind::Arc(arc) => s.point_at(arc.centre),
            EntityKind::Line(_)
            | EntityKind::Circle { .. }
            | EntityKind::Ellipse { .. }
            | EntityKind::Spline { .. } => None,
        })
        .collect();
    centres.sort_by(|a, b| a.x.total_cmp(&b.x));
    centres
}

/// A quarter a crossing of the set is named in, and where its rounding of 2 stands.
struct Quarter {
    near_first: Point2,
    centre_first: Point2,
}

/// A SET OF A CORNER AT A POINT AND CORNERS OF CROSSINGS IS CUT WHOLE, each in its quarter: an L of (40, 0), (40, 20),
/// (60, 20), and two uprights through (10, 0) and (25, 0) crossing a line along X from (-20, 0) to (30, 0) - a set of
/// the corner of the L and the corners of both crossings, the second above right, the first above right or above left,
/// rounded R 2: three arcs about (42, 18), (27, 2) and (12, 2) or (8, 2), as the released tool cut each crossing and
/// named its corner in the set. Two crossings on one line: the cut of the first leaves the line in pieces - above left,
/// the halves beyond it split at the second crossing - and the second is found on the piece it stands on.
#[test]
fn a_set_of_a_corner_at_a_point_and_corners_of_crossings_is_cut_whole() {
    let quarters = [
        Quarter { near_first: Point2 { x: 13.0, y: 3.0 }, centre_first: Point2 { x: 12.0, y: 2.0 } },
        Quarter { near_first: Point2 { x: 7.0, y: 3.0 }, centre_first: Point2 { x: 8.0, y: 2.0 } },
    ];
    let mut faults = Vec::new();
    for quarter in quarters {
        let mut bench = Bench::new("ported-corner-set-crossings");
        let sketch = bench.sketch();
        let leg = |from: Point2, to: Point2| Leg { from, to };
        let along = lines(&mut bench, sketch, &[leg(Point2 { x: -20.0, y: 0.0 }, Point2 { x: 30.0, y: 0.0 })]);
        let first = lines(&mut bench, sketch, &[leg(Point2 { x: 10.0, y: -20.0 }, Point2 { x: 10.0, y: 20.0 })]);
        let second = lines(&mut bench, sketch, &[leg(Point2 { x: 25.0, y: -20.0 }, Point2 { x: 25.0, y: 20.0 })]);
        let _l = lines(
            &mut bench,
            sketch,
            &[
                leg(Point2 { x: 40.0, y: 0.0 }, Point2 { x: 40.0, y: 20.0 }),
                leg(Point2 { x: 40.0, y: 20.0 }, Point2 { x: 60.0, y: 20.0 }),
            ],
        );
        let corner = {
            let s = bench.sketch_held(sketch);
            s.points
                .iter()
                .find(|p| p.at.distance(Point2 { x: 40.0, y: 20.0 }) < SAME)
                .map(|p| p.id)
                .expect("the corner")
        };
        let crossings = vec![
            qymcad_ops::CornerCrossing { first: along[0], second: first[0], near: quarter.near_first },
            qymcad_ops::CornerCrossing { first: along[0], second: second[0], near: Point2 { x: 28.0, y: 3.0 } },
        ];
        let set = CornerSet::Set { points: vec![corner], crossings };
        let outcome = bench.outcome(&corner_cut(sketch, set, CornerTool::Fillet { radius: lit(2.0) }));
        let centres = arc_centres(&bench, sketch);
        let want = [quarter.centre_first, Point2 { x: 27.0, y: 2.0 }, Point2 { x: 42.0, y: 18.0 }];
        let stands = centres.len() == 3 && centres.iter().zip(want).all(|(got, wanted)| got.distance(wanted) < 1e-6);
        if !stands {
            faults.push(format!(
                "first named near {:?}: arcs about {centres:?}, not {want:?}: {outcome:?}",
                quarter.near_first
            ));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
