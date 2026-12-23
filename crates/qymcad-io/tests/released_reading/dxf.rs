//! THE DXF READER reads as the released one did: exact curves, an entity in its own plane, blocks placed, what is not
//! read named - and a section it does not need is no reason to refuse the drawing.

use dxf::entities::{Arc, Circle, Ellipse, Entity, EntityType, Insert, Line, LwPolyline, Spline, Text};
use dxf::{Block, Drawing, LwPolylineVertex, Point, Vector};
use qymcad_curve2::Curve;
use qymcad_io::{FormatId, LeftOutWhy};

use crate::drawing::{arc, at, circle, closed, data, left, left_for, line, near, read};

/// The bytes of a drawing.
fn bytes(d: &Drawing) -> Vec<u8> {
    let mut out = Vec::new();
    d.save(&mut out).expect("the drawing is written");
    out
}

/// A closed 10 x 10 polyline square, a circle of r 5, and two lines making an open chain from (0,0) through (5,0)
/// to (5,5).
const FIXTURE: &str = "0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\n0\n90\n4\n70\n1\n10\n0.0\n20\n0.0\n10\n10.0\n20\n0.0\n\
10\n10.0\n20\n10.0\n10\n0.0\n20\n10.0\n0\nCIRCLE\n8\n0\n10\n20.0\n20\n20.0\n40\n5.0\n0\nLINE\n8\n0\n10\n0.0\n20\n0.0\n11\n\
5.0\n21\n0.0\n0\nLINE\n8\n0\n10\n5.0\n20\n0.0\n11\n5.0\n21\n5.0\n0\nENDSEC\n0\nEOF\n";

/// Exact curves: the square gives four segments, the circle one, the two lines two - not a tessellation into hundreds.
#[test]
fn a_square_a_circle_and_lines_come_in_as_exact_curves() {
    let d = read(FormatId::Dxf, FIXTURE.as_bytes()).expect("the drawing reads");
    let circles: Vec<f64> = d.curves.iter().filter_map(circle).map(|c| c.radius).collect();
    assert!(
        matches!(circles.as_slice(), [r] if (r - 5.0).abs() < 1e-9),
        "the circle of r 5 did not stay one: {circles:?}"
    );
    assert_eq!(d.curves.iter().filter_map(line).count(), 6, "the square gives four and the two lines two");
    assert_eq!(d.curves.len(), 7, "seven exact curves in total");
}

/// THE UNIT A DRAWING NAMES IS TAKEN: a line of 10 and an arc of radius 2 at the scale of every unit the program knows,
/// and as millimetres where the drawing names none or one the program does not know. Reported behaviour: a drawing in
/// centimetres came in ten times smaller than drawn.
#[test]
fn a_drawing_comes_in_at_the_size_its_unit_says() {
    struct Row {
        code: u8,
        mm: f64,
    }
    let rows = [
        Row { code: 0, mm: 1.0 },
        Row { code: 1, mm: 25.4 },
        Row { code: 2, mm: 304.8 },
        Row { code: 3, mm: 1_609_344.0 },
        Row { code: 4, mm: 1.0 },
        Row { code: 5, mm: 10.0 },
        Row { code: 6, mm: 1000.0 },
        Row { code: 7, mm: 1_000_000.0 },
        Row { code: 8, mm: 0.000_025_4 },
        Row { code: 9, mm: 0.0254 },
        Row { code: 13, mm: 0.001 },
        Row { code: 20, mm: 1.0 },
    ];
    let mut faults = Vec::new();
    for Row { code, mm } in rows {
        let text = format!(
            "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n{code}\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n10\n1.0\n20\n\
             0.0\n11\n11.0\n21\n0.0\n0\nCIRCLE\n8\n0\n10\n20.0\n20\n20.0\n40\n2.0\n0\nENDSEC\n0\nEOF\n"
        );
        let d = read(FormatId::Dxf, text.as_bytes()).expect("the drawing reads");
        let long = d.curves.iter().find_map(line);
        let round = d.curves.iter().filter_map(circle).map(|c| c.radius).next();
        let near = |have: f64, want: f64| (have - want * mm).abs() <= 1e-9 * mm;
        if !long.is_some_and(|l| near(l.from.x, 1.0) && near(l.to.x, 11.0)) || !round.is_some_and(|r| near(r, 2.0)) {
            faults.push(format!("unit {code}: the line {long:?}, the radius {round:?}, a unit is {mm} mm"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// SPLINES, ELLIPSES AND BLOCKS ARE READ, and what is not read is named: a whole ellipse about (50, 0) of 20 and 10, a
/// cubic with the control points of a Bezier from (0, 0) to (40, 0), a block of one line inserted at (100, 100) turned
/// 90 deg and scaled twice, and a text.
#[test]
fn splines_ellipses_and_blocks_are_read() {
    let mut d = Drawing::new();
    // ellipses and splines came with R13; the default writes R12
    d.header.version = dxf::enums::AcadVersion::R2013;
    d.add_entity(Entity::new(EntityType::Ellipse(Ellipse {
        center: Point::new(50.0, 0.0, 0.0),
        major_axis: Vector::new(20.0, 0.0, 0.0),
        minor_axis_ratio: 0.5,
        start_parameter: 0.0,
        end_parameter: std::f64::consts::TAU,
        ..Default::default()
    })));
    let mut spline =
        Spline { degree_of_curve: 3, knot_values: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0], ..Default::default() };
    spline.control_points = vec![
        Point::new(0.0, 0.0, 0.0),
        Point::new(10.0, 20.0, 0.0),
        Point::new(30.0, -20.0, 0.0),
        Point::new(40.0, 0.0, 0.0),
    ];
    d.add_entity(Entity::new(EntityType::Spline(spline)));
    let mut block = Block { name: "B".into(), ..Default::default() };
    block
        .entities
        .push(Entity::new(EntityType::Line(Line::new(Point::new(0.0, 0.0, 0.0), Point::new(10.0, 0.0, 0.0)))));
    d.add_block(block);
    d.add_entity(Entity::new(EntityType::Insert(Insert {
        name: "B".into(),
        location: Point::new(100.0, 100.0, 0.0),
        x_scale_factor: 2.0,
        y_scale_factor: 2.0,
        rotation: 90.0,
        ..Default::default()
    })));
    d.add_entity(Entity::new(EntityType::Text(Text { value: "note".into(), ..Default::default() })));
    let got = read(FormatId::Dxf, &bytes(&d)).expect("the drawing reads");

    let ellipse = got.curves.iter().find(|c| matches!(c, Curve::Oval(_)));
    let on_ellipse = ellipse.is_some_and(|e| {
        (0..=64)
            .map(|k| at(e, f64::from(k) / 64.0))
            .all(|q| (((q.x - 50.0) / 20.0).powi(2) + (q.y / 10.0).powi(2) - 1.0).abs() < 1e-9)
    });
    assert!(
        on_ellipse && ellipse.is_some_and(|e| e.ends().is_none()),
        "not the whole ellipse about (50, 0): {ellipse:?}"
    );
    let spline = got.curves.iter().find(|c| matches!(c, Curve::Spline(_)));
    assert!(
        spline.is_some_and(|s| near(at(s, 0.5), [20.0, 0.0])),
        "the spline does not run through (20, 0): {spline:?}"
    );
    let ends = spline.and_then(Curve::ends);
    assert!(ends.is_some_and(|e| near(e.start, [0.0, 0.0]) && near(e.end, [40.0, 0.0])), "the spline's ends: {ends:?}");
    let inserted =
        got.curves.iter().filter_map(line).any(|s| near(s.from, [100.0, 100.0]) && near(s.to, [100.0, 120.0]));
    assert!(inserted, "the block's line is not where its insert puts it");
    assert_eq!(
        left_for(&got, LeftOutWhy::NotRead),
        vec![left("TEXT", 1, LeftOutWhy::NotRead)],
        "the text is not named"
    );
}

/// A DRAWING IS NOT REFUSED FOR AN OBJECT IT DOES NOT NEED: a `VISUALSTYLE` in `OBJECTS`, as `AutoCAD` 2018 writes it,
/// made the library refuse the whole drawing; both drawings converted from DWG were refused so.
#[test]
fn an_unneeded_object_does_not_refuse_the_drawing() {
    let object = include_str!("../data/drawing/visualstyle-object.dxf.part");
    let text = format!(
        "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1032\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n10\n0.0\n20\n\
         0.0\n30\n0.0\n11\n10.0\n21\n0.0\n31\n0.0\n0\nENDSEC\n0\nSECTION\n2\nOBJECTS\n{object}0\nENDSEC\n0\nEOF\n"
    );
    let got = read(FormatId::Dxf, text.as_bytes()).expect("the drawing is read, not refused");
    assert_eq!(got.curves.len(), 1, "the line of the drawing did not come in: {:?}", got.curves);
}

/// AN ENTITY IS READ IN ITS OWN PLANE: for the extrusion (0,0,-1) the X axis of an entity is the drawing's -X and a turn
/// counter-clockwise in it runs clockwise on the drawing. `slot_ocs.dxf`: a 40 x 20 slot whose right arc is written
/// that way, centre (-40,10), 90 to 270 deg. `slot_plain.dxf`: the same slot in the drawing's own axes.
#[test]
fn an_entity_is_read_in_its_own_plane() {
    let got = data(FormatId::Dxf, "slot_ocs.dxf").curves;
    let right = got.iter().filter_map(arc).find(|a| a.centre.x.abs() > 20.0);
    assert!(
        right.is_some_and(|a| near(a.centre, [40.0, 10.0])
            && near(a.a, [40.0, 20.0])
            && near(a.b, [40.0, 0.0])
            && !a.ccw),
        "the right arc is not the one about (40,10) from (40,20) clockwise to (40,0): {right:?}"
    );
    assert!(closed(&got), "the slot is not closed: {got:?}");
    assert!(closed(&data(FormatId::Dxf, "slot_plain.dxf").curves), "the control slot is not closed");

    // a circle, a polyline with a bulge and an insert, each written with the extrusion (0,0,-1)
    let down = Vector::new(0.0, 0.0, -1.0);
    let mut d = Drawing::new();
    // the lightweight polyline came with R14; the default writes R12
    d.header.version = dxf::enums::AcadVersion::R2013;
    d.add_entity(Entity::new(EntityType::Circle(Circle {
        center: Point::new(-40.0, 10.0, 0.0),
        radius: 5.0,
        normal: down.clone(),
        ..Default::default()
    })));
    let mut poly = LwPolyline { extrusion_direction: down.clone(), ..Default::default() };
    poly.vertices = vec![
        LwPolylineVertex { x: 0.0, y: 50.0, bulge: 1.0, ..Default::default() },
        LwPolylineVertex { x: -10.0, y: 50.0, ..Default::default() },
    ];
    d.add_entity(Entity::new(EntityType::LwPolyline(poly)));
    let mut block = Block { name: "B".into(), ..Default::default() };
    block
        .entities
        .push(Entity::new(EntityType::Line(Line::new(Point::new(0.0, 0.0, 0.0), Point::new(10.0, 0.0, 0.0)))));
    d.add_block(block);
    d.add_entity(Entity::new(EntityType::Insert(Insert {
        name: "B".into(),
        location: Point::new(-100.0, 0.0, 0.0),
        extrusion_direction: down.clone(),
        ..Default::default()
    })));
    d.add_entity(Entity::new(EntityType::Ellipse(Ellipse {
        center: Point::new(50.0, -50.0, 0.0),
        major_axis: Vector::new(20.0, 0.0, 0.0),
        minor_axis_ratio: 0.5,
        start_parameter: 0.0,
        end_parameter: std::f64::consts::FRAC_PI_2,
        normal: down,
    })));
    let got = read(FormatId::Dxf, &bytes(&d)).expect("the drawing reads").curves;
    assert!(
        got.iter().filter_map(circle).any(|c| near(c.centre, [40.0, 10.0]) && (c.radius - 5.0).abs() < 1e-9),
        "the circle is not about (40,10): {got:?}"
    );
    let bulge = got.iter().find_map(arc);
    assert!(
        bulge.is_some_and(|a| near(a.a, [0.0, 50.0])
            && near(a.b, [10.0, 50.0])
            && near(a.centre, [5.0, 50.0])
            && !a.ccw),
        "the bulge does not run clockwise about (5,50) from (0,50) over (5,55) to (10,50): {bulge:?}"
    );
    // the ellipse's centre and major axis are the drawing's; its minor axis is (0,0,-1) x (20,0,0) / 2 = (0,-10)
    let ellipse = got.iter().find(|c| matches!(c, Curve::Oval(_)));
    assert!(ellipse.is_some_and(|e| near(at(e, 1.0), [50.0, -60.0])), "the quarter ellipse does not end at (50,-60)");
    assert!(
        got.iter().filter_map(line).any(|s| near(s.from, [100.0, 0.0]) && near(s.to, [90.0, 0.0])),
        "the block's line is not at (100,0)-(90,0): {got:?}"
    );

    // an arc standing across the drawing plane is not drawn flat: it is named as not read
    let mut d = Drawing::new();
    d.add_entity(Entity::new(EntityType::Arc(Arc {
        center: Point::new(0.0, 0.0, 7.0),
        radius: 5.0,
        start_angle: 0.0,
        end_angle: 180.0,
        normal: Vector::new(1.0, 0.0, 0.0),
        ..Default::default()
    })));
    let got = read(FormatId::Dxf, &bytes(&d)).expect("the drawing reads");
    assert!(got.curves.is_empty(), "an arc across the drawing plane was drawn: {:?}", got.curves);
    assert_eq!(got.left_out, vec![left("ARC", 1, LeftOutWhy::NotRead)], "the arc across the plane is not named");
}

/// A BLOCK INSERTED UNEVENLY KEEPS ITS CIRCLES AND ELLIPSES EXACT: a circle of r 5 and a whole ellipse of 20 and 10 in a
/// block inserted 2 x 1 come in as the ellipses they become - every point on the ellipse of 10 and 5 about (200, 0),
/// of 40 and 10 about (300, 0) - one curve each, not a run of segments or a fitted spline.
#[test]
fn a_block_inserted_unevenly_keeps_its_circles_and_ellipses_exact() {
    let mut d = Drawing::new();
    d.header.version = dxf::enums::AcadVersion::R2013;
    let mut block = Block { name: "B".into(), ..Default::default() };
    block.entities.push(Entity::new(EntityType::Circle(Circle {
        center: Point::new(0.0, 0.0, 0.0),
        radius: 5.0,
        ..Default::default()
    })));
    block.entities.push(Entity::new(EntityType::Ellipse(Ellipse {
        center: Point::new(50.0, 0.0, 0.0),
        major_axis: Vector::new(14.142_135_623_730_951, 14.142_135_623_730_951, 0.0),
        minor_axis_ratio: 0.5,
        start_parameter: 0.0,
        end_parameter: std::f64::consts::TAU,
        ..Default::default()
    })));
    d.add_block(block);
    d.add_entity(Entity::new(EntityType::Insert(Insert {
        name: "B".into(),
        location: Point::new(200.0, 0.0, 0.0),
        x_scale_factor: 2.0,
        y_scale_factor: 1.0,
        ..Default::default()
    })));
    let got = read(FormatId::Dxf, &bytes(&d)).expect("the drawing reads").curves;
    assert!(got.len() == 2 && got.iter().all(|c| matches!(c, Curve::Oval(_))), "not two ellipses: {got:?}");
    let circle_on =
        |point: qymcad_math::Point2| (((point.x - 200.0) / 10.0).powi(2) + (point.y / 5.0).powi(2) - 1.0).abs() < 1e-9;
    let circle = got.first();
    assert!(circle.is_some_and(|c| (0..=64).all(|k| circle_on(at(c, f64::from(k) / 64.0)))), "the circle: {got:?}");
    // the tilted ellipse of the block, stretched: x = 2 (50 + 14.14 cos t - 7.07 sin t), y = 14.14 cos t + 7.07 sin t
    let major = 14.142_135_623_730_951;
    let minor = 7.071_067_811_865_476;
    let on = |point: qymcad_math::Point2| {
        let across = (point.x - 200.0) / 2.0 - 50.0;
        // solve across = major cos - minor sin, up = major cos + minor sin, and see cos^2 + sin^2 = 1
        let cos = (across + point.y) / (2.0 * major);
        let sin = (point.y - across) / (2.0 * minor);
        (cos * cos + sin * sin - 1.0).abs() < 1e-9
    };
    let stretched = got.get(1);
    assert!(stretched.is_some_and(|c| (0..=64).all(|k| on(at(c, f64::from(k) / 64.0)))), "the ellipse: {got:?}");
}

/// A CUBIC WHOSE ENDS THE FILE LEAVES FREE comes in as the curve it means, exactly: a uniform knot vector, clamped by
/// the reader, every point of it where de Boor's rule puts it - not a spline fitted within 0.001 mm.
#[test]
fn a_cubic_with_free_ends_comes_in_exactly() {
    let knots: Vec<f64> = (0..10).map(f64::from).collect();
    let poles = [(0.0, 0.0), (10.0, 20.0), (20.0, -5.0), (30.0, 20.0), (40.0, 0.0), (50.0, 10.0)];
    let mut d = Drawing::new();
    d.header.version = dxf::enums::AcadVersion::R2013;
    let mut spline = Spline { degree_of_curve: 3, knot_values: knots.clone(), ..Default::default() };
    spline.control_points = poles.iter().map(|(x, y)| Point::new(*x, *y, 0.0)).collect();
    d.add_entity(Entity::new(EntityType::Spline(spline)));
    let got = read(FormatId::Dxf, &bytes(&d)).expect("the drawing reads").curves;
    let [Curve::Spline(spline_read)] = got.as_slice() else { panic!("the cubic came in as {got:?}, not one spline") };
    // de Boor on the file's knots over its range, knot 3 to knot 6
    let de_boor = |param: f64| {
        let span = (3..6).rev().find(|index| knots.get(*index).is_some_and(|knot| *knot <= param)).unwrap_or(3);
        let pole = |offset: usize| poles.get(span - 3 + offset).map_or([0.0; 2], |p| [p.0, p.1]);
        let mut net: Vec<[f64; 2]> = (0..=3).map(pole).collect();
        for round in 1..=3 {
            for offset in (round..=3).rev() {
                let index = span - 3 + offset;
                let low = knots.get(index).copied().unwrap_or(0.0);
                let high = knots.get(index + 4 - round).copied().unwrap_or(1.0);
                let share = (param - low) / (high - low);
                let before = net.get(offset - 1).copied().unwrap_or_default();
                let here = net.get(offset).copied().unwrap_or_default();
                if let Some(slot) = net.get_mut(offset) {
                    *slot = [(1.0 - share) * before[0] + share * here[0], (1.0 - share) * before[1] + share * here[1]];
                }
            }
        }
        net.get(3).copied().unwrap_or_default()
    };
    let laid = Curve::Spline(spline_read.clone());
    let off = (0..=60)
        .map(|k| {
            let share = f64::from(k) / 60.0;
            let want = de_boor(3.0 + 3.0 * share);
            let point = at(&laid, share);
            (point.x - want[0]).hypot(point.y - want[1])
        })
        .fold(0.0, f64::max);
    let count = spline_read.poles().len();
    assert!(off < 1e-9 && count == 6, "the cubic stands {off:e} off its curve with {count} poles");
}

/// AN ARC FROM AN ANGLE BACK TO THE SAME ANGLE IS A WHOLE CIRCLE, as a DXF ARC whose two angles are one is meant and
/// as other programs read it: r 4 about (5, 6) from 30 deg to 30 deg, and the same written with the extrusion
/// (0,0,-1), about (-5, 6). The released reader laid an arc of no sweep - a point (`bench-old/src/bin/still_arc.rs`):
/// a bug of the released program, read here as a circle.
#[test]
fn an_arc_from_an_angle_back_to_it_comes_in_as_a_whole_circle() {
    let got = data(FormatId::Dxf, "still_arc.dxf").curves;
    let circles: Vec<_> = got.iter().filter_map(circle).collect();
    assert_eq!(circles.len(), 2, "not two whole circles: {got:?}");
    for (c, [x, y]) in circles.iter().zip([[5.0, 6.0], [-5.0, 6.0]]) {
        assert!(near(c.centre, [x, y]) && (c.radius - 4.0).abs() < 1e-9, "not r 4 about ({x}, {y}): {c:?}");
    }
}
