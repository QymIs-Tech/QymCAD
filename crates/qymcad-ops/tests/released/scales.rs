//! A SHAPE SCALED IS THE SAME SHAPE AT ANOTHER SIZE, whatever holds it: every curve where the scale takes it, every
//! length of it taken along, every angle and every tie of it kept - about a point off the shape, about a corner or a
//! centre of it, and about the zero of the sheet it stands on. What is not picked keeps its sizes; a factor that
//! scales nothing is refused in words.

use qymcad_curve2::Curve;
use qymcad_doc::{
    AnyId, Combine, ConstraintKind, ConstraintRec, CurveRef, CurveSide, DimensionValue, DistanceAxis, EdgeEnd,
    EdgeSide, EntityKind, EntityRec, EntityUse, Extent, Id, LinePoints, ProjectionFollow, RoundSize, SketchItem,
    SketchItemValue, SketchPointRec, SketchRec, SplineEnds, TopoRef, Turning, Value, ValueInput, ValueKey,
};
use qymcad_math::{Angle, Point2, Vec2, tol};
use qymcad_ops::{
    ArcBy, CircleBy, EdgeRef, EllipseBy, GiveName, HeldSize, HeldTie, ItemTransform, LinearLayout, OpRequest,
    PatternLayout, ProjSource, ProjectInto, RectBy, Shape, SketchOp, SketchPattern, SplineBy, Spot, TextBy,
    TransformItems, ValueOp, dimension_measure,
};
use qymcad_value::Ident;

use crate::bench::{Bench, Circle, curves, points};
use crate::kit::{Leg, SAME, ends, formula, lines, lit, offset_left, rect, row_by_step, transformed};
use crate::ties::{constrain, dimension};

/// The points a scale of these checks is about: off every shape, and the ones a shape stands on.
const OFF: Point2 = Point2 { x: -20.0, y: 30.0 };
/// The corner or the centre of the shapes drawn away from the zero.
const AT: Point2 = Point2 { x: 12.0, y: 8.0 };

/// A shape with what holds it, and the points it is scaled about.
struct Case {
    name: &'static str,
    draw: fn(&mut Bench, Id<SketchRec>),
    about: &'static [Point2],
    /// How near a curve stands to where the scale takes it, mm: the copy of an offset is a spline laid anew, off by
    /// [`tol::OFFSET`] itself and by twice that where it stood before a scale by two.
    within: f64,
}

/// A dimension of `kind` at the size it measures now, driving.
fn sized(bench: &mut Bench, sketch: Id<SketchRec>, kind: ConstraintKind) -> Id<ConstraintRec> {
    let value = dimension_measure(&bench.sketch_held(sketch), &[], &kind).expect("a measure");
    let made = bench.run(&dimension(sketch, kind, value, HeldSize::Refused));
    made.iter().find_map(|id| if let AnyId::Constraint(c) = id { Some(*c) } else { None }).expect("a dimension")
}

/// The distance of the two points of `ends` straight.
fn apart(ends: LinePoints) -> ConstraintKind {
    ConstraintKind::Distance { first: ends.start, second: ends.end, axis: DistanceAxis::Aligned }
}

/// The zero of the sheet as a place to draw on.
fn zero(bench: &Bench, sketch: Id<SketchRec>) -> Spot {
    Spot::On(bench.sketch_held(sketch).frame.origin)
}

/// A rectangle 30 x 20 from the corner `first`, its two sizes held.
fn rectangle(bench: &mut Bench, sketch: Id<SketchRec>, first: Spot, at: Point2) {
    let opposite = at + Vec2 { x: 30.0, y: 20.0 };
    let _drawn = bench.draw(sketch, Shape::Rect(RectBy::Corners { first, opposite }));
    let corners = rect(&bench.sketch_held(sketch)).expect("the rectangle").corners;
    let _wide = sized(bench, sketch, apart(LinePoints { start: corners.first, end: corners.second }));
    let _high = sized(bench, sketch, apart(LinePoints { start: corners.second, end: corners.third }));
}

/// A circle R10 about `centre`, its size held as `size`; its centre.
fn round(bench: &mut Bench, sketch: Id<SketchRec>, centre: Spot, at: Point2, size: RoundSize) -> Id<SketchPointRec> {
    let rim = at + Vec2 { x: 10.0, y: 0.0 };
    let drawn = curves(&bench.draw(sketch, Shape::Circle(CircleBy::Centre { centre, rim })))[0];
    let centre = bench.sketch_held(sketch).entities.get(drawn).and_then(|e| e.kind.round_centre()).expect("a centre");
    let _size = sized(bench, sketch, ConstraintKind::Diameter { centre, size });
    centre
}

/// An ellipse 40 by 16 about `centre`, both sizes typed.
fn oval(bench: &mut Bench, sketch: Id<SketchRec>, centre: Spot, at: Point2) -> Id<EntityRec> {
    let (major, through) = (at + Vec2 { x: 20.0, y: 0.0 }, at + Vec2 { x: 0.0, y: 8.0 });
    let drawn = curves(&bench.draw(sketch, Shape::Ellipse(EllipseBy { centre, major, through })))[0];
    let key = |item| ValueKey::SketchItem(SketchItemValue { sketch, item });
    let _wide = bench.set(key(SketchItem::EllipseWidth(drawn)), lit(40.0));
    let _high = bench.set(key(SketchItem::EllipseHeight(drawn)), lit(16.0));
    bench.settle();
    drawn
}

/// An open spline through three nodes from `at`.
fn wave(bench: &mut Bench, sketch: Id<SketchRec>, at: Point2) -> Id<EntityRec> {
    let nodes = [Vec2::ZERO, Vec2 { x: 14.0, y: 5.0 }, Vec2 { x: 30.0, y: 1.0 }].map(|by| Spot::At(at + by)).to_vec();
    curves(&bench.draw(sketch, Shape::Spline(SplineBy { nodes, ends: SplineEnds::Open })))[0]
}

/// The line `leg`.
fn line(bench: &mut Bench, sketch: Id<SketchRec>, leg: Leg) -> LinePoints {
    let drawn = lines(bench, sketch, &[leg])[0];
    ends(&bench.sketch_held(sketch), drawn)
}

/// Every curve of `sketch` laid in a pattern by `layout`.
fn in_rows(bench: &mut Bench, sketch: Id<SketchRec>, layout: PatternLayout) {
    let source = bench.sketch_held(sketch).entities.ids().collect();
    bench.run(&OpRequest::Sketch(SketchOp::Pattern(SketchPattern {
        sketch,
        pattern: None,
        source,
        points: Vec::new(),
        layout,
    })));
}

/// Rectangles by where they stand.
fn rectangles() -> Vec<Case> {
    let anywhere: &'static [Point2] = &[OFF, AT, Point2::ORIGIN];
    vec![
        Case {
            name: "a rectangle standing on the zero",
            draw: |bench, sketch| rectangle(bench, sketch, zero(bench, sketch), Point2::ORIGIN),
            about: anywhere,
            within: SAME,
        },
        Case {
            name: "a rectangle off the zero",
            draw: |bench, sketch| rectangle(bench, sketch, Spot::At(AT), AT),
            about: anywhere,
            within: SAME,
        },
        Case {
            name: "a rectangle pinned by a corner",
            draw: |bench, sketch| {
                rectangle(bench, sketch, Spot::At(AT), AT);
                let point = rect(&bench.sketch_held(sketch)).expect("the rectangle").corners.first;
                bench.run(&constrain(sketch, ConstraintKind::Fixed { point }, HeldTie::Refused));
            },
            about: &[AT],
            within: SAME,
        },
    ]
}

/// Circles, arcs and ellipses by the sizes that hold them.
fn rounds() -> Vec<Case> {
    let anywhere: &'static [Point2] = &[OFF, AT, Point2::ORIGIN];
    vec![
        Case {
            name: "a circle about the zero with its diameter",
            draw: |bench, sketch| {
                let _centre = round(bench, sketch, zero(bench, sketch), Point2::ORIGIN, RoundSize::Diameter);
            },
            about: anywhere,
            within: SAME,
        },
        Case {
            name: "two circles by their radii and the gap between them",
            draw: |bench, sketch| {
                let first = round(bench, sketch, Spot::At(AT), AT, RoundSize::Radius);
                let far = AT + Vec2 { x: 45.0, y: 0.0 };
                let second = round(bench, sketch, Spot::At(far), far, RoundSize::Radius);
                let near = |centre| EdgeEnd { centre, side: EdgeSide::Near };
                let gap = ConstraintKind::EdgeDistance { first: near(first), second: near(second) };
                let _gap = sized(bench, sketch, gap);
            },
            about: anywhere,
            within: SAME,
        },
        Case {
            name: "an arc about the zero with its radius and its length",
            draw: |bench, sketch| {
                let by = ArcBy::Centre {
                    centre: zero(bench, sketch),
                    start: Spot::At(Point2 { x: 10.0, y: 0.0 }),
                    end: Point2 { x: 0.0, y: 10.0 },
                    turning: Turning::CounterClockwise,
                };
                let drawn = curves(&bench.draw(sketch, Shape::Arc(by)))[0];
                let held = bench.sketch_held(sketch);
                let Some(EntityKind::Arc(arc)) = held.entities.get(drawn).map(|e| e.kind.clone()) else {
                    panic!("an arc")
                };
                let size = ConstraintKind::Diameter { centre: arc.centre, size: RoundSize::Radius };
                let _radius = sized(bench, sketch, size);
                let _long = sized(bench, sketch, ConstraintKind::ArcLength { arc });
            },
            about: anywhere,
            within: SAME,
        },
        Case {
            name: "an ellipse about the zero with its sizes typed",
            draw: |bench, sketch| {
                let _oval = oval(bench, sketch, zero(bench, sketch), Point2::ORIGIN);
            },
            about: anywhere,
            within: SAME,
        },
    ]
}

/// Curves held by what is measured between them.
fn measured() -> Vec<Case> {
    let origin: &'static [Point2] = &[Point2::ORIGIN];
    let anywhere: &'static [Point2] = &[OFF, AT, Point2::ORIGIN];
    vec![
        Case {
            name: "two splines and the gap between them",
            draw: |bench, sketch| {
                let first = wave(bench, sketch, AT);
                let second = wave(bench, sketch, AT + Vec2 { x: 0.0, y: 25.0 });
                let spline = |curve| CurveRef::Spline { curve };
                let gap = ConstraintKind::CurveDistance { from: spline(first), to: spline(second) };
                let _gap = sized(bench, sketch, gap);
            },
            about: anywhere,
            within: SAME,
        },
        Case {
            name: "a line measured from the zero and from an axis, level with the zero",
            draw: |bench, sketch| {
                let frame = bench.sketch_held(sketch).frame;
                let drawn =
                    line(bench, sketch, Leg { from: Point2 { x: 25.0, y: 0.0 }, to: Point2 { x: 40.0, y: 15.0 } });
                let level = ConstraintKind::Horizontal { first: frame.origin, second: drawn.start };
                bench.run(&constrain(sketch, level, HeldTie::Refused));
                let _from_zero = sized(bench, sketch, apart(LinePoints { start: frame.origin, end: drawn.start }));
                let axis = LinePoints { start: frame.anchor, end: frame.x_guide };
                let above = ConstraintKind::DistancePL { point: drawn.end, line: axis, side: CurveSide::Left };
                let _from_axis = sized(bench, sketch, above);
            },
            about: origin,
            within: SAME,
        },
        Case {
            name: "two lines and the angle between them",
            draw: |bench, sketch| {
                let first = line(bench, sketch, Leg { from: AT, to: AT + Vec2 { x: 30.0, y: 0.0 } });
                let second = line(bench, sketch, Leg { from: AT, to: AT + Vec2 { x: 20.0, y: 20.0 } });
                let _long = sized(bench, sketch, apart(first));
                let _angle = sized(bench, sketch, ConstraintKind::AngleLines { first, second });
            },
            about: anywhere,
            within: SAME,
        },
    ]
}

/// Curves repeated in rows, round a place and by an offset.
fn repeated() -> Vec<Case> {
    let anywhere: &'static [Point2] = &[OFF, AT, Point2::ORIGIN];
    vec![
        Case {
            name: "a circle in two rows of three",
            draw: |bench, sketch| {
                let _centre = round(bench, sketch, Spot::At(AT), AT, RoundSize::Diameter);
                let first = row_by_step(3.0, Vec2 { x: 24.0, y: 0.0 });
                let second = Some(row_by_step(2.0, Vec2 { x: 0.0, y: 27.0 }));
                in_rows(bench, sketch, PatternLayout::Linear(Box::new(LinearLayout { first, second })));
            },
            about: anywhere,
            within: SAME,
        },
        Case {
            name: "a circle four times round a place off the zero",
            draw: |bench, sketch| {
                let _centre = round(bench, sketch, Spot::At(AT), AT, RoundSize::Diameter);
                let centre = Point2 { x: 40.0, y: 3.0 };
                in_rows(bench, sketch, PatternLayout::Circular { centre, count: lit(4.0), total_angle: lit(360.0) });
            },
            about: anywhere,
            within: SAME,
        },
        Case {
            name: "an ellipse and its offset",
            draw: |bench, sketch| {
                let source = oval(bench, sketch, Spot::At(AT), AT);
                bench.run(&OpRequest::Sketch(SketchOp::Offset(offset_left(sketch, vec![source], 3.0))));
            },
            about: anywhere,
            within: 3.0 * tol::OFFSET.mm,
        },
    ]
}

/// The shapes and what holds them.
fn cases() -> Vec<Case> {
    [rectangles(), rounds(), measured(), repeated()].into_iter().flatten().collect()
}

/// The curves of `sketch`, as they are laid.
fn laid(sketch: &SketchRec) -> Vec<Curve> {
    sketch.entities.iter().filter_map(|curve| sketch.curve(curve)).collect()
}

/// Places along every curve of `curves`, seventeen a curve.
fn along(curves: &[Curve]) -> Vec<Point2> {
    let places = curves.iter().flat_map(|curve| {
        let range = curve.range();
        (0..=16_u32).map(move |k| curve.at(range.from + (range.to - range.from) * f64::from(k) / 16.0))
    });
    places.collect()
}

/// How far the farthest of `places` stands from every curve of `now`.
fn farthest(places: &[Point2], now: &[Curve]) -> f64 {
    let off = |at: Point2| now.iter().map(|curve| curve.nearest(at).point.distance(at)).fold(f64::INFINITY, f64::min);
    places.iter().map(|at| off(*at)).fold(0.0, f64::max)
}

/// The number the dimension `constraint` of `sketch` holds; `None` for a constraint that measures nothing.
fn number(bench: &Bench, sketch: Id<SketchRec>, constraint: Id<ConstraintRec>) -> Option<f64> {
    let key = ValueKey::Dimension(DimensionValue { sketch, constraint });
    bench.session.read().head().evaluation.number(&key).ok()
}

/// Whether `got` is the number `want`.
fn reads(got: Option<f64>, want: f64) -> bool {
    got.is_some_and(|got| (got - want).abs() < SAME)
}

/// The scale of `entities` alone.
fn scaled(sketch: Id<SketchRec>, entities: Vec<Id<EntityRec>>, about: Point2, factor: f64) -> OpRequest {
    transformed(sketch, entities, ItemTransform::Scale { about, factor: lit(factor) })
}

/// Reported behaviour: a circle drawn about the zero and scaled about it kept its diameter and was pulled back to it.
#[test]
fn a_shape_scaled_is_the_same_shape_at_another_size_whatever_holds_it() {
    let mut faults = Vec::new();
    for (n, case) in cases().into_iter().enumerate() {
        for (m, about) in case.about.iter().copied().enumerate() {
            for (k, factor) in [2.0, 0.4].into_iter().enumerate() {
                let what = format!("{} about ({}, {}) by {factor}", case.name, about.x, about.y);
                let mut bench = Bench::new(&format!("scales-{n}-{m}-{k}"));
                let sketch = bench.sketch();
                (case.draw)(&mut bench, sketch);
                let was = bench.sketch_held(sketch);
                let numbers: Vec<Option<f64>> = was.constraints.ids().map(|c| number(&bench, sketch, c)).collect();
                bench.run(&scaled(sketch, was.entities.ids().collect(), about, factor));
                bench.settle();
                let now = bench.sketch_held(sketch);
                if now.entities.len() != was.entities.len() {
                    faults.push(format!("{what}: {} curves, not {}", now.entities.len(), was.entities.len()));
                }
                let taken: Vec<Point2> = along(&laid(&was)).iter().map(|at| about.lerp(*at, factor)).collect();
                let off = farthest(&taken, &laid(&now));
                if off > case.within {
                    faults.push(format!("{what}: a curve stands {off} mm from where the scale takes it"));
                }
                // the ties of the copies of a pattern are laid again with them
                let laid_again = |id| was.patterns.iter().any(|pattern| pattern.ties.contains(&id));
                for (constraint, measured) in was.constraints.iter().zip(numbers) {
                    if laid_again(constraint.id) {
                        continue;
                    }
                    // a scale about another point takes a shape off the zero, and the coincidence with it is let go
                    let on_zero = matches!(constraint.kind, ConstraintKind::Coincident { first, second }
                        if [first, second].contains(&was.frame.origin));
                    if on_zero && about != Point2::ORIGIN {
                        if now.constraints.get(constraint.id).is_some() {
                            faults.push(format!("{what}: still held on the zero"));
                        }
                        continue;
                    }
                    if now.constraints.get(constraint.id).is_none() {
                        faults.push(format!("{what}: {:?} is gone", constraint.kind));
                        continue;
                    }
                    let Some(measured) = measured else { continue };
                    let turned = matches!(constraint.kind, ConstraintKind::AngleLines { .. });
                    let want = if turned { measured } else { measured * factor };
                    let got = number(&bench, sketch, constraint.id);
                    if !reads(got, want) {
                        faults.push(format!("{what}: {:?} reads {got:?}, not {want}", constraint.kind));
                    }
                }
            }
        }
    }
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}

/// WHAT IS NOT PICKED KEEPS ITS SIZES: a line scaled leaves the gap of two splines not picked, and of two circles about
/// one centre the one scaled leaves the diameter of the other.
#[test]
fn a_scale_leaves_the_sizes_of_what_is_not_picked() {
    let mut bench = Bench::new("scales-others");
    let sketch = bench.sketch();
    let first = wave(&mut bench, sketch, AT);
    let second = wave(&mut bench, sketch, AT + Vec2 { x: 0.0, y: 25.0 });
    let spline = |curve| CurveRef::Spline { curve };
    let gap = ConstraintKind::CurveDistance { from: spline(first), to: spline(second) };
    let gap = sized(&mut bench, sketch, gap);
    let alone = Leg { from: Point2 { x: 80.0, y: 0.0 }, to: Point2 { x: 95.0, y: 9.0 } };
    let alone = lines(&mut bench, sketch, &[alone])[0];
    let was = number(&bench, sketch, gap).expect("the gap");
    bench.run(&scaled(sketch, vec![alone], OFF, 3.0));
    let now = number(&bench, sketch, gap);
    assert!(reads(now, was), "the gap of the splines not picked went from {was} to {now:?}");

    let far = Point2 { x: 0.0, y: -80.0 };
    let centre = round(&mut bench, sketch, Spot::At(far), far, RoundSize::Diameter);
    let held = bench.sketch_held(sketch);
    let inner = held.rounds_about(centre).map(|e| e.id).next().expect("the circle");
    let mut sizes = held.constraints.iter().filter(|c| matches!(c.kind, ConstraintKind::Diameter { .. }));
    let size = sizes.next().map(|c| c.id).expect("its diameter");
    let rim = far + Vec2 { x: 18.0, y: 0.0 };
    let outer = curves(&bench.draw(sketch, Shape::Circle(CircleBy::Centre { centre: Spot::On(centre), rim })))[0];
    bench.run(&scaled(sketch, vec![outer], far, 2.0));
    let held = bench.sketch_held(sketch);
    let radius = held.entities.get(inner).and_then(|e| held.radius_of(e)).map(|r| r.mm);
    assert!(radius.is_some_and(|r| (r - 10.0).abs() < SAME), "the circle not picked has the radius {radius:?}");
    let now = number(&bench, sketch, size);
    assert!(reads(now, 20.0), "the diameter of the circle not picked reads {now:?}");
}

/// A CIRCLE LAID BY A PROJECTION KEEPS THE SIZE THE BODY GIVES IT: picked with the rest of the drawing and scaled, its
/// radius stays, before any rebuild lays it again.
#[test]
fn a_projected_circle_picked_with_the_rest_keeps_its_radius() {
    let mut bench = Bench::new("scales-projected");
    let ground = bench.sketch();
    bench.circle(ground, Circle { centre: AT, radius: 6.0 });
    let post = bench.prism(ground, Extent::Length { value: Value::literal(10.0) }, Combine::NewBody);
    bench.settle();
    let rim = bench.edges_at(post, 10.0).first().copied().expect("GUARD: the rim of the post");
    let edge = EdgeRef { body: Bench::body_ref(post), edges: TopoRef::picks(vec![bench.pick(post, rim)]) };
    let sketch = bench.sketch();
    bench.run(&OpRequest::Sketch(SketchOp::Project(ProjectInto {
        sketch,
        source: ProjSource::Edges(vec![edge]),
        follow: ProjectionFollow::Associative,
        usage: EntityUse::Geometry,
    })));
    bench.settle();
    let _beside = line(&mut bench, sketch, Leg { from: Point2 { x: 40.0, y: 0.0 }, to: Point2 { x: 60.0, y: 5.0 } });
    let radii = |bench: &Bench| -> Vec<f64> {
        let held = bench.sketch_held(sketch);
        held.entities.iter().filter_map(|e| held.radius_of(e)).map(|r| r.mm).collect()
    };
    let was = radii(&bench);
    assert!(!was.is_empty(), "GUARD: the rim is projected as a circle");
    let all = bench.sketch_held(sketch).entities.ids().collect();
    let _scaled = bench.session.run(&scaled(sketch, all, AT, 2.0));
    let now = radii(&bench);
    let kept = was.len() == now.len() && was.iter().zip(&now).all(|(was, now)| (was - now).abs() < SAME);
    assert!(kept, "the projected circle went from {was:?} to {now:?} before the rebuild");
}

/// ONE FACTOR FOR ALL: a factor typed as a formula reading a length the scale itself takes along gives the curves and
/// the text one number, the one before the scale.
#[test]
fn a_factor_reading_a_length_it_scales_takes_the_curves_and_the_texts_alike() {
    let mut bench = Bench::new("scales-formula");
    let sketch = bench.sketch();
    let drawn = lines(&mut bench, sketch, &[Leg { from: AT, to: AT + Vec2 { x: 2.0, y: 0.0 } }]);
    let at = ends(&bench.sketch_held(sketch), drawn[0]);
    let long = sized(&mut bench, sketch, apart(at));
    let key = ValueKey::Dimension(DimensionValue { sketch, constraint: long });
    let name = Ident::new("w").expect("a name");
    let _named = bench.outcome(&OpRequest::Value(ValueOp::NameValue(GiveName { key, name })));
    let text = TextBy {
        at: Point2 { x: 5.0, y: 0.0 },
        content: String::from("I"),
        height: ValueInput::Literal(5.0),
        turn: Angle::ZERO,
        outlines: Vec::new(),
        font: None,
    };
    let made = bench.draw(sketch, Shape::Text(text));
    let text = made.iter().find_map(|id| if let AnyId::Text(t) = id { Some(*t) } else { None }).expect("a text");
    bench.run(&OpRequest::Sketch(SketchOp::Transform(TransformItems {
        sketch,
        entities: drawn,
        texts: vec![text],
        points: Vec::new(),
        how: ItemTransform::Scale { about: Point2::ORIGIN, factor: formula("w") },
    })));
    let long = number(&bench, sketch, long);
    assert!(reads(long, 4.0), "the length reads {long:?}, not 4");
    let key = ValueKey::SketchItem(SketchItemValue { sketch, item: SketchItem::TextHeight(text) });
    let high = bench.session.read().head().evaluation.number(&key).ok();
    assert!(reads(high, 10.0), "the text is {high:?} high, not 10: the factor was read again after the lengths");
}

/// A FACTOR THAT SCALES NOTHING OR TURNS THE SHAPE INSIDE OUT IS REFUSED, and nothing of the sketch changes: 1 would
/// only let go of the ties of what is picked.
#[test]
fn a_factor_of_one_none_or_less_is_refused_in_words() {
    let mut bench = Bench::new("scales-refused");
    let sketch = bench.sketch();
    let made = bench.draw(sketch, Shape::Point(Spot::At(AT)));
    let level = points(&made)[0];
    let drawn = lines(&mut bench, sketch, &[Leg { from: Point2 { x: 30.0, y: 8.0 }, to: Point2 { x: 50.0, y: 20.0 } }]);
    let first = ends(&bench.sketch_held(sketch), drawn[0]).start;
    bench.run(&constrain(sketch, ConstraintKind::Horizontal { first, second: level }, HeldTie::Refused));
    let was = bench.sketch_held(sketch);
    for factor in [1.0, 0.0, -2.0] {
        let refusal = format!("{:?}", bench.refused(&scaled(sketch, drawn.clone(), OFF, factor)));
        assert_eq!(bench.sketch_held(sketch), was, "refused, {factor} changes nothing");
        assert!(factor <= 0.0 || refusal.contains("sketch-scale-of-nothing"), "{factor} is refused as {refusal}");
    }
}
