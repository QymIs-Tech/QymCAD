//! The touch-ups of what a sketch has laid: a note moved, the tangent of a spline node set, a dimension switched,
//! close points stitched, an extension to a chosen curve, the height of a text with its words, the unsolved parts
//! counted, a sketch moved to another part.

use qymcad_doc::{
    AnyId, ArriveTangent, Combine, ConstraintKind, DimLabel, DimMode, EdgeEnd, EdgeSide, EntityKind, Evaluation,
    Extent, FeatureKind, LabelAlong, LabelStand, LeaveTangent, NodePlace, PrismFeature, RoundSize, SketchItem,
    SketchItemValue, SketchRec, SplineEnds, Value, ValueInput, ValueKey,
};
use qymcad_math::{Angle, Length, Point2, Vec2, tol};
use qymcad_ops::{
    AddDimension, AssemblyOp, CircleBy, DimSwitch, ExtendCurve, ExtendEnds, ExtendTill, FeatureOp, FreedomAnswer,
    GapSides, HeldSize, LineBy, MoveNote, MoveSketch, NewComponent, NewFeature, NodeTangent, NoteBy, OpRequest, RectBy,
    SetText, Shape, SketchOp, SplineBy, Spot, Stitch, SwitchDimension, TangentGiven, TextBy, sketch_freedom,
};

use crate::bench::{Bench, at, curves, points};

fn sketch_op(op: SketchOp) -> OpRequest {
    OpRequest::Sketch(op)
}

#[test]
fn a_note_moves_where_it_is_asked_and_a_note_gone_is_refused() {
    let mut bench = Bench::new("note");
    let sketch = bench.sketch();
    let made = bench.draw(sketch, Shape::Note(NoteBy { at: Point2 { x: 1.0, y: 1.0 }, content: "pin".to_owned() }));
    let note = made.iter().find_map(|id| if let AnyId::Note(n) = id { Some(*n) } else { None }).expect("a note");
    for to in [Point2 { x: 5.0, y: -3.0 }, Point2 { x: 0.0, y: 0.0 }, Point2 { x: -200.0, y: 40.5 }] {
        bench.run(&sketch_op(SketchOp::MoveNote(MoveNote { sketch, note, to })));
        assert_eq!(bench.sketch_held(sketch).notes.get(note).map(|n| n.at), Some(to));
    }
    let _refused =
        bench.refused(&sketch_op(SketchOp::MoveNote(MoveNote { sketch, note, to: Point2 { x: f64::NAN, y: 0.0 } })));
    bench.run(&sketch_op(SketchOp::DeleteItems(qymcad_ops::DeleteItems {
        sketch,
        items: qymcad_ops::SketchItems { notes: vec![note], ..Default::default() },
    })));
    let _gone = bench.refused(&sketch_op(SketchOp::MoveNote(MoveNote { sketch, note, to: Point2 { x: 1.0, y: 1.0 } })));
}

#[test]
fn a_node_tangent_given_bends_the_spline_through_its_nodes_and_automatic_gives_it_back() {
    let mut bench = Bench::new("tangent");
    let sketch = bench.sketch();
    let nodes = vec![
        Spot::At(Point2 { x: 0.0, y: 0.0 }),
        Spot::At(Point2 { x: 10.0, y: 5.0 }),
        Spot::At(Point2 { x: 20.0, y: 0.0 }),
    ];
    let made = bench.draw(sketch, Shape::Spline(SplineBy { nodes, ends: SplineEnds::Open }));
    let spline = curves(&made)[0];
    let node = points(&made)[1];
    let tangents = |bench: &Bench| {
        let s = bench.sketch_held(sketch);
        match s.entities.get(spline).map(|e| e.kind.clone()) {
            Some(EntityKind::Spline { nodes, .. }) => {
                nodes.into_iter().find(|n| n.point == node).map(|n| (n.arrive, n.leave))
            }
            _ => None,
        }
    };
    let given = Vec2 { x: 0.0, y: 15.0 };
    for tangent in [TangentGiven::Given(given), TangentGiven::Automatic] {
        bench.run(&sketch_op(SketchOp::SetNodeTangent(NodeTangent { sketch, spline, node, tangent })));
        let want = match tangent {
            TangentGiven::Given(v) => ArriveTangent::Given(v),
            TangentGiven::Automatic => ArriveTangent::Automatic,
        };
        assert_eq!(tangents(&bench), Some((want, LeaveTangent::AsArrived)));
        // the node stays where it was: the tangent moves no point
        assert!(at(&bench, sketch, node).distance(Point2 { x: 10.0, y: 5.0 }) <= tol::SAME_POINT.mm);
    }
    let not_a_node = points(&made)[0];
    let _end_ok = bench.run(&sketch_op(SketchOp::SetNodeTangent(NodeTangent {
        sketch,
        spline,
        node: not_a_node,
        tangent: TangentGiven::Given(given),
    })));
    let line = curves(&bench.draw(
        sketch,
        Shape::Line(LineBy { from: Spot::At(Point2 { x: 0.0, y: 30.0 }), to: Spot::At(Point2 { x: 9.0, y: 30.0 }) }),
    ))[0];
    let _not_a_spline = bench.refused(&sketch_op(SketchOp::SetNodeTangent(NodeTangent {
        sketch,
        spline: line,
        node,
        tangent: TangentGiven::Given(given),
    })));
    let _no_length = bench.refused(&sketch_op(SketchOp::SetNodeTangent(NodeTangent {
        sketch,
        spline,
        node,
        tangent: TangentGiven::Given(Vec2::ZERO),
    })));
}

/// A TANGENT GIVEN BOWS THE SPLINE AND AUTOMATIC STRAIGHTENS IT AGAIN: a spline through three nodes on a line is
/// straight; the tangent of its middle node turned up turns it off its line by more than 1 mm on either side of the
/// node, an S through it; set back to automatic it is straight again. The spline alone is one open contour.
#[test]
fn a_tangent_given_bows_a_straight_spline_and_automatic_straightens_it_again() {
    let mut bench = Bench::new("tangent-bows");
    let sketch = bench.sketch();
    let p = |x: f64| Spot::At(Point2 { x, y: 0.0 });
    let made =
        bench.draw(sketch, Shape::Spline(SplineBy { nodes: vec![p(0.0), p(10.0), p(20.0)], ends: SplineEnds::Open }));
    let spline = curves(&made)[0];
    let node = points(&made)[1];
    // how far the spline stands off the line of its nodes at most: its half-way point is the middle node whatever the
    // tangent there, the bow turning about it the same both ways
    let middle = |bench: &Bench| {
        let held = bench.sketch_held(sketch);
        held.entities
            .get(spline)
            .and_then(|e| held.curve(e))
            .map(|c| c.polyline(Length::mm(1e-3)).iter().map(|p| p.y.abs()).fold(0.0, f64::max))
    };
    let straight = middle(&bench);
    // an open spline alone is one contour of the sketch, an open chain
    let contours: Vec<qymcad_doc::ContourClosure> =
        bench.sketch_held(sketch).contours.iter().map(|c| c.closure).collect();
    assert_eq!(contours, vec![qymcad_doc::ContourClosure::Open], "the spline alone is not one open contour");
    let tangent = TangentGiven::Given(Vec2 { x: 0.0, y: 15.0 });
    bench.run(&sketch_op(SketchOp::SetNodeTangent(NodeTangent { sketch, spline, node, tangent })));
    let bowed = middle(&bench);
    bench.run(&sketch_op(SketchOp::SetNodeTangent(NodeTangent {
        sketch,
        spline,
        node,
        tangent: TangentGiven::Automatic,
    })));
    let again = middle(&bench);
    assert!(
        straight.is_some_and(|y| y.abs() < 0.5),
        "the spline through three nodes on a line is not straight: {straight:?}"
    );
    assert!(bowed.is_some_and(|y| y.abs() > 1.0), "the tangent turned up did not bow the spline: {bowed:?}");
    assert!(again.is_some_and(|y| y.abs() < 0.5), "the tangent set back to automatic left it bowed: {again:?}");
}

/// A dimension laid on `kind` at `value`; its id.
fn dimension(
    bench: &mut Bench,
    sketch: qymcad_doc::Id<SketchRec>,
    kind: ConstraintKind,
    value: f64,
) -> qymcad_doc::Id<qymcad_doc::ConstraintRec> {
    let made = bench.run(&sketch_op(SketchOp::Dimension(AddDimension {
        sketch,
        kind,
        value: ValueInput::Literal(value),
        mode: DimMode::Driving,
        label: DimLabel { stand: LabelStand::Default, along: LabelAlong::Default },
        name: None,
        if_held: HeldSize::Refused,
    })));
    made.iter().find_map(|id| if let AnyId::Constraint(c) = id { Some(*c) } else { None }).expect("a dimension")
}

/// What a dimension measures and the number it holds.
#[derive(Debug, PartialEq)]
struct Read {
    kind: ConstraintKind,
    number: f64,
}

/// The kind and the number of a dimension.
fn read(bench: &Bench, sketch: qymcad_doc::Id<SketchRec>, id: qymcad_doc::Id<qymcad_doc::ConstraintRec>) -> Read {
    let s = bench.sketch_held(sketch);
    let c = s.constraints.get(id).expect("the dimension");
    let ValueInput::Literal(number) = c.dimension().expect("a dimension").value.input().clone() else {
        panic!("a number")
    };
    Read { kind: c.kind.clone(), number }
}

#[test]
fn a_dimension_switched_measures_the_same_geometry_another_way_and_nothing_moves() {
    let mut bench = Bench::new("switch");
    let sketch = bench.sketch();
    let first = bench.draw(
        sketch,
        Shape::Circle(CircleBy::Centre { centre: Spot::At(Point2 { x: 0.0, y: 0.0 }), rim: Point2 { x: 5.0, y: 0.0 } }),
    );
    let second = bench.draw(
        sketch,
        Shape::Circle(CircleBy::Centre {
            centre: Spot::At(Point2 { x: 30.0, y: 0.0 }),
            rim: Point2 { x: 35.0, y: 0.0 },
        }),
    );
    let (c1, c2) = (points(&first)[0], points(&second)[0]);
    let size = dimension(&mut bench, sketch, ConstraintKind::Diameter { centre: c1, size: RoundSize::Diameter }, 10.0);
    let switch = |constraint, to| sketch_op(SketchOp::SwitchDimension(SwitchDimension { sketch, constraint, to }));
    bench.run(&switch(size, DimSwitch::Round(RoundSize::Radius)));
    let radius = ConstraintKind::Diameter { centre: c1, size: RoundSize::Radius };
    assert_eq!(read(&bench, sketch, size), Read { kind: radius, number: 5.0 });
    let _same = bench.refused(&switch(size, DimSwitch::Round(RoundSize::Radius)));
    bench.run(&switch(size, DimSwitch::Round(RoundSize::Diameter)));
    assert_eq!(read(&bench, sketch, size).number, 10.0);
    let near = |centre| EdgeEnd { centre, side: EdgeSide::Near };
    let gap = dimension(&mut bench, sketch, ConstraintKind::EdgeDistance { first: near(c1), second: near(c2) }, 20.0);
    // every pair of sides the gap may take: the value is what the geometry measures there
    let rows = [
        (EdgeSide::Far, EdgeSide::Far, 40.0),
        (EdgeSide::Centre, EdgeSide::Far, 35.0),
        (EdgeSide::Near, EdgeSide::Centre, 25.0),
        (EdgeSide::Near, EdgeSide::Near, 20.0),
    ];
    for (first_side, second_side, value) in rows {
        bench.run(&switch(gap, DimSwitch::Gap(GapSides { first: first_side, second: second_side })));
        let Read { kind, number: n } = read(&bench, sketch, gap);
        let ConstraintKind::EdgeDistance { first, second } = kind else { panic!("{kind:?}") };
        assert_eq!((first.side, second.side), (first_side, second_side));
        assert!((n - value).abs() < 1e-6, "{first_side:?} {second_side:?}: {n}");
        assert!(at(&bench, sketch, c2).distance(Point2 { x: 30.0, y: 0.0 }) <= 1e-6, "the circles stay");
    }
    let both_centres = GapSides { first: EdgeSide::Centre, second: EdgeSide::Centre };
    let _a_distance = bench.refused(&switch(gap, DimSwitch::Gap(both_centres)));
    let _not_round = bench.refused(&switch(gap, DimSwitch::Round(RoundSize::Radius)));
}

#[test]
fn a_stitch_makes_one_point_of_ends_within_its_reach_and_finds_nothing_the_second_time() {
    let mut bench = Bench::new("stitch");
    let sketch = bench.sketch();
    let _a = bench.draw(
        sketch,
        Shape::Line(LineBy { from: Spot::At(Point2 { x: 0.0, y: 0.0 }), to: Spot::At(Point2 { x: 10.0, y: 0.0 }) }),
    );
    let _b = bench.draw(
        sketch,
        Shape::Line(LineBy { from: Spot::At(Point2 { x: 10.05, y: 0.0 }), to: Spot::At(Point2 { x: 10.0, y: 10.0 }) }),
    );
    let count = |bench: &Bench| bench.sketch_held(sketch).points.len();
    let before = count(&bench);
    let stitch = |mm| sketch_op(SketchOp::Stitch(Stitch { sketch, within: Length::mm(mm) }));
    let _short = bench.refused(&stitch(0.01));
    bench.run(&stitch(0.1));
    assert_eq!(count(&bench), before - 1, "the two ends a hair apart are one point");
    let _nothing_left = bench.refused(&stitch(0.1));
    let _no_reach = bench.refused(&stitch(0.0));
}

#[test]
fn an_extension_runs_to_the_curve_chosen_past_the_next_one_it_meets() {
    let mut bench = Bench::new("extend");
    let sketch = bench.sketch();
    let line = curves(&bench.draw(
        sketch,
        Shape::Line(LineBy { from: Spot::At(Point2 { x: 0.0, y: 0.0 }), to: Spot::At(Point2 { x: 5.0, y: 0.0 }) }),
    ))[0];
    let near = curves(&bench.draw(
        sketch,
        Shape::Line(LineBy { from: Spot::At(Point2 { x: 10.0, y: -5.0 }), to: Spot::At(Point2 { x: 10.0, y: 5.0 }) }),
    ))[0];
    let far = curves(&bench.draw(
        sketch,
        Shape::Line(LineBy { from: Spot::At(Point2 { x: 20.0, y: -5.0 }), to: Spot::At(Point2 { x: 20.0, y: 5.0 }) }),
    ))[0];
    let end_x = |bench: &Bench| {
        let s = bench.sketch_held(sketch);
        let EntityKind::Line(l) = s.entities.get(line).expect("the line").kind else { panic!("a line") };
        s.points.get(l.end).map(|q| q.at.x).expect("its end")
    };
    let extend = |till| {
        sketch_op(SketchOp::Extend(ExtendCurve {
            sketch,
            entity: line,
            near: Point2 { x: 5.0, y: 0.0 },
            ends: ExtendEnds::Nearer,
            till,
        }))
    };
    // the whole class: a chosen one past the next, the next curve, and a chosen one the way on never meets (the line
    // itself under the pointer), which takes the end to the next curve, as the released Extend did
    bench.run(&extend(ExtendTill::Curve(far)));
    assert!((end_x(&bench) - 20.0).abs() < 1e-6, "{}", end_x(&bench));
    let _undone = bench.session.undo();
    bench.settle();
    bench.run(&extend(ExtendTill::Next));
    assert!((end_x(&bench) - 10.0).abs() < 1e-6, "{}", end_x(&bench));
    let _undone = bench.session.undo();
    bench.settle();
    bench.run(&extend(ExtendTill::Curve(line)));
    assert!((end_x(&bench) - 10.0).abs() < 1e-6, "the line under the pointer: {}", end_x(&bench));
    let _ = near;
}

/// AN EXTENSION OF BOTH ENDS AND OF THE START ALONE: the line (0, 0) - (5, 0) between upright lines at x = -10 and
/// x = 10 runs from -10 to 10 with both ends asked, and from -10 to 5 with the start asked; each end lands on the line
/// it meets, which stays where it was drawn.
#[test]
fn an_extension_of_both_ends_or_of_the_start_lands_each_end_on_the_line_it_meets() {
    let mut wrong = Vec::new();
    for (ends, near, want) in [
        (ExtendEnds::Both, Point2 { x: 2.0, y: 0.0 }, [-10.0, 10.0]),
        (ExtendEnds::Nearer, Point2 { x: 1.0, y: 0.0 }, [-10.0, 5.0]),
    ] {
        let mut bench = Bench::new("extend-both");
        let sketch = bench.sketch();
        let draw = |bench: &mut Bench, from: Point2, to: Point2| {
            curves(&bench.draw(sketch, Shape::Line(LineBy { from: Spot::At(from), to: Spot::At(to) })))[0]
        };
        let line = draw(&mut bench, Point2 { x: 0.0, y: 0.0 }, Point2 { x: 5.0, y: 0.0 });
        let left = draw(&mut bench, Point2 { x: -10.0, y: -5.0 }, Point2 { x: -10.0, y: 8.0 });
        let right = draw(&mut bench, Point2 { x: 10.0, y: -5.0 }, Point2 { x: 10.0, y: 8.0 });
        bench.run(&sketch_op(SketchOp::Extend(ExtendCurve {
            sketch,
            entity: line,
            near,
            ends,
            till: ExtendTill::Next,
        })));
        let s = bench.sketch_held(sketch);
        let xs = |id| {
            let EntityKind::Line(l) = s.entities.get(id).expect("a line").kind else { panic!("a line") };
            [l.start, l.end].map(|p| s.points.get(p).map(|q| q.at.x).expect("an end"))
        };
        let got = xs(line);
        if (got[0] - want[0]).abs() > 1e-6 || (got[1] - want[1]).abs() > 1e-6 {
            wrong.push(format!(
                "{ends:?}: the line runs {got:?}, wanted {want:?}; the uprights at {:?} {:?}",
                xs(left),
                xs(right)
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_text_changed_with_its_height_keeps_both_in_one_step() {
    let mut bench = Bench::new("text");
    let sketch = bench.sketch();
    let made = bench.draw(
        sketch,
        Shape::Text(TextBy {
            at: Point2 { x: 0.0, y: 0.0 },
            content: "A".to_owned(),
            height: ValueInput::Literal(5.0),
            turn: Angle::degrees(0.0),
            outlines: Vec::new(),
            font: None,
        }),
    );
    let text = made.iter().find_map(|id| if let AnyId::Text(t) = id { Some(*t) } else { None }).expect("a text");
    let set = |content: &str, height| {
        sketch_op(SketchOp::SetText(SetText {
            sketch,
            text,
            content: content.to_owned(),
            outlines: Vec::new(),
            font: None,
            height,
        }))
    };
    let height_of = |bench: &Bench| {
        let key = ValueKey::SketchItem(SketchItemValue { sketch, item: SketchItem::TextHeight(text) });
        bench.session.read().head().evaluation.number(&key).ok()
    };
    bench.run(&set("B", Some(ValueInput::Literal(12.0))));
    assert_eq!(height_of(&bench), Some(12.0));
    bench.run(&set("C", None));
    assert_eq!(height_of(&bench), Some(12.0), "no height keeps the one it has");
    let _out_of_range = bench.refused(&set("D", Some(ValueInput::Literal(-1.0))));
}

#[test]
fn a_solved_sketch_counts_no_unsolved_part() {
    let mut bench = Bench::new("unsolved");
    let sketch = bench.sketch();
    let _line = bench.draw(
        sketch,
        Shape::Line(LineBy { from: Spot::At(Point2 { x: 0.0, y: 0.0 }), to: Spot::At(Point2 { x: 5.0, y: 0.0 }) }),
    );
    let read = bench.session.read();
    let evaluation: &Evaluation = &read.head().evaluation;
    let held = read.doc().sketch(sketch).expect("the sketch");
    let FreedomAnswer::Counted(freedom) = sketch_freedom(held, evaluation, &read.trials()) else { panic!("uncounted") };
    assert_eq!(freedom.unsolved, 0);
}

/// The volume of the body `node` built; `None` when the node did not build.
fn built_volume(bench: &Bench, node: qymcad_doc::Id<qymcad_doc::Node>) -> Option<f64> {
    let read = bench.session.read();
    let derived = read.derived();
    let done = derived.node(node)?;
    if done.outcome != qymcad_rebuild::NodeOutcome::Built {
        return None;
    }
    derived.body(*done.outputs.first()?).map(|body| body.built.mesh().volume())
}

#[test]
fn a_sketch_moves_to_another_part_keeping_its_id_and_node_and_what_reads_it_still_builds() {
    let mut bench = Bench::new("move-sketch");
    let sketch = bench.sketch();
    bench.draw(
        sketch,
        Shape::Rect(RectBy::Corners {
            first: Spot::At(Point2 { x: 0.0, y: 0.0 }),
            opposite: Point2 { x: 20.0, y: 10.0 },
        }),
    );
    let contour = bench.sketch_held(sketch).contours.iter().next().map(|c| c.id).expect("the rectangle closes");
    let made = bench.run(&OpRequest::Feature(FeatureOp::Create(Box::new(NewFeature {
        spec: FeatureKind::Prism(PrismFeature {
            faces: Vec::new(),
            profiles: vec![contour],
            extent: Extent::Length { value: Value::literal(5.0) },
            combine: Combine::NewBody,
        }),
        part: bench.part(),
        place: NodePlace::AtBar,
    }))));
    let prism = qymcad_doc::first_node(&made).expect("a prism");
    let volume = built_volume(&bench, prism).expect("the prism builds before the move");
    assert!((volume - 1000.0).abs() < 1e-3, "20 x 10 x 5 = 1000 mm^3, built {volume}");
    let root = bench.doc(|doc| doc.root());
    let made = bench.run(&OpRequest::Assembly(AssemblyOp::NewPart(NewComponent {
        parent: root,
        placement: qymcad_math::Placement::IDENTITY,
    })));
    let other = made.iter().find_map(|id| if let AnyId::Component(c) = id { Some(*c) } else { None }).expect("a part");
    let node_of =
        |bench: &Bench| bench.doc(|doc| qymcad_doc::node_holding(doc, AnyId::Sketch(sketch)).map(|n| (n.id, n.part)));
    let (node, home) = node_of(&bench).expect("the sketch node");
    let move_to = |into| OpRequest::Sketch(SketchOp::MoveToComponent(MoveSketch { sketch, into }));
    let _same = bench.refused(&move_to(home));
    bench.run(&move_to(other));
    assert_eq!(node_of(&bench), Some((node, other)), "the sketch keeps its id and its node");
    let prism_part = bench.doc(|doc| doc.node(prism).map(|n| n.part));
    assert_eq!(prism_part, Some(home), "the prism stays in its part");
    let after = built_volume(&bench, prism).expect("the prism reading the moved sketch still builds");
    assert!((after - volume).abs() < 1e-6, "the same body: {after} against {volume}");
    bench.run(&move_to(home));
    assert_eq!(node_of(&bench), Some((node, home)), "it moves back");
    assert!(built_volume(&bench, prism).is_some(), "and the prism builds");
}
