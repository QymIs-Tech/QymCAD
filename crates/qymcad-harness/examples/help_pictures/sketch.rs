//! THE SCENES OF THE SKETCH for the pictures of the help: an open sketch, the curves drawn by the clicks of a person,
//! a tool of the sketch applied to them.

use super::{
    Aim, Code, Corners, Driver, End, FieldKey, Lit, NewDoc, Path, Point2, SwitchIs, SwitchKey, ToolUse, Typed, circle,
    code, fitted, lines, plane_xy, rectangle, said, sketch_on, write_view,
};

/// A new part with a sketch open on XY, nothing drawn.
pub(super) fn sketch_open(driver: &mut Driver) -> Result<(), String> {
    driver.new_document(NewDoc::Part).map_err(said)?;
    sketch_on(driver, plane_xy()).map_err(said)
}

/// A sketch open on XY with `draw` drawn on it, the view fitted: a still of a sketch.
pub(super) fn sketched(driver: &mut Driver, draw: fn(&mut Driver) -> Result<(), String>) -> Result<(), String> {
    sketch_open(driver)?;
    draw(driver)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)
}

/// How far the scenes of a sketch stand off the origin of the sheet: a curve laid along an axis of the sheet hides
/// under it, and a click there takes the axis.
pub(super) const OFF_AXES: Point2 = Point2 { x: 45.0, y: 40.0 };

/// A point `at` of a sketch scene, off the axes by [`OFF_AXES`].
pub(super) const fn p(at: Point2) -> Point2 {
    Point2 { x: at.x + OFF_AXES.x, y: at.y + OFF_AXES.y }
}

/// A place `place` of the sheet of a sketch scene, off the axes as [`p`].
pub(super) const fn at(place: Point2) -> Aim {
    Aim::Sheet(p(place))
}

/// The sketch tool `tool` laid by `picks` and put down.
pub(super) fn drawn_by(driver: &mut Driver, tool: Code, picks: Vec<Aim>) -> Result<(), String> {
    let id = driver.tool("sketch", tool).map_err(said)?;
    driver.use_tool(&ToolUse::drawn(id, picks)).map_err(said)
}

/// The sketch tool `tool` taken on `picks` with `values`, applied by Enter.
pub(super) fn applied_by(driver: &mut Driver, tool: Code, picks: Vec<Aim>, values: Vec<Typed>) -> Result<(), String> {
    let id = driver.tool("sketch", tool).map_err(said)?;
    driver.use_tool(&ToolUse { end: End::Enter, ..ToolUse::of(id, picks, values) }).map_err(said)
}

/// A rectangle of the sheet between its two corners.
pub(super) fn rect(driver: &mut Driver, corners: Corners) -> Result<(), String> {
    rectangle(driver, corners).map_err(said)
}

pub(super) fn polyline(driver: &mut Driver) -> Result<(), String> {
    let points = [
        p(Point2 { x: -30.0, y: -14.0 }),
        p(Point2 { x: -6.0, y: 16.0 }),
        p(Point2 { x: 16.0, y: -6.0 }),
        p(Point2 { x: 32.0, y: 12.0 }),
    ];
    lines(driver, &points).map_err(said)
}

pub(super) fn rectangle_alone(driver: &mut Driver) -> Result<(), String> {
    rect(driver, Corners { from: p(Point2 { x: -28.0, y: -18.0 }), to: p(Point2 { x: 28.0, y: 18.0 }) })
}

pub(super) fn circle_alone(driver: &mut Driver) -> Result<(), String> {
    circle(driver, p(Point2 { x: 0.0, y: 0.0 }), 20.0).map_err(said)
}

pub(super) fn arc_down(driver: &mut Driver) -> Result<(), String> {
    drawn_by(
        driver,
        code!("arc"),
        vec![at(Point2 { x: 0.0, y: -8.0 }), at(Point2 { x: -22.0, y: -8.0 }), at(Point2 { x: 22.0, y: -8.0 })],
    )
}

pub(super) fn spline_alone(driver: &mut Driver) -> Result<(), String> {
    drawn_by(
        driver,
        code!("spline"),
        vec![
            at(Point2 { x: -30.0, y: -6.0 }),
            at(Point2 { x: -12.0, y: 16.0 }),
            at(Point2 { x: 8.0, y: -14.0 }),
            at(Point2 { x: 30.0, y: 8.0 }),
        ],
    )
}

pub(super) fn hexagon(driver: &mut Driver) -> Result<(), String> {
    drawn_by(driver, code!("polygon"), vec![at(Point2 { x: 0.0, y: 0.0 }), at(Point2 { x: 22.0, y: 0.0 })])
}

pub(super) fn slot_alone(driver: &mut Driver) -> Result<(), String> {
    drawn_by(
        driver,
        code!("slot"),
        vec![at(Point2 { x: -16.0, y: 0.0 }), at(Point2 { x: 16.0, y: 0.0 }), at(Point2 { x: 16.0, y: 9.0 })],
    )
}

pub(super) fn ellipse_alone(driver: &mut Driver) -> Result<(), String> {
    drawn_by(
        driver,
        code!("ellipse"),
        vec![at(Point2 { x: 0.0, y: 0.0 }), at(Point2 { x: 26.0, y: 0.0 }), at(Point2 { x: 0.0, y: 14.0 })],
    )
}

pub(super) fn rectangle_and_circle(driver: &mut Driver) -> Result<(), String> {
    // drawn as a closed chain of lines, the auto constraints lay a level or an upright on each side with its glyph -
    // the sides of the rectangle tool hold their own constraints and show none
    let corners = [
        p(Point2 { x: -26.0, y: -18.0 }),
        p(Point2 { x: 26.0, y: -18.0 }),
        p(Point2 { x: 26.0, y: 18.0 }),
        p(Point2 { x: -26.0, y: 18.0 }),
        p(Point2 { x: -26.0, y: -18.0 }),
    ];
    lines(driver, &corners).map_err(said)?;
    circle(driver, p(Point2 { x: 0.0, y: 0.0 }), 9.0).map_err(said)
}

/// A line of the sheet from one end to the other.
pub(super) struct Line {
    /// Where it starts.
    pub(super) from: Point2,
    /// Where it ends.
    pub(super) to: Point2,
}

/// The line `line` of the sheet drawn as construction, by the tick of the drawing tool.
pub(super) fn construction_line(driver: &mut Driver, line: &Line) -> Result<(), String> {
    let Line { from, to } = *line;
    let id = driver.tool("sketch", code!("line")).map_err(said)?;
    let tick = SwitchIs { key: SwitchKey::of(code!("construction")), is: Lit::On };
    let using = ToolUse { switches: vec![tick], ..ToolUse::drawn(id.clone(), vec![Aim::Sheet(from), Aim::Sheet(to)]) };
    driver.use_tool(&using).map_err(said)?;
    // the tick is remembered for the next drawing: it is let go, or every sketch after this one is drawn dashed
    let off = SwitchIs { key: SwitchKey::of(code!("construction")), is: Lit::Off };
    driver
        .use_tool(&ToolUse { switches: vec![off], end: End::InHand, ..ToolUse::of(id, Vec::new(), Vec::new()) })
        .map_err(said)?;
    driver.escape().map_err(said)
}

pub(super) fn circles_on_a_centre_line(driver: &mut Driver) -> Result<(), String> {
    circle(driver, p(Point2 { x: -18.0, y: 0.0 }), 8.0).map_err(said)?;
    circle(driver, p(Point2 { x: 18.0, y: 0.0 }), 8.0).map_err(said)?;
    construction_line(driver, &Line { from: p(Point2 { x: -18.0, y: 0.0 }), to: p(Point2 { x: 18.0, y: 0.0 }) })
}

pub(super) fn mirrored_halves(driver: &mut Driver) -> Result<(), String> {
    for side in [-1.0, 1.0] {
        let points = [
            p(Point2 { x: side * 8.0, y: -16.0 }),
            p(Point2 { x: side * 8.0, y: 6.0 }),
            p(Point2 { x: side * 26.0, y: 16.0 }),
        ];
        lines(driver, &points).map_err(said)?;
    }
    construction_line(driver, &Line { from: p(Point2 { x: 0.0, y: -22.0 }), to: p(Point2 { x: 0.0, y: 22.0 }) })
}

pub(super) fn points_for_holes(driver: &mut Driver) -> Result<(), String> {
    rect(driver, Corners { from: p(Point2 { x: -28.0, y: -18.0 }), to: p(Point2 { x: 28.0, y: 18.0 }) })?;
    let corners = [
        at(Point2 { x: -18.0, y: -10.0 }),
        at(Point2 { x: 18.0, y: -10.0 }),
        at(Point2 { x: 18.0, y: 10.0 }),
        at(Point2 { x: -18.0, y: 10.0 }),
    ];
    drawn_by(driver, code!("point"), corners.to_vec())?;
    for centre in [
        p(Point2 { x: -18.0, y: -10.0 }),
        p(Point2 { x: 18.0, y: -10.0 }),
        p(Point2 { x: 18.0, y: 10.0 }),
        p(Point2 { x: -18.0, y: 10.0 }),
    ] {
        circle(driver, centre, 3.0).map_err(said)?;
    }
    Ok(())
}

/// "QYM CAD" 22 high placed at the left of the sheet: real outlines of the letters, closed curves of the sketch.
pub(super) fn lettering(driver: &mut Driver) -> Result<(), String> {
    let id = driver.tool("sketch", code!("text")).map_err(said)?;
    driver.take(&id).map_err(said)?;
    driver.type_field(&FieldKey::of(code!("words")), "QYM CAD").map_err(said)?;
    driver.type_field(&FieldKey::of(code!("height")), "22").map_err(said)?;
    driver.click_aim(&at(Point2 { x: -34.0, y: -8.0 })).map_err(said)?;
    driver.settle().map_err(said)
}

/// The curves through `on` selected together, the first alone and each next with Shift, as a person selects them.
pub(super) fn selected_curves(driver: &mut Driver, on: &[Point2]) -> Result<(), String> {
    for (place, point) in on.iter().enumerate() {
        let at = driver.aim(&Aim::OnCurve(*point)).map_err(said)?;
        if place == 0 {
            driver.click(at).map_err(said)?;
        } else {
            driver.click_holding(at, egui::Modifiers::SHIFT).map_err(said)?;
        }
    }
    Ok(())
}

pub(super) fn small_rectangle(driver: &mut Driver) -> Result<(), String> {
    rect(driver, Corners { from: p(Point2 { x: -30.0, y: -6.0 }), to: p(Point2 { x: -14.0, y: 6.0 }) })
}

/// The four sides of the small rectangle selected and copied from its lower left corner 30 to the right.
pub(super) fn copied_aside(driver: &mut Driver) -> Result<(), String> {
    selected_curves(
        driver,
        &[
            p(Point2 { x: -22.0, y: -6.0 }),
            p(Point2 { x: -14.0, y: 0.0 }),
            p(Point2 { x: -22.0, y: 6.0 }),
            p(Point2 { x: -30.0, y: 0.0 }),
        ],
    )?;
    drawn_by(driver, code!("copy"), vec![at(Point2 { x: -30.0, y: -6.0 }), at(Point2 { x: 0.0, y: -6.0 })])
}

pub(super) fn crossing_lines(driver: &mut Driver) -> Result<(), String> {
    lines(driver, &[p(Point2 { x: -30.0, y: 0.0 }), p(Point2 { x: 30.0, y: 0.0 })]).map_err(said)?;
    lines(driver, &[p(Point2 { x: 10.0, y: -20.0 }), p(Point2 { x: 10.0, y: 20.0 })]).map_err(said)
}

pub(super) fn tail_trimmed(driver: &mut Driver) -> Result<(), String> {
    drawn_by(driver, code!("trim"), vec![Aim::OnCurve(p(Point2 { x: 25.0, y: 0.0 }))])
}

pub(super) fn broken_at_the_crossing(driver: &mut Driver) -> Result<(), String> {
    drawn_by(driver, code!("break"), vec![Aim::OnCurve(p(Point2 { x: 10.0, y: 0.0 }))])
}

pub(super) fn offset_rectangle(driver: &mut Driver) -> Result<(), String> {
    circle(driver, p(Point2 { x: 0.0, y: 0.0 }), 15.0).map_err(said)
}

pub(super) fn offset_inwards(driver: &mut Driver) -> Result<(), String> {
    // the contour clicked on its line, then the side the copy goes to: inside
    let picks = vec![at(Point2 { x: 15.0, y: 0.0 }), at(Point2 { x: 5.0, y: 0.0 })];
    applied_by(driver, code!("offset"), picks, vec![Typed::number(code!("distance"), 6.0)])
}

pub(super) fn short_of_its_neighbour(driver: &mut Driver) -> Result<(), String> {
    lines(driver, &[p(Point2 { x: -6.0, y: -20.0 }), p(Point2 { x: -6.0, y: 20.0 })]).map_err(said)?;
    lines(driver, &[p(Point2 { x: -30.0, y: 0.0 }), p(Point2 { x: -16.0, y: 0.0 })]).map_err(said)
}

pub(super) fn extended(driver: &mut Driver) -> Result<(), String> {
    // the first click takes the line by its end, the second applies
    let end = Aim::OnCurve(p(Point2 { x: -17.0, y: 0.0 }));
    drawn_by(driver, code!("extend"), vec![end.clone(), end])
}

pub(super) fn corner_rectangle(driver: &mut Driver) -> Result<(), String> {
    rect(driver, Corners { from: p(Point2 { x: -26.0, y: -17.0 }), to: p(Point2 { x: 26.0, y: 17.0 }) })
}

pub(super) fn corners_rounded(driver: &mut Driver) -> Result<(), String> {
    let id = driver.tool("sketch", code!("corner")).map_err(said)?;
    let all = SwitchIs { key: SwitchKey::of(code!("all-corners")), is: Lit::On };
    let using = ToolUse {
        switches: vec![all],
        end: End::Enter,
        ..ToolUse::of(id, vec![at(Point2 { x: -26.0, y: -17.0 })], vec![Typed::number(code!("radius"), 8.0)])
    };
    driver.use_tool(&using).map_err(said)
}

pub(super) fn rectangle_and_circle_drawn(driver: &mut Driver) -> Result<(), String> {
    rect(driver, Corners { from: p(Point2 { x: -26.0, y: -17.0 }), to: p(Point2 { x: 26.0, y: 17.0 }) })?;
    circle(driver, p(Point2 { x: 0.0, y: 0.0 }), 9.0).map_err(said)
}

pub(super) fn circle_deleted(driver: &mut Driver) -> Result<(), String> {
    drawn_by(driver, code!("delete"), vec![Aim::OnCurve(p(Point2 { x: 9.0, y: 0.0 }))])
}

pub(super) fn rectangle_to_dimension(driver: &mut Driver) -> Result<(), String> {
    rect(driver, Corners { from: p(Point2 { x: -25.0, y: -18.0 }), to: p(Point2 { x: 25.0, y: 18.0 }) })
}

pub(super) fn dimensioned(driver: &mut Driver) -> Result<(), String> {
    applied_by(
        driver,
        code!("dim"),
        vec![Aim::OnCurve(p(Point2 { x: 0.0, y: -18.0 })), at(Point2 { x: 0.0, y: -26.0 })],
        Vec::new(),
    )?;
    applied_by(
        driver,
        code!("dim"),
        vec![Aim::OnCurve(p(Point2 { x: -25.0, y: 0.0 })), at(Point2 { x: -33.0, y: 0.0 })],
        Vec::new(),
    )
}

/// Two, four and six circles in a row in one sketch, the six laid first and the view fitted on them and held, each
/// undone before the next: one number changes, not the drawing.
pub(super) fn circles_two_four_six(driver: &mut Driver, frames: &Path) -> Result<usize, String> {
    sketch_open(driver)?;
    circle(driver, p(Point2 { x: -25.0, y: 0.0 }), 4.0).map_err(said)?;
    for (place, (frame, copies)) in [(2, 6.0), (1, 4.0), (0, 2.0)].into_iter().enumerate() {
        circles_in_a_row(driver, copies)?;
        if place == 0 {
            fitted(driver)?;
        }
        write_view(driver, frames, &format!("{frame:02}"))?;
        driver.undo().map_err(said)?;
    }
    Ok(3)
}

/// The circle R4 of the row patterned along X ten apart, `copies` of it.
pub(super) fn circles_in_a_row(driver: &mut Driver, copies: f64) -> Result<(), String> {
    let values = vec![Typed::number(code!("count"), copies), Typed::number(code!("spacing"), 10.0)];
    applied_by(driver, code!("pattern-linear"), vec![Aim::OnCurve(p(Point2 { x: -21.0, y: 0.0 }))], values)
}
