//! THE SCENES OF THE PART for the pictures of the help: a document built through the window and a tool of the part
//! applied in it, the state of each frame named by the article.

use super::sketch::{at, sketch_open};
use super::{
    Aim, AnyId, ChoiceKey, Code, Corners, Driver, End, FIRST_TOP, FeatureCode, FieldKey, Fixture, Lit, ModeIs, ModeKey,
    NewDoc, Path, Point2, Point3, SwitchIs, SwitchKey, ToolUse, Typed, circle, code, extrude, fitted, lines, plane_xy,
    plane_xz, pointer_off, rectangle, said, select_rows, sketch_on, taken_back, write_view,
};

/// A point of the top of [`Fixture::Block`] off the hole of [`Fixture::BlockWithHole`].
pub(super) const PLATE_TOP: Point3 = Point3 { x: 8.0, y: 6.0, z: 10.0 };

/// The middle of the right face of [`Fixture::Block`], the face x = 40.
pub(super) const PLATE_RIGHT: Point3 = Point3 { x: 40.0, y: 15.0, z: 5.0 };

/// The block drilled through, mirrored about its right face as a new body: the plate with its hole and its reflection,
/// one feature.
pub(super) fn plate_mirrored(driver: &mut Driver) -> Result<(), String> {
    Fixture::BlockWithHole.build(driver).map_err(said)?;
    let tool = driver.tool("part", code!("mirror")).map_err(said)?;
    let using = ToolUse {
        end: End::Enter,
        ..ToolUse::of(tool, vec![Aim::Face(PLATE_TOP), Aim::Face(PLATE_RIGHT)], Vec::new())
    };
    driver.use_tool(&using).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)
}

/// The block patterned three along X, 55 apart, and two along Y, 45 apart, every copy a body of its own: a grid of 3 x 2.
pub(super) fn block_in_a_grid(driver: &mut Driver) -> Result<(), String> {
    Fixture::Block.build(driver).map_err(said)?;
    let tool = driver.tool("part", code!("array-linear")).map_err(said)?;
    let second = SwitchIs { key: SwitchKey::of(code!("second")), is: Lit::On };
    let values = vec![
        Typed::number(code!("copies"), 3.0),
        Typed::number(code!("step-x"), 55.0),
        Typed::number(code!("copies-2"), 2.0),
        Typed::number(code!("step-2-y"), 45.0),
    ];
    let using =
        ToolUse { switches: vec![second], end: End::Enter, ..ToolUse::of(tool, vec![Aim::Face(FIRST_TOP)], values) };
    driver.use_tool(&using).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)
}

/// A rectangle 18 x 13 on XZ standing 7 above the X axis, turned 270° about X: a ring with a quarter left open,
/// as the article shows a profile away from the axis.
pub(super) fn ring_turned(driver: &mut Driver) -> Result<(), String> {
    driver.new_document(NewDoc::Part).map_err(said)?;
    sketch_on(driver, plane_xz()).map_err(said)?;
    rectangle(driver, Corners { from: Point2 { x: -9.0, y: 7.0 }, to: Point2 { x: 9.0, y: 20.0 } }).map_err(said)?;
    driver.finish_open().map_err(said)?;
    let sketch = driver.last_node(Some(FeatureCode::Sketch)).map_err(said)?;
    driver.select_row(sketch).map_err(said)?;
    let tool = driver.tool("part", code!("revolve")).map_err(said)?;
    // the first axis of the sheet of XZ lies along the world's X, which the profile stands off
    let about_x = ModeIs { group: ModeKey::of(code!("sheet-axis")), choice: ChoiceKey::of(code!("first-axis")) };
    let using = ToolUse {
        modes: vec![about_x],
        end: End::Enter,
        ..ToolUse::of(tool, Vec::new(), vec![Typed::number(code!("angle"), 270.0)])
    };
    driver.use_tool(&using).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)
}

/// A square 30 across on XY and a circle R11 on a datum plane 34 above it, lofted: the transition from a square
/// at the bottom to a circle at the top in one operation.
pub(super) fn square_to_circle(driver: &mut Driver) -> Result<(), String> {
    lofted(driver, Vec::new())?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)
}

/// The square and the circle of [`square_to_circle`] lofted with the modes `modes` of the loft.
pub(super) fn lofted(driver: &mut Driver, modes: Vec<ModeIs>) -> Result<(), String> {
    driver.new_document(NewDoc::Part).map_err(said)?;
    sketch_on(driver, plane_xy()).map_err(said)?;
    rectangle(driver, Corners { from: Point2 { x: -15.0, y: -15.0 }, to: Point2 { x: 15.0, y: 15.0 } })
        .map_err(said)?;
    driver.finish_open().map_err(said)?;
    let lower = driver.last_node(Some(FeatureCode::Sketch)).map_err(said)?;
    let datum = driver.tool("part", code!("datum-plane")).map_err(said)?;
    driver.use_tool(&ToolUse::of(datum, vec![plane_xy()], vec![Typed::number(code!("offset"), 34.0)])).map_err(said)?;
    let plane = driver.last_node(None).map_err(said)?;
    let words = driver.row_words(plane).map_err(said)?;
    sketch_on(driver, Aim::Named(words)).map_err(said)?;
    circle(driver, Point2 { x: 0.0, y: 0.0 }, 11.0).map_err(said)?;
    driver.finish_open().map_err(said)?;
    let upper = driver.last_node(Some(FeatureCode::Sketch)).map_err(said)?;
    select_rows(driver, &[lower, upper]).map_err(said)?;
    let tool = driver.tool("part", code!("loft")).map_err(said)?;
    driver.use_tool(&ToolUse { modes, end: End::Enter, ..ToolUse::of(tool, Vec::new(), Vec::new()) }).map_err(said)
}

/// A point of the side of the loft of [`square_to_circle`], halfway up its side facing +X.
pub(super) const LOFT_SIDE: Point3 = Point3 { x: 13.0, y: 0.0, z: 17.0 };

/// The loft of [`square_to_circle`] made a surface, then thickened 2 outwards: a wall grown from a surface, the plate
/// standing alone, as the part has no solid to weld it to.
pub(super) fn surface_thickened(driver: &mut Driver) -> Result<(), String> {
    let surface = ModeIs { group: ModeKey::of(code!("combine")), choice: ChoiceKey::of(code!("surface")) };
    lofted(driver, vec![surface])?;
    let tool = driver.tool("part", code!("thicken")).map_err(said)?;
    let using = ToolUse {
        end: End::Enter,
        ..ToolUse::of(tool, vec![Aim::Face(LOFT_SIDE)], vec![Typed::number(code!("value"), 2.0)])
    };
    driver.use_tool(&using).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)
}

/// The block with the tool `tool` of the part in hand on its top: the gizmo of a move with its arrows and rings at the
/// middle of the body, the box of a pattern by the picks.
pub(super) fn block_with_tool_in_hand(driver: &mut Driver, tool: Code) -> Result<(), String> {
    Fixture::Block.build(driver).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)?;
    let id = driver.tool("part", tool).map_err(said)?;
    let using = ToolUse { end: End::InHand, ..ToolUse::of(id, vec![Aim::Face(FIRST_TOP)], Vec::new()) };
    driver.use_tool(&using).map_err(said)?;
    // the click that took the tool left the pointer on the block: it is taken off again
    pointer_off(driver)
}

/// A circle 10 across on XY swept along a path on XZ that rises 30 and bends off 26 across and 14 up: a round section run along a
/// path with a bend.
pub(super) fn round_along_a_bend(driver: &mut Driver) -> Result<(), String> {
    driver.new_document(NewDoc::Part).map_err(said)?;
    sketch_on(driver, plane_xy()).map_err(said)?;
    circle(driver, Point2 { x: 0.0, y: 0.0 }, 5.0).map_err(said)?;
    driver.finish_open().map_err(said)?;
    let profile = driver.last_node(Some(FeatureCode::Sketch)).map_err(said)?;
    sketch_on(driver, plane_xz()).map_err(said)?;
    let bend = [Point2 { x: 0.0, y: 0.0 }, Point2 { x: 0.0, y: 30.0 }, Point2 { x: 26.0, y: 44.0 }];
    lines(driver, &bend).map_err(said)?;
    driver.finish_open().map_err(said)?;
    let path = driver.last_node(Some(FeatureCode::Sketch)).map_err(said)?;
    select_rows(driver, &[profile, path]).map_err(said)?;
    let tool = driver.tool("part", code!("sweep")).map_err(said)?;
    driver.use_tool(&ToolUse { end: End::Enter, ..ToolUse::of(tool, Vec::new(), Vec::new()) }).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)
}

/// A block 14 x 10 x 6 standing 26 to 40 off the Z axis, patterned eight times about the Z axis of the part.
pub(super) fn eight_about_z(driver: &mut Driver) -> Result<(), String> {
    driver.new_document(NewDoc::Part).map_err(said)?;
    sketch_on(driver, plane_xy()).map_err(said)?;
    rectangle(driver, Corners { from: Point2 { x: 26.0, y: -5.0 }, to: Point2 { x: 40.0, y: 5.0 } }).map_err(said)?;
    driver.finish_open().map_err(said)?;
    extrude(driver, 6.0).map_err(said)?;
    let tool = driver.tool("part", code!("array-circular")).map_err(said)?;
    let values = vec![Typed::number(code!("copies"), 8.0), Typed::number(code!("angle"), 360.0)];
    let top = Point3 { x: 33.0, y: 0.0, z: 6.0 };
    driver.use_tool(&ToolUse { end: End::Enter, ..ToolUse::of(tool, vec![Aim::Face(top)], values) }).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)
}

/// A box 30 x 30 x 20 and beside it a cylinder R12, 26 high: two of the six primitives, a body each from sizes alone.
pub(super) fn box_and_cylinder(driver: &mut Driver) -> Result<(), String> {
    driver.new_document(NewDoc::Part).map_err(said)?;
    let cube = driver.tool("part", code!("box")).map_err(said)?;
    let sizes = vec![
        Typed::number(code!("width"), 30.0),
        Typed::number(code!("depth"), 30.0),
        Typed::number(code!("height"), 20.0),
    ];
    driver.use_tool(&ToolUse { end: End::Enter, ..ToolUse::of(cube, Vec::new(), sizes) }).map_err(said)?;
    let cylinder = driver.tool("part", code!("cylinder")).map_err(said)?;
    let sizes = vec![
        Typed::number(code!("radius"), 12.0),
        Typed::number(code!("height"), 26.0),
        Typed::number(code!("shift-x"), 55.0),
        Typed::number(code!("shift-y"), 15.0),
    ];
    driver.use_tool(&ToolUse { end: End::Enter, ..ToolUse::of(cylinder, Vec::new(), sizes) }).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)
}

/// The block split at 5 below its top into two bodies, the upper moved 15 along X and 2 down into the lower: two
/// bodies of one part overlapping; then the lower cut by the upper, A - B. Two frames, one camera.
pub(super) fn pieces_cut_one_by_another(driver: &mut Driver, frames: &Path) -> Result<usize, String> {
    Fixture::Block.build(driver).map_err(said)?;
    let split = driver.tool("part", code!("split-body")).map_err(said)?;
    let below = vec![Typed::number(code!("offset"), -5.0)];
    driver
        .use_tool(&ToolUse { end: End::Enter, ..ToolUse::of(split, vec![Aim::Face(FIRST_TOP)], below) })
        .map_err(said)?;
    let moved = driver.tool("part", code!("gizmo-step")).map_err(said)?;
    let by = vec![Typed::number(code!("move-x"), 15.0), Typed::number(code!("move-z"), -2.0)];
    driver
        .use_tool(&ToolUse { end: End::Enter, ..ToolUse::of(moved, vec![Aim::Face(FIRST_TOP)], by) })
        .map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)?;
    write_view(driver, frames, "00")?;
    // A is the lower piece, clicked on its front; B the upper, clicked on its top where it stands now
    let lower = driver.aim(&Aim::Face(Point3 { x: 8.0, y: 0.0, z: 1.5 })).map_err(said)?;
    driver.click(lower).map_err(said)?;
    let boolean = driver.tool("part", code!("boolean")).map_err(said)?;
    let upper = Aim::Face(Point3 { x: 40.0, y: 15.0, z: 8.0 });
    driver.use_tool(&ToolUse { end: End::Enter, ..ToolUse::of(boolean, vec![upper], Vec::new()) }).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    write_view(driver, frames, "01")?;
    Ok(2)
}

/// The four edges of the rim of the opening of the block shelled 2 with its top open: the inner contour at the top.
pub(super) const RIM: [Point3; 4] = [
    Point3 { x: 20.0, y: 2.0, z: 10.0 },
    Point3 { x: 38.0, y: 15.0, z: 10.0 },
    Point3 { x: 20.0, y: 28.0, z: 10.0 },
    Point3 { x: 2.0, y: 15.0, z: 10.0 },
];

/// A point of the middle of the top of the block, where a patch over the opening of the shelled block lies.
pub(super) const OPENING: Point3 = Point3 { x: 20.0, y: 15.0, z: 10.0 };

/// The block shelled 2 inwards with its top taken away: an open box.
pub(super) fn open_box(driver: &mut Driver) -> Result<(), String> {
    Fixture::Block.build(driver).map_err(said)?;
    let shell = driver.tool("part", code!("shell")).map_err(said)?;
    let wall = vec![Typed::number(code!("thickness"), 2.0)];
    driver.use_tool(&ToolUse { end: End::Enter, ..ToolUse::of(shell, vec![Aim::Face(FIRST_TOP)], wall) }).map_err(said)
}

/// The rim of the opening of [`open_box`] patched by its four edges.
pub(super) fn rim_patched(driver: &mut Driver) -> Result<(), String> {
    let patch = driver.tool("part", code!("patch")).map_err(said)?;
    let rim = RIM.iter().map(|at| Aim::Edge(*at)).collect();
    driver.use_tool(&ToolUse { end: End::Enter, ..ToolUse::of(patch, rim, Vec::new()) }).map_err(said)
}

/// The patch step by step: the open box, the four edges of its rim picked with the patch in hand, the surface spanned.
pub(super) fn opening_patched(driver: &mut Driver, frames: &Path) -> Result<usize, String> {
    open_box(driver)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)?;
    write_view(driver, frames, "00")?;
    let patch = driver.tool("part", code!("patch")).map_err(said)?;
    driver.take(&patch).map_err(said)?;
    for at in RIM {
        driver.click_aim(&Aim::Edge(at)).map_err(said)?;
    }
    pointer_off(driver)?;
    write_view(driver, frames, "01")?;
    driver.enter().map_err(said)?;
    driver.clear_selection().map_err(said)?;
    pointer_off(driver)?;
    write_view(driver, frames, "02")?;
    Ok(3)
}

/// What a patch is for, over four frames: the open box, its opening patched, the patch thickened 2 into a lid, the lid
/// and the box made one body. Drawn from the last back by undo, the camera fitted on the whole part.
pub(super) fn open_box_closed(driver: &mut Driver, frames: &Path) -> Result<usize, String> {
    open_box(driver)?;
    rim_patched(driver)?;
    let thicken = driver.tool("part", code!("thicken")).map_err(said)?;
    // the patch faces into the box: a negative thickness grows the lid outwards, over the rim
    let lid = vec![Typed::number(code!("value"), -2.0)];
    driver
        .use_tool(&ToolUse { end: End::Enter, ..ToolUse::of(thicken, vec![Aim::Face(OPENING)], lid) })
        .map_err(said)?;
    let boolean = driver.tool("part", code!("boolean")).map_err(said)?;
    let union = ModeIs { group: ModeKey::of(code!("op")), choice: ChoiceKey::of(code!("union")) };
    let lid_top = Point3 { x: 20.0, y: 15.0, z: 12.0 };
    let both = vec![Aim::Face(Point3 { x: 20.0, y: 0.0, z: 5.0 }), Aim::Face(lid_top)];
    driver
        .use_tool(&ToolUse { modes: vec![union], end: End::Enter, ..ToolUse::of(boolean, both, Vec::new()) })
        .map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)?;
    write_view(driver, frames, "03")?;
    for frame in ["02", "01", "00"] {
        driver.undo().map_err(said)?;
        driver.clear_selection().map_err(said)?;
        pointer_off(driver)?;
        write_view(driver, frames, frame)?;
    }
    Ok(4)
}

/// The sheet of the face seen through `at` copied off the block, its row returned.
pub(super) fn face_copied(driver: &mut Driver, at: Point3) -> Result<AnyId, String> {
    let copy = driver.tool("part", code!("face-copy")).map_err(said)?;
    driver
        .use_tool(&ToolUse { end: End::Enter, ..ToolUse::of(copy, vec![Aim::Face(at)], Vec::new()) })
        .map_err(said)?;
    driver.last_node(Some(FeatureCode::FaceCopy)).map_err(said)
}

/// The body seen through `at` moved `by` along Z by the move of a body.
pub(super) fn moved_up(driver: &mut Driver, at: Point3, by: f64) -> Result<(), String> {
    let moved = driver.tool("part", code!("gizmo-step")).map_err(said)?;
    let shift = vec![Typed::number(code!("move-z"), by)];
    driver.use_tool(&ToolUse { end: End::Enter, ..ToolUse::of(moved, vec![Aim::Face(at)], shift) }).map_err(said)?;
    driver.clear_selection().map_err(said)
}

/// A point of the right side of the block, where no sheet copied off its top or front lies.
pub(super) const BLOCK_RIGHT: Point3 = Point3 { x: 40.0, y: 15.0, z: 5.0 };

/// A point of the front of the block, and of the sheet copied off it.
pub(super) const BLOCK_FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 5.0 };

/// Stitching over three frames, as two frames cannot show it - sheets meeting edge to edge look the same before and
/// after: the top and the front of the block copied off, the block lowered 25 away from them, the front sheet lowered
/// 5 more, two sheets apart; the two edge to edge stitched, the one sheet selected whole; the stitched sheet thickened
/// 2 into one bent plate. Drawn from the last back by undo, the camera fitted on the plate.
pub(super) fn sheets_stitched(driver: &mut Driver, frames: &Path) -> Result<usize, String> {
    Fixture::Block.build(driver).map_err(said)?;
    face_copied(driver, FIRST_TOP)?;
    face_copied(driver, BLOCK_FRONT)?;
    moved_up(driver, BLOCK_RIGHT, -25.0)?;
    let stitch = driver.tool("part", code!("stitch")).map_err(said)?;
    let sheets = vec![Aim::Face(FIRST_TOP), Aim::Face(BLOCK_FRONT)];
    driver.use_tool(&ToolUse { end: End::Enter, ..ToolUse::of(stitch, sheets, Vec::new()) }).map_err(said)?;
    let thicken = driver.tool("part", code!("thicken")).map_err(said)?;
    let plate = vec![Typed::number(code!("value"), 2.0)];
    driver
        .use_tool(&ToolUse { end: End::Enter, ..ToolUse::of(thicken, vec![Aim::Face(FIRST_TOP)], plate) })
        .map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)?;
    write_view(driver, frames, "02")?;
    driver.undo().map_err(said)?;
    driver.clear_selection().map_err(said)?;
    // a double click takes the stitched sheet whole: it lights as one
    let sheet = driver.aim(&Aim::Face(FIRST_TOP)).map_err(said)?;
    driver.double_click(sheet).map_err(said)?;
    pointer_off(driver)?;
    write_view(driver, frames, "01")?;
    driver.undo().map_err(said)?;
    driver.clear_selection().map_err(said)?;
    moved_up(driver, BLOCK_FRONT, -5.0)?;
    pointer_off(driver)?;
    write_view(driver, frames, "00")?;
    Ok(3)
}

/// The face copy over three frames: the block; its top copied off and the block lowered 16 away from it, the copy a
/// surface of its own; the sheet handed back in place of the top, the block grown up to it. Drawn from the last back
/// by undo.
pub(super) fn face_copied_and_handed_back(driver: &mut Driver, frames: &Path) -> Result<usize, String> {
    Fixture::Block.build(driver).map_err(said)?;
    face_copied(driver, FIRST_TOP)?;
    moved_up(driver, BLOCK_RIGHT, -16.0)?;
    let replace = driver.tool("part", code!("surface-replace")).map_err(said)?;
    // the lowered top seen past the sheet: the iso view looks at it from the right front, clear of the sheet's edge
    let picks = vec![Aim::Face(Point3 { x: 35.0, y: 25.0, z: -6.0 }), Aim::Face(FIRST_TOP)];
    driver.use_tool(&ToolUse { end: End::Enter, ..ToolUse::of(replace, picks, Vec::new()) }).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)?;
    write_view(driver, frames, "02")?;
    driver.undo().map_err(said)?;
    driver.clear_selection().map_err(said)?;
    pointer_off(driver)?;
    write_view(driver, frames, "01")?;
    // the move of the block undone: the copy lies on the top again, as the block was
    driver.undo().map_err(said)?;
    driver.clear_selection().map_err(said)?;
    pointer_off(driver)?;
    write_view(driver, frames, "00")?;
    Ok(3)
}

/// The mesh of the block clicked with the recognition in hand: the bar counts the planes Enter builds.
pub(super) fn mesh_in_recognition(driver: &mut Driver) -> Result<(), String> {
    Fixture::MeshOfBlock.build(driver).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)?;
    let recognise = driver.tool("part", code!("recognise")).map_err(said)?;
    driver.take(&recognise).map_err(said)?;
    driver.click_aim(&Aim::Face(FIRST_TOP)).map_err(said)?;
    pointer_off(driver)
}

/// The mesh of the block with a side of a plane chosen in the recognition: XY raised by 6, the side under it - the bar
/// counts its planes, the arrow stands at the cut.
pub(super) fn mesh_side_in_recognition(driver: &mut Driver) -> Result<(), String> {
    mesh_in_recognition(driver)?;
    let by_plane = ModeIs { group: ModeKey::of(code!("part")), choice: ChoiceKey::of(code!("by-plane")) };
    driver.set_mode(&by_plane).map_err(said)?;
    driver.click_aim(&plane_xy()).map_err(said)?;
    driver.type_field(&FieldKey::of(code!("offset")), "6").map_err(said)?;
    driver.settle().map_err(said)?;
    pointer_off(driver)
}

/// The mesh of the block with the move in hand, a copy of it carried 50 along X.
pub(super) fn mesh_copied_beside(driver: &mut Driver) -> Result<(), String> {
    Fixture::MeshOfBlock.build(driver).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)?;
    taken_back(driver, PLANE_LINES_BACK)?;
    let tool = driver.tool("part", code!("gizmo-step")).map_err(said)?;
    driver.take(&tool).map_err(said)?;
    driver.click_aim(&Aim::Face(FIRST_TOP)).map_err(said)?;
    driver.set_switch(&SwitchIs { key: SwitchKey::of(code!("move-copy")), is: Lit::On }).map_err(said)?;
    driver.type_field(&FieldKey::of(code!("move-x")), "50").map_err(said)?;
    driver.settle().map_err(said)?;
    pointer_off(driver)
}

/// The block with a datum plane 15 over its top: what is built from when there is no face yet.
pub(super) fn plane_over_the_block(driver: &mut Driver) -> Result<(), String> {
    Fixture::Block.build(driver).map_err(said)?;
    let id = driver.tool("part", code!("datum-plane")).map_err(said)?;
    let offset = vec![Typed::number(code!("offset"), 15.0)];
    driver
        .use_tool(&ToolUse { end: End::Enter, ..ToolUse::of(id, vec![Aim::Face(FIRST_TOP)], offset) })
        .map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)?;
    // the fit frames the bodies alone and the plane, wider than the block, runs past the view
    taken_back(driver, PLANE_LINES_BACK)?;
    // the plane is drawn as a faint outline; selected by its row, it is drawn in the colour of the selection
    let plane = driver.last_node(Some(FeatureCode::Plane)).map_err(said)?;
    driver.select_row(plane).map_err(said)?;
    pointer_off(driver)
}

/// The lines of the wheel that take the view back from the fitted block until its datum plane is seen whole.
pub(super) const PLANE_LINES_BACK: u32 = 8;

/// The block drilled through 20 across, the wall of its hole clicked with the measure in hand: the program answers with
/// the diameter. The wall clicked is the far side of the hole, the side the home view sees.
pub(super) fn hole_wall_measured(driver: &mut Driver) -> Result<(), String> {
    Fixture::BlockWithHole.build(driver).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)?;
    let id = driver.tool("part", code!("measure")).map_err(said)?;
    let wall = vec![Aim::Face(Point3 { x: 12.93, y: 22.07, z: 6.0 })];
    driver.use_tool(&ToolUse { end: End::InHand, ..ToolUse::of(id, wall, Vec::new()) }).map_err(said)?;
    pointer_off(driver)
}

/// The block, its extrusion reopened by a double click on its row: the box of the extrusion at the tip of its arrow.
pub(super) fn extrusion_reopened(driver: &mut Driver) -> Result<(), String> {
    Fixture::Block.build(driver).map_err(said)?;
    driver.clear_selection().map_err(said)?;
    fitted(driver)?;
    let extrusion = driver.last_node(Some(FeatureCode::Prism)).map_err(said)?;
    driver.open_row(extrusion).map_err(said)?;
    driver.settle().map_err(said)
}

/// A rectangle just drawn, the tool still in hand: its box with the width and the height.
pub(super) fn rectangle_in_hand(driver: &mut Driver) -> Result<(), String> {
    sketch_open(driver)?;
    let id = driver.tool("sketch", code!("rect")).map_err(said)?;
    let using = ToolUse {
        end: End::InHand,
        ..ToolUse::of(id, vec![at(Point2 { x: -25.0, y: -15.0 }), at(Point2 { x: 25.0, y: 15.0 })], Vec::new())
    };
    driver.use_tool(&using).map_err(said)?;
    fitted(driver)
}
