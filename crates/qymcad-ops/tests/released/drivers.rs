//! A VALUE DRIVES ANOTHER BY ITS NAME OR BY A FORMULA, and the geometry follows: a dimension named `w` written into the
//! dimension of another sketch sets its line, follows when `w` is edited, mixes with a parameter (`w + k`) and is read
//! by a parameter (`w * 2`); a dimension written as a parameter follows it from 40 to 60; the sides of a polygon follow
//! the parameter they are written as and are read by their name; the height of a prism written through a named
//! dimension has its value and is read by another formula.

use qymcad_doc::{
    AnyId, ConstraintKind, DimensionValue, DistanceAxis, FeatureField, FeatureValue, Id, LinePoints, SketchItem,
    SketchItemValue, SketchRec, ValueInput, ValueKey, evaluate,
};
use qymcad_math::{Point2, Vec3};
use qymcad_ops::{GiveName, HeldSize, NewParam, OpRequest, PolygonBy, PolygonFit, Shape, Specs, Spot, ValueOp};
use qymcad_session::OpOutcome;
use qymcad_value::Ident;

use crate::bench::Bench;
use crate::kit::{Leg, ends, formula, kinds, lines};
use crate::ties::dimension;

/// How near a solved length must come to its value, mm.
const NEAR: f64 = 1e-6;

/// A line of a sketch of its own and the dimension of its length.
#[derive(Clone, Copy)]
struct Measured {
    sketch: Id<SketchRec>,
    line: LinePoints,
    key: DimensionValue,
}

/// A line of `length` along X in a sketch of its own, its length dimensioned.
fn measured(bench: &mut Bench, length: f64) -> Measured {
    let sketch = bench.sketch();
    let drawn = lines(bench, sketch, &[Leg { from: Point2::ORIGIN, to: Point2 { x: length, y: 0.0 } }]);
    let line = ends(&bench.sketch_held(sketch), drawn[0]);
    let across = ConstraintKind::Distance { first: line.start, second: line.end, axis: DistanceAxis::Aligned };
    let made = bench.run(&dimension(sketch, across, length, HeldSize::Refused));
    let constraint =
        made.iter().find_map(|id| if let AnyId::Constraint(c) = id { Some(*c) } else { None }).expect("the dimension");
    Measured { sketch, line, key: DimensionValue { sketch, constraint } }
}

/// How long the line of `measured` stands now.
fn length(bench: &Bench, measured: Measured) -> f64 {
    let held = bench.sketch_held(measured.sketch);
    let at = |p| held.point_at(p).expect("an end of the line");
    at(measured.line.start).distance(at(measured.line.end))
}

/// `key` given the name `name`.
fn named(bench: &mut Bench, key: ValueKey, name: &str) {
    let give = GiveName { key, name: Ident::new(name).expect("a name") };
    assert!(matches!(bench.outcome(&OpRequest::Value(ValueOp::NameValue(give))), OpOutcome::Done { .. }), "{name}");
}

/// A parameter of a formula: its name and the text of the formula.
struct Param {
    name: &'static str,
    text: &'static str,
}

/// The parameter `param` added.
fn param_of(bench: &mut Bench, param: &Param) {
    let new = NewParam { name: Ident::new(param.name).expect("a name"), value: formula(param.text) };
    assert!(
        matches!(bench.outcome(&OpRequest::Value(ValueOp::AddParam(new))), OpOutcome::Done { .. }),
        "{}",
        param.name
    );
    bench.settle();
}

/// The number the name `name` reads now.
fn reads(bench: &Bench, name: &str) -> Option<f64> {
    let name = Ident::new(name).expect("a name");
    evaluate(bench.session.read().doc().doc(), &Specs).number_of_name(&name).ok()
}

/// What a probe saw against what it wanted.
struct Seen {
    what: &'static str,
    got: Option<f64>,
    want: f64,
}

/// The faults among `seen`.
fn faults(seen: &[Seen]) -> Vec<String> {
    seen.iter()
        .filter(|s| !s.got.is_some_and(|got| (got - s.want).abs() < NEAR))
        .map(|s| format!("{}: {:?}, not {}", s.what, s.got, s.want))
        .collect()
}

#[test]
fn a_named_dimension_drives_another_mixes_with_a_parameter_and_is_read_by_one() {
    let mut bench = Bench::new("ported-drivers-named");
    let driver = measured(&mut bench, 50.0);
    named(&mut bench, ValueKey::Dimension(driver.key), "w");
    let follower = measured(&mut bench, 30.0);
    let mut seen = Vec::new();
    let _set = bench.set(ValueKey::Dimension(follower.key), formula("w"));
    bench.settle();
    seen.push(Seen { what: "the line of w", got: Some(length(&bench, follower)), want: 50.0 });
    let _set = bench.set(ValueKey::Dimension(driver.key), ValueInput::Literal(60.0));
    bench.settle();
    seen.push(Seen { what: "the line of w once w is 60", got: Some(length(&bench, follower)), want: 60.0 });
    bench.param("k", 3.0);
    let _set = bench.set(ValueKey::Dimension(follower.key), formula("w+k"));
    bench.settle();
    seen.push(Seen { what: "the line of w + k", got: Some(length(&bench, follower)), want: 63.0 });
    param_of(&mut bench, &Param { name: "q", text: "w*2" });
    seen.push(Seen { what: "q = w * 2", got: reads(&bench, "q"), want: 120.0 });
    let found = faults(&seen);
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn a_dimension_written_as_a_parameter_follows_it() {
    let mut bench = Bench::new("ported-drivers-parameter");
    bench.param("len", 40.0);
    let line = measured(&mut bench, 25.0);
    let _set = bench.set(ValueKey::Dimension(line.key), formula("len"));
    bench.settle();
    let mut seen = vec![Seen { what: "the line of len 40", got: Some(length(&bench, line)), want: 40.0 }];
    bench.set_param("len", 60.0);
    seen.push(Seen { what: "the line of len 60", got: Some(length(&bench, line)), want: 60.0 });
    let found = faults(&seen);
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn the_sides_of_a_polygon_follow_a_formula_and_are_read_by_a_name() {
    let mut bench = Bench::new("ported-drivers-polygon");
    let sketch = bench.sketch();
    let hexagon = Shape::Polygon(PolygonBy {
        first: Spot::At(Point2::ORIGIN),
        second: Point2 { x: 10.0, y: 0.0 },
        sides: ValueInput::Literal(6.0),
        fit: PolygonFit::Inscribed,
    });
    let _drawn = bench.draw(sketch, hexagon);
    let figure = bench.sketch_held(sketch).figures.ids().next().expect("the polygon");
    let sides = ValueKey::SketchItem(SketchItemValue { sketch, item: SketchItem::PolygonSides(figure) });
    named(&mut bench, sides.clone(), "n");
    let edges = |bench: &Bench| Some(f64::from(u32::try_from(kinds(&bench.sketch_held(sketch)).lines).unwrap_or(0)));
    let mut seen = vec![Seen { what: "the name of the sides of a hexagon", got: reads(&bench, "n"), want: 6.0 }];
    bench.param("k", 8.0);
    let _set = bench.set(sides, formula("k"));
    bench.settle();
    seen.push(Seen { what: "the sides of k = 8", got: edges(&bench), want: 8.0 });
    bench.set_param("k", 5.0);
    seen.push(Seen { what: "the sides of k = 5", got: edges(&bench), want: 5.0 });
    seen.push(Seen { what: "the name of the sides of k = 5", got: reads(&bench, "n"), want: 5.0 });
    let found = faults(&seen);
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn a_number_of_a_feature_written_through_a_dimension_has_a_value_and_is_read_by_another() {
    let mut bench = Bench::new("ported-drivers-feature");
    let side = measured(&mut bench, 40.0);
    named(&mut bench, ValueKey::Dimension(side.key), "a_len");
    let block = bench.block(Vec3 { x: 20.0, y: 20.0, z: 5.0 });
    let height = ValueKey::Feature(FeatureValue { node: block, field: FeatureField::Distance });
    let _set = bench.set(height.clone(), formula("a_len/4"));
    named(&mut bench, height, "depth");
    param_of(&mut bench, &Param { name: "twice", text: "depth*2" });
    let mut seen = vec![Seen { what: "depth = a_len / 4", got: reads(&bench, "depth"), want: 10.0 }];
    seen.push(Seen { what: "depth * 2", got: reads(&bench, "twice"), want: 20.0 });
    seen.push(Seen { what: "the height of the block", got: Some(bench.size_of(block).z), want: 10.0 });
    let found = faults(&seen);
    assert!(found.is_empty(), "{found:#?}");
}
