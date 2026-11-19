//! A CURVE OF SCHEMA 2 STANDING ON THE FRAME IS TAKEN OFF IT: the released drawing welded an end drawn at zero into the
//! origin of the sketch, and a file kept it so - the line's near end was the origin itself. Brought up, the line stands
//! on a point of its own at zero, tied to the origin by a coincidence; its far end and the origin stand where they
//! stood.
//!
//! A node of schema 2 that stood in no component is brought up into the root.
//!
//! Reported behaviour: a circle drawn at the origin could not be moved away from it - its centre was the origin.

use qymcad_compat::upgrade;
use qymcad_doc::{ConstraintKind, EntityKind, SketchRec};
use qymcad_math::Point2;

use crate::table::id;

/// A document of schema 2 whose sketch holds a line from its origin (point 10) to (30, 0), and a circle about it.
const ON_THE_ORIGIN: &str = r#"(
    components: [(id: 1, name: "name-assembly", kind: Assembly, parent: None)],
    root: 1,
    sketches: [
        (
            id: 30,
            name: "Sketch",
            points: [(id: 10, x: 0.0, y: 0.0), (id: 11, x: 30.0, y: 0.0)],
            entities: [(id: 40, kind: Line(a: 10, b: 11)), (id: 41, kind: Circle(center: 10, r: 5.0))],
            origin: 10,
        ),
    ],
)"#;

#[test]
fn a_curve_standing_on_the_origin_of_a_sketch_is_given_a_point_of_its_own_tied_there() {
    let upgraded = upgrade(ON_THE_ORIGIN.as_bytes(), 2).expect("the file is brought up");
    let sketch: &SketchRec = upgraded.file.sketches.get(&id(30)).expect("the sketch");
    let origin = sketch.frame.origin;
    let place = |p| sketch.point_at(p);
    let mut faults = Vec::new();
    if origin != id(10) {
        faults.push(format!("the origin is {origin:?}, not the file's point 10"));
    }
    let on_frame: Vec<_> =
        sketch.entities.iter().flat_map(|e| e.kind.points()).filter(|p| sketch.frame.holds(*p)).collect();
    if !on_frame.is_empty() {
        faults.push(format!("curves still stand on points of the frame {on_frame:?}"));
    }
    let Some(EntityKind::Line(line)) = sketch.entities.get(id(40)).map(|e| e.kind.clone()) else { panic!("the line") };
    if place(line.start) != Some(Point2 { x: 0.0, y: 0.0 }) || place(line.end) != Some(Point2 { x: 30.0, y: 0.0 }) {
        faults.push(format!("the line moved: {:?} - {:?}", place(line.start), place(line.end)));
    }
    if place(origin) != Some(Point2 { x: 0.0, y: 0.0 }) {
        faults.push(format!("the origin moved to {:?}", place(origin)));
    }
    let Some(EntityKind::Circle { centre, .. }) = sketch.entities.get(id(41)).map(|e| e.kind.clone()) else {
        panic!("the circle")
    };
    if centre != line.start {
        faults.push("the line and the circle that stood on one point stand on two".to_owned());
    }
    let tied = sketch.constraints.iter().any(|c| {
        c.kind == ConstraintKind::Coincident { first: line.start, second: origin }
            || c.kind == ConstraintKind::Coincident { first: origin, second: line.start }
    });
    if !tied {
        faults.push("the point of their own is not tied to the origin".to_owned());
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A document of schema 2 whose sketch node stands in no component.
const FLOATING: &str = r#"(
    components: [(id: 1, name: "name-assembly", kind: Assembly, parent: None)],
    root: 1,
    sketches: [(id: 30, name: "Old sketch", points: [(id: 10, x: 0.0, y: 0.0)], origin: 10)],
    timeline: [(id: 50, name: "Old sketch", kind: Sketch(sketch: 30), parent: None)],
)"#;

#[test]
fn a_node_of_schema_two_in_no_component_is_brought_up_into_the_root() {
    let upgraded = upgrade(FLOATING.as_bytes(), 2).expect("the file is brought up");
    let file = &upgraded.file;
    // schema 3 gives the node of a sketch an id of its own, the sketch keeping the old: the node is the one holding it
    let node = file
        .timeline
        .nodes
        .values()
        .find(|node| node.kind == qymcad_doc::FeatureKind::Sketch(id(30)))
        .expect("the node of the sketch");
    assert_eq!(node.part, id(1), "the node standing in no component is not the root's");
    assert_eq!(
        file.components.items.values().filter(|c| c.parent.is_none()).count(),
        1,
        "more than the root stands in no component"
    );
}

/// A document of schema 2 whose parameters are named as no formula of schema 3 can read, and formulas reading them.
const NAMED_AGAINST_THE_RULES: &str = r#"(
    components: [(id: 1, name: "name-assembly", kind: Assembly, parent: None)],
    root: 1,
    parameters: [
        (name: "pi", expr: "3", value: 3.0),
        (name: "bad name", expr: "2", value: 2.0),
        (name: "q", expr: "pi * 2", value: 6.0),
        (name: "r", expr: "bad name + 1", value: 3.0),
    ],
)"#;

#[test]
fn a_parameter_named_against_the_rules_is_renamed_in_the_formulas_reading_it() {
    // A PARAMETER NAMED AGAINST THE RULES IS RENAMED IN THE FORMULAS READING IT: `pi` - the name of a constant -
    // becomes `pi_v` and `bad name` becomes `bad_name`, and the formulas `pi * 2` and `bad name + 1` read the renamed
    // parameters, `pi_v * 2` and `bad_name + 1`, not the constant pi. Red before: `pi * 2` read the
    // constant, 6.28 where the document held 6.
    let upgraded = upgrade(NAMED_AGAINST_THE_RULES.as_bytes(), 2).expect("the file is brought up");
    let text = |name: &str| {
        let param = upgraded.file.params.values().find(|p| p.name.as_str() == name)?;
        crate::table::formula(&param.value).map(str::to_owned)
    };
    assert_eq!(text("q").as_deref(), Some("pi_v * 2"), "the formula of q");
    assert_eq!(text("r").as_deref(), Some("bad_name + 1"), "the formula of r");
}
