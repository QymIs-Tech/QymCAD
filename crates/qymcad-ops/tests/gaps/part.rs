//! The doors that read a body or a corner set: a body edge taken in as construction under a point drawn on it, the
//! largest size a corner set takes, a change of a split that would change its pieces, a hole at the points of a
//! sketch that has none, a projection that laid nothing when made laying its edges later as it was made.

use qymcad_doc::{
    BasePlane, BodyRef, Combine, ConstraintKind, EntityKind, EntityUse, FeatureKind, FeaturePlane, HoleFeature,
    HolePlace, HoleShape, Picked, ProjectionFollow, Pull, SplineEnds, SplitBodyFeature, Target, TopoRef, Turning,
    Value, ValueInput,
};
use qymcad_kernel_port::PieceCount;
use qymcad_math::{Point2, Vec3};
use qymcad_ops::{
    ArcBy, Batch, BatchStep, ChangeFeature, CornerCut, CornerSet, CornerTool, DrawShape, EdgeRef, FeatureOp, LineBy,
    OpDoor, OpRequest, ProjSource, ProjectInto, RectBy, ReplaceSeat, Shape, SketchOp, SketchSeat, SplineBy, Spot,
    StepDoes, Ties, corner_limit,
};
use qymcad_phrase::{MessageKey, key};

use crate::bench::{Bench, Block, curves};

/// Every tool's leading size, its largest value on the corners of a rectangle 40 x 30: what a rounding of radius 15
/// (half the short side) or a bevel of legs 15 takes, in the way the tool gives its size.
struct Row {
    tool: CornerTool,
    most: f64,
}

#[test]
fn the_limit_of_a_corner_set_is_where_the_check_starts_to_refuse_for_every_way_of_giving_the_size() {
    let mut bench = Bench::new("corner-limit");
    let sketch = bench.sketch();
    bench.draw(
        sketch,
        Shape::Rect(RectBy::Corners {
            first: Spot::At(Point2 { x: 0.0, y: 0.0 }),
            opposite: Point2 { x: 40.0, y: 30.0 },
        }),
    );
    let one = || ValueInput::Literal(1.0);
    let half = std::f64::consts::FRAC_PI_2;
    let rows = [
        Row { tool: CornerTool::Fillet { radius: one() }, most: 15.0 },
        Row { tool: CornerTool::FilletChord { chord: one() }, most: 15.0 * 2f64.sqrt() },
        Row { tool: CornerTool::FilletArc { length: one() }, most: 15.0 * half },
        Row { tool: CornerTool::ChamferEqual { cut: one() }, most: 15.0 * 2f64.sqrt() },
        Row { tool: CornerTool::Chamfer { first: one(), second: ValueInput::Literal(15.0) }, most: 15.0 },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let cut = CornerCut { sketch, corners: CornerSet::All, tool: row.tool.clone() };
        let found = bench.doc(|doc| corner_limit(doc, &cut)).map(|limit| limit.most);
        let Some(most) = found else {
            faults.push(format!("{:?}: no limit", row.tool));
            continue;
        };
        if (most - row.most).abs() > 1e-3 * row.most {
            faults.push(format!("{:?}: {most}, not {}", row.tool, row.most));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A split of `source` by the XY plane shifted `offset` up, asked to leave `pieces`.
fn split(source: BodyRef, offset: f64, pieces: u32) -> FeatureKind {
    FeatureKind::SplitBody(SplitBodyFeature {
        source,
        plane: FeaturePlane::World(BasePlane::Xy),
        offset: Value::literal(offset),
        pieces: PieceCount::of(pieces),
        dropped: Vec::new(),
    })
}

#[test]
fn a_split_changed_to_leave_another_number_of_pieces_is_refused_and_one_that_keeps_them_runs() {
    let mut bench = Bench::new("split-count");
    // a U: a base 30 x 10 x 10 and two arms 20 high; a plane at 5 cuts the base and the arms (two pieces), at 15 only
    // the arms (three pieces)
    bench.box_primitive(Block { size: Vec3 { x: 30.0, y: 10.0, z: 10.0 }, at: Vec3::ZERO, combine: Combine::NewBody });
    bench.box_primitive(Block {
        size: Vec3 { x: 5.0, y: 10.0, z: 20.0 },
        at: Vec3 { x: -12.5, y: 0.0, z: 0.0 },
        combine: Combine::Add(Target::PartBody),
    });
    let last = bench.box_primitive(Block {
        size: Vec3 { x: 5.0, y: 10.0, z: 20.0 },
        at: Vec3 { x: 12.5, y: 0.0, z: 0.0 },
        combine: Combine::Add(Target::PartBody),
    });
    let made = bench.run(&bench.create(split(Bench::body_ref(last), 5.0, 2)));
    let node = qymcad_doc::first_node(&made).expect("the split");
    let change = |offset| {
        OpRequest::Feature(FeatureOp::Change(Box::new(ChangeFeature {
            node,
            spec: split(Bench::body_ref(last), offset, 2),
        })))
    };
    // the count is the body's to say: the check asks the kernel's trial, which answers after the pause a person's
    // typing takes
    bench.tried(&change(15.0));
    let refused = bench.refused(&change(15.0));
    let qymcad_doc::RefusalCode::Said(said) = &refused.cause else { panic!("{refused:?}") };
    assert_eq!(said.phrase.key, MessageKey::Builtin(key!("cmd-split-count-changed")));
    bench.tried(&change(4.0));
    bench.run(&change(4.0));
}

#[test]
fn a_hole_at_the_points_of_a_sketch_with_no_lone_point_is_refused_and_a_lone_point_lets_it_run() {
    let mut bench = Bench::new("hole-points");
    let block = bench.box_primitive(Block {
        size: Vec3 { x: 20.0, y: 20.0, z: 10.0 },
        at: Vec3::ZERO,
        combine: Combine::NewBody,
    });
    let sketch = bench.sketch();
    bench.draw(
        sketch,
        Shape::Line(LineBy { from: Spot::At(Point2 { x: -5.0, y: 0.0 }), to: Spot::At(Point2 { x: 5.0, y: 0.0 }) }),
    );
    let hole = bench.create(FeatureKind::Hole(HoleFeature {
        source: Bench::body_ref(block),
        place: HolePlace::SketchPoints { sketch, pull: Pull::AgainstNormal },
        diameter: Value::literal(3.0),
        depth: Value::literal(5.0),
        shape: HoleShape::Simple,
    }));
    let refused = bench.refused(&hole);
    let qymcad_doc::RefusalCode::Said(said) = &refused.cause else { panic!("{refused:?}") };
    assert_eq!(said.phrase.key, MessageKey::Builtin(key!("rebuild-no-lone-points")));
    bench.draw(sketch, Shape::Point(Spot::At(Point2 { x: 3.0, y: 3.0 })));
    assert_eq!(bench.session.check(&hole), None);
}

#[test]
fn a_body_edge_taken_in_as_construction_holds_a_line_drawn_from_it_in_one_step() {
    let mut bench = Bench::new("edge-under-point");
    let block = bench.box_primitive(Block {
        size: Vec3 { x: 20.0, y: 20.0, z: 10.0 },
        at: Vec3::ZERO,
        combine: Combine::NewBody,
    });
    let sketch = bench.sketch();
    // the bottom edge of the front face: along y = -10 at z = 0
    let name = bench
        .session
        .read()
        .derived()
        .bodies()
        .values()
        .flat_map(|body| body.built.edges().iter())
        .find(|e| [e.start, e.end].iter().all(|q| q.z.abs() < 1e-6 && (q.y + 10.0).abs() < 1e-6))
        .map(|e| e.name)
        .expect("the front bottom edge");
    let edge = EdgeRef { body: Bench::body_ref(block), edges: TopoRef::picks(vec![Picked { name, seen: None }]) };
    let project = OpRequest::Sketch(SketchOp::Project(ProjectInto {
        sketch,
        source: ProjSource::Edges(vec![edge]),
        follow: ProjectionFollow::Associative,
        usage: EntityUse::Construction,
    }));
    let draw = OpRequest::Sketch(SketchOp::Draw(DrawShape {
        sketch,
        shape: Shape::Line(LineBy {
            from: Spot::At(Point2 { x: 4.0, y: -10.0 }),
            to: Spot::At(Point2 { x: 4.0, y: -25.0 }),
        }),
        usage: EntityUse::Geometry,
        ties: Ties::Auto,
    }));
    let step = |request| BatchStep { at: None, does: StepDoes::Request(request) };
    let made = bench.run(&OpRequest::Batch(Batch { steps: vec![step(project), step(draw)] }));
    let laid = curves(&made);
    let s = bench.sketch_held(sketch);
    let projected = s.projections.iter().next().expect("a projection").curves[0].entity;
    let usage = s.entities.get(projected).map(|e| e.usage);
    assert_eq!(usage, Some(EntityUse::Construction));
    let drawn = laid.into_iter().find(|e| *e != projected).expect("the line drawn");
    let (Some(EntityKind::Line(on)), Some(EntityKind::Line(line))) =
        (s.entities.get(projected).map(|e| e.kind.clone()), s.entities.get(drawn).map(|e| e.kind.clone()))
    else {
        panic!("two lines")
    };
    let held = s.constraints.iter().any(|c| c.kind == ConstraintKind::PointOnLine { point: line.start, line: on });
    assert!(held, "the end drawn on the edge is held on its curve: {:?}", s.constraints);
}

#[test]
fn a_projection_empty_when_made_lays_its_edges_later_as_what_it_was_made() {
    for usage in [EntityUse::Construction, EntityUse::Geometry] {
        let mut bench = Bench::new("projection-laid-later");
        let block = bench.box_primitive(Block {
            size: Vec3 { x: 20.0, y: 20.0, z: 10.0 },
            at: Vec3::ZERO,
            combine: Combine::NewBody,
        });
        let sketch = bench.sketch();
        // an upright edge: seen end on from the XY plane it lands as no curve, from the XZ plane as a line
        let name = bench
            .session
            .read()
            .derived()
            .bodies()
            .values()
            .flat_map(|body| body.built.edges().iter())
            .find(|e| (e.start.z - e.end.z).abs() > 1.0 && (e.start.x - e.end.x).abs() < 1e-6)
            .map(|e| e.name)
            .expect("an upright edge");
        let edge = EdgeRef { body: Bench::body_ref(block), edges: TopoRef::picks(vec![Picked { name, seen: None }]) };
        bench.run(&OpRequest::Sketch(SketchOp::Project(ProjectInto {
            sketch,
            source: ProjSource::Edges(vec![edge]),
            follow: ProjectionFollow::Associative,
            usage,
        })));
        let held = |bench: &Bench| bench.sketch_held(sketch);
        let empty = held(&bench);
        let made = empty.projections.iter().next().expect("a projection");
        assert!(made.curves.is_empty(), "{usage:?}: an edge seen end on lays nothing: {made:?}");
        bench.run(&OpRequest::Sketch(SketchOp::ReplaceSeat(ReplaceSeat {
            sketch,
            seat: SketchSeat::World(BasePlane::Xz),
        })));
        // the session lays the edges a rebuild finds for a projection holding none, as a step of its own
        let laid = held(&bench);
        let curve = laid.projections.iter().next().and_then(|p| p.curves.first()).expect("the edge laid").entity;
        assert_eq!(laid.entities.get(curve).map(|e| e.usage), Some(usage), "the edge laid later");
    }
}

/// The size a cut of a corner leads with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Leading {
    /// The radius of a rounding.
    Radius,
    /// The cut of an equal bevel.
    EqualCut,
    /// The first leg of a bevel, its second leg 1.
    FirstLeg,
}

impl Leading {
    fn tool(self, size: f64) -> CornerTool {
        let lit = ValueInput::Literal;
        match self {
            Leading::Radius => CornerTool::Fillet { radius: lit(size) },
            Leading::EqualCut => CornerTool::ChamferEqual { cut: lit(size) },
            Leading::FirstLeg => CornerTool::Chamfer { first: lit(size), second: lit(1.0) },
        }
    }
}

/// A curve meeting the end of a line at a corner: what a corner of round curves is limited by, and the bound its
/// geometry sets on that limit.
struct RoundCorner {
    name: &'static str,
    curve: fn(Spot) -> Shape,
    held: fn(f64) -> bool,
}

/// THE LIMIT OF A CORNER OF A LINE AND A ROUND CURVE is where Apply starts to refuse, as for two lines: a rounding, an
/// equal bevel and a bevel of two legs a hundredth under it are laid, a hundredth over it refused - a line ending on an
/// arc square to it, and on a spline.
#[test]
fn the_limit_of_a_corner_of_a_line_and_an_arc_or_a_spline_is_where_apply_starts_to_refuse() {
    let corner_at = Point2 { x: 30.0, y: 0.0 };
    let rows = [
        RoundCorner {
            name: "an arc",
            curve: |start| {
                Shape::Arc(ArcBy::Centre {
                    centre: Spot::At(Point2 { x: 50.0, y: 0.0 }),
                    start,
                    end: Point2 { x: 50.0, y: 20.0 },
                    turning: Turning::Clockwise,
                })
            },
            // the rounding lies outside the circle of 20 about (50, 0) and on the line y = 0: its centre stands at
            // x = 50 - sqrt(400 + 40 r), which leaves the line of 30 at r = 52.5
            held: |most| most > 50.0 && most <= 52.5 + 1e-6,
        },
        RoundCorner {
            name: "a spline",
            curve: |start| {
                Shape::Spline(SplineBy {
                    nodes: vec![start, Spot::At(Point2 { x: 38.0, y: 14.0 }), Spot::At(Point2 { x: 52.0, y: 20.0 })],
                    ends: SplineEnds::Open,
                })
            },
            // a spline has no closed form of its limit; a rounding of it is still some size
            held: |most| most.is_finite() && most > 0.0,
        },
    ];
    let mut faults = Vec::new();
    for row in rows {
        for way in [Leading::Radius, Leading::EqualCut, Leading::FirstLeg] {
            let mut bench = Bench::new(&format!("corner-limit-{}-{way:?}", row.name.replace(' ', "-")));
            let sketch = bench.sketch();
            let line = curves(
                &bench.draw(sketch, Shape::Line(LineBy { from: Spot::At(Point2::ORIGIN), to: Spot::At(corner_at) })),
            )[0];
            let ends = crate::bench::ends(&bench.sketch_held(sketch), line);
            bench.draw(sketch, (row.curve)(Spot::On(ends.end)));
            let cut = |size: f64| CornerCut { sketch, corners: CornerSet::All, tool: way.tool(size) };
            let Some(most) = bench.doc(|doc| corner_limit(doc, &cut(1.0))).map(|limit| limit.most) else {
                faults.push(format!("{}, {way:?}: no limit", row.name));
                continue;
            };
            if way == Leading::Radius && !(row.held)(most) {
                faults.push(format!("{}: the limit {most} is not the one its geometry sets", row.name));
            }
            let request = |size: f64| OpRequest::Sketch(SketchOp::Corner(cut(size)));
            if matches!(bench.outcome(&request(1.01 * most)), qymcad_session::OpOutcome::Done { .. }) {
                faults.push(format!("{}, {way:?}: a hundredth over the limit {most} was laid", row.name));
            }
            if !matches!(bench.outcome(&request(0.999 * most)), qymcad_session::OpOutcome::Done { .. }) {
                faults.push(format!("{}, {way:?}: a hundredth under the limit {most} was refused", row.name));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE LIMIT OF A CORNER OF TWO LINES IS THE ONE OF THEIR ANGLE AND THE SHORTER LINE: a line of 20 and an upright of 12
/// at a right angle take a rounding up to 12 tan 45 deg and an equal bevel up to 12 x 2 sin 45 deg.
#[test]
fn the_limit_of_a_square_corner_of_two_lines_is_set_by_the_shorter() {
    let mut bench = Bench::new("corner-limit-square");
    let sketch = bench.sketch();
    let corner = curves(&bench.draw(
        sketch,
        Shape::Line(LineBy { from: Spot::At(Point2 { x: 20.0, y: 0.0 }), to: Spot::At(Point2::ORIGIN) }),
    ))[0];
    let ends = crate::bench::ends(&bench.sketch_held(sketch), corner);
    bench.draw(sketch, Shape::Line(LineBy { from: Spot::On(ends.end), to: Spot::At(Point2 { x: 0.0, y: 12.0 }) }));
    let limit = |way: Leading| {
        let cut = CornerCut { sketch, corners: CornerSet::All, tool: way.tool(1.0) };
        bench.doc(|doc| corner_limit(doc, &cut)).map(|l| l.most)
    };
    let rounding = limit(Leading::Radius);
    let bevel = limit(Leading::EqualCut);
    assert!(rounding.is_some_and(|m| (m - 12.0).abs() < 1e-6), "a rounding up to {rounding:?}, not 12");
    assert!(
        bevel.is_some_and(|m| (m - 12.0 * 2f64.sqrt()).abs() < 1e-6),
        "an equal bevel up to {bevel:?}, not 16.970563"
    );
}

/// How a projection of a case is laid.
#[derive(Clone, Copy, Debug)]
struct Laying {
    follow: ProjectionFollow,
    usage: EntityUse,
}

/// A PROJECTION LINKED FOLLOWS ITS EDGE, A PLAIN ONE STAYS WHERE IT WAS LAID: the front bottom edge of a block 20 wide
/// projected into a sketch on XY, as construction that follows its body and as plain geometry laid once; the block
/// made 30 wide - the linked line is as long as the edge now (30), the plain one as it was laid (20); each keeps the
/// use it was laid as.
#[test]
fn a_linked_projection_follows_its_edge_and_a_plain_one_stays_where_it_was_laid() {
    let layings = [
        Laying { follow: ProjectionFollow::Associative, usage: EntityUse::Construction },
        Laying { follow: ProjectionFollow::Fixed, usage: EntityUse::Geometry },
    ];
    let mut faults = Vec::new();
    for laying in layings {
        let mut bench = Bench::new("projection-linked-or-plain");
        let block = bench.box_primitive(Block {
            size: Vec3 { x: 20.0, y: 20.0, z: 10.0 },
            at: Vec3::ZERO,
            combine: Combine::NewBody,
        });
        let sketch = bench.sketch();
        let name = bench
            .session
            .read()
            .derived()
            .bodies()
            .values()
            .flat_map(|body| body.built.edges().iter())
            .find(|e| [e.start, e.end].iter().all(|q| q.z.abs() < 1e-6 && (q.y + 10.0).abs() < 1e-6))
            .map(|e| e.name)
            .expect("the front bottom edge");
        let edge = EdgeRef { body: Bench::body_ref(block), edges: TopoRef::picks(vec![Picked { name, seen: None }]) };
        bench.run(&OpRequest::Sketch(SketchOp::Project(ProjectInto {
            sketch,
            source: ProjSource::Edges(vec![edge]),
            follow: laying.follow,
            usage: laying.usage,
        })));
        let wider = qymcad_doc::ValueKey::Feature(qymcad_doc::FeatureValue {
            node: block,
            field: qymcad_doc::FeatureField::Width,
        });
        let _made = bench.run(&OpRequest::Value(qymcad_ops::ValueOp::SetValue(qymcad_ops::SetValue {
            key: wider,
            input: ValueInput::Literal(30.0),
        })));
        bench.settle();
        let s = bench.sketch_held(sketch);
        let line = s.projections.iter().next().and_then(|p| p.curves.first()).map(|c| c.entity);
        let entity = line.and_then(|id| s.entities.get(id));
        // a linked curve stands where the rebuild lays it from its edge; a plain one where the document holds it
        let rebuilt = line.and_then(|id| {
            bench
                .session
                .read()
                .derived()
                .sketch(sketch)
                .and_then(|d| d.projected.get(&id).map(qymcad_curve2::Curve::length))
        });
        let held = match entity.map(|e| &e.kind) {
            Some(EntityKind::Line(on)) => s.point_at(on.start).and_then(|a| s.point_at(on.end).map(|b| a.distance(b))),
            Some(_) | None => None,
        };
        let length = rebuilt.or(held);
        let due = match laying.follow {
            ProjectionFollow::Associative => 30.0,
            ProjectionFollow::Fixed => 20.0,
        };
        let usage = entity.map(|e| e.usage);
        if length.is_none_or(|l| (l - due).abs() > 1e-6) || usage != Some(laying.usage) {
            faults.push(format!("{laying:?}: the line is {length:?} long as {usage:?}, due {due}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
