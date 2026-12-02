//! THE SHAPES OF A SKETCH WORKED BY HAND AS THE RELEASED SKETCH WORKED THEM: a rectangle led by its centre goes whole
//! with it, an ellipse made level turns whole about its centre, a polygon refuses a corner on its centre and keeps the
//! centre, a constraint met only by shrinking a line to a point is refused with the points kept, a way of drawing
//! chosen lets go of the points clicked under the way before.

use qymcad_doc::{EntityKind, Id, SketchPointRec};
use qymcad_harness::{Button, DragPath, Driver, Fixture};
use qymcad_math::Point2;
use qymcad_tool::{Aim, ChoiceKey, ModeIs, ModeKey, code};

use super::open_sketch;
use crate::start;

/// Where every point of the open sketch stands, by its id.
fn points(driver: &mut Driver) -> Vec<Standing> {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            read.doc().sketch(sketch).map(|held| held.points.iter().map(|p| Standing { id: p.id, at: p.at }).collect())
        })
        .flatten()
        .unwrap_or_default()
}

/// A point of the sketch and where it stands.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Standing {
    id: Id<SketchPointRec>,
    at: Point2,
}

/// The words of the last few messages the program said.
fn said(driver: &Driver) -> Vec<String> {
    driver.harness().told().into_iter().rev().take(8).map(|told| told.words).collect()
}

/// A RECTANGLE LED BY ITS CENTRE GOES WHOLE WITH IT: a rectangle drawn from (10, 40) to (50, 70), held by nothing, its
/// centre (30, 55) pressed with nothing in hand and led 12 mm right in 30 small steps - every corner stands 12 mm right
/// of where it stood.
#[test]
fn a_rectangle_led_by_its_centre_goes_whole_with_it() {
    let mut driver = start("rectangle-by-centre");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let tool = driver.tool("sketch", code!("rect")).expect("the rectangle tool");
    driver.take(&tool).expect("taken");
    for at in [Point2 { x: 10.0, y: 40.0 }, Point2 { x: 50.0, y: 70.0 }] {
        driver.click_aim(&Aim::Sheet(at)).expect("a corner");
    }
    driver.put_down().expect("put down");
    let corners = [
        Point2 { x: 10.0, y: 40.0 },
        Point2 { x: 50.0, y: 40.0 },
        Point2 { x: 50.0, y: 70.0 },
        Point2 { x: 10.0, y: 70.0 },
    ];
    let from = driver.aim(&Aim::Sheet(Point2 { x: 30.0, y: 55.0 })).expect("on screen");
    let to = driver.aim(&Aim::Sheet(Point2 { x: 42.0, y: 55.0 })).expect("on screen");
    driver.drag(&DragPath { from, to, button: Button::Primary, steps: Some(30) }).expect("the drag");
    driver.settle().expect("settled");
    let now = points(&mut driver);
    driver.quit();
    let missing: Vec<Point2> = corners
        .iter()
        .map(|c| Point2 { x: c.x + 12.0, y: c.y })
        .filter(|wanted| !now.iter().any(|p| p.at.distance(*wanted) <= 0.05))
        .collect();
    assert!(missing.is_empty(), "no corner at {missing:?}; the points stand at {now:?}");
}

/// AN ELLIPSE MADE LEVEL TURNS WHOLE ABOUT ITS CENTRE: an ellipse about (0, 40), its major end at (20, 50), picked by its
/// rim and given Horizontal - the major end stands at (22.36, 40), the centre where it was.
#[test]
fn an_ellipse_made_level_turns_whole_about_its_centre() {
    let mut driver = start("ellipse-made-level");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let tool = driver.tool("sketch", code!("ellipse")).expect("the ellipse tool");
    driver.take(&tool).expect("taken");
    for at in [Point2 { x: 0.0, y: 40.0 }, Point2 { x: 20.0, y: 50.0 }, Point2 { x: -2.0, y: 44.0 }] {
        driver.click_aim(&Aim::Sheet(at)).expect("a click of the ellipse");
    }
    driver.put_down().expect("put down");
    let rim = driver.on_curve(Point2 { x: -20.0, y: 30.0 }).expect("the far side of the ellipse");
    driver.click_aim(&Aim::Sheet(rim)).expect("the ellipse picked");
    driver.run_named("sketch", code!("con-horizontal")).expect("Horizontal");
    driver.settle().expect("settled");
    let sketch = open_sketch(&mut driver);
    let frame = driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch)?;
            held.entities.iter().find_map(|entity| match &entity.kind {
                EntityKind::Ellipse { frame, .. } => {
                    Some([held.points.get(frame.centre)?.at, held.points.get(frame.major)?.at])
                }
                EntityKind::Line(_) | EntityKind::Arc(_) | EntityKind::Circle { .. } | EntityKind::Spline { .. } => {
                    None
                }
            })
        })
        .flatten();
    let told = said(&driver);
    driver.quit();
    let Some([centre, major]) = frame else { panic!("no ellipse; said {told:?}") };
    let wanted = Point2 { x: 0.0 + 500.0_f64.sqrt(), y: 40.0 };
    assert!(
        centre.distance(Point2 { x: 0.0, y: 40.0 }) <= 1e-6 && major.distance(wanted) <= 1e-3,
        "the centre at {centre:?}, the major end at {major:?}, not {wanted:?}; said {told:?}"
    );
}

/// A CORNER OF A POLYGON CLICKED ON ITS CENTRE IS REFUSED AND THE CENTRE KEPT: the polygon tool's centre clicked at
/// (0, 40), the corner clicked there too - refused in the released words and nothing laid; the next click at (10, 40)
/// lays the polygon about (0, 40).
#[test]
fn a_corner_of_a_polygon_clicked_on_its_centre_is_refused_and_the_centre_kept() {
    let mut driver = start("polygon-corner-on-centre");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let before = points(&mut driver).len();
    let tool = driver.tool("sketch", code!("polygon")).expect("the polygon tool");
    driver.take(&tool).expect("taken");
    let centre = Point2 { x: 0.0, y: 40.0 };
    driver.click_aim(&Aim::Sheet(centre)).expect("the centre");
    driver.click_aim(&Aim::Sheet(centre)).expect("the corner on the centre");
    let refused = said(&driver);
    let after_refusal = points(&mut driver).len();
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 40.0 })).expect("the corner");
    driver.settle().expect("settled");
    let laid = points(&mut driver);
    let words = driver.say(qymcad_phrase::key!("sk-polygon-no-size"));
    driver.quit();
    assert!(refused.contains(&words), "the corner on the centre said {refused:?}, not {words:?}");
    assert_eq!(after_refusal, before, "the refused corner laid points");
    let corner = laid.iter().any(|p| p.at.distance(Point2 { x: 10.0, y: 40.0 }) <= 1e-6);
    let about = laid.iter().any(|p| p.at.distance(centre) <= 1e-6);
    assert!(corner && about, "the polygon about the centre kept: {laid:?}");
}

/// A CONSTRAINT MET ONLY BY SHRINKING A LINE TO A POINT IS REFUSED, THE POINTS KEPT: a sloping line from (20, 40) to
/// (30, 55), held by nothing, made Vertical, then given Horizontal - refused in the released words, the line standing
/// upright as it stood.
#[test]
fn a_constraint_met_only_by_shrinking_a_line_is_refused_and_the_points_kept() {
    let mut driver = start("constraint-shrinks");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    super::chain(&mut driver, &[Point2 { x: 20.0, y: 40.0 }, Point2 { x: 30.0, y: 55.0 }]);
    let pick = |driver: &mut Driver| {
        driver.clear_selection().expect("nothing selected");
        let on = driver.on_curve(Point2 { x: 24.0, y: 47.0 }).expect("a place on the sloping line");
        driver.click_aim(&Aim::Sheet(on)).expect("the line picked");
    };
    pick(&mut driver);
    driver.run_named("sketch", code!("con-vertical")).expect("Vertical");
    driver.settle().expect("settled");
    let upright = points(&mut driver);
    pick(&mut driver);
    driver.run_named("sketch", code!("con-horizontal")).expect("Horizontal");
    driver.settle().expect("settled");
    let after = points(&mut driver);
    let told = said(&driver);
    let words = driver.say(qymcad_phrase::key!("sk-constraint-shrinks"));
    driver.quit();
    assert!(told.contains(&words), "Horizontal on the line {upright:?} said {told:?}, not {words:?}");
    assert_eq!(upright, after, "the points moved");
}

/// The corners of the one rectangle of the open sketch, in the order the figure keeps them, and its lines.
fn rectangle(driver: &mut Driver) -> Option<Laid> {
    let sketch = open_sketch(driver);
    driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch)?;
            let figure = held.figures.iter().find_map(|f| {
                if let qymcad_doc::FigureShape::Rectangle(frame) = &f.shape { Some(frame.corners) } else { None }
            })?;
            let corners = [figure.first, figure.second, figure.third, figure.fourth];
            let at: Option<Vec<Point2>> = corners.iter().map(|c| held.point_at(*c)).collect();
            let lines = held.entities.iter().filter(|e| matches!(e.kind, EntityKind::Line(_))).map(|e| e.id).collect();
            Some(Laid { corners: corners.to_vec(), at: at?, lines })
        })
        .flatten()
}

/// A rectangle as the sketch holds it: its corner points, where they stand, and the lines of the sketch.
#[derive(Clone, Debug, PartialEq)]
struct Laid {
    corners: Vec<Id<SketchPointRec>>,
    at: Vec<Point2>,
    lines: Vec<Id<qymcad_doc::EntityRec>>,
}

/// A WIDTH TYPED IN THE BOX OF A RECTANGLE MOVES THE SAME LINES AND POINTS, ITS TIES HELD: the rectangle drawn from the
/// origin to (40, 30), 55 typed for its width in its box and Enter - the same four corners and lines, the first corner
/// still on the origin, 55 wide and 30 high.
#[test]
fn a_width_typed_in_the_box_of_a_rectangle_moves_the_same_lines_and_points() {
    let mut driver = start("rectangle-typed");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let tool = driver.tool("sketch", code!("rect")).expect("the rectangle tool");
    driver.take(&tool).expect("taken");
    for at in [Point2 { x: 0.0, y: 0.0 }, Point2 { x: 40.0, y: 30.0 }] {
        driver.click_aim(&Aim::Sheet(at)).expect("a corner");
    }
    let laid = rectangle(&mut driver);
    driver.type_field(&qymcad_tool::FieldKey::of(code!("width")), "55").expect("the width typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.put_down().expect("put down");
    let typed = rectangle(&mut driver);
    driver.quit();
    let laid = laid.expect("the rectangle laid");
    let typed = typed.expect("the rectangle typed");
    assert_eq!(laid.corners, typed.corners, "the corners are new ones");
    assert_eq!(laid.lines, typed.lines, "the lines are new ones");
    let xs: Vec<f64> = typed.at.iter().map(|p| p.x).collect();
    let ys: Vec<f64> = typed.at.iter().map(|p| p.y).collect();
    let wide = xs.iter().copied().fold(f64::MIN, f64::max) - xs.iter().copied().fold(f64::MAX, f64::min);
    let high = ys.iter().copied().fold(f64::MIN, f64::max) - ys.iter().copied().fold(f64::MAX, f64::min);
    let on_origin = typed.at.iter().any(|p| p.distance(Point2 { x: 0.0, y: 0.0 }) <= 1e-6);
    assert!(
        (wide - 55.0).abs() <= 1e-6 && (high - 30.0).abs() <= 1e-6 && on_origin,
        "typed 55 wide the rectangle stands at {:?}",
        typed.at
    );
}

/// AN ANGLE ON A SIDE OF A RECTANGLE TURNS IT: a rectangle from (10, 40) to (50, 70), the angle tool on its bottom side
/// and the Y axis of the sheet, 30 typed and Enter - the rectangle stands turned 30 deg,
/// still square at its corners, its sides 40 x 15.04 as the released solve left them.
#[test]
fn an_angle_on_a_side_of_a_rectangle_turns_it() {
    let mut driver = start("rectangle-turned");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let tool = driver.tool("sketch", code!("rect")).expect("the rectangle tool");
    driver.take(&tool).expect("taken");
    for at in [Point2 { x: 10.0, y: 40.0 }, Point2 { x: 50.0, y: 70.0 }] {
        driver.click_aim(&Aim::Sheet(at)).expect("a corner");
    }
    driver.put_down().expect("put down");
    let angle = driver.tool("sketch", code!("dim-angle")).expect("the angle tool");
    driver.take(&angle).expect("taken");
    for at in [Point2 { x: 30.0, y: 40.0 }, Point2 { x: 0.0, y: -28.0 }, Point2 { x: 20.0, y: 20.0 }] {
        driver.click_aim(&Aim::Sheet(at)).expect("a click");
    }
    driver.type_field(&qymcad_tool::FieldKey::of(code!("value")), "30").expect("30 typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    driver.put_down().expect("put down");
    let turned = rectangle(&mut driver);
    let told = said(&driver);
    driver.quit();
    let Some(turned) = turned else { panic!("no rectangle; said {told:?}") };
    let [a, b, c, ..] = turned.at[..] else { panic!("corners {:?}", turned.at) };
    let side = b - a;
    let next = c - b;
    let turn = side.heading().to_radians().to_degrees().rem_euclid(90.0);
    let square = side.dot(next).abs() <= 1e-6;
    assert!(
        ((turn - 30.0).abs() <= 1e-3 || (turn - 60.0).abs() <= 1e-3) && square,
        "the rectangle stands at {:?} (a side turned {turn} deg); said {told:?}",
        turned.at
    );
    // no dimension holds its sides: the solve leaves them as the released one did, 40.00 x 15.04 (the stand
    // `bench-old/src/bin/rect_turned`: "sides 40.0011 x 15.0407, the bottom turned -60 deg")
    let (long, short) = (side.length().max(next.length()), side.length().min(next.length()));
    assert!(
        (long - 40.0).abs() <= 0.01 && (short - 15.04).abs() <= 0.01,
        "the sides of the turned rectangle: {long:.4} x {short:.4}"
    );
}

/// ENTER IN THE BOX OF A POLYGON KEEPS ITS SIDES AND ITS TURN WITH THEIR DRIVERS: a polygon about (0, 40) to the corner
/// (10, 40), "4+1" typed for its sides and "15*2" for its turn, Enter - the polygon holds 5 sides and the record of the
/// polygon keeps both as typed, formulas and not numbers. Coverage of an equal outcome.
#[test]
fn enter_in_the_box_of_a_polygon_keeps_its_sides_and_turn_as_typed() {
    let mut driver = start("polygon-kept-as-typed");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let tool = driver.tool("sketch", code!("polygon")).expect("the polygon tool");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 0.0, y: 40.0 })).expect("the centre");
    driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 40.0 })).expect("the corner");
    driver.type_field(&qymcad_tool::FieldKey::of(code!("count")), "4+1").expect("the sides typed");
    driver.type_field(&qymcad_tool::FieldKey::of(code!("turn")), "15*2").expect("the turn typed");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let sketch = open_sketch(&mut driver);
    let kept = driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch)?;
            held.figures.iter().find_map(|figure| match &figure.shape {
                qymcad_doc::FigureShape::Polygon(frame) => Some((
                    figure.curves.len(),
                    format!("{:?}", frame.sides.input()),
                    format!("{:?}", frame.turn.as_ref().map(qymcad_doc::Value::input)),
                )),
                qymcad_doc::FigureShape::Rectangle(_) | qymcad_doc::FigureShape::Slot => None,
            })
        })
        .flatten();
    driver.quit();
    let Some((curves, sides, turn)) = kept else { panic!("no polygon laid") };
    assert!(sides.contains("4+1"), "the sides kept as {sides}");
    assert!(turn.contains("15*2"), "the turn kept as {turn}");
    // five sides and the construction circle
    assert_eq!(curves, 6, "the curves of the polygon");
}

/// ENTER IN THE BOX OF A SLOT LAYS A DIMENSION FOR EACH VALUE TYPED, AND NONE FOR ONE LEFT UNTOUCHED: a slot from (0, 40)
/// to (30, 40), 5 across, only "12" typed for its width - Enter lays one dimension, the width of 12, and leaves the
/// length free. Red before: the length laid too,
/// `["Literal(30.0)", "Literal(12.0)"]`.
#[test]
fn enter_in_the_box_of_a_slot_lays_only_the_sizes_typed() {
    let mut driver = start("slot-sizes-typed");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let tool = driver.tool("sketch", code!("slot")).expect("the slot tool");
    driver.take(&tool).expect("taken");
    for at in [Point2 { x: 0.0, y: 40.0 }, Point2 { x: 30.0, y: 40.0 }, Point2 { x: 15.0, y: 45.0 }] {
        driver.click_aim(&Aim::Sheet(at)).expect("a click of the slot");
    }
    driver.type_field(&qymcad_tool::FieldKey::of(code!("width")), "12").expect("the width typed");
    driver.enter().expect("Enter");
    driver.put_down().expect("put down");
    let sketch = open_sketch(&mut driver);
    let dimensions: Vec<String> = driver
        .harness()
        .read(|read| {
            let held = read.doc().sketch(sketch)?;
            Some(
                held.constraints
                    .iter()
                    .filter_map(|c| c.dimension().map(|d| format!("{:?}", d.value.input())))
                    .collect::<Vec<String>>(),
            )
        })
        .flatten()
        .unwrap_or_default();
    driver.quit();
    assert_eq!(dimensions.len(), 1, "the dimensions laid: {dimensions:?}");
    assert!(dimensions[0].contains("12"), "the dimension laid: {dimensions:?}");
}

/// A drawing tool, the way chosen after its first click.
struct WayChosen {
    /// The code of the tool.
    tool: &'static str,
    /// The way chosen.
    way: &'static str,
}

/// A WAY OF DRAWING CHOSEN STARTS THE SHAPE ANEW: a rectangle, a circle or an arc clicked once and given a way, the
/// one in force too, holds no point of the click before.
#[test]
fn a_way_of_drawing_chosen_lets_go_of_the_points_clicked_before() {
    let rows = [
        WayChosen { tool: "rect", way: "centre" },
        WayChosen { tool: "rect", way: "corners" },
        WayChosen { tool: "circle", way: "two-points" },
        WayChosen { tool: "arc", way: "three-points" },
    ];
    let mut wrong = Vec::new();
    for row in rows {
        let mut driver = start(&format!("way-chosen-{}-{}", row.tool, row.way));
        Fixture::LineInSketch.build(&mut driver).expect("the fixture");
        let tool = driver.tool("sketch", qymcad_tool::Code::new(row.tool).expect("a code")).expect("the tool");
        driver.take(&tool).expect("taken");
        driver.click_aim(&Aim::Sheet(Point2 { x: 10.0, y: 30.0 })).expect("a first click");
        let held = |driver: &Driver| driver.values_held();
        let clicked = held(&driver);
        let way = ModeIs { group: ModeKey::of(code!("mode")), choice: ChoiceKey::new(row.way).expect("a choice") };
        driver.set_mode(&way).expect("the way chosen");
        driver.settle().expect("settled");
        let chosen = held(&driver);
        if clicked != Some(1) || chosen != Some(0) {
            wrong.push(format!("{} {}: held {clicked:?} after the click, {chosen:?} after the way", row.tool, row.way));
        }
        driver.quit();
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Whether `points` run once round `centre` at one distance above zero and close, as a whole ring drawn about it does:
/// a half arc of the outline of a slot is no ring.
fn rings(points: &[qymcad_math::Point3], centre: Point2) -> bool {
    let flat = |p: &qymcad_math::Point3| Point2 { x: p.x, y: p.y };
    let far = |p: &qymcad_math::Point3| flat(p).distance(centre);
    let Some(first) = points.first() else { return false };
    let Some(last) = points.last() else { return false };
    let radius = far(first);
    let closes = flat(first).distance(flat(last)) < 1e-6;
    points.len() >= 8 && radius > 1e-6 && closes && points.iter().all(|p| (far(p) - radius).abs() < 1e-6)
}

/// AFTER THE AXIS OF A SLOT ITS ROUND ENDS FOLLOW THE POINTER, WHEREVER IT GOES: the slot tool, its ends clicked at
/// (0, 40) and (30, 40), the pointer resting beside the axis at (15, 45), past its end at (40, 42) and on the axis at
/// (15, 40) - each time the ghost holds a ring about each end, where the released slot drew its ends about the two
/// clicks; 8 typed as the width, the rings stand at radius 4 with the pointer beside the axis at (15, 45). Reported
/// behaviour: after the axis of a slot a line followed the pointer instead of a circle.
#[test]
fn after_the_axis_of_a_slot_its_round_ends_follow_the_pointer_wherever_it_goes() {
    let mut driver = start("slot-ghost-rings");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    let tool = driver.tool("sketch", code!("slot")).expect("the slot tool");
    driver.take(&tool).expect("taken");
    let ends = [Point2 { x: 0.0, y: 40.0 }, Point2 { x: 30.0, y: 40.0 }];
    for at in ends {
        driver.click_aim(&Aim::Sheet(at)).expect("an end of the slot");
    }
    let mut faults = Vec::new();
    let beside = Point2 { x: 15.0, y: 45.0 };
    for pointer in [beside, Point2 { x: 40.0, y: 42.0 }, Point2 { x: 15.0, y: 40.0 }] {
        let over = driver.aim(&Aim::Sheet(pointer)).expect("on screen");
        driver.rest_over(over);
        let ringed = driver
            .harness()
            .held(|held| {
                let lines: Vec<Vec<qymcad_math::Point3>> = held
                    .follow
                    .ghost()
                    .map(|ghost| {
                        ghost
                            .items
                            .iter()
                            .filter_map(|item| {
                                let qymcad_raster::Overlay::Lines { points, .. } = item else { return None };
                                Some(points.clone())
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                ends.iter().all(|end| lines.iter().any(|points| rings(points, *end)))
            })
            .unwrap_or_default();
        if !ringed {
            faults.push(format!("the pointer at {pointer:?}: no ring about each end of the slot"));
        }
    }
    driver.type_field(&qymcad_tool::FieldKey::of(code!("width")), "8").expect("the width typed");
    let over = driver.aim(&Aim::Sheet(beside)).expect("on screen");
    driver.rest_over(over);
    let radius = driver
        .harness()
        .held(|held| {
            held.follow.ghost().and_then(|ghost| {
                ghost.items.iter().find_map(|item| {
                    let qymcad_raster::Overlay::Lines { points, .. } = item else { return None };
                    let first = points.first()?;
                    rings(points, ends[0]).then(|| Point2 { x: first.x, y: first.y }.distance(ends[0]))
                })
            })
        })
        .flatten();
    if radius.is_none_or(|radius| (radius - 4.0).abs() > 1e-6) {
        faults.push(format!("8 typed as the width: the ring about the first end stands at radius {radius:?}"));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A third click of an ellipse and the minor semi-axis it sets.
struct ThirdClick {
    at: Point2,
    minor: f64,
}

/// THE THIRD CLICK OF AN ELLIPSE SETS ITS MINOR SEMI-AXIS BY ITS DISTANCE FROM THE MAJOR AXIS, wherever it stands, as
/// the ellipse of 0.1.1 took it: about (0, 40), the major end at (20, 40), a third click at (10, 48)
/// over the middle of the axis, at (30, 48) past its end and at (-30, 34) past the other end make ellipses of minor
/// semi-axes 8, 8 and 6. Reported behaviour: after two points, the pointer led along the line of the axis made no
/// ellipse.
#[test]
fn the_third_click_of_an_ellipse_sets_its_minor_semi_axis_by_its_distance_from_the_major_axis() {
    let rows = [
        ThirdClick { at: Point2 { x: 10.0, y: 48.0 }, minor: 8.0 },
        ThirdClick { at: Point2 { x: 30.0, y: 48.0 }, minor: 8.0 },
        ThirdClick { at: Point2 { x: -30.0, y: 34.0 }, minor: 6.0 },
    ];
    let mut faults = Vec::new();
    for (n, row) in rows.iter().enumerate() {
        let mut driver = start(&format!("ellipse-third-click-{n}"));
        Fixture::LineInSketch.build(&mut driver).expect("a sketch");
        let tool = driver.tool("sketch", code!("ellipse")).expect("the ellipse tool");
        driver.take(&tool).expect("taken");
        for at in [Point2 { x: 0.0, y: 40.0 }, Point2 { x: 20.0, y: 40.0 }, row.at] {
            driver.click_aim(&Aim::Sheet(at)).expect("a click of the ellipse");
        }
        driver.settle().expect("settled");
        let sketch = open_sketch(&mut driver);
        let minor = driver
            .harness()
            .read(|read| {
                let held = read.doc().sketch(sketch)?;
                held.entities.iter().find_map(|entity| match &entity.kind {
                    EntityKind::Ellipse { frame, .. } => {
                        Some(held.points.get(frame.minor)?.at.distance(held.points.get(frame.centre)?.at))
                    }
                    EntityKind::Line(_)
                    | EntityKind::Arc(_)
                    | EntityKind::Circle { .. }
                    | EntityKind::Spline { .. } => None,
                })
            })
            .flatten();
        let told = said(&driver);
        driver.quit();
        if !minor.is_some_and(|b| (b - row.minor).abs() <= 1e-6) {
            faults.push(format!("third click at {:?}: minor {minor:?}, not {}; said {told:?}", row.at, row.minor));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The lines of the freedom a probe read, and the words of a sketch fully defined.
struct Freedom {
    lines: [Option<String>; 2],
    fully: String,
    /// The ties Horizontal the sketch holds.
    level: usize,
}

/// A POLYGON SIZED BY ITS DIMENSION WITH ITS CENTRE FIXED IS FULLY DEFINED: in a new sketch on XY, a hexagon drawn
/// about (20, 20) with a corner at (30, 20) - its size held by the dimension it is laid with - and its centre fixed:
/// the polygon keeps the turn it was drawn at, so the status line reads the sketch fully defined; a side then made
/// level takes that turn and the sketch stays fully defined, no tie argues. Reported behaviour: a polygon with its
/// dimension and its centre anchored stood yellow, not defined.
#[test]
fn a_polygon_sized_by_its_dimension_with_its_centre_fixed_is_fully_defined() {
    let mut driver = start("polygon-fully-defined");
    driver.new_document(qymcad_harness::NewDoc::Part).expect("a new part");
    let mut defined = None;
    crate::part_profile::sketch(&mut driver, crate::part_profile::PLANE_XY, |driver| {
        let tool = driver.tool("sketch", code!("polygon")).expect("the polygon tool");
        driver.take(&tool).expect("taken");
        for at in [Point2 { x: 20.0, y: 20.0 }, Point2 { x: 30.0, y: 20.0 }] {
            driver.click_aim(&Aim::Sheet(at)).expect("a click of the polygon");
        }
        driver.put_down().expect("put down");
        driver.settle().expect("settled");
        driver.run_named("sketch", code!("con-fix")).expect("Fix");
        driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 20.0 })).expect("the centre clicked");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let line_of = |driver: &Driver| {
            driver
                .harness()
                .seen()
                .nodes
                .iter()
                .filter_map(|node| qymcad_harness::words_of(node).map(str::to_owned))
                .find(|words| words.contains("Degrees of freedom"))
        };
        let fixed = line_of(driver);
        // a side made level by the person: the polygon gives its drawn turn to the tie and stays defined
        driver.click_aim(&Aim::Sheet(Point2 { x: 27.5, y: 24.33 })).expect("a side clicked");
        driver.run_named("sketch", code!("con-horizontal")).expect("Horizontal");
        driver.settle().expect("settled");
        let fully = driver.say(qymcad_phrase::key!("dof-fully-defined"));
        let sketch = open_sketch(driver);
        let level = driver
            .harness()
            .read(|read| {
                read.doc().sketch(sketch).map_or(0, |held| {
                    held.constraints
                        .iter()
                        .filter(|c| matches!(c.kind, qymcad_doc::ConstraintKind::Horizontal { .. }))
                        .count()
                })
            })
            .unwrap_or(0);
        defined = Some(Freedom { lines: [fixed, line_of(driver)], fully, level });
    });
    driver.quit();
    let Some(Freedom { lines, fully, level }) = defined else { panic!("the sketch was not drawn") };
    assert!(
        level == 1 && lines.iter().all(|line| line.as_deref().is_some_and(|words| words.contains(&fully))),
        "the line of the freedom with the centre fixed, then a side made level: {lines:?}; {level} ties Horizontal laid"
    );
}
