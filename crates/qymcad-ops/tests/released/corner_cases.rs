//! CORNERS CUT AS THE RELEASED SKETCHER CUT THEM, case by case: a chamfer at the apex and a fillet at a base corner of
//! a triangle of two equal sides leave the corners they do not touch where they stood and the sketch solved; two cuts
//! on a cross of four lines keep every line on the middle point and on its axis as the point is dragged; a corner held
//! by its automatic constraints rounds and bevels as a bare one; a rectangle 40 x 30 with its sizes rounded all round
//! stays 40 x 30 with nothing over-defined, follows its width to 50 and stays so when its radius goes to 8; every
//! corner rounded at R0.01, R5 and R14.9 leaves no point that nothing draws; the corners of a thin rectangle take the
//! same ids in every run; every corner of a rectangle 40 x 30 takes up to half its short side.
//!
//! A rounding where a spline crosses a circle drops the half beyond it as far as the next crossing and no further, and
//! a circle a spline ends inside takes the corner and keeps the rest of itself.
//! At a point where four lines meet the corner of
//! the two named is bounded by its own sides, every pair that turns there has a bound, and the point alone names none.

use qymcad_curve2::Segment2;
use qymcad_doc::{
    ConstraintKind, DimensionValue, DistanceAxis, EntityKind, EntityRec, Id, SketchPointRec, SketchRec, ValueInput,
    ValueKey,
};
use qymcad_math::Point2;
use qymcad_ops::{
    CornerCut, CornerSet, CornerTool, DragPoints, HeldSize, HeldTie, OpRequest, RectBy, Shape, SketchOp, Spot,
    corner_limit,
};

use crate::bench::{Bench, at};
use crate::kit::{Leg, SAME, corner_cut, ends, freedom, kinds, lines, lit, point_at, rect};
use crate::ties::{constrain, dimension};

/// A bench and a sketch drawn in it.
struct Drawn {
    bench: Bench,
    sketch: Id<SketchRec>,
}

/// What is wrong with the solve of `sketch`, if anything: unsolved, arguing or held twice.
fn unsound(bench: &Bench, sketch: Id<SketchRec>) -> Option<String> {
    let f = freedom(bench, sketch);
    (f.unsolved != 0 || f.conflicts != 0 || f.redundant != 0).then(|| format!("{f:?}"))
}

/// A sketch drawn and the curves of what was drawn.
struct Sides {
    drawn: Drawn,
    sides: Vec<Id<EntityRec>>,
}

/// A triangle of two equal sides held equal: the base (0, 0) -> (60, 0), the apex at (30, 50); its three sides.
fn isosceles(name: &str) -> Sides {
    let mut bench = Bench::new(name);
    let sketch = bench.sketch();
    let c = [Point2 { x: 0.0, y: 0.0 }, Point2 { x: 60.0, y: 0.0 }, Point2 { x: 30.0, y: 50.0 }];
    let sides = lines(&mut bench, sketch, &[0, 1, 2].map(|i| Leg { from: c[i], to: c[(i + 1) % 3] }));
    let held = bench.sketch_held(sketch);
    let equal = ConstraintKind::Equal { first: ends(&held, sides[1]), second: ends(&held, sides[2]) };
    bench.run(&constrain(sketch, equal, HeldTie::Refused));
    Sides { drawn: Drawn { bench, sketch }, sides }
}

#[test]
fn a_cut_on_a_triangle_of_two_equal_sides_leaves_the_corners_it_does_not_touch() {
    let mut faults = Vec::new();
    let Sides { drawn: Drawn { mut bench, sketch }, sides } = isosceles("ported-corner-apex");
    let apex = corner_cut(
        sketch,
        CornerSet::Pair { first: sides[1], second: sides[2], near: Point2 { x: 30.0, y: 50.0 } },
        CornerTool::Chamfer { first: lit(3.0), second: lit(8.0) },
    );
    bench.run(&apex);
    let held = bench.sketch_held(sketch);
    for corner in [Point2 { x: 0.0, y: 0.0 }, Point2 { x: 60.0, y: 0.0 }] {
        if point_at(&held, corner).is_none() {
            faults.push(format!("a chamfer of 3 and 8 at the apex moved the base corner at {corner:?}"));
        }
    }
    faults.extend(unsound(&bench, sketch).map(|f| format!("after the chamfer: {f}")));
    let Sides { drawn: Drawn { mut bench, sketch }, sides } = isosceles("ported-corner-base");
    let base = corner_cut(
        sketch,
        CornerSet::Pair { first: sides[0], second: sides[1], near: Point2 { x: 60.0, y: 0.0 } },
        CornerTool::Fillet { radius: lit(5.0) },
    );
    bench.run(&base);
    let held = bench.sketch_held(sketch);
    for corner in [Point2 { x: 30.0, y: 50.0 }, Point2 { x: 0.0, y: 0.0 }] {
        if point_at(&held, corner).is_none() {
            faults.push(format!("a fillet of R5 at (60, 0) moved the corner at {corner:?}"));
        }
    }
    faults.extend(unsound(&bench, sketch).map(|f| format!("after the fillet: {f}")));
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn two_cuts_on_a_cross_keep_every_line_on_its_corner_as_it_is_dragged() {
    let mut faults = Vec::new();
    for tool in [CornerTool::Chamfer { first: lit(3.0), second: lit(3.0) }, CornerTool::Fillet { radius: lit(3.0) }] {
        let mut bench = Bench::new(&format!("ported-corner-cross-{tool:?}").replace(['{', '}', ':', ' '], ""));
        let sketch = bench.sketch();
        let far = [
            Point2 { x: 20.0, y: 0.0 },
            Point2 { x: 0.0, y: 20.0 },
            Point2 { x: -20.0, y: 0.0 },
            Point2 { x: 0.0, y: -20.0 },
        ];
        let cross = lines(&mut bench, sketch, &far.map(|to| Leg { from: Point2::ORIGIN, to }));
        let held = bench.sketch_held(sketch);
        let middle = point_at(&held, Point2::ORIGIN).expect("the middle of the cross");
        for (k, line) in cross.iter().enumerate() {
            let l = ends(&held, *line);
            let kind = if k % 2 == 0 {
                ConstraintKind::Horizontal { first: l.start, second: l.end }
            } else {
                ConstraintKind::Vertical { first: l.start, second: l.end }
            };
            bench.run(&constrain(sketch, kind, HeldTie::Refused));
        }
        for pair in [[cross[0], cross[1]], [cross[2], cross[3]]] {
            let near = Point2::ORIGIN;
            bench.run(&corner_cut(sketch, CornerSet::Pair { first: pair[0], second: pair[1], near }, tool.clone()));
        }
        bench.run(&OpRequest::Sketch(SketchOp::DragPoints(DragPoints {
            sketch,
            grip: vec![middle],
            to: Point2 { x: 5.0, y: 4.0 },
        })));
        let now = bench.sketch_held(sketch);
        let m = at(&bench, sketch, middle);
        for (k, line) in cross.iter().enumerate() {
            let l = ends(&now, *line);
            let a = at(&bench, sketch, l.start);
            let b = at(&bench, sketch, l.end);
            let off = Segment2 { from: a, to: b }.line_distance(m);
            if off > SAME {
                faults.push(format!("{tool:?}: line {k} stands {off:.3} off the corner at {m:?}"));
            }
            let across = if k % 2 == 0 { (b - a).y.abs() } else { (b - a).x.abs() };
            if across > SAME {
                faults.push(format!("{tool:?}: line {k} left its axis by {across:.3}"));
            }
        }
        faults.extend(unsound(&bench, sketch).map(|f| format!("{tool:?}: {f}")));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The points of `sketch` but those of its frame.
fn drawn_points(sketch: &SketchRec) -> usize {
    sketch.points.iter().filter(|p| !sketch.frame.holds(p.id)).count()
}

#[test]
fn a_corner_held_by_its_automatic_constraints_rounds_and_bevels() {
    let mut faults = Vec::new();
    for tool in [CornerTool::Fillet { radius: lit(3.0) }, CornerTool::Chamfer { first: lit(3.0), second: lit(3.0) }] {
        let mut bench = Bench::new(&format!("ported-corner-auto-{}", matches!(tool, CornerTool::Fillet { .. })));
        let sketch = bench.sketch();
        let legs = [
            Leg { from: Point2 { x: 30.0, y: 0.0 }, to: Point2::ORIGIN },
            Leg { from: Point2::ORIGIN, to: Point2 { x: 0.0, y: 30.0 } },
        ];
        let drawn = lines(&mut bench, sketch, &legs);
        let held = bench.sketch_held(sketch);
        let first = ends(&held, drawn[0]);
        let second = ends(&held, drawn[1]);
        for kind in [
            ConstraintKind::Horizontal { first: first.start, second: first.end },
            ConstraintKind::Vertical { first: second.start, second: second.end },
            ConstraintKind::Equal { first, second },
        ] {
            bench.run(&constrain(sketch, kind, HeldTie::Refused));
        }
        let corner = point_at(&bench.sketch_held(sketch), Point2::ORIGIN).expect("the corner");
        bench.run(&corner_cut(sketch, CornerSet::Vertex(corner), tool.clone()));
        let s = bench.sketch_held(sketch);
        let k = kinds(&s);
        let counts = [drawn_points(&s), k.lines, k.arcs];
        let want = if matches!(tool, CornerTool::Fillet { .. }) { [6, 2, 1] } else { [5, 3, 0] };
        if counts != want {
            faults.push(format!("{tool:?}: points, lines and arcs {counts:?}, not {want:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A sketch drawn and the dimension of the width of its rectangle.
struct Sized {
    drawn: Drawn,
    width: Id<qymcad_doc::ConstraintRec>,
}

/// A rectangle 40 x 30 at the origin, its first corner fixed, its width and height dimensioned.
fn sized_rectangle(name: &str) -> Sized {
    let mut bench = Bench::new(name);
    let sketch = bench.sketch();
    bench.draw(
        sketch,
        Shape::Rect(RectBy::Corners { first: Spot::At(Point2::ORIGIN), opposite: Point2 { x: 40.0, y: 30.0 } }),
    );
    let c = rect(&bench.sketch_held(sketch)).expect("the rectangle").corners;
    bench.run(&constrain(sketch, ConstraintKind::Fixed { point: c.first }, HeldTie::Refused));
    let width = ConstraintKind::Distance { first: c.first, second: c.second, axis: DistanceAxis::Aligned };
    let made = bench.run(&dimension(sketch, width, 40.0, HeldSize::Refused));
    let height = ConstraintKind::Distance { first: c.second, second: c.third, axis: DistanceAxis::Aligned };
    bench.run(&dimension(sketch, height, 30.0, HeldSize::Refused));
    let width = made
        .iter()
        .find_map(|id| if let qymcad_doc::AnyId::Constraint(k) = id { Some(*k) } else { None })
        .expect("the width");
    Sized { drawn: Drawn { bench, sketch }, width }
}

/// How far the drawing of `sketch` reaches along X and Y from the origin.
fn reach(sketch: &SketchRec) -> Point2 {
    let most = |pick: fn(&SketchPointRec) -> f64| sketch.points.iter().map(pick).fold(f64::MIN, f64::max);
    Point2 { x: most(|p| p.at.x), y: most(|p| p.at.y) }
}

/// Whether `sketch` closes a contour.
fn closes(sketch: &SketchRec) -> bool {
    sketch.contours.iter().any(|c| matches!(c.closure, qymcad_doc::ContourClosure::Closed))
}

#[test]
fn a_sized_rectangle_rounded_all_round_stays_solvable_and_follows_its_sizes() {
    let Sized { drawn: Drawn { mut bench, sketch }, width } = sized_rectangle("ported-corner-sized-rounded");
    bench.run(&corner_cut(sketch, CornerSet::All, CornerTool::Fillet { radius: lit(5.0) }));
    let mut faults = Vec::new();
    faults.extend(unsound(&bench, sketch).map(|f| format!("rounded R5: {f}")));
    let s = bench.sketch_held(sketch);
    if reach(&s).distance(Point2 { x: 40.0, y: 30.0 }) > SAME || !closes(&s) {
        faults.push(format!("rounded R5: reaches {:?}, closes {}", reach(&s), closes(&s)));
    }
    let _wider =
        bench.set(ValueKey::Dimension(DimensionValue { sketch, constraint: width }), ValueInput::Literal(50.0));
    bench.settle();
    let s = bench.sketch_held(sketch);
    if reach(&s).distance(Point2 { x: 50.0, y: 30.0 }) > SAME || !closes(&s) {
        faults.push(format!("the width to 50: reaches {:?}, closes {}", reach(&s), closes(&s)));
    }
    let radii: Vec<_> = s
        .constraints
        .iter()
        .filter(|c| matches!(c.kind, ConstraintKind::Diameter { .. }))
        .map(|c| ValueKey::Dimension(DimensionValue { sketch, constraint: c.id }))
        .collect();
    if radii.len() != 4 {
        faults.push(format!("{} radii laid by the rounding, not 4", radii.len()));
    }
    for key in radii {
        let _eight = bench.set(key, ValueInput::Literal(8.0));
    }
    bench.settle();
    let s = bench.sketch_held(sketch);
    if reach(&s).distance(Point2 { x: 50.0, y: 30.0 }) > SAME || !closes(&s) {
        faults.push(format!("the radii to 8: reaches {:?}, closes {}", reach(&s), closes(&s)));
    }
    faults.extend(unsound(&bench, sketch).map(|f| format!("edited: {f}")));
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn every_corner_rounded_leaves_no_point_that_nothing_draws_and_nothing_dangling() {
    let mut faults = Vec::new();
    for radius in [0.01, 5.0, 14.9] {
        let mut bench = Bench::new(&format!("ported-corner-loose-{radius}"));
        let sketch = bench.sketch();
        bench.draw(
            sketch,
            Shape::Rect(RectBy::Corners { first: Spot::At(Point2::ORIGIN), opposite: Point2 { x: 40.0, y: 30.0 } }),
        );
        bench.run(&corner_cut(sketch, CornerSet::All, CornerTool::Fillet { radius: lit(radius) }));
        let s = bench.sketch_held(sketch);
        let frame = rect(&s);
        let of_rect: Vec<Id<SketchPointRec>> = frame
            .map(|f| vec![f.corners.first, f.corners.second, f.corners.third, f.corners.fourth, f.centre])
            .unwrap_or_default();
        let used: Vec<Id<SketchPointRec>> = s.entities.iter().flat_map(|e| e.kind.points()).collect();
        let loose: Vec<Point2> = s
            .points
            .iter()
            .filter(|p| !s.frame.holds(p.id) && !used.contains(&p.id) && !of_rect.contains(&p.id))
            .map(|p| p.at)
            .collect();
        if kinds(&s).arcs != 4 || !loose.is_empty() {
            faults.push(format!("R{radius}: {} arcs, points drawn by nothing at {loose:?}", kinds(&s).arcs));
        }
        // the sides are still held at their turn, 0 deg and 90 deg, carried onto the shortened sides
        let turns: Vec<f64> = s
            .constraints
            .iter()
            .filter_map(|c| {
                if let ConstraintKind::Orientation { turn, .. } = &c.kind { Some(turn.to_degrees()) } else { None }
            })
            .collect();
        if turns.len() != 4 || turns.iter().filter(|t| t.abs() < 1e-9).count() != 2 {
            faults.push(format!("R{radius}: the sides are held at the turns {turns:?}, not two at 0 and two at 90"));
        }
        let audit = bench.session.read().head().doc.audit();
        if !audit.is_empty() {
            faults.push(format!("R{radius}: the audit finds {audit:?}"));
        }
        faults.extend(unsound(&bench, sketch).map(|f| format!("R{radius}: {f}")));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The arcs of a 100 x 4 rectangle of lines with every corner rounded R1.5, by where their centres stand: the ids the
/// arcs took, in the order of their centres.
fn arcs_by_corner(run: usize) -> Vec<Id<EntityRec>> {
    let mut bench = Bench::new(&format!("ported-corner-same-ids-{run}"));
    let sketch = bench.sketch();
    let c = [
        Point2 { x: 0.0, y: 0.0 },
        Point2 { x: 100.0, y: 0.0 },
        Point2 { x: 100.0, y: 4.0 },
        Point2 { x: 0.0, y: 4.0 },
    ];
    let _sides = lines(&mut bench, sketch, &[0, 1, 2, 3].map(|i| Leg { from: c[i], to: c[(i + 1) % 4] }));
    bench.run(&corner_cut(sketch, CornerSet::All, CornerTool::Fillet { radius: lit(1.5) }));
    let s = bench.sketch_held(sketch);
    let mut arcs: Vec<ArcAt> = s
        .entities
        .iter()
        .filter_map(|e| {
            let EntityKind::Arc(arc) = e.kind else { return None };
            let centre = s.points.get(arc.centre)?.at;
            Some(ArcAt { x: centre.x, y: centre.y, arc: e.id })
        })
        .collect();
    arcs.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    arcs.into_iter().map(|a| a.arc).collect()
}

/// An arc and where its centre stands.
struct ArcAt {
    x: f64,
    y: f64,
    arc: Id<EntityRec>,
}

#[test]
fn every_corner_rounded_takes_the_same_ids_in_every_run() {
    let first = arcs_by_corner(0);
    assert_eq!(first.len(), 4, "every corner of the rectangle is rounded");
    let differ: Vec<usize> = (1..12).filter(|run| arcs_by_corner(*run) != first).collect();
    assert!(differ.is_empty(), "the runs {differ:?} gave the arcs other ids than {first:?}");
}

#[test]
fn every_corner_of_a_rectangle_takes_up_to_half_its_short_side() {
    let mut bench = Bench::new("ported-corner-half-short");
    let sketch = bench.sketch();
    bench.draw(
        sketch,
        Shape::Rect(RectBy::Corners { first: Spot::At(Point2::ORIGIN), opposite: Point2 { x: 40.0, y: 30.0 } }),
    );
    let all = CornerCut { sketch, corners: CornerSet::All, tool: CornerTool::Fillet { radius: lit(1.0) } };
    let most = bench.doc(|doc| corner_limit(doc, &all)).map(|limit| limit.most);
    assert!(most.is_some_and(|m| (m - 15.0).abs() < 1e-9), "every corner of 40 x 30 takes up to {most:?}, not 15");
}

/// The circle about (20, 20) of R10 and an open spline through `nodes`, the corner of their crossing nearest `near`
/// rounded R1 on the outside of the circle: the bench and the sketch.
fn rounded_crossing(name: &str, nodes: [Point2; 3], near: Point2) -> Drawn {
    let mut bench = Bench::new(name);
    let sketch = bench.sketch();
    let centre = Point2 { x: 20.0, y: 20.0 };
    let circle =
        Shape::Circle(qymcad_ops::CircleBy::Centre { centre: Spot::At(centre), rim: Point2 { x: 30.0, y: 20.0 } });
    let round = crate::bench::curves(&bench.draw(sketch, circle))[0];
    let spline =
        Shape::Spline(qymcad_ops::SplineBy { nodes: nodes.map(Spot::At).to_vec(), ends: qymcad_doc::SplineEnds::Open });
    let curve = crate::bench::curves(&bench.draw(sketch, spline))[0];
    // half a millimetre outside the circle, out along the radius through the place asked
    let toward = centre + (near - centre) * (10.5 / near.distance(centre));
    let corner = CornerSet::Pair { first: round, second: curve, near: toward };
    bench.run(&corner_cut(sketch, corner, CornerTool::Fillet { radius: lit(1.0) }));
    Drawn { bench, sketch }
}

/// Whether an open curve of `sketch` ends at `at`.
fn ends_at(sketch: &SketchRec, at: Point2) -> bool {
    sketch
        .entities
        .iter()
        .filter_map(|e| sketch.curve(e).and_then(|c| c.ends()))
        .any(|ends| ends.start.distance(at) < SAME || ends.end.distance(at) < SAME)
}

#[test]
fn a_rounding_where_a_spline_crosses_a_circle_drops_the_half_beyond_to_the_next_crossing() {
    let nodes = [Point2 { x: 4.0, y: 34.0 }, Point2 { x: 20.0, y: 24.0 }, Point2 { x: 36.0, y: 34.0 }];
    let Drawn { bench, sketch } = rounded_crossing("ported-corner-spline-through", nodes, Point2 { x: 12.0, y: 28.0 });
    let s = bench.sketch_held(sketch);
    let tail = ends_at(&s, Point2 { x: 36.0, y: 34.0 });
    let start = ends_at(&s, Point2 { x: 4.0, y: 34.0 });
    assert!(
        tail && start,
        "after the rounding at the first crossing the tail past the second stands {tail}, the start {start}"
    );
}

#[test]
fn a_circle_a_spline_ends_inside_takes_the_corner_and_keeps_the_rest_of_itself() {
    let nodes = [Point2 { x: 4.0, y: 34.0 }, Point2 { x: 12.0, y: 27.0 }, Point2 { x: 18.0, y: 22.0 }];
    let Drawn { bench, sketch } = rounded_crossing("ported-corner-spline-inside", nodes, Point2 { x: 12.0, y: 27.0 });
    let s = bench.sketch_held(sketch);
    let inside_gone = !ends_at(&s, Point2 { x: 18.0, y: 22.0 });
    let rest: f64 = s
        .entities
        .iter()
        .filter_map(|e| s.curve(e))
        .filter(|c| matches!(c, qymcad_curve2::Curve::Round(arc) if (arc.radius - 10.0).abs() < 1e-3))
        .map(|c| c.length())
        .sum();
    let whole = std::f64::consts::TAU * 10.0;
    assert!(
        inside_gone && rest > 0.8 * whole,
        "the piece of the spline inside the circle gone {inside_gone}, the circle left {rest:.2} long of {whole:.2}"
    );
}

#[test]
fn a_corner_of_two_of_four_lines_at_a_point_is_bounded_by_its_own_sides() {
    let mut bench = Bench::new("ported-corner-four-lines-bound");
    let sketch = bench.sketch();
    let l = lines(&mut bench, sketch, &crate::corner_pairs::CROSS);
    let shared = point_at(&bench.sketch_held(sketch), Point2 { x: 20.0, y: 20.0 }).expect("the shared point");
    let bound = |corners: CornerSet| {
        let asked = CornerCut { sketch, corners, tool: CornerTool::Chamfer { first: lit(1.0), second: lit(1.0) } };
        bench.doc(|doc| corner_limit(doc, &asked)).map(|limit| limit.most)
    };
    let at = [l[1], l[2], l[4], l[7]];
    let mut faults = Vec::new();
    let mut turning = 0;
    let mut tightest: Option<f64> = None;
    for (k, first) in at.iter().enumerate() {
        for second in &at[k + 1..] {
            let near = Point2 { x: 20.0, y: 20.0 };
            if let Some(most) = bound(CornerSet::Pair { first: *first, second: *second, near }) {
                turning += 1;
                tightest = Some(tightest.map_or(most, |t| t.min(most)));
                if most <= 0.0 || most > 20.0 + SAME {
                    faults.push(format!(
                        "the corner of {first:?} and {second:?} is bounded at {most}, not within its sides of 20"
                    ));
                }
            }
        }
    }
    if turning != 4 {
        faults.push(format!("{turning} pairs of the four lines turn at the point, not the 4 that are no straight"));
    }
    let under = bound(CornerSet::Pair { first: l[1], second: l[2], near: Point2 { x: 19.0, y: 19.0 } });
    if under.is_none_or(|most| (most - 20.0).abs() > SAME) {
        faults.push(format!(
            "the corner of the first square at (19, 19) is bounded at {under:?}, not by its sides of 20"
        ));
    }
    // the point alone names none of its corners: the field asking a size there is bounded by the tightest of them
    let at_point = bound(CornerSet::Vertex(shared));
    let off = tightest.and_then(|tight| at_point.map(|most| (most - tight).abs()));
    if off.is_none_or(|off| off > SAME) {
        faults.push(format!("the point alone is bounded at {at_point:?}, not by the tightest corner {tightest:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// EVERY CORNER OF A RECTANGLE ROUNDED TO HALF ITS SHORT SIDE IS A SLOT: a rectangle 40 x 20, every corner rounded R10,
/// the most its short side lets: the rounding is made, and the sketch holds four arcs of 10 and two lines of 20 - the
/// short sides gone into the arcs.
#[test]
fn every_corner_of_a_rectangle_rounded_to_half_its_short_side_is_a_slot() {
    let mut bench = Bench::new("ported-corner-slot");
    let sketch = bench.sketch();
    bench.draw(
        sketch,
        Shape::Rect(RectBy::Corners { first: Spot::At(Point2::ORIGIN), opposite: Point2 { x: 40.0, y: 20.0 } }),
    );
    let outcome = bench.outcome(&corner_cut(sketch, CornerSet::All, CornerTool::Fillet { radius: lit(10.0) }));
    let s = bench.sketch_held(sketch);
    let radii: Vec<f64> = s
        .entities
        .iter()
        .filter(|e| matches!(e.kind, EntityKind::Arc(_)))
        .filter_map(|e| s.radius_of(e).map(|r| r.mm))
        .collect();
    let lengths: Vec<f64> = s
        .entities
        .iter()
        .filter_map(|e| if let EntityKind::Line(l) = e.kind { Some(ends_apart(&s, l)) } else { None })
        .collect();
    assert!(
        matches!(outcome, qymcad_session::OpOutcome::Done { .. })
            && radii.len() == 4
            && radii.iter().all(|r| (r - 10.0).abs() < SAME)
            && lengths.len() == 2
            && lengths.iter().all(|l| (l - 20.0).abs() < SAME),
        "rounded R10: {outcome:?}, arcs of {radii:?}, lines of {lengths:?}"
    );
}

/// How far apart the two ends of the line `l` of `s` stand.
fn ends_apart(s: &SketchRec, l: qymcad_doc::LinePoints) -> f64 {
    match [s.points.get(l.start), s.points.get(l.end)] {
        [Some(a), Some(b)] => a.at.distance(b.at),
        [None, _] | [_, None] => f64::NAN,
    }
}
