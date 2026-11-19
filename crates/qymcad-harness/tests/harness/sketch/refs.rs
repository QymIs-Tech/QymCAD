//! THE "REF." OF A ROW OF A SHAPE'S BOX LAYS ITS SIZE AS A REFERENCE: the released box of a shape laid each size a
//! dimension holds as the row of that dimension, with "ref." beside its driver; switched on, Enter lays the dimension
//! as a reference showing what it measures, with nothing typed.
//! The circle and the arc lay their size, a rectangle both its sizes once one is asked, a
//! slot the size asked alone, a polygon its radius held as a reference; a circle reopened opens the box of its
//! dimension with its "ref." on, and switched off there and applied the dimension drives again.

use qymcad::harness::SeenNode;
use qymcad_doc::{DimMode, EntityKind};
use qymcad_harness::{Driver, Fixture};
use qymcad_math::Point2;
use qymcad_phrase::key;
use qymcad_tool::{Aim, Code, code};

use super::open_sketch;
use crate::start;

/// A shape drawn, the "ref." pressed (the first one of its box), and what Enter must lay.
struct Case {
    /// The tool.
    tool: Code,
    /// Its clicks.
    clicks: Vec<Point2>,
    /// The dimensions laid as references, after Enter.
    references: usize,
    /// The dimensions laid driving, after Enter.
    driving: usize,
}

/// The dimensions of the open sketch, by mode.
#[derive(Debug, PartialEq, Eq)]
struct Laid {
    /// References.
    references: usize,
    /// Driving.
    driving: usize,
}

/// How many dimensions the open sketch holds in each mode.
fn laid(driver: &mut Driver) -> Laid {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch)?;
            let modes: Vec<DimMode> = held.constraints.iter().filter_map(|c| c.dimension().map(|d| d.mode)).collect();
            Some(Laid {
                references: modes.iter().filter(|mode| **mode == DimMode::Driven).count(),
                driving: modes.iter().filter(|mode| **mode == DimMode::Driving).count(),
            })
        })
        .flatten()
        .expect("the sketch held")
}

/// The "ref." switches the box shows, top to bottom: each on the line of a value field, after it - a "ref." on the
/// bar of the tool is none of them.
fn switches(driver: &Driver) -> Vec<SeenNode> {
    let words = driver.say(key!("sk-ref-short"));
    let fields: Vec<egui::Rect> = driver
        .harness()
        .seen()
        .nodes
        .iter()
        .filter(|node| node.role == "TextInput")
        .filter_map(|node| node.bounds)
        .collect();
    let in_row = |node: &SeenNode| {
        node.bounds.is_some_and(|rect| {
            fields.iter().any(|field| (field.center().y - rect.center().y).abs() < 4.0 && field.right() < rect.left())
        })
    };
    let mut found: Vec<SeenNode> = driver
        .widgets(&words)
        .into_iter()
        .filter(|node| node.role == crate::CHECK_BOX)
        .filter(|node| in_row(node))
        .collect();
    found.sort_by(|a, b| {
        let top = |node: &SeenNode| node.bounds.map_or(f32::MAX, |rect| rect.top());
        top(a).total_cmp(&top(b))
    });
    found
}

/// Every shape whose box holds a size a dimension keeps, drawn clear of the fixture's line along y = 0.
fn every_case() -> Vec<Case> {
    let at = |x, y| Point2 { x, y };
    vec![
        Case { tool: code!("circle"), clicks: vec![at(0.0, 30.0), at(10.0, 30.0)], references: 1, driving: 0 },
        Case {
            tool: code!("arc"),
            clicks: vec![at(40.0, 30.0), at(50.0, 30.0), at(40.0, 40.0)],
            references: 1,
            driving: 0,
        },
        Case { tool: code!("rect"), clicks: vec![at(0.0, 30.0), at(40.0, 60.0)], references: 1, driving: 1 },
        Case {
            tool: code!("slot"),
            clicks: vec![at(0.0, 30.0), at(40.0, 30.0), at(20.0, 35.0)],
            references: 1,
            driving: 0,
        },
        Case { tool: code!("polygon"), clicks: vec![at(0.0, 40.0), at(10.0, 40.0)], references: 1, driving: 0 },
    ]
}

#[test]
fn the_ref_of_a_row_of_a_shape_lays_its_size_as_a_reference_on_enter() {
    let mut faults = Vec::new();
    for case in every_case() {
        let name = case.tool.as_str().to_owned();
        let mut driver = start(&format!("ref-{name}"));
        Fixture::LineInSketch.build(&mut driver).expect("a sketch");
        let tool = driver.tool("sketch", case.tool.clone()).expect("the tool");
        driver.take(&tool).expect("taken");
        for click in &case.clicks {
            driver.click_aim(&Aim::Sheet(*click)).expect("a click of the shape");
        }
        driver.settle().expect("settled");
        let shown = switches(&driver);
        let Some(first) = shown.first().and_then(|node| node.bounds) else {
            faults.push(format!("{name}: no \"ref.\" in the box"));
            driver.quit();
            continue;
        };
        driver.click(first.center()).expect("the ref. pressed");
        driver.settle().expect("settled");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        driver.put_down().expect("put down");
        let now = laid(&mut driver);
        let wanted = Laid { references: case.references, driving: case.driving };
        if now != wanted {
            faults.push(format!("{name}: {} \"ref.\" shown, Enter laid {now:?}, wanted {wanted:?}", shown.len()));
        }
        if case.tool == code!("circle") {
            let sketch = open_sketch(&mut driver);
            let rim = driver
                .harness()
                .read(|read| {
                    let held = read.doc().sketch(sketch)?;
                    held.entities.iter().find_map(|e| match e.kind {
                        EntityKind::Circle { centre, radius } => {
                            held.points.get(centre).map(|p| Point2 { x: p.at.x + radius.mm, y: p.at.y })
                        }
                        EntityKind::Line(_)
                        | EntityKind::Arc(_)
                        | EntityKind::Ellipse { .. }
                        | EntityKind::Spline { .. } => None,
                    })
                })
                .flatten()
                .expect("the circle");
            let place = driver.aim(&Aim::Sheet(rim)).expect("the rim on screen");
            driver.double_click(place).expect("the double click");
            driver.settle().expect("settled");
            let reopened = driver
                .harness()
                .held(|held| held.state.switches.iter().filter(|(_, lit)| **lit == qymcad_tool::Lit::On).count());
            if reopened != Some(1) {
                faults.push(format!("circle reopened: {reopened:?} switches on, wanted its \"ref.\" on"));
            }
            // its "ref." pressed off and Enter: the dimension drives again
            if let Some(off) = switches(&driver).first().and_then(|node| node.bounds) {
                driver.click(off.center()).expect("the ref. pressed off");
                driver.settle().expect("settled");
                driver.enter().expect("Enter");
                driver.settle().expect("settled");
                driver.put_down().expect("put down");
            }
            let back = laid(&mut driver);
            if back != (Laid { references: 0, driving: 1 }) {
                faults.push(format!("circle reopened, \"ref.\" off and Enter: {back:?}, wanted one driving"));
            }
        }
        driver.quit();
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// The "ref." switch in the row of the field after `caption`, as the box shows it.
fn reference_of(driver: &mut Driver, caption: &str) -> Option<SeenNode> {
    let field = driver.field_at_geometry(caption)?.bounds?;
    switches(driver)
        .into_iter()
        .find(|node| node.bounds.is_some_and(|rect| (rect.center().y - field.center().y).abs() < 4.0))
}

/// THE TURN OF A POLYGON NAMED AND MADE A REFERENCE STAYS A REFERENCE, as the released box of a polygon gave each value
/// the polygon keeps its "ref." beside its name, on where the value is named and holds no formula
/// (`item_field_name`): a polygon laid and reopened by a double click on a side, its turn typed 15, named "pa" and its
/// "ref." pressed, Enter - reopened, the "ref." of the turn stands on; its first corner dragged a twelfth of a turn,
/// the name reads the turn the polygon stands at.
#[test]
fn the_turn_of_a_polygon_named_and_made_a_reference_stays_a_reference() {
    let mut driver = start("ref-polygon-turn");
    polygon_with_a_reference_turn(&mut driver);
    let caption = driver.say(key!("sk-angle"));
    let side = driver.aim(&Aim::Sheet(SIDE)).expect("a side on screen");
    let reopen = |driver: &mut Driver| {
        driver.double_click(side).expect("the side reopens the polygon");
        driver.settle().expect("settled");
    };
    reopen(&mut driver);
    let again = reference_of(&mut driver, &caption).and_then(|node| node.ticked);
    driver.put_down().expect("put down");
    // the first corner dragged a twelfth of a turn about the centre: the name reads the turn that stands
    let corner = driver.aim(&Aim::Sheet(Point2 { x: 10.0, y: 40.0 })).expect("the first corner on screen");
    let turned = driver.aim(&Aim::Sheet(Point2 { x: 8.660_254, y: 45.0 })).expect("the place on screen");
    let path =
        qymcad_harness::DragPath { from: corner, to: turned, button: qymcad_harness::Button::Primary, steps: Some(8) };
    driver.drag(&path).expect("the corner dragged");
    driver.settle().expect("settled");
    let read = named_reads(&driver, "pa");
    let stands = polygon_turn(&driver);
    driver.quit();
    assert_eq!(again, Some(qymcad_settings::Switched::On), "the \"ref.\" of the turn reopened");
    let moved = stands.is_some_and(|turn| turn.abs() > 1.0);
    let follows = read.zip(stands).is_some_and(|(read, stands)| (read - stands).abs() < 1e-6);
    assert!(moved && follows, "the polygon turned to {stands:?} deg, the name pa reads {read:?}");
}

/// The number the value named `name` holds as the document works it out.
fn named_reads(driver: &Driver, name: &str) -> Option<f64> {
    let name = qymcad_value::Ident::new(name).ok()?;
    driver
        .harness()
        .read(|read| {
            let key = read.doc().names().key_of(&name).cloned()?;
            read.state().evaluation.number(&key).ok()
        })
        .flatten()
}

/// The turn the first polygon of the open sketch stands at: from its centre to its first corner, degrees.
fn polygon_turn(driver: &Driver) -> Option<f64> {
    use qymcad_doc::FigureShape;
    driver
        .harness()
        .read(|read| {
            let sketch = read.doc().sketches().iter().next()?;
            let polygon = sketch.figures.iter().find(|figure| matches!(figure.shape, FigureShape::Polygon(_)))?;
            let FigureShape::Polygon(frame) = &polygon.shape else { return None };
            let circle = frame.circle;
            let curves = &polygon.curves;
            let at = |point| sketch.point_at(point);
            let centre = match sketch.entities.get(circle)?.kind {
                EntityKind::Circle { centre, .. } => at(centre)?,
                EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Ellipse { .. } | EntityKind::Spline { .. } => {
                    return None;
                }
            };
            let first = curves.iter().find_map(|curve| match sketch.entities.get(*curve)?.kind {
                EntityKind::Line(line) => at(line.start),
                EntityKind::Arc(_)
                | EntityKind::Circle { .. }
                | EntityKind::Ellipse { .. }
                | EntityKind::Spline { .. } => None,
            })?;
            Some((first - centre).heading().to_radians().to_degrees())
        })
        .flatten()
}

/// The middle of the first side of the polygon of [`polygon_with_a_reference_turn`]: a hexagon about (0, 40) of radius
/// 10, its first corner at (10, 40).
const SIDE: Point2 = Point2 { x: 7.5, y: 44.33 };

/// A polygon laid about (0, 40) through (10, 40), reopened by a double click on a side, its turn typed 15, named "pa"
/// and its "ref." pressed, Enter; nothing in hand.
fn polygon_with_a_reference_turn(driver: &mut Driver) {
    Fixture::LineInSketch.build(driver).expect("a line in a sketch");
    let polygon = driver.tool("sketch", code!("polygon")).expect("the polygon tool");
    driver.take(&polygon).expect("taken");
    for at in [Point2 { x: 0.0, y: 40.0 }, Point2 { x: 10.0, y: 40.0 }] {
        driver.click_aim(&Aim::Sheet(at)).expect("a click of the polygon");
    }
    driver.put_down().expect("put down");
    let side = driver.aim(&Aim::Sheet(SIDE)).expect("a side on screen");
    driver.double_click(side).expect("the side reopens the polygon");
    driver.settle().expect("settled");
    let turn = qymcad_tool::FieldKey::of(code!("turn"));
    driver.type_field(&turn, "15").expect("the turn typed");
    driver.name_field(&turn, "pa").expect("the turn named");
    let caption = driver.say(key!("sk-angle"));
    let made = reference_of(driver, &caption).and_then(|node| node.bounds);
    let made = made.expect("the turn has no \"ref.\" in its row");
    driver.click(made.center()).expect("the ref. of the turn pressed");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.put_down().expect("put down");
}

/// A POLYGON WHOSE TURN STANDS AS A REFERENCE IS DELETED ALONE: the polygon of
/// [`polygon_with_a_reference_turn`], a side clicked and Delete - the polygon is gone, the sketch and its line stay, the
/// name pa goes with the turn it named.
#[test]
fn a_polygon_whose_turn_stands_as_a_reference_is_deleted_alone() {
    let mut driver = start("ref-polygon-deleted");
    polygon_with_a_reference_turn(&mut driver);
    let side = driver.aim(&Aim::Sheet(SIDE)).expect("a side on screen");
    driver.click(side).expect("a side selected");
    driver.settle().expect("settled");
    driver.key(egui::Key::Delete).expect("Delete");
    driver.settle().expect("settled");
    let held = driver
        .harness()
        .read(|read| {
            read.doc().sketches().iter().map(|s| Held { figures: s.figures.len(), curves: s.entities.len() }).next()
        })
        .flatten();
    let names = crate::value_names(&driver);
    driver.quit();
    assert_eq!(held.map(|held| held.figures), Some(0), "the polygon is gone, the sketch held {held:?}");
    assert!(held.is_some_and(|held| held.curves >= 1), "the line of the sketch stays: {held:?}");
    assert!(names.is_empty(), "the name of the turn deleted stays: {names:?}");
}

/// What a sketch holds, counted.
#[derive(Clone, Copy, Debug)]
struct Held {
    figures: usize,
    curves: usize,
}

/// THE WIDTH OF AN ELLIPSE NAMED AND MADE A REFERENCE READS THE WIDTH IT STANDS AT, as the released box of an ellipse
/// gave each value it keeps its "ref." (`item_field_name`) and read a reference size off the ellipse: an ellipse laid
/// about (0, 40) to (20, 40) through (0, 50), reopened by a double click on its rim, its width named "ew" and its "ref."
/// pressed, Enter - reopened, the "ref." of the width stands on, its place stands empty and the name reads twice the
/// major semi-axis the ellipse stands at (the reading after a move is the turn of a polygon's probe: a press on a point
/// of an ellipse takes no drag).
#[test]
fn the_width_of_an_ellipse_made_a_reference_reads_the_width_it_stands_at() {
    let mut driver = start("ref-ellipse-width");
    Fixture::LineInSketch.build(&mut driver).expect("a line in a sketch");
    let ellipse = driver.tool("sketch", code!("ellipse")).expect("the ellipse tool");
    driver.take(&ellipse).expect("taken");
    for at in [Point2 { x: 0.0, y: 40.0 }, Point2 { x: 20.0, y: 40.0 }, Point2 { x: 0.0, y: 50.0 }] {
        driver.click_aim(&Aim::Sheet(at)).expect("a click of the ellipse");
    }
    driver.put_down().expect("put down");
    let rim = driver.aim(&Aim::Sheet(Point2 { x: 14.142_136, y: 47.071_068 })).expect("the rim on screen");
    let reopen = |driver: &mut Driver| {
        driver.double_click(rim).expect("the rim reopens the ellipse");
        driver.settle().expect("settled");
    };
    reopen(&mut driver);
    let width = qymcad_tool::FieldKey::of(code!("width"));
    driver.name_field(&width, "ew").expect("the width named");
    let caption = driver.say(key!("sk-width"));
    let made = reference_of(&mut driver, &caption).and_then(|node| node.bounds);
    driver.click(made.expect("the width has no \"ref.\" in its row").center()).expect("the ref. pressed");
    driver.settle().expect("settled");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.put_down().expect("put down");
    reopen(&mut driver);
    let again = reference_of(&mut driver, &caption).and_then(|node| node.ticked);
    driver.put_down().expect("put down");
    let read = named_reads(&driver, "ew");
    let stands = ellipse_width(&driver);
    let held = driver
        .harness()
        .read(|read| {
            let sketch = read.doc().sketches().iter().next()?;
            sketch.entities.iter().find_map(|entity| match &entity.kind {
                EntityKind::Ellipse { values, .. } => Some(values.width.is_none()),
                EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Spline { .. } => {
                    None
                }
            })
        })
        .flatten();
    driver.quit();
    assert_eq!(again, Some(qymcad_settings::Switched::On), "the \"ref.\" of the width reopened");
    assert_eq!(held, Some(true), "GUARD: the width stands as a reference, its place empty");
    let follows = read.zip(stands).is_some_and(|(read, stands)| (read - stands).abs() < 1e-6);
    assert!(follows, "the ellipse stands {stands:?} wide, the name ew reads {read:?}");
}

/// Twice the major semi-axis of the first ellipse of the open sketch.
fn ellipse_width(driver: &Driver) -> Option<f64> {
    driver
        .harness()
        .read(|read| {
            let sketch = read.doc().sketches().iter().next()?;
            let at = |point| sketch.point_at(point);
            sketch.entities.iter().find_map(|entity| match &entity.kind {
                EntityKind::Ellipse { frame, .. } => Some(2.0 * at(frame.centre)?.distance(at(frame.major)?)),
                EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Spline { .. } => {
                    None
                }
            })
        })
        .flatten()
}
