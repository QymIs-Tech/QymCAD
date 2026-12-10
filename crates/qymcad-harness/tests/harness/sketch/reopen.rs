//! A DOUBLE CLICK ON A SHAPE OPENS THE BOX OF THAT SHAPE: its own sizes and nothing of another shape - a circle its
//! diameter, an arc its radius, a polygon its sides, radius and turn - whatever else stands on its rim.
//!
//! Reported behaviour: a circle a line ended on, or a circle left with the ends of a trimmed line on it, opened the box
//! of a polygon, with a field of the number of sides. The released window took a circle with any point held on its rim
//! for the circle of a polygon (`popups.rs`, `is_poly_rim`: a `PointOnCircle` about its centre); measured on the
//! released window (stand `the_box_a_double_click_opens_on_each_shape`): the circle a line ends on opened "R 10",
//! "Angle 0" and "Sides 6". Here a polygon is a figure of its own record, and only its curves open it.

use qymcad_harness::{Driver, Fixture, ToolUse};
use qymcad_math::Point2;
use qymcad_tool::{Aim, ChoiceKey, Code, FieldKey, ModeIs, ModeKey, code};

use crate::start;

/// A shape drawn by a tool in one of its ways.
struct Drawn {
    /// The tool.
    tool: Code,
    /// The way, when not the first.
    way: Option<&'static str>,
    /// Its clicks on the sheet.
    clicks: Vec<Point2>,
    /// Where the pointer is carried before the last click: the way an arc about a centre is swept.
    swept: Vec<Point2>,
}

/// A trim click after the drawing: the part of a curve it cuts away.
struct Trimmed {
    /// Where the trim tool is clicked.
    at: Point2,
}

/// A case: what is drawn beside the line of the fixture (y = 0, x from -20 to 20), what is trimmed, where the double
/// click lands, and the fields the box must show, in order.
struct Case {
    /// What the case is.
    name: &'static str,
    /// What is drawn, in order.
    drawn: Vec<Drawn>,
    /// What is trimmed after.
    trimmed: Option<Trimmed>,
    /// A point of the curve double-clicked.
    at: Point2,
    /// The tool the double click must put in hand.
    tool: Code,
    /// The fields its box must show, in order.
    fields: &'static [&'static str],
}

/// What a double click put in hand: the tool and the fields its box shows.
struct Opened {
    /// The tool.
    tool: Code,
    /// The fields shown, in order.
    fields: Vec<String>,
}

/// A circle about (0, 40) of radius 10.
fn circle() -> Drawn {
    Drawn {
        tool: code!("circle"),
        way: None,
        clicks: vec![Point2 { x: 0.0, y: 40.0 }, Point2 { x: 10.0, y: 40.0 }],
        swept: Vec::new(),
    }
}

/// The upper half of the arc of radius 10 about `centre`, by the way about a centre: the centre, the start 10 to its
/// right, the pointer carried over the top, the end 10 to its left - the way the pointer swept is the way the arc
/// goes.
fn half_over(centre: Point2) -> Drawn {
    let on = |deg: f64| {
        let turn = qymcad_math::Angle::degrees(deg);
        Point2 { x: centre.x + 10.0 * turn.cos(), y: centre.y + 10.0 * turn.sin() }
    };
    Drawn {
        tool: code!("arc"),
        way: None,
        clicks: vec![centre, on(0.0), on(180.0)],
        swept: vec![on(45.0), on(90.0), on(135.0)],
    }
}

/// A line by its clicks.
fn line(clicks: Vec<Point2>) -> Drawn {
    Drawn { tool: code!("line"), way: None, clicks, swept: Vec::new() }
}

/// A shape by the first way of its tool.
fn shape(tool: Code, clicks: Vec<Point2>) -> Drawn {
    Drawn { tool, way: None, clicks, swept: Vec::new() }
}

/// The fields the box of an arc shows: its radius, the coordinates of its centre and the angles of its ends.
pub(crate) const ARC_FIELDS: &[&str] = &["radius", "centre-x", "centre-y", "start-angle", "end-angle"];

/// A round case: what is drawn and trimmed, a circle's top double-clicked, an arc 45 deg off its middle. The radius
/// an Enter lays on an arc runs its leader through the middle of the arc, so a second double click there takes the
/// dimension; 45 deg off it the arc is 7.9 mm (31 px at the 4 px/mm the sheet opens at) clear of that leader.
fn round(name: &'static str, drawn: Vec<Drawn>, trimmed: Option<Trimmed>, tool: Code) -> Case {
    let circle = tool == code!("circle");
    let fields: &[&str] = if circle { &["diameter"] } else { ARC_FIELDS };
    let at = if circle { Point2 { x: 0.0, y: 50.0 } } else { Point2 { x: 7.071, y: 47.071 } };
    Case { name, drawn, trimmed, at, tool, fields }
}

fn every_case() -> Vec<Case> {
    let across = || vec![Point2 { x: -30.0, y: 40.0 }, Point2 { x: 30.0, y: 40.0 }];
    vec![
        round("a free circle", vec![circle()], None, code!("circle")),
        round(
            "a circle a line ends on",
            vec![circle(), line(vec![Point2 { x: 30.0, y: 70.0 }, Point2 { x: 10.0, y: 40.0 }])],
            None,
            code!("circle"),
        ),
        round(
            "a circle a trimmed line ends on",
            vec![circle(), line(across())],
            Some(Trimmed { at: Point2 { x: -25.0, y: 40.0 } }),
            code!("circle"),
        ),
        round(
            "a circle trimmed into an arc",
            vec![circle(), line(across())],
            Some(Trimmed { at: Point2 { x: 0.0, y: 30.0 } }),
            code!("arc"),
        ),
        round("an arc by its centre", vec![half_over(Point2 { x: 0.0, y: 40.0 })], None, code!("arc")),
        round(
            "an arc by three points",
            vec![Drawn {
                tool: code!("arc"),
                way: Some("three-points"),
                // the start, the end, then a point on the arc
                clicks: vec![Point2 { x: -10.0, y: 40.0 }, Point2 { x: 10.0, y: 40.0 }, Point2 { x: 0.0, y: 50.0 }],
                swept: Vec::new(),
            }],
            None,
            code!("arc"),
        ),
        Case {
            name: "an arc leaving the end of the line",
            drawn: vec![Drawn {
                tool: code!("arc"),
                way: Some("tangent"),
                clicks: vec![Point2 { x: 20.0, y: 0.0 }, Point2 { x: 40.0, y: 20.0 }],
                swept: Vec::new(),
            }],
            trimmed: None,
            // the arc about (20, 20) of radius 20, 22.5 deg before its middle: clear of the leader of its radius
            at: Point2 { x: 27.654, y: 1.522 },
            tool: code!("arc"),
            fields: ARC_FIELDS,
        },
        Case {
            name: "an ellipse",
            drawn: vec![shape(
                code!("ellipse"),
                vec![Point2 { x: 0.0, y: 40.0 }, Point2 { x: 20.0, y: 40.0 }, Point2 { x: 0.0, y: 50.0 }],
            )],
            trimmed: None,
            at: Point2 { x: 14.142, y: 47.071 },
            tool: code!("ellipse"),
            fields: &["width", "height", "turn"],
        },
        Case {
            name: "a polygon",
            drawn: vec![shape(code!("polygon"), vec![Point2 { x: 0.0, y: 40.0 }, Point2 { x: 15.0, y: 40.0 }])],
            trimmed: None,
            at: Point2 { x: 11.25, y: 46.495 },
            tool: code!("polygon"),
            fields: &["count", "radius", "turn"],
        },
        Case {
            name: "the circle of a polygon",
            drawn: vec![shape(code!("polygon"), vec![Point2 { x: 0.0, y: 40.0 }, Point2 { x: 30.0, y: 40.0 }])],
            trimmed: None,
            // its circle of radius 30 at 30 deg, 4.02 off the side the corners at 0 and 60 deg bound: at radius 15 the
            // 2.01 between them was under the 2 px a curve of construction yields to geometry, and the side was taken
            at: Point2 { x: 25.981, y: 55.0 },
            tool: code!("polygon"),
            fields: &["count", "radius", "turn"],
        },
        Case {
            name: "a rectangle",
            drawn: vec![shape(code!("rect"), vec![Point2 { x: 0.0, y: 30.0 }, Point2 { x: 40.0, y: 60.0 }])],
            trimmed: None,
            at: Point2 { x: 20.0, y: 30.0 },
            tool: code!("rect"),
            fields: &["width", "height"],
        },
        Case {
            name: "a slot",
            drawn: vec![shape(
                code!("slot"),
                vec![Point2 { x: 0.0, y: 40.0 }, Point2 { x: 40.0, y: 40.0 }, Point2 { x: 20.0, y: 45.0 }],
            )],
            trimmed: None,
            at: Point2 { x: 20.0, y: 45.0 },
            tool: code!("slot"),
            fields: &["width", "length"],
        },
    ]
}

/// The shapes of a case drawn and trimmed, every tool put down.
fn lay(driver: &mut Driver, case: &Case) {
    for drawn in &case.drawn {
        let tool = driver.tool("sketch", drawn.tool.clone()).expect("the tool");
        if !drawn.swept.is_empty()
            && let [first @ .., last] = drawn.clicks.as_slice()
        {
            driver.take(&tool).expect("taken");
            for at in first {
                driver.click_aim(&Aim::Sheet(*at)).expect("a click");
            }
            for at in &drawn.swept {
                let on = driver.aim(&Aim::Sheet(*at)).expect("on screen");
                driver.move_to(on);
                driver.settle().expect("settled");
            }
            driver.click_aim(&Aim::Sheet(*last)).expect("the last click");
            driver.put_down().expect("put down");
            continue;
        }
        let mut using = ToolUse::drawn(tool, drawn.clicks.iter().copied().map(Aim::Sheet).collect());
        if let Some(way) = drawn.way {
            using.modes =
                vec![ModeIs { group: ModeKey::of(code!("mode")), choice: ChoiceKey::new(way).expect("a choice") }];
        }
        driver.use_tool(&using).expect("drawn");
        driver.put_down().expect("put down");
    }
    if let Some(trimmed) = &case.trimmed {
        let trim = driver.tool("sketch", code!("trim")).expect("the trim tool");
        driver.take(&trim).expect("taken");
        driver.click_aim(&Aim::OnCurve(trimmed.at)).expect("the trim click");
        driver.settle().expect("settled");
        driver.put_down().expect("put down");
    }
}

#[test]
fn a_double_click_on_every_shape_opens_its_own_sizes_only() {
    let mut wrong = Vec::new();
    for case in every_case() {
        let mut driver = start("reopen-own-box");
        Fixture::LineInSketch.build(&mut driver).expect("the fixture");
        lay(&mut driver, &case);
        let place = driver.aim(&Aim::OnCurve(case.at)).expect("the curve on screen");
        driver.double_click(place).expect("the double click");
        driver.settle().expect("settled");
        match opened(&driver) {
            Some(opened) if opened.tool == case.tool && opened.fields == case.fields => {}
            Some(opened) => wrong.push(format!(
                "{}: opened {} {:?}, wanted {} {:?}",
                case.name,
                opened.tool.as_str(),
                opened.fields,
                case.tool.as_str(),
                case.fields
            )),
            None => wrong.push(format!("{}: the double click opened nothing", case.name)),
        }
        driver.quit();
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The first field of a box and the text it shows.
struct FirstField {
    /// The field.
    key: FieldKey,
    /// Its text.
    text: String,
}

/// What a double click put in hand, read from the harness: the tool and the fields its box shows.
fn opened(driver: &Driver) -> Option<Opened> {
    driver.harness().held(|held| Opened {
        tool: held.spec.id.tool.clone(),
        fields: held.shown_fields().iter().map(|f| f.key.as_str().to_owned()).collect(),
    })
}

/// ENTER IN A BOX A DOUBLE CLICK OPENED, A VALUE TYPED, CLOSES THE BOX AND LEAVES NOTHING IN HAND, so the next double
/// click on a shape reopens that shape instead of being taken as the clicks of a drawing tool. Measured on the released
/// window (stand `a_box_reopened_by_a_double_click_and_its_enter`): a rectangle's side double-clicked with nothing in
/// hand opened Width 40 and Height 30, 50 typed and Enter laid the width, closed the box and left the arrow in hand; a
/// double click on the side of a second rectangle then opened its Width and Height. Every shape of the table: its first
/// field typed back as a formula of the value it holds, Enter, then the same place double-clicked again.
#[test]
fn enter_in_a_box_a_double_click_opened_leaves_nothing_in_hand_and_the_next_double_click_reopens() {
    let mut wrong = Vec::new();
    for case in every_case() {
        let mut driver = start("reopen-enter-again");
        Fixture::LineInSketch.build(&mut driver).expect("the fixture");
        lay(&mut driver, &case);
        let place = driver.aim(&Aim::OnCurve(case.at)).expect("the curve on screen");
        driver.double_click(place).expect("the double click");
        driver.settle().expect("settled");
        let first = driver.harness().held(|held| {
            held.shown_fields().first().and_then(|field| {
                held.state
                    .fields
                    .get(&field.key)
                    .map(|entry| FirstField { key: field.key.clone(), text: entry.text.clone() })
            })
        });
        let Some(Some(first)) = first.filter(|_| opened(&driver).is_some_and(|o| o.tool == case.tool)) else {
            wrong.push(format!("{}: the first double click opened no box of {}", case.name, case.tool.as_str()));
            driver.quit();
            continue;
        };
        // typed as a formula of the same value: a value typed, the shape where it stands
        driver.type_field(&first.key, &format!("{}*1", first.text)).expect("the first field typed back");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        if let Some(tool) = driver.tool_in_hand() {
            wrong.push(format!("{}: Enter left {} in hand", case.name, tool.tool.as_str()));
        }
        driver.double_click(place).expect("the second double click");
        driver.settle().expect("settled");
        match opened(&driver) {
            Some(again) if again.tool == case.tool && again.fields == case.fields => {}
            Some(again) => wrong.push(format!(
                "{}: the second double click opened {} {:?}",
                case.name,
                again.tool.as_str(),
                again.fields
            )),
            None => wrong.push(format!("{}: the second double click opened nothing", case.name)),
        }
        driver.quit();
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A CLICK BESIDE THE BOX OF A SHAPE REOPENED DRAWS NOTHING: the rectangle's side double-clicked with nothing in hand,
/// its box open; a click on the empty sheet far from it closes the box and puts the tool down, no new rectangle begun.
/// The released window reopened a shape with the arrow in hand. Reported behaviour: after a double click on a shape, a
/// click anywhere began drawing a new shape.
#[test]
fn a_click_beside_the_box_of_a_shape_reopened_draws_nothing() {
    let mut driver = start("click-beside-reopened");
    Fixture::RectangleInSketch.build(&mut driver).expect("the rectangle");
    let side = driver.aim(&Aim::Sheet(Point2 { x: 20.0, y: 0.0 })).expect("the side on screen");
    driver.double_click(side).expect("the side double-clicked");
    driver.settle().expect("settled");
    let reopened = driver.tool_in_hand().map(|id| id.tool.as_str().to_owned());
    driver.click_aim(&Aim::Sheet(Point2 { x: 120.0, y: 90.0 })).expect("the empty sheet clicked");
    driver.settle().expect("settled");
    let after = driver.tool_in_hand().map(|id| id.tool.as_str().to_owned());
    driver.quit();
    assert_eq!(reopened.as_deref(), Some("rect"), "the double click reopens the rectangle");
    assert_eq!(after, None, "the click beside the box closes it, no rectangle begun");
}

/// A field of the box of an arc and the number it shows.
struct Shown {
    /// The field.
    key: &'static str,
    /// The number it shows.
    want: f64,
}

/// The arc about (20, 60) of radius 10 from (30, 60) to (10, 60), clear of the axes and of the line of the sketch,
/// double-clicked 45 deg off its middle: its box open.
fn arc_box_open(driver: &mut Driver) {
    let drawn = half_over(Point2 { x: 20.0, y: 60.0 });
    let at = Point2 { x: 27.071, y: 67.071 };
    let case = Case {
        name: "an arc off the axes",
        drawn: vec![drawn],
        trimmed: None,
        at,
        tool: code!("arc"),
        fields: ARC_FIELDS,
    };
    lay(driver, &case);
    let place = driver.aim(&Aim::OnCurve(case.at)).expect("the arc on screen");
    driver.double_click(place).expect("the double click");
    driver.settle().expect("settled");
}

/// AN ARC IS PLACED FROM ITS OWN BOX: the arc about (20, 60) of radius 10 from (30, 60) to (10, 60), clear of the axes
/// and of the line of the sketch, double-clicked 45 deg off its middle opens its box with its radius, the coordinates
/// of its centre and the angles of its ends (0 and 180 deg); 35 typed as the X of the centre and Enter, the arc stands
/// about (35, 60), from (45, 60) to (25, 60), its radius and its angles as they were. An arc whose centre a tie holds
/// on an axis keeps it there: the tie holds, as the solve of the sketch holds every tie.
#[test]
fn an_arc_is_placed_from_its_own_box() {
    let mut driver = start("reopen-arc-placed");
    Fixture::LineInSketch.build(&mut driver).expect("the fixture");
    arc_box_open(&mut driver);
    let rows = [
        Shown { key: "centre-x", want: 20.0 },
        Shown { key: "centre-y", want: 60.0 },
        Shown { key: "start-angle", want: 0.0 },
        Shown { key: "end-angle", want: 180.0 },
    ];
    let mut faults = Vec::new();
    for row in &rows {
        let text = driver
            .harness()
            .held(|held| held.state.fields.get(&FieldKey::new(row.key).expect("a key")).map(|e| e.text.clone()))
            .flatten();
        if text.as_deref().and_then(|t| t.trim().parse::<f64>().ok()).is_none_or(|got| (got - row.want).abs() > 1e-6) {
            faults.push(format!("{} shows {text:?}, wanted {}", row.key, row.want));
        }
    }
    driver.type_field(&FieldKey::new("centre-x").expect("a key"), "35").expect("the X of the centre typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let placed = super::arcs(&mut driver);
    driver.quit();
    let near = |got: Point2, want: Point2| got.distance(want) < 1e-6;
    let stands = placed.first().is_some_and(|arc| {
        near(arc.centre, Point2 { x: 35.0, y: 60.0 })
            && near(arc.start, Point2 { x: 45.0, y: 60.0 })
            && near(arc.end, Point2 { x: 25.0, y: 60.0 })
    });
    if placed.len() != 1 || !stands {
        let start = placed.first().map(|arc| arc.start);
        let end = placed.first().map(|arc| arc.end);
        faults.push(format!("the arc runs from {start:?} to {end:?}, wanted (45, 60) to (25, 60) about (35, 60)"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// AN ARC THE TIES HOLD IS NOT PLACED AGAINST THEM, AND THE BOX SAYS SO: the arc about (0, 40) drawn with its centre on
/// the Y axis, the axis holds the centre; 20 typed as the X of the centre and Enter, the arc stays about (0, 40) and the
/// refusal says the constraints hold it elsewhere. Reported behaviour: the arc went back with nothing said.
#[test]
fn an_arc_the_ties_hold_is_not_placed_against_them_and_the_box_says_so() {
    let mut driver = start("reopen-arc-held");
    Fixture::LineInSketch.build(&mut driver).expect("the fixture");
    let drawn = half_over(Point2 { x: 0.0, y: 40.0 });
    let case = round("an arc on the axis", vec![drawn], None, code!("arc"));
    lay(&mut driver, &case);
    let place = driver.aim(&Aim::OnCurve(case.at)).expect("the arc on screen");
    driver.double_click(place).expect("the double click");
    driver.settle().expect("settled");
    let said = driver.harness().told_count();
    driver.type_field(&FieldKey::new("centre-x").expect("a key"), "20").expect("the X of the centre typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let refused: Vec<String> = driver
        .harness()
        .told_since(said)
        .iter()
        .filter(|told| told.tone == qymcad_phrase::Tone::Refusal)
        .map(|told| told.words.clone())
        .collect();
    let words = driver.say(qymcad_phrase::key!("sk-place-held"));
    let placed = super::arcs(&mut driver);
    driver.quit();
    let mut faults = Vec::new();
    if !refused.contains(&words) {
        faults.push(format!("the refusals said {refused:?}, not {words:?}"));
    }
    if !placed.first().is_some_and(|arc| arc.centre.distance(Point2 { x: 0.0, y: 40.0 }) < 1e-6) {
        faults.push(format!("the arc moved: {:?}", placed.first().map(|arc| arc.centre)));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// THE PIECES OF A CUT CIRCLE SHOW NO PLACE BY THE SIZE THEY SHARE: the circle about (0, 40) of radius 10 broken at its
/// top and at its bottom into two arcs on one centre; the right arc double-clicked shows its place, and its radius
/// typed, 12, lays a radius on the centre the two share; double-clicked again it opens that shared size and no field
/// of a place, as which of the two arcs the size is no field can tell.
#[test]
fn the_pieces_of_a_cut_circle_show_no_place() {
    let mut driver = start("reopen-arc-pieces");
    Fixture::LineInSketch.build(&mut driver).expect("the fixture");
    let case = round("a circle", vec![circle()], None, code!("circle"));
    lay(&mut driver, &case);
    let cut = driver.tool("sketch", code!("break")).expect("the break tool");
    driver.take(&cut).expect("taken");
    for at in [Point2 { x: 0.0, y: 50.0 }, Point2 { x: 0.0, y: 30.0 }] {
        driver.click_aim(&Aim::OnCurve(at)).expect("the circle broken");
        driver.settle().expect("settled");
    }
    driver.put_down().expect("put down");
    let pieces = super::arcs(&mut driver).len();
    let place = driver.aim(&Aim::OnCurve(Point2 { x: 10.0, y: 40.0 })).expect("the right arc on screen");
    driver.double_click(place).expect("the double click");
    driver.settle().expect("settled");
    let alone = opened(&driver).map(|o| o.fields);
    driver.type_field(&FieldKey::new("radius").expect("a key"), "12").expect("the radius typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    // 45 deg off the middle of the arc of radius 12, clear of the leader of its radius
    let again = driver.aim(&Aim::OnCurve(Point2 { x: 8.485, y: 48.485 })).expect("the right arc on screen");
    driver.double_click(again).expect("the second double click");
    driver.settle().expect("settled");
    let shown = opened(&driver).map(|o| o.fields);
    driver.quit();
    assert_eq!(pieces, 2, "GUARD: the circle broken twice is two arcs");
    assert_eq!(
        alone.as_deref(),
        Some(ARC_FIELDS.iter().map(|f| (*f).to_owned()).collect::<Vec<_>>().as_slice()),
        "GUARD: the arc alone shows its place"
    );
    let placed = shown.as_ref().is_some_and(|fields| fields.iter().any(|f| ARC_FIELDS[1..].contains(&f.as_str())));
    assert!(shown.is_some() && !placed, "the pieces of a cut circle show {shown:?}");
}

/// What is typed into the first field of a box a double click opened.
#[derive(Clone, Copy, Debug)]
enum Retyped {
    /// The very text it holds.
    Same,
    /// A formula of the value it holds: a value typed, the shape where it stands.
    Formula,
}

/// The dimensions `case`'s shape gains when its box, opened by a double click, takes its first field typed `how` and
/// Enter; `None` when the double click opens no box of the shape's tool.
fn gained(case: &Case, how: Retyped) -> Option<usize> {
    let mut driver = start("reopen-same-value");
    Fixture::LineInSketch.build(&mut driver).expect("the fixture");
    lay(&mut driver, case);
    let place = driver.aim(&Aim::OnCurve(case.at)).expect("the curve on screen");
    driver.double_click(place).expect("the double click");
    driver.settle().expect("settled");
    let first = driver.harness().held(|held| {
        held.shown_fields().first().and_then(|field| {
            held.state
                .fields
                .get(&field.key)
                .map(|entry| FirstField { key: field.key.clone(), text: entry.text.clone() })
        })
    });
    let Some(Some(first)) = first.filter(|_| opened(&driver).is_some_and(|o| o.tool == case.tool)) else {
        driver.quit();
        return None;
    };
    let before = super::dim_box::dimensions(&mut driver);
    let text = match how {
        Retyped::Same => first.text.clone(),
        Retyped::Formula => format!("{}*1", first.text),
    };
    driver.type_field(&first.key, &text).expect("the first field typed");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let after = super::dim_box::dimensions(&mut driver);
    driver.quit();
    Some(after.saturating_sub(before))
}

/// THE SAME VALUE TYPED AGAIN IN A BOX A DOUBLE CLICK OPENED IS A VALUE TYPED: every shape of the table double-clicked,
/// its first field typed again with the very text it holds and Enter, lays as many dimensions as a formula of the same
/// value typed there lays - the value typed is the person's though it is the same. Reported behaviour: a size of 2
/// typed again over 2 laid no dimension on the shape edited.
#[test]
fn the_same_value_typed_again_in_a_box_a_double_click_opened_is_a_value_typed() {
    let mut wrong = Vec::new();
    for case in every_case() {
        let same = gained(&case, Retyped::Same);
        let formula = gained(&case, Retyped::Formula);
        if same.is_none() || same != formula {
            wrong.push(format!("{}: the same text laid {same:?} dimensions, a formula of it {formula:?}", case.name));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
