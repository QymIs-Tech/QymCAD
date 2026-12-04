//! THE SCENES OF THE ASSEMBLY for the pictures of the help: parts made in an assembly, joints and relations between
//! them, a pattern of components, the check of interferences.

use super::{
    Aim, AnyId, Button, ChoiceKey, Corners, DragPath, Driver, End, FIRST_TOP, FieldKey, Fixture, Lit, ModeIs, ModeKey,
    NewDoc, Path, Point2, Point3, ScreenPoint, SwitchIs, SwitchKey, ToolUse, Typed, block, code, extrude, fitted,
    plane_xy, pointer_off, rectangle, said, sketch_on, taken_back, write_view,
};

/// Two blocks in an assembly, the second stepped into with its neighbours in context, its extrusion taken and the top
/// of the first clicked, 5 and Enter: the extrusion of the second stands on a face of the first by an external
/// reference, the first shown beside it in context; the view fitted on the two.
pub(super) fn neighbours_top_extruded(driver: &mut Driver) -> Result<(), String> {
    Fixture::TwoBlocksInAssembly.build(driver).map_err(said)?;
    let second = driver.root_parts().map_err(said)?.get(1).copied().ok_or("no second block")?;
    driver.open_row(AnyId::Component(second)).map_err(said)?;
    let switch = driver.say(qymcad_phrase::key!("wb-in-context"));
    driver.press_words(&switch).map_err(said)?;
    // the top of the first is clicked at the size the picture shows it
    fitted(driver)?;
    let extrude = driver.tool("part", code!("extrude")).map_err(said)?;
    driver.take(&extrude).map_err(said)?;
    driver.click_aim(&Aim::Face(FIRST_TOP)).map_err(said)?;
    driver.settle().map_err(said)?;
    driver.type_field(&FieldKey::of(code!("length")), "5").map_err(said)?;
    driver.enter().map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)
}

/// A point of the lower rim of the shaft of [`Fixture::BlockAndShaftInAssembly`], on the side the home view sees.
pub(super) const SHAFT_FOOT: Point3 = Point3 { x: 70.0, y: 10.0, z: 0.0 };

/// The block and the shaft, the shaft stood on the middle of the block's top by a revolute joint - the rim of its foot
/// clicked, so the anchor is the centre of the round - and the view fitted: the plate grounded by the first joint, the
/// post turning on it, the glyphs of both drawn.
pub(super) fn post_on_plate(driver: &mut Driver) -> Result<(), String> {
    Fixture::BlockAndShaftInAssembly.build(driver).map_err(said)?;
    let tool = driver.tool("assembly", code!("joint")).map_err(said)?;
    let revolute = ModeIs { group: ModeKey::of(code!("kind")), choice: ChoiceKey::of(code!("revolute")) };
    let using = ToolUse {
        modes: vec![revolute],
        end: End::Enter,
        ..ToolUse::of(tool, vec![Aim::Face(FIRST_TOP), Aim::Edge(SHAFT_FOOT)], Vec::new())
    };
    driver.use_tool(&using).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)
}

/// A part of the assembly worked in: a box from `corners` on XY, run `height` along Z - a negative height under XY.
pub(super) fn box_part(driver: &mut Driver, corners: Corners, height: f64) -> Result<(), String> {
    driver.run_named("assembly", code!("new-part")).map_err(said)?;
    sketch_on(driver, plane_xy()).map_err(said)?;
    rectangle(driver, corners).map_err(said)?;
    driver.finish_open().map_err(said)?;
    extrude(driver, height).map_err(said)?;
    driver.finish_open().map_err(said)
}

/// A hinge of a scene: where it is clicked and how it is driven.
pub(super) struct Hinge {
    /// A point of the top of the post, the first end.
    post: Point3,
    /// A point of the top of the arm lying on the post, the second end.
    arm: Point3,
    /// The turn it is driven at, degrees; none leaves it free.
    turn: Option<f64>,
}

/// The hinge `hinge` from the top of a post to an arm lying on it, held as the parts stand.
pub(super) fn hinge(driver: &mut Driver, hinge: &Hinge) -> Result<(), String> {
    let Hinge { post, arm, turn } = *hinge;
    let tool = driver.tool("assembly", code!("joint")).map_err(said)?;
    let revolute = ModeIs { group: ModeKey::of(code!("kind")), choice: ChoiceKey::of(code!("revolute")) };
    let held = SwitchIs { key: SwitchKey::of(code!("as-built")), is: Lit::On };
    let using = ToolUse {
        modes: vec![revolute],
        switches: vec![held],
        end: End::Enter,
        ..ToolUse::of(
            tool,
            vec![Aim::Face(post), Aim::Face(arm)],
            turn.map(|turn| Typed::number(code!("drive1"), turn)).into_iter().collect(),
        )
    };
    driver.use_tool(&using).map_err(said)?;
    driver.clear_selection().map_err(said)
}

/// The turns the arm of [`arm_driven`] is driven to, a frame each.
pub(super) const DRIVEN_TO: [f64; 3] = [0.0, 40.0, 80.0];

/// A drive over three frames: a base 26 x 20 x 8 under XY about the origin and an arm 62 x 10 x 6 lying on it across
/// its middle along X, a hinge from the middle of the top of the base to the middle of the arm driven to 0, 40 and 80
/// deg: the arm turns about the axis of the base. The view fitted on the arm along X and taken back so the arm stays
/// in it as it turns.
pub(super) fn arm_driven(driver: &mut Driver, frames: &Path) -> Result<usize, String> {
    driver.new_document(NewDoc::Assembly).map_err(said)?;
    box_part(driver, Corners { from: Point2 { x: -13.0, y: -10.0 }, to: Point2 { x: 13.0, y: 10.0 } }, -8.0)?;
    box_part(driver, Corners { from: Point2 { x: -31.0, y: -5.0 }, to: Point2 { x: 31.0, y: 5.0 } }, 6.0)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)?;
    taken_back(driver, DRIVE_LINES_BACK)?;
    pointer_off(driver)?;
    for (frame, turn) in DRIVEN_TO.into_iter().enumerate() {
        // the top of the base clicked beside the arm, in front of it
        let post = Point3 { x: -8.0, y: -8.0, z: 0.0 };
        hinge(driver, &Hinge { post, arm: Point3 { x: 20.0, y: 0.0, z: 6.0 }, turn: Some(turn) })?;
        pointer_off(driver)?;
        write_view(driver, frames, &format!("{frame:02}"))?;
        driver.undo().map_err(said)?;
    }
    Ok(DRIVEN_TO.len())
}

/// The lines of the wheel that take the view back from the arm along X so it stays clear of the edges turned 80 deg.
pub(super) const DRIVE_LINES_BACK: u32 = 1;

/// The turns the leading arm of [`arms_geared`] is driven to, a frame each; the driven arm turns twice as far.
pub(super) const LEADS: [f64; 3] = [0.0, 20.0, 40.0];

/// One post and its arm of [`arms_geared`]: a post 20 x 18 x 8 under XY about `x` on the X axis, an arm 34 x 8 x 5 on
/// it across its middle along X.
pub(super) fn post_and_arm(driver: &mut Driver, x: f64) -> Result<(), String> {
    box_part(driver, Corners { from: Point2 { x: x - 10.0, y: -9.0 }, to: Point2 { x: x + 10.0, y: 9.0 } }, -8.0)?;
    box_part(driver, Corners { from: Point2 { x: x - 17.0, y: -4.0 }, to: Point2 { x: x + 17.0, y: 4.0 } }, 5.0)
}

/// The hinges and the gear relation of [`arms_geared`], the first hinge driven at `lead` degrees.
pub(super) fn geared_at(driver: &mut Driver, lead: f64) -> Result<(), String> {
    hinge(driver, &Hinge { post: FIRST_POST, arm: Point3 { x: -20.0, y: 0.0, z: 5.0 }, turn: Some(lead) })?;
    hinge(driver, &Hinge { post: SECOND_POST, arm: Point3 { x: 40.0, y: 0.0, z: 5.0 }, turn: None })?;
    let names = ["Revolute 1", "Revolute 2"].map(|name| Aim::Named(name.to_owned()));
    driver.select(&names).map_err(said)?;
    let relation = driver.tool("assembly", code!("relation")).map_err(said)?;
    let ratio = vec![Typed::number(code!("ratio"), 2.0)];
    driver.use_tool(&ToolUse { end: End::Enter, ..ToolUse::of(relation, Vec::new(), ratio) }).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    pointer_off(driver)
}

/// How far the panel at the right is widened for the row of the gear of [`arms_geared`], points: the row overran it by
/// 75 points.
pub(super) const PANEL_WIDENED: f64 = 110.0;

/// The top of the first post of [`arms_geared`] in front of its arm, halfway between its edge and the arm: a click
/// there takes the face, its middle and its normal, not an edge and an axis along it.
pub(super) const FIRST_POST: Point3 = Point3 { x: -34.0, y: -6.5, z: 0.0 };

/// The top of the second post of [`arms_geared`], as [`FIRST_POST`].
pub(super) const SECOND_POST: Point3 = Point3 { x: 26.0, y: -6.5, z: 0.0 };

/// A relation over three frames: two posts 60 apart along X, both grounded, each with its arm on a hinge, a gear
/// relation of ratio 2 between the hinges made with the first hinge driven at 0; then the first hinge selected by its
/// row and its turn typed into its card, 20 and 40 deg, as a person turns the pinion: the second arm turns 40 and 80.
/// The relation holds the arms where they stand when it is made, so the turn is typed after it. The camera fitted on
/// the arms along X.
pub(super) fn arms_geared(driver: &mut Driver, frames: &Path) -> Result<usize, String> {
    driver.new_document(NewDoc::Assembly).map_err(said)?;
    post_and_arm(driver, -30.0)?;
    post_and_arm(driver, 30.0)?;
    // the parts are clicked at the size they are seen at in the frames
    driver.clear_selection().map_err(said)?;
    fitted(driver)?;
    let ground = driver.tool("assembly", code!("ground")).map_err(said)?;
    let posts = vec![Aim::Face(FIRST_POST), Aim::Face(SECOND_POST)];
    driver.use_tool(&ToolUse { end: End::InHand, ..ToolUse::of(ground, posts, Vec::new()) }).map_err(said)?;
    driver.put_down().map_err(said)?;
    geared_at(driver, 0.0)?;
    // the row of the gear in the panel of the joints is wider than the panel, and the panel's words run left over
    // the view: the panel is widened by its edge, as a person widens it, until they fit
    let clear = driver.view().map_err(said)?.clear;
    let edge = ScreenPoint { x: clear.max.x + 3.0, y: clear.min.y.midpoint(clear.max.y) };
    let wider = ScreenPoint { x: edge.x - PANEL_WIDENED, y: edge.y };
    let path =
        DragPath { from: qymcad_ui::pos_of(edge), to: qymcad_ui::pos_of(wider), button: Button::Primary, steps: None };
    driver.drag(&path).map_err(said)?;
    pointer_off(driver)?;
    write_view(driver, frames, "00")?;
    for (frame, lead) in LEADS.into_iter().enumerate().skip(1) {
        // the hinge selected by its row in the panel, its turn typed into its card, as a person turns the pinion
        let row = driver.place_of("Revolute 1").map_err(said)?;
        driver.click(row).map_err(said)?;
        driver.settle().map_err(said)?;
        // the card of the properties stands over the edge of the view clear of the panels, its caption on one side of
        // that edge and its field on the other, so neither the view nor the panels hold both: the field is the input
        // on the row of the caption "Angle" of the card, right of it
        let caption = driver
            .widgets("Angle")
            .into_iter()
            .filter_map(|node| node.bounds)
            .max_by(|a, b| a.min.x.total_cmp(&b.min.x));
        let caption = caption.ok_or("the card shows no angle")?;
        let field = driver
            .harness()
            .seen()
            .nodes
            .iter()
            .filter(|node| node.role == "TextInput")
            .filter_map(|node| node.bounds)
            .find(|at| at.min.x > caption.max.x && at.y_range().contains(caption.center().y))
            .ok_or("the card shows no field of the angle")?;
        driver.click(field.center()).map_err(said)?;
        driver.replace_text(&format!("{lead}")).map_err(said)?;
        driver.enter().map_err(said)?;
        driver.clear_selection().map_err(said)?;
        pointer_off(driver)?;
        write_view(driver, frames, &format!("{frame:02}"))?;
    }
    Ok(LEADS.len())
}

/// An assembly of a plate 60 x 40 x 12 on XY and a post 16 x 16 x 34 standing at (22, 12) from XY, sunk 12 into the
/// plate, the check of interferences switched on by its chip on the path bar: the panel of the joints counts the
/// overlap in red, while the view shows a post standing on a plate.
pub(super) fn post_sunk_in_plate(driver: &mut Driver) -> Result<(), String> {
    driver.new_document(NewDoc::Assembly).map_err(said)?;
    box_part(driver, Corners { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 60.0, y: 40.0 } }, 12.0)?;
    box_part(driver, Corners { from: Point2 { x: 22.0, y: 12.0 }, to: Point2 { x: 38.0, y: 28.0 } }, 34.0)?;
    driver.clear_selection().map_err(said)?;
    let check = driver.say(qymcad_phrase::key!("settings-show-interference"));
    driver.press_words(&check).map_err(said)?;
    fitted(driver)
}

/// An assembly of a base 100 x 40 x 8 under XY and a post 14 x 14 x 30 on it at (10, 13), the post patterned along X
/// four times at a pitch of 22: four posts in a row, one row of the timeline.
pub(super) fn posts_in_a_row(driver: &mut Driver) -> Result<(), String> {
    driver.new_document(NewDoc::Assembly).map_err(said)?;
    driver.run_named("assembly", code!("new-part")).map_err(said)?;
    sketch_on(driver, plane_xy()).map_err(said)?;
    rectangle(driver, Corners { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 100.0, y: 40.0 } }).map_err(said)?;
    driver.finish_open().map_err(said)?;
    // a negative length runs against the normal of XY: the base lies under the plane the post stands on
    extrude(driver, -8.0).map_err(said)?;
    driver.finish_open().map_err(said)?;
    driver.run_named("assembly", code!("new-part")).map_err(said)?;
    block(driver, Corners { from: Point2 { x: 10.0, y: 13.0 }, to: Point2 { x: 24.0, y: 27.0 } }, 30.0)
        .map_err(said)?;
    driver.finish_open().map_err(said)?;
    let pattern = driver.tool("assembly", code!("comp-pattern")).map_err(said)?;
    let row = vec![Typed::number(code!("count"), 4.0), Typed::number(code!("pitch"), 22.0)];
    let post_top = Point3 { x: 17.0, y: 20.0, z: 30.0 };
    driver
        .use_tool(&ToolUse { end: End::Enter, ..ToolUse::of(pattern, vec![Aim::Face(post_top)], row) })
        .map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)
}
