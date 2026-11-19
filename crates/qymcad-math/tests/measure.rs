//! The measurement case table: every pair of item kinds in every configuration, checked against geometry whose answer
//! is known by hand, both ways round; the size of single items; and the refusals of degenerate input.

use qymcad_math::measure::{self, Circle3, CurveLength, Cylinder, Item, ItemPair, Measured, Segment3, Size};
use qymcad_math::{Angle, AxisLine, Length, Plane, Point3, Unit3, Vec3, tol};

/// One row of the pair table: two items and what a person reads off them.
struct Row {
    name: &'static str,
    first: Item,
    second: Item,
    want: Want,
}

/// What a pair should measure: the distance in mm and the angle, each or neither.
#[derive(Clone, Copy)]
struct Want {
    distance: Option<f64>,
    angle: Option<Angle>,
}

/// One item measured alone and the size it should report.
struct Single {
    item: Item,
    size: Option<Size>,
}

const ORIGIN: Point3 = Point3::ORIGIN;

/// A distance and no angle.
fn gap(mm: f64) -> Want {
    Want { distance: Some(mm), angle: None }
}

/// An angle and no distance.
fn turned(degrees: f64) -> Want {
    Want { distance: None, angle: Some(Angle::degrees(degrees)) }
}

impl Want {
    /// The same distance, and an angle.
    fn turned(self, degrees: f64) -> Want {
        Want { angle: Some(Angle::degrees(degrees)), ..self }
    }
}

fn edge(start: Point3, direction: Unit3) -> Option<Item> {
    Segment3::new(start, direction.get() * 10.0).map(Item::Line)
}

fn rim(centre: Point3, axis: Unit3, radius: f64) -> Option<Item> {
    Circle3::new(centre, axis, Length::mm(radius)).map(Item::Circle)
}

fn wall(origin: Point3, direction: Unit3, radius: f64) -> Option<Item> {
    Cylinder::new(AxisLine { origin, direction }, Length::mm(radius)).map(Item::Cylinder)
}

fn face(origin: Point3, normal: Unit3) -> Item {
    Item::Plane(Plane { origin, normal })
}

/// The table, one row per line pair, laid out by hand so it reads as a table.
#[rustfmt::skip]
#[expect(clippy::too_many_lines, reason = "one table of every kind pair and configuration reads as one piece")]
fn rows() -> Option<Vec<Row>> {
    let slant_in_floor = Vec3 { x: 1.0, y: 1.0, z: 0.0 }.unit()?;
    let slant_up_x = Vec3 { x: 1.0, y: 0.0, z: 1.0 }.unit()?;
    let slant_up_y = Vec3 { x: 0.0, y: 1.0, z: 1.0 }.unit()?;
    let floor = face(ORIGIN, Unit3::Z);
    let hole = rim(ORIGIN, Unit3::Z, 4.0)?;
    let shaft = wall(ORIGIN, Unit3::Z, 4.0)?;
    let down = Unit3::Z.reversed();
    let root_45 = 45.0_f64.sqrt();
    Some(vec![
        // Point and every kind.
        Row { name: "point-point 3-4-5", want: gap(5.0),
              first: Item::Point(ORIGIN), second: Item::Point(Point3 { x: 3.0, y: 4.0, z: 0.0 }) },
        Row { name: "point-point coincident", want: gap(0.0),
              first: Item::Point(ORIGIN), second: Item::Point(ORIGIN) },
        Row { name: "point-line across", want: gap(5.0),
              first: Item::Point(Point3 { x: 0.0, y: 3.0, z: 4.0 }), second: edge(ORIGIN, Unit3::X)? },
        Row { name: "point-circle to the rim, not the centre", want: gap(root_45),
              first: Item::Point(Point3 { x: 10.0, y: 0.0, z: 3.0 }), second: hole },
        Row { name: "point-circle on the axis", want: gap(5.0),
              first: Item::Point(Point3 { x: 0.0, y: 0.0, z: 3.0 }), second: hole },
        Row { name: "point-plane along the normal", want: gap(12.0),
              first: Item::Point(Point3 { x: 5.0, y: -7.0, z: 12.0 }), second: floor },
        Row { name: "point-cylinder outside to the wall", want: gap(6.0),
              first: Item::Point(Point3 { x: 10.0, y: 0.0, z: 3.0 }), second: shaft },
        Row { name: "point-cylinder inside to the wall", want: gap(3.0),
              first: Item::Point(Point3 { x: 1.0, y: 0.0, z: 0.0 }), second: shaft },
        // Line and line.
        Row { name: "line-line parallel, opposite directions", want: gap(5.0).turned(0.0),
              first: edge(ORIGIN, Unit3::X)?, second: edge(Point3 { x: 5.0, y: 3.0, z: 4.0 }, Unit3::X.reversed())? },
        Row { name: "line-line skew square", want: gap(7.0).turned(90.0),
              first: edge(ORIGIN, Unit3::X)?, second: edge(Point3 { x: 0.0, y: 0.0, z: 7.0 }, Unit3::Y)? },
        Row { name: "line-line on one another", want: gap(0.0).turned(0.0),
              first: edge(ORIGIN, Unit3::X)?, second: edge(Point3 { x: 30.0, y: 0.0, z: 0.0 }, Unit3::X)? },
        Row { name: "line-line crossing oblique", want: turned(45.0),
              first: edge(ORIGIN, Unit3::X)?, second: edge(ORIGIN, slant_in_floor)? },
        // Line and circle.
        Row { name: "line-circle coaxial", want: gap(4.0).turned(0.0),
              first: edge(ORIGIN, Unit3::Z)?, second: hole },
        Row { name: "line-circle parallel outside", want: gap(6.0).turned(0.0),
              first: edge(Point3 { x: 10.0, y: 0.0, z: 0.0 }, Unit3::Z)?, second: hole },
        Row { name: "line-circle parallel nested", want: gap(3.0).turned(0.0),
              first: edge(Point3 { x: 1.0, y: 0.0, z: 0.0 }, Unit3::Z)?, second: hole },
        Row { name: "line-circle square, missing the disc", want: gap(root_45).turned(90.0),
              first: edge(Point3 { x: 10.0, y: 0.0, z: 3.0 }, Unit3::Y)?, second: hole },
        Row { name: "line-circle square, over the disc", want: gap(3.0).turned(90.0),
              first: edge(Point3 { x: 1.0, y: 0.0, z: 3.0 }, Unit3::Y)?, second: hole },
        Row { name: "line-circle square, through the rim", want: turned(90.0),
              first: edge(Point3 { x: 1.0, y: 0.0, z: 0.0 }, Unit3::Y)?, second: hole },
        Row { name: "line-circle oblique", want: turned(45.0),
              first: edge(Point3 { x: 10.0, y: 0.0, z: 0.0 }, slant_up_x)?, second: hole },
        // Line and plane.
        Row { name: "line-plane along the plane", want: gap(9.0).turned(0.0),
              first: edge(Point3 { x: 3.0, y: 3.0, z: 9.0 }, slant_in_floor)?, second: floor },
        Row { name: "line-plane oblique, crossing it", want: turned(45.0),
              first: edge(Point3 { x: 3.0, y: 3.0, z: 9.0 }, slant_up_x)?, second: floor },
        Row { name: "line-plane standing on it", want: turned(90.0),
              first: edge(Point3 { x: 3.0, y: 3.0, z: 9.0 }, Unit3::Z)?, second: floor },
        // Line and cylinder. Reported behaviour: an edge parallel to a cylinder measured between arbitrary points.
        Row { name: "line-cylinder parallel outside", want: gap(6.0).turned(0.0),
              first: edge(Point3 { x: 10.0, y: 0.0, z: 0.0 }, Unit3::Z)?, second: shaft },
        Row { name: "line-cylinder parallel inside", want: gap(3.0).turned(0.0),
              first: edge(Point3 { x: 1.0, y: 0.0, z: 0.0 }, Unit3::Z)?, second: shaft },
        Row { name: "line-cylinder on the axis", want: gap(4.0).turned(0.0),
              first: edge(Point3 { x: 0.0, y: 0.0, z: 50.0 }, Unit3::Z)?, second: shaft },
        Row { name: "line-cylinder skew outside", want: gap(6.0).turned(90.0),
              first: edge(Point3 { x: 0.0, y: 10.0, z: 5.0 }, Unit3::X)?, second: shaft },
        Row { name: "line-cylinder through the wall", want: turned(90.0),
              first: edge(Point3 { x: 0.0, y: 1.0, z: 0.0 }, Unit3::X)?, second: shaft },
        // Circle and circle.
        Row { name: "circle-circle coaxial in one plane", want: gap(2.0).turned(0.0),
              first: rim(ORIGIN, Unit3::Z, 3.0)?, second: rim(ORIGIN, Unit3::Z, 5.0)? },
        Row { name: "circle-circle coaxial at a height", want: gap(5.0).turned(0.0),
              first: rim(ORIGIN, Unit3::Z, 3.0)?, second: rim(Point3 { x: 0.0, y: 0.0, z: 4.0 }, down, 6.0)? },
        Row { name: "circle-circle outside", want: gap(12.0).turned(0.0),
              first: rim(ORIGIN, Unit3::Z, 3.0)?, second: rim(Point3 { x: 20.0, y: 0.0, z: 0.0 }, Unit3::Z, 5.0)? },
        Row { name: "circle-circle nested off the axis", want: gap(5.0).turned(0.0),
              first: rim(ORIGIN, Unit3::Z, 10.0)?, second: rim(Point3 { x: 3.0, y: 0.0, z: 0.0 }, Unit3::Z, 2.0)? },
        Row { name: "circle-circle crossing in one plane", want: turned(0.0),
              first: rim(ORIGIN, Unit3::Z, 5.0)?, second: rim(Point3 { x: 6.0, y: 0.0, z: 0.0 }, Unit3::Z, 5.0)? },
        Row { name: "circle-circle crossing seen along the axis, at a height", want: gap(7.0).turned(0.0),
              first: rim(ORIGIN, Unit3::Z, 5.0)?, second: rim(Point3 { x: 6.0, y: 0.0, z: 7.0 }, Unit3::Z, 5.0)? },
        Row { name: "circle-circle square", want: turned(90.0),
              first: rim(ORIGIN, Unit3::Z, 5.0)?, second: rim(Point3 { x: 20.0, y: 0.0, z: 0.0 }, Unit3::X, 5.0)? },
        // Circle and plane.
        Row { name: "circle-plane parallel", want: gap(8.0).turned(0.0),
              first: rim(Point3 { x: 0.0, y: 0.0, z: 8.0 }, Unit3::Z, 3.0)?, second: floor },
        Row { name: "circle-plane standing above it", want: gap(6.0).turned(90.0),
              first: rim(Point3 { x: 0.0, y: 0.0, z: 10.0 }, Unit3::X, 4.0)?, second: floor },
        Row { name: "circle-plane standing through it", want: turned(90.0),
              first: rim(Point3 { x: 0.0, y: 0.0, z: 2.0 }, Unit3::X, 4.0)?, second: floor },
        Row { name: "circle-plane tilted above it", want: gap(10.0 - 4.0 * 0.5_f64.sqrt()).turned(45.0),
              first: rim(Point3 { x: 0.0, y: 0.0, z: 10.0 }, slant_up_y, 4.0)?, second: floor },
        // Circle and cylinder.
        Row { name: "circle-cylinder coaxial", want: gap(2.0).turned(0.0),
              first: rim(Point3 { x: 0.0, y: 0.0, z: 7.0 }, Unit3::Z, 3.0)?, second: wall(ORIGIN, Unit3::Z, 5.0)? },
        Row { name: "circle-cylinder parallel outside", want: gap(13.0).turned(0.0),
              first: rim(Point3 { x: 20.0, y: 0.0, z: 3.0 }, Unit3::Z, 2.0)?, second: wall(ORIGIN, Unit3::Z, 5.0)? },
        Row { name: "circle-cylinder parallel nested", want: gap(2.0).turned(0.0),
              first: rim(Point3 { x: 2.0, y: 0.0, z: 0.0 }, Unit3::Z, 1.0)?, second: wall(ORIGIN, Unit3::Z, 5.0)? },
        Row { name: "circle-cylinder crossing the wall", want: turned(0.0),
              first: rim(Point3 { x: 5.0, y: 0.0, z: 0.0 }, Unit3::Z, 3.0)?, second: wall(ORIGIN, Unit3::Z, 5.0)? },
        Row { name: "circle-cylinder square", want: turned(90.0),
              first: rim(Point3 { x: 20.0, y: 0.0, z: 0.0 }, Unit3::X, 3.0)?, second: wall(ORIGIN, Unit3::Z, 5.0)? },
        // Plane and plane.
        Row { name: "plane-plane parallel, opposite normals", want: gap(8.0).turned(0.0),
              first: floor, second: face(Point3 { x: 100.0, y: 50.0, z: 8.0 }, down) },
        Row { name: "plane-plane flush", want: gap(0.0).turned(0.0),
              first: floor, second: face(Point3 { x: 100.0, y: 50.0, z: 0.0 }, Unit3::Z) },
        Row { name: "plane-plane at an angle", want: turned(45.0),
              first: floor, second: face(ORIGIN, slant_up_y) },
        // Plane and cylinder. Reported behaviour: a face parallel to a cylinder measured between arbitrary points.
        Row { name: "plane-cylinder lying along it", want: gap(6.0).turned(0.0),
              first: floor, second: wall(Point3 { x: 0.0, y: 0.0, z: 10.0 }, Unit3::X, 4.0)? },
        Row { name: "plane-cylinder lying through it", want: turned(0.0),
              first: floor, second: wall(Point3 { x: 0.0, y: 0.0, z: 2.0 }, Unit3::X, 4.0)? },
        Row { name: "plane-cylinder standing on it", want: turned(90.0),
              first: floor, second: shaft },
        Row { name: "plane-cylinder leaning", want: turned(45.0),
              first: floor, second: wall(ORIGIN, slant_up_x, 4.0)? },
        // Cylinder and cylinder. Reported behaviour: coaxial walls of radii 3 and 5 measured as -8.
        Row { name: "cylinder-cylinder coaxial", want: gap(2.0).turned(0.0),
              first: wall(ORIGIN, Unit3::Z, 3.0)?, second: wall(Point3 { x: 0.0, y: 0.0, z: 40.0 }, down, 5.0)? },
        Row { name: "cylinder-cylinder coaxial, one radius", want: gap(0.0).turned(0.0),
              first: wall(ORIGIN, Unit3::Z, 5.0)?, second: wall(ORIGIN, Unit3::Z, 5.0)? },
        Row { name: "cylinder-cylinder outside", want: gap(12.0).turned(0.0),
              first: wall(ORIGIN, Unit3::Z, 3.0)?, second: wall(Point3 { x: 20.0, y: 0.0, z: 0.0 }, Unit3::Z, 5.0)? },
        Row { name: "cylinder-cylinder nested off the axis", want: gap(5.0).turned(0.0),
              first: wall(ORIGIN, Unit3::Z, 10.0)?, second: wall(Point3 { x: 3.0, y: 0.0, z: 0.0 }, Unit3::Z, 2.0)? },
        Row { name: "cylinder-cylinder crossing walls", want: turned(0.0),
              first: wall(ORIGIN, Unit3::Z, 5.0)?, second: wall(Point3 { x: 6.0, y: 0.0, z: 0.0 }, Unit3::Z, 5.0)? },
        Row { name: "cylinder-cylinder skew apart", want: gap(5.0).turned(90.0),
              first: wall(ORIGIN, Unit3::X, 2.0)?, second: wall(Point3 { x: 0.0, y: 0.0, z: 10.0 }, Unit3::Y, 3.0)? },
        Row { name: "cylinder-cylinder skew through each other", want: turned(90.0),
              first: wall(ORIGIN, Unit3::X, 2.0)?, second: wall(Point3 { x: 0.0, y: 0.0, z: 4.0 }, Unit3::Y, 3.0)? },
    ])
}

/// What went wrong with one result against its row, or nothing.
fn mismatch(row: &Row, got: Measured) -> Option<String> {
    let Measured::Value(m) = got else {
        return Some(format!("{}: no value", row.name));
    };
    let distance_holds = match (row.want.distance, m.distance) {
        (None, None) => true,
        (Some(want), Some(have)) => (want - have.mm).abs() <= tol::SAME_POINT.mm,
        (Some(_), None) | (None, Some(_)) => false,
    };
    let angle_holds = match (row.want.angle, m.angle) {
        (None, None) => true,
        (Some(want), Some(have)) => (want.to_radians() - have.to_radians()).abs() <= tol::PARALLEL.to_radians(),
        (Some(_), None) | (None, Some(_)) => false,
    };
    let distance_never_negative = m.distance.is_none_or(|d| d.mm >= 0.0);
    if distance_holds && angle_holds && distance_never_negative && m.size.is_none() {
        return None;
    }
    Some(format!(
        "{}: want distance {:?} angle {:?} deg, got distance {:?} angle {:?} deg",
        row.name,
        row.want.distance,
        row.want.angle.map(Angle::to_degrees),
        m.distance.map(|d| d.mm),
        m.angle.map(Angle::to_degrees)
    ))
}

#[test]
fn every_pair_kind_in_every_configuration_measures_as_its_row_both_ways_round() {
    let rows = rows().expect("every item of the table is valid");
    let mut failures = Vec::new();
    for row in &rows {
        failures.extend(mismatch(row, measure::pair(ItemPair { first: row.first, second: row.second })));
        failures.extend(
            mismatch(row, measure::pair(ItemPair { first: row.second, second: row.first }))
                .map(|f| format!("swapped {f}")),
        );
    }
    assert!(failures.is_empty(), "{} of {} rows failed:\n{}", failures.len(), rows.len(), failures.join("\n"));
}

#[test]
fn two_points_give_the_displacement_by_axis_and_it_turns_round_when_swapped() {
    let p = Item::Point(Point3 { x: 1.0, y: 2.0, z: 3.0 });
    let q = Item::Point(Point3 { x: 4.0, y: 6.0, z: 3.0 });
    let Measured::Value(there) = measure::pair(ItemPair { first: p, second: q }) else {
        panic!("two points have a distance")
    };
    let Measured::Value(back) = measure::pair(ItemPair { first: q, second: p }) else {
        panic!("two points have a distance")
    };
    assert_eq!(there.delta, Some(Vec3 { x: 3.0, y: 4.0, z: 0.0 }));
    assert_eq!(back.delta, Some(Vec3 { x: -3.0, y: -4.0, z: 0.0 }));
    assert_eq!(there.angle, None, "two points have no angle");
}

#[test]
fn a_pair_other_than_two_points_has_no_displacement_by_axis() {
    let rows = rows().expect("every item of the table is valid");
    let with_delta: Vec<&str> = rows
        .iter()
        .filter(|row| !matches!((row.first, row.second), (Item::Point(_), Item::Point(_))))
        .filter(|row| matches!(measure::pair(ItemPair { first: row.first, second: row.second }), Measured::Value(m) if m.delta.is_some()))
        .map(|row| row.name)
        .collect();
    assert!(with_delta.is_empty(), "rows with a displacement by axis: {with_delta:?}");
}

#[test]
fn a_single_item_reports_its_length_or_diameter_and_a_vertex_or_face_has_no_value() {
    let edge = Segment3::new(ORIGIN, Vec3 { x: 0.0, y: 17.5, z: 0.0 }).expect("a real edge");
    let hole = Circle3::new(ORIGIN, Unit3::Z, Length::mm(4.0)).expect("a real circle");
    let shaft = Cylinder::new(AxisLine { origin: ORIGIN, direction: Unit3::X }, Length::mm(4.0)).expect("a shaft");
    let table = [
        Single { item: Item::Line(edge), size: Some(Size::Length(Length::mm(17.5))) },
        Single { item: Item::Circle(hole), size: Some(Size::Diameter(Length::mm(8.0))) },
        Single { item: Item::Cylinder(shaft), size: Some(Size::Diameter(Length::mm(8.0))) },
        Single {
            item: Item::Curve(CurveLength::new(Length::mm(31.4)).expect("a real curve")),
            size: Some(Size::Length(Length::mm(31.4))),
        },
        Single { item: Item::Point(Point3 { x: 1.0, y: 2.0, z: 3.0 }), size: None },
        Single { item: Item::Plane(Plane { origin: ORIGIN, normal: Unit3::Z }), size: None },
    ];
    for Single { item, size } in table {
        let got = measure::one(&item);
        match size {
            Some(size) => assert!(
                matches!(got, Measured::Value(m) if m.size == Some(size) && m.distance.is_none() && m.angle.is_none()),
                "{item:?}: want {size:?}, got {got:?}"
            ),
            None => assert_eq!(got, Measured::NoValue, "{item:?} has no size of its own"),
        }
    }
}

#[test]
fn a_non_finite_vertex_gives_no_value_instead_of_a_number() {
    let broken = Item::Point(Point3 { x: f64::NAN, y: 0.0, z: 0.0 });
    let far = Item::Point(Point3 { x: f64::INFINITY, y: 0.0, z: 0.0 });
    let others = [
        Item::Point(ORIGIN),
        Item::Plane(Plane { origin: ORIGIN, normal: Unit3::Z }),
        Item::Line(Segment3::new(ORIGIN, Vec3 { x: 1.0, y: 0.0, z: 0.0 }).expect("a real edge")),
        Item::Circle(Circle3::new(ORIGIN, Unit3::Z, Length::mm(4.0)).expect("a real circle")),
        Item::Cylinder(
            Cylinder::new(AxisLine { origin: ORIGIN, direction: Unit3::Z }, Length::mm(4.0)).expect("a shaft"),
        ),
    ];
    for other in others {
        for bad in [broken, far] {
            assert_eq!(
                measure::pair(ItemPair { first: bad, second: other }),
                Measured::NoValue,
                "{bad:?} against {other:?}"
            );
            assert_eq!(
                measure::pair(ItemPair { first: other, second: bad }),
                Measured::NoValue,
                "{other:?} against {bad:?}"
            );
        }
    }
}

#[test]
fn degenerate_items_cannot_be_made() {
    let nan = Point3 { x: f64::NAN, y: 0.0, z: 0.0 };
    assert_eq!(Segment3::new(ORIGIN, Vec3::ZERO), None, "an edge of no length");
    assert_eq!(Segment3::new(nan, Vec3 { x: 1.0, y: 0.0, z: 0.0 }), None, "an edge from a non-finite point");
    assert_eq!(Segment3::new(ORIGIN, Vec3 { x: f64::INFINITY, y: 0.0, z: 0.0 }), None, "an endless edge");
    assert_eq!(Circle3::new(ORIGIN, Unit3::Z, Length::mm(0.0)), None, "a circle of no radius");
    assert_eq!(Circle3::new(ORIGIN, Unit3::Z, Length::mm(-3.0)), None, "a circle of negative radius");
    assert_eq!(Circle3::new(ORIGIN, Unit3::Z, Length::mm(f64::NAN)), None, "a circle of no finite radius");
    assert_eq!(Circle3::new(nan, Unit3::Z, Length::mm(3.0)), None, "a circle about a non-finite centre");
    let axis = AxisLine { origin: ORIGIN, direction: Unit3::Z };
    assert_eq!(Cylinder::new(axis, Length::mm(0.0)), None, "a cylinder of no radius");
    assert_eq!(Cylinder::new(axis, Length::mm(f64::INFINITY)), None, "a cylinder of endless radius");
    assert_eq!(Cylinder::new(AxisLine { origin: nan, direction: Unit3::Z }, Length::mm(3.0)), None, "a lost axis");
}

#[test]
fn an_edge_keeps_its_ends_and_length() {
    let start = Point3 { x: 1.0, y: 2.0, z: 3.0 };
    let edge = Segment3::new(start, Vec3 { x: 3.0, y: 0.0, z: 4.0 }).expect("a real edge");
    assert!((edge.length().mm - 5.0).abs() <= tol::SAME_POINT.mm);
    assert!(edge.end().distance(Point3 { x: 4.0, y: 2.0, z: 7.0 }) <= tol::SAME_POINT.mm);
    assert_eq!(edge.line().origin, start);
}

#[test]
fn a_curved_edge_against_every_kind_has_no_value_both_ways_round() {
    let curve = Item::Curve(CurveLength::new(Length::mm(12.0)).expect("a real curve"));
    let axis = AxisLine { origin: ORIGIN, direction: Unit3::Z };
    let every_kind = [
        Item::Point(ORIGIN),
        Item::Line(Segment3::new(ORIGIN, Vec3 { x: 1.0, y: 0.0, z: 0.0 }).expect("a real edge")),
        Item::Circle(Circle3::new(ORIGIN, Unit3::Z, Length::mm(4.0)).expect("a real circle")),
        Item::Plane(Plane { origin: ORIGIN, normal: Unit3::Z }),
        Item::Cylinder(Cylinder::new(axis, Length::mm(4.0)).expect("a shaft")),
        curve,
    ];
    for other in every_kind {
        assert_eq!(
            measure::pair(ItemPair { first: curve, second: other }),
            Measured::NoValue,
            "curve against {other:?}"
        );
        assert_eq!(
            measure::pair(ItemPair { first: other, second: curve }),
            Measured::NoValue,
            "{other:?} against curve"
        );
    }
}

#[test]
fn a_curve_laid_as_a_polyline_is_as_long_as_the_polyline_not_its_chord() {
    let bent = [ORIGIN, Point3 { x: 3.0, y: 4.0, z: 0.0 }, Point3 { x: 3.0, y: 4.0, z: 12.0 }];
    let curve = CurveLength::along(&bent).expect("a real polyline");
    assert!((curve.length().mm - 17.0).abs() <= tol::SAME_POINT.mm, "5 + 12, got {:?}", curve.length());
    assert_eq!(CurveLength::along(&bent[..1]), None, "one point is no curve");
    assert_eq!(CurveLength::along(&[ORIGIN, ORIGIN]), None, "a curve of no length");
    assert_eq!(CurveLength::new(Length::mm(f64::NAN)), None, "a curve of no finite length");
    assert_eq!(CurveLength::new(Length::mm(-2.0)), None, "a curve of negative length");
}
