//! The clicks of the corner tools on what makes no corner, at crossings and at points of several curves: what each
//! click takes into the set, lets go of or refuses, and what it says.

use super::*;

/// THE FILLET OF CORNERS AT A STRAIGHT JOINT AND A CLICK ON NOTHING, as the released window took them (stand
/// `the_fillet_of_corners_at_a_straight_joint_and_a_click_on_nothing`): a chain (-20, 0) - (0, 0) - (20, 0) and a line
/// up from (0, 0) to (0, 20); the left and the right lines chosen (a click, then Shift and a click), the line up with
/// Shift is not taken and "The third line at (0.00, 0.00) is not taken ..." is said once as a refusal (the released
/// words wrapped the point in a second pair of brackets, a fault not copied); the left line then the line up make a
/// corner, and a click on nothing after says nothing and keeps the set. Red before: the third line was taken (the
/// joint passed over in a warning), and the click on nothing was refused ("The tool does not take what was clicked").
#[test]
fn a_third_line_at_a_straight_joint_is_refused_and_a_click_on_nothing_says_nothing() {
    let mut wrong = Vec::new();
    let joint = |name: &str| {
        let mut driver = start(name);
        Fixture::LineInSketch.build(&mut driver).expect("a sketch");
        chain(&mut driver, &[Point2 { x: -20.0, y: 30.0 }, Point2 { x: 0.0, y: 30.0 }, Point2 { x: 20.0, y: 30.0 }]);
        chain(&mut driver, &[Point2 { x: 0.0, y: 30.0 }, Point2 { x: 0.0, y: 50.0 }]);
        let tool = driver.tool("sketch", code!("corner")).expect("the fillet");
        driver.take(&tool).expect("taken");
        driver
    };
    let shift_click = |driver: &mut Driver, at: Point2| {
        let on = driver.aim(&Aim::Sheet(at)).expect("on the screen");
        driver.click_holding(on, egui::Modifiers::SHIFT).expect("a click with Shift");
        driver.settle().expect("settled");
    };
    let mut driver = joint("corner-straight-joint");
    driver.click_aim(&Aim::Sheet(Point2 { x: -15.0, y: 30.0 })).expect("the left line");
    shift_click(&mut driver, Point2 { x: 15.0, y: 30.0 });
    let said = driver.harness().told_count();
    shift_click(&mut driver, Point2 { x: 0.0, y: 45.0 });
    let words = driver.harness().say(
        &qymcad_phrase::Phrase::new(qymcad_phrase::key!("sk-corner-straight"))
            .with("x", qymcad_phrase::Arg::length_digits(0.0))
            .with("y", qymcad_phrase::Arg::length_digits(30.0)),
    );
    let told = driver.harness().told_since(said);
    let refused = matches!(told.as_slice(), [one] if one.words == words && one.tone == qymcad_phrase::Tone::Refusal);
    if !refused || set_size(&driver) != 2 {
        wrong.push(format!(
            "the third line: told {told:?}, the set holds {}, wanted 2 and {words:?}",
            set_size(&driver)
        ));
    }
    driver.quit();
    let mut driver = joint("corner-click-on-nothing");
    driver.click_aim(&Aim::Sheet(Point2 { x: -15.0, y: 30.0 })).expect("the left line");
    shift_click(&mut driver, Point2 { x: 0.0, y: 45.0 });
    let said = driver.harness().told_count();
    driver.click_aim(&Aim::Sheet(Point2 { x: 25.0, y: 55.0 })).expect("nothing");
    driver.settle().expect("settled");
    let told: Vec<String> = driver.harness().words_since(said);
    if !told.is_empty() || set_size(&driver) != 2 {
        wrong.push(format!("a click on nothing: told {told:?}, the set holds {}", set_size(&driver)));
    }
    driver.quit();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// THE CORNER TOOL NAMES NO CROSSING WHERE ITS CUT FINDS NONE: a line from (-5, 0) to (5, 0) drawn on the line of the
/// fixture lies on it, and a click 6 px up and right of its end at (5, 0) leaves no corner following the pointer.
/// Red before: the hover read the crossings by the touch distance, took the ends of the short line for
/// crossings of the two lines and named a corner that the cut, reading them by the sketch's stitch, could not make.
#[test]
fn the_corner_tool_names_no_crossing_where_its_cut_finds_none() {
    let mut driver = start("corner-no-crossing-on-a-straight");
    Fixture::LineInSketch.build(&mut driver).expect("a line along X");
    chain(&mut driver, &[Point2 { x: -5.0, y: 0.0 }, Point2 { x: 5.0, y: 0.0 }]);
    let lines = line_ends(&mut driver);
    let tool = driver.tool("sketch", code!("corner")).expect("the fillet");
    driver.take(&tool).expect("taken");
    let end = driver.aim(&Aim::Sheet(Point2 { x: 5.0, y: 0.0 })).expect("the end on screen");
    driver.click(end + egui::vec2(6.0, -6.0)).expect("beside the end");
    driver.settle().expect("settled");
    let follow = driver.say(qymcad_phrase::key!("sk-corner-click-to-fix"));
    let said = plate(&driver);
    driver.quit();
    let along = lines.iter().all(|[a, b]| a.y.abs() < 1e-9 && b.y.abs() < 1e-9);
    assert!(lines.len() == 2 && along, "GUARD: two lines along X: {lines:?}");
    assert!(!said.contains(&follow), "a corner follows the pointer at the end of a line lying on another: {said:?}");
}

/// A CORNER BETWEEN A LINE AND A SPLINE AT A POINT OF THREE CURVES is rounded by a click in its sector: two lines and a
/// spline end at (40, 40), the rounding clicked by the point between the line going -X and the spline - one arc of R3
/// stands there, its centre above that line and left of the point, not in the corner of the two lines below it.
/// Reported behaviour: the tool counted the spline among the curves at the point but gave it no way out of it, and
/// rounded the corner of the lines.
#[test]
fn a_corner_of_a_line_and_a_spline_at_a_point_of_three_curves_is_rounded_by_its_sector() {
    let mut driver = start("corner-line-spline-sector");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    chain(&mut driver, &[Point2 { x: 0.0, y: 40.0 }, Point2 { x: 40.0, y: 40.0 }, Point2 { x: 40.0, y: 0.0 }]);
    let spline = driver.tool("sketch", code!("spline")).expect("the spline tool");
    driver.take(&spline).expect("taken");
    for node in [Point2 { x: 40.0, y: 40.0 }, Point2 { x: 55.0, y: 48.0 }, Point2 { x: 60.0, y: 65.0 }] {
        driver.click_aim(&Aim::Sheet(node)).expect("a node");
    }
    driver.put_down().expect("put down");
    let before = curve_count(&mut driver);
    cut(&mut driver, &code!("corner"), None, &[Point2 { x: 39.6, y: 40.8 }], 3.0);
    let laid: Vec<Point2> =
        arcs(&mut driver).into_iter().filter(|arc| (arc.radius - 3.0).abs() < 1e-6).map(|arc| arc.centre).collect();
    driver.quit();
    assert!(
        laid.len() == 1 && laid.iter().all(|centre| centre.y > 40.0 && centre.x < 40.0),
        "{before} curves before: the arcs of R3 stand about {laid:?}, not one above the line"
    );
}

/// THE FIRST CLICK AFTER THE TOOL IS TAKEN GROWS THE SET THE SELECTION BROUGHT: the left side and the bottom of the
/// square selected, the rounding taken, the right side clicked without Shift, 3 typed and Enter - both corners of the
/// bottom are rounded, as the released tool took the first click after it was taken as one that adds
/// (`corner_click`: the click that opens the field grows the set). Reported behaviour: the first click singled the
/// right side out and the corners the selection brought were lost.
#[test]
fn the_first_click_after_the_tool_is_taken_grows_the_set_the_selection_brought() {
    let mut driver = start("corner-first-click-grows");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    chain(&mut driver, &SQUARE);
    driver
        .select(&[Aim::OnCurve(Point2 { x: 0.0, y: 25.0 }), Aim::OnCurve(Point2 { x: 20.0, y: 10.0 })])
        .expect("the left side and the bottom selected");
    let tool = driver.tool("sketch", code!("corner")).expect("the rounding");
    driver.take(&tool).expect("taken with the two sides");
    driver.click_aim(&Aim::OnCurve(Point2 { x: 40.0, y: 25.0 })).expect("the right side clicked");
    let typed = driver.type_field(&FieldKey::of(code!("radius")), "3");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let radii = arc_radii(&mut driver);
    driver.quit();
    assert!(
        typed.is_ok() && radii.len() == 2 && radii.iter().all(|r| (r - 3.0).abs() < 1e-6),
        "typed {typed:?}; the corners rounded: {radii:?}, not the two of the bottom at R3"
    );
}

/// ANY CLICK OPENS THE SET, A CLICK AT A CROSSING TOO: with nothing picked the rounding taken, the crossing of the line
/// along X and an upright through (10, 0) clicked and its quarter fixed by a click, then an upright through (40, 0)
/// clicked without Shift - that click singles the line out, the set holds it alone, as the released tool, whose field
/// any click opened, replaced the set on a click without Shift. Reported behaviour: neither the click at the crossing
/// nor the click fixing its quarter marked the tool clicked, and the third click grew the set.
#[test]
fn a_click_at_a_crossing_opens_the_set_and_a_click_after_it_singles_a_line_out() {
    let mut driver = start("corner-crossing-then-line");
    Fixture::LineInSketch.build(&mut driver).expect("a line along X");
    chain(&mut driver, &[Point2 { x: 10.0, y: -20.0 }, Point2 { x: 10.0, y: 20.0 }]);
    chain(&mut driver, &[Point2 { x: 40.0, y: -20.0 }, Point2 { x: 40.0, y: 20.0 }]);
    let tool = driver.tool("sketch", code!("corner")).expect("the fillet");
    driver.take(&tool).expect("taken");
    let crossing = driver.aim(&Aim::Sheet(Point2 { x: 10.0, y: 0.0 })).expect("the crossing on screen");
    driver.click(crossing + egui::vec2(6.0, -6.0)).expect("at the crossing");
    driver.click_aim(&Aim::Sheet(Point2 { x: 16.0, y: 6.0 })).expect("the quarter above right fixed");
    let after_crossing = set_size(&driver);
    driver.click_aim(&Aim::OnCurve(Point2 { x: 40.0, y: 10.0 })).expect("the far upright clicked");
    let after_line = set_size(&driver);
    driver.quit();
    assert!(
        after_crossing > 0 && after_line == 1,
        "the set held {after_crossing} after the crossing and {after_line} after the far line, not it alone"
    );
}

/// A CLICK AT A POINT SAYS WHAT IT DID TO THE CORNER THERE, before the count of the set: the bottom left corner of the
/// square clicked with the rounding in hand - the plate says the corner is named at the point; the same point clicked
/// again - it says the corner there is taken away, as the released status line said at each click at a point
/// (`corner_point_says`: "Corner named at the point (violet)", "The corner named at the point is taken away").
/// Reported behaviour: the plate said only the count of the set, and a click at a point said nothing of itself.
#[test]
fn a_click_at_a_point_says_what_it_did_to_the_corner_there() {
    let mut driver = start("corner-point-says");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    chain(&mut driver, &SQUARE);
    let tool = driver.tool("sketch", code!("corner")).expect("the rounding");
    driver.take(&tool).expect("taken");
    let named = driver.say(qymcad_phrase::key!("sk-corner-point-added"));
    let taken = driver.say(qymcad_phrase::key!("sk-corner-point-off"));
    driver.click_aim(&Aim::Sheet(Point2 { x: 0.0, y: 10.0 })).expect("the corner point clicked");
    let first = plate(&driver);
    driver.click_aim(&Aim::Sheet(Point2 { x: 0.0, y: 10.0 })).expect("the same point clicked again");
    let second = plate(&driver);
    driver.quit();
    assert!(
        first.contains(&named) && second.contains(&taken),
        "the plate after the first click {first:?}, after the second {second:?}"
    );
}

/// THE WORDS OF A CLICK AT A POINT ARE ITS OWN: the line along X of the fixture, an upright through (10, 0) crossing
/// it, an L of (40, 0), (40, 20), (60, 20), a free line from (70, 30) to (90, 30) and a straight joint of (100, -30),
/// (120, -30), (140, -30). With the rounding in hand, a click at the free end (90, 30) names no corner, and clicked
/// again it takes none away; a click at the straight joint (120, -30) takes its point and names no corner; a click at
/// the corner (40, 20) of the L names it; a click at the crossing after it lets the words of that point go. Reported
/// behaviour: a free end and a straight joint said a corner was named, and the words of a point stood on after a click
/// at a crossing.
#[test]
fn the_words_of_a_click_at_a_point_are_its_own() {
    let mut driver = start("corner-point-words-own");
    Fixture::LineInSketch.build(&mut driver).expect("a line along X");
    chain(&mut driver, &[Point2 { x: 10.0, y: -20.0 }, Point2 { x: 10.0, y: 20.0 }]);
    chain(&mut driver, &[Point2 { x: 40.0, y: 0.0 }, Point2 { x: 40.0, y: 20.0 }, Point2 { x: 60.0, y: 20.0 }]);
    chain(&mut driver, &[Point2 { x: 70.0, y: 30.0 }, Point2 { x: 90.0, y: 30.0 }]);
    chain(&mut driver, &[Point2 { x: 100.0, y: -30.0 }, Point2 { x: 120.0, y: -30.0 }, Point2 { x: 140.0, y: -30.0 }]);
    let tool = driver.tool("sketch", code!("corner")).expect("the rounding");
    driver.take(&tool).expect("taken");
    let named = driver.say(qymcad_phrase::key!("sk-corner-point-added"));
    let taken = driver.say(qymcad_phrase::key!("sk-corner-point-off"));
    let mut faults = Vec::new();
    driver.click_aim(&Aim::Sheet(Point2 { x: 90.0, y: 30.0 })).expect("the free end clicked");
    if plate(&driver).contains(&named) {
        faults.push(format!("the free end said named: {:?}", plate(&driver)));
    }
    driver.click_aim(&Aim::Sheet(Point2 { x: 90.0, y: 30.0 })).expect("the free end clicked again");
    if plate(&driver).contains(&taken) {
        faults.push(format!("the free end clicked again said taken: {:?}", plate(&driver)));
    }
    driver.click_aim(&Aim::Sheet(Point2 { x: 120.0, y: -30.0 })).expect("the straight joint clicked");
    // the click takes the point of the joint itself: a line taken there would leave the check of the words blind
    let point_alone = driver
        .harness()
        .held(|tool| match tool.state.values(&qymcad_tool::SlotKey::of(code!("corners"))) {
            [qymcad_tool::SlotValue::Item(picked)] => {
                matches!(picked.item, qymcad_doc::ItemRef::Record(qymcad_doc::AnyId::SketchPoint(_)))
            }
            _ => false,
        })
        .unwrap_or(false);
    if !point_alone {
        faults.push("the straight joint clicked does not hold its point alone in the set".to_owned());
    }
    if plate(&driver).contains(&named) {
        faults.push(format!("the straight joint said named: {:?}", plate(&driver)));
    }
    driver.click_aim(&Aim::Sheet(Point2 { x: 40.0, y: 20.0 })).expect("the corner of the L clicked");
    if !plate(&driver).contains(&named) {
        faults.push(format!("the corner of the L did not say named: {:?}", plate(&driver)));
    }
    let crossing = driver.aim(&Aim::Sheet(Point2 { x: 10.0, y: 0.0 })).expect("the crossing on screen");
    driver.click(crossing + egui::vec2(6.0, -6.0)).expect("at the crossing");
    if plate(&driver).contains(&named) {
        faults.push(format!("the crossing kept the words of the point: {:?}", plate(&driver)));
    }
    driver.quit();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// SHIFT AT A CROSSING ADDS ITS QUARTER TO THE SET: the line along X of the fixture, an upright through (10, 0)
/// crossing it and an L of (40, 0), (40, 20), (60, 20). With the rounding in hand, the corner of the L clicked, then
/// the crossing clicked with Shift and its quarter above right fixed, R 3 and Enter: both are rounded, the corner of
/// the L about (43, 17) and the quarter of the crossing about (13, 3), as the released tool cut the lines at the
/// crossing and named the corner of the quarter in the set on a click with Shift. Reported behaviour: a click at a
/// crossing with Shift took no crossing into the set.
#[test]
fn shift_at_a_crossing_adds_its_quarter_to_the_set() {
    let mut driver = start("corner-shift-crossing");
    Fixture::LineInSketch.build(&mut driver).expect("a line along X");
    chain(&mut driver, &[Point2 { x: 10.0, y: -20.0 }, Point2 { x: 10.0, y: 20.0 }]);
    chain(&mut driver, &[Point2 { x: 40.0, y: 0.0 }, Point2 { x: 40.0, y: 20.0 }, Point2 { x: 60.0, y: 20.0 }]);
    let tool = driver.tool("sketch", code!("corner")).expect("the rounding");
    driver.take(&tool).expect("taken");
    driver.click_aim(&Aim::Sheet(Point2 { x: 40.0, y: 20.0 })).expect("the corner of the L clicked");
    let crossing = driver.aim(&Aim::Sheet(Point2 { x: 10.0, y: 0.0 })).expect("the crossing on screen");
    driver.click_holding(crossing + egui::vec2(6.0, -6.0), egui::Modifiers::SHIFT).expect("the crossing with Shift");
    driver.click_aim(&Aim::Sheet(Point2 { x: 16.0, y: 6.0 })).expect("the quarter above right fixed");
    let _typed = driver.type_field(&FieldKey::of(code!("radius")), "3");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let mut centres = arc_centres(&mut driver);
    centres.sort_by(|a, b| a.x.total_cmp(&b.x));
    driver.quit();
    let want = [Point2 { x: 13.0, y: 3.0 }, Point2 { x: 43.0, y: 17.0 }];
    assert!(
        centres.len() == 2 && centres.iter().zip(want).all(|(got, wanted)| got.distance(wanted) < 1e-6),
        "the arcs stand about {centres:?}, not {want:?}"
    );
}

/// Whether the crossing of [`a_crossing_fixed_at_once_keeps_its_quarter_in_the_set`] is clicked a second time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Again {
    /// Clicked once.
    Not,
    /// Clicked again with Shift.
    Clicked,
}

/// A CROSSING FIXED AT ONCE KEEPS ITS QUARTER IN THE SET: the line along X of the fixture, an upright through (10, 0)
/// and an L of (40, 0), (40, 20), (60, 20). With the rounding in hand, the crossing is clicked beside it, 15 px down
/// and left: in the quarter below left, out of the reach of the point, so the click fixes it at once. Then the corner
/// of the L is clicked with Shift, R 3 typed and Enter pressed: the arcs stand about (7, -3) and (43, 17). The crossing
/// clicked a second time with Shift is taken out of the set: the arc of the L alone. Reported behaviour: a crossing
/// fixed at once kept its quarter only while it was the last of the set.
#[test]
fn a_crossing_fixed_at_once_keeps_its_quarter_in_the_set() {
    let mut faults = Vec::new();
    for again in [Again::Not, Again::Clicked] {
        let mut driver = start("corner-crossing-fixed-at-once");
        Fixture::LineInSketch.build(&mut driver).expect("a line along X");
        chain(&mut driver, &[Point2 { x: 10.0, y: -20.0 }, Point2 { x: 10.0, y: 20.0 }]);
        chain(&mut driver, &[Point2 { x: 40.0, y: 0.0 }, Point2 { x: 40.0, y: 20.0 }, Point2 { x: 60.0, y: 20.0 }]);
        let tool = driver.tool("sketch", code!("corner")).expect("the rounding");
        driver.take(&tool).expect("taken");
        let crossing = driver.aim(&Aim::Sheet(Point2 { x: 10.0, y: 0.0 })).expect("the crossing on screen");
        driver.click(crossing + egui::vec2(-15.0, 15.0)).expect("beside the crossing");
        let l_corner = driver.aim(&Aim::Sheet(Point2 { x: 40.0, y: 20.0 })).expect("the corner of the L on screen");
        driver.click_holding(l_corner, egui::Modifiers::SHIFT).expect("the corner of the L with Shift");
        if again == Again::Clicked {
            driver
                .click_holding(crossing + egui::vec2(-15.0, 15.0), egui::Modifiers::SHIFT)
                .expect("the crossing again");
        }
        let _typed = driver.type_field(&FieldKey::of(code!("radius")), "3");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        let mut centres = arc_centres(&mut driver);
        centres.sort_by(|a, b| a.x.total_cmp(&b.x));
        driver.quit();
        let want: Vec<Point2> = if again == Again::Clicked {
            vec![Point2 { x: 43.0, y: 17.0 }]
        } else {
            vec![Point2 { x: 7.0, y: -3.0 }, Point2 { x: 43.0, y: 17.0 }]
        };
        let stands =
            centres.len() == want.len() && centres.iter().zip(&want).all(|(got, wanted)| got.distance(*wanted) < 1e-6);
        if !stands {
            faults.push(format!("{again:?}: the arcs stand about {centres:?}, not {want:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// TWO CROSSINGS OF ONE PAIR OF CURVES ARE TWO CORNERS OF THE SET: a line along X through a circle of 10 about the
/// origin ([`Fixture::LineThroughCircle`]), crossing it at (-10, 0) and (10, 0). With the rounding in hand, the crossing
/// at (-10, 0) is clicked beside it below left, then the crossing at (10, 0) beside it below right with Shift; R 1 and
/// Enter round both, one arc each side of the origin under the line. The crossing at (10, 0) clicked once more with
/// Shift instead takes it out, and the set of the other alone rounds one. Reported behaviour: the set told a crossing by
/// its two curves alone, and Shift at the second crossing took the first out.
#[test]
fn two_crossings_of_one_pair_of_curves_are_two_corners_of_the_set() {
    let mut faults = Vec::new();
    for again in [Again::Not, Again::Clicked] {
        let mut driver = start("corner-two-crossings-one-pair");
        Fixture::LineThroughCircle.build(&mut driver).expect("a line through a circle");
        let tool = driver.tool("sketch", code!("corner")).expect("the rounding");
        driver.take(&tool).expect("taken");
        let left = driver.aim(&Aim::Sheet(Point2 { x: -10.0, y: 0.0 })).expect("the left crossing on screen");
        driver.click(left + egui::vec2(-15.0, 15.0)).expect("beside the left crossing");
        let right = driver.aim(&Aim::Sheet(Point2 { x: 10.0, y: 0.0 })).expect("the right crossing on screen");
        driver.click_holding(right + egui::vec2(15.0, 15.0), egui::Modifiers::SHIFT).expect("the right one, Shift");
        if again == Again::Clicked {
            driver.click_holding(right + egui::vec2(15.0, 15.0), egui::Modifiers::SHIFT).expect("the right one again");
        }
        let _typed = driver.type_field(&FieldKey::of(code!("radius")), "1");
        driver.enter().expect("Enter");
        driver.settle().expect("settled");
        // the arcs of the rounding, of 1, apart from the pieces of the circle the cuts leave
        let centres: Vec<Point2> =
            arcs(&mut driver).into_iter().filter(|arc| (arc.radius - 1.0).abs() < 1e-6).map(|arc| arc.centre).collect();
        driver.quit();
        let below = centres.iter().all(|c| c.y < 0.0);
        let left_one = centres.iter().filter(|c| c.x < 0.0).count();
        let right_one = centres.iter().filter(|c| c.x > 0.0).count();
        let right_wanted = usize::from(again == Again::Not);
        if !(below && left_one == 1 && right_one == right_wanted) {
            faults.push(format!("{again:?}: the arcs stand about {centres:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A CLICK ON NOTHING OPENS THE SET TOO: the left side and the bottom of the square selected, the rounding taken, the
/// empty sheet inside the square clicked, then the right side clicked without Shift - that click sets the corners
/// anew, the right side alone, as the released tool, whose field any click opened, replaced the set on a click without
/// Shift; 3 typed and Enter round the one corner of the right side and the bottom. Reported behaviour: a click on
/// nothing left the tool unmarked, and the next click grew the set the selection brought.
#[test]
fn a_click_on_nothing_opens_the_set_and_the_next_click_sets_it_anew() {
    let mut driver = start("corner-nothing-then-line");
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    chain(&mut driver, &SQUARE);
    driver
        .select(&[Aim::OnCurve(Point2 { x: 0.0, y: 25.0 }), Aim::OnCurve(Point2 { x: 20.0, y: 10.0 })])
        .expect("the left side and the bottom selected");
    let tool = driver.tool("sketch", code!("corner")).expect("the rounding");
    driver.take(&tool).expect("taken with the two sides");
    driver.click_aim(&Aim::Sheet(Point2 { x: 20.0, y: 30.0 })).expect("the empty sheet inside clicked");
    driver.click_aim(&Aim::OnCurve(Point2 { x: 40.0, y: 25.0 })).expect("the right side clicked");
    let typed = driver.type_field(&FieldKey::of(code!("radius")), "3");
    driver.enter().expect("Enter");
    driver.settle().expect("settled");
    let radii = arc_radii(&mut driver);
    driver.quit();
    assert!(
        typed.is_ok() && radii.len() == 1,
        "typed {typed:?}; the corners rounded: {radii:?}, not the one of the right side"
    );
}

/// The rounding in hand with the four sides of the square chosen: a click, then three with Shift.
fn square_chosen(name: &str) -> Driver {
    let mut driver = start(name);
    Fixture::LineInSketch.build(&mut driver).expect("a sketch");
    chain(&mut driver, &SQUARE);
    let tool = driver.tool("sketch", code!("corner")).expect("the rounding");
    driver.take(&tool).expect("taken");
    let sides = [
        Point2 { x: 20.0, y: 10.0 },
        Point2 { x: 40.0, y: 25.0 },
        Point2 { x: 20.0, y: 40.0 },
        Point2 { x: 0.0, y: 25.0 },
    ];
    for (place, at) in sides.iter().enumerate() {
        corner_click(&mut driver, *at, if place == 0 { Press::Plain } else { Press::Shift });
    }
    driver
}

/// A CLICK WITH SHIFT AT A POINT PUTS A CORNER OF THE LINES AWAY, AND THE SAME CLICK BRINGS IT BACK, as the released
/// set did (`corner_click` -> `CornerSet::click_at_point`, `PointAct::LineHidden`; stand `a_click_at_a_point_puts_a_
/// corner_away_and_the_same_click_brings_it_back`): the four sides of the square chosen, Shift and a click at its
/// corner (40, 10) put that corner away and say so ("Corner put away - the same click brings it back"), the same
/// click brings it back and the plate says the count alone, a third puts it away again, and Enter rounds the three
/// corners left. A plain click at a corner of the lines is a single selection of a point the set holds: the whole set
/// goes and the plate says the corner at the point is taken away (`PointRemoved`). Reported behaviour: the click with
/// Shift put the point in beside the lines and the corner there was cut all the same, and a plain click there took the
/// point alone and named its corner.
#[test]
fn a_click_at_a_point_puts_a_corner_of_the_lines_away_and_the_same_click_brings_it_back() {
    let corner = Point2 { x: 40.0, y: 10.0 };
    let mut faults = Vec::new();
    let mut driver = square_chosen("corner-put-away");
    let put_away = driver.say(qymcad_phrase::key!("sk-corner-set-off"));
    corner_click(&mut driver, corner, Press::Shift);
    if !plate(&driver).contains(&put_away) {
        faults.push(format!("the first click at the corner did not say it was put away: {:?}", plate(&driver)));
    }
    corner_click(&mut driver, corner, Press::Shift);
    if plate(&driver).contains(&put_away) {
        faults.push(format!("the second click at the corner did not bring it back: {:?}", plate(&driver)));
    }
    corner_click(&mut driver, corner, Press::Shift);
    driver.type_field(&FieldKey::of(code!("radius")), "3").expect("the radius typed");
    driver.enter().expect("Enter");
    let rounded = arcs(&mut driver).len();
    driver.quit();
    if rounded != 3 {
        faults.push(format!("Enter rounded {rounded} corners, not the three left standing"));
    }
    let mut driver = square_chosen("corner-plain-at-a-corner");
    let taken = driver.say(qymcad_phrase::key!("sk-corner-point-off"));
    corner_click(&mut driver, corner, Press::Plain);
    let held = set_size(&driver);
    let said = plate(&driver);
    driver.quit();
    if held != 0 || !said.contains(&taken) {
        faults.push(format!("a plain click at a corner of the lines left {held} picks and said {said:?}"));
    }
    assert!(faults.is_empty(), "a corner put away at its point:\n{}", faults.join("\n"));
}
