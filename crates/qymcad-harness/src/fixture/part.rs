//! THE FIXTURES OF THE PART'S CONTRACTS: the block and what is done to it (a hole, sheets copied out, a boss, a
//! split), a cylinder, the mesh of the block imported, two sketches selected for a sweep and a loft.

use qymcad_doc::AnyId;
use qymcad_math::{Point2, Point3};
use qymcad_tool::kit::BLOCK;
use qymcad_tool::{Aim, code};

use super::steps::{
    Corners, HoleSize, PART, Round, SKETCH, Setup, Side, block, circle, cylinder, dimension, extrude, face_copy, hole,
    new_part, plane_xy, plane_xz, plane_yz, rectangle, select_rows, sized_rectangle, sketch_on, width_dimension,
};
use crate::driver::Driver;
use crate::error::DriverError;
use crate::person::{ToolUse, Typed};

/// The middle of the top of the block, where the contracts click it.
const TOP: Point3 = BLOCK.top();

/// The middle of the front of the block.
const FRONT: Point3 = BLOCK.front();

/// How deep the holes of the fixtures are drilled, mm: past the block's 10, so they go right through.
pub(super) const THROUGH: f64 = 15.0;

/// The height of the loft's upper square over the lower, mm.
const LOFT_RISE: f64 = 30.0;

/// How far below the top of the block the split of the pieces runs, mm.
const SPLIT_BELOW: f64 = 5.0;

/// A new part, nothing in it.
pub(super) fn first_part(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    new_part(driver, setup)
}

/// A new part with a finished sketch of the sized 40 x 30 rectangle on XY, the sketch selected.
pub(super) fn rectangle_sketch(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    new_part(driver, setup)?;
    sketch_on(driver, plane_xy())?;
    sized_rectangle(driver, Corners { from: Point2 { x: 0.0, y: 0.0 }, to: block_far() })?;
    driver.finish_open()?;
    let sketch = driver.last_node(Some(qymcad_doc::FeatureCode::Sketch))?;
    driver.select_row(sketch)
}

/// The far corner of the block's rectangle on XY.
pub(super) const fn block_far() -> Point2 {
    Point2 { x: BLOCK.width, y: BLOCK.depth }
}

/// The block 40 x 30 x 10 from the origin ([`BLOCK`]).
pub(super) fn block_fixture(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    new_part(driver, setup)?;
    block(driver, Corners { from: Point2 { x: 0.0, y: 0.0 }, to: block_far() }, BLOCK.height)
}

/// The block drilled right through at (20, 15), 20 across.
pub(super) fn block_with_hole(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    block_fixture(driver, setup)?;
    hole(driver, TOP, HoleSize { diameter: 20.0, depth: THROUGH })
}

/// The block with holes of two diameters drilled from its top - 6 right through at (8, 8) and (32, 8), 10 across and
/// 5 deep at (20, 22) - and one 4 across, 5 deep, into its front at x 20, 5 up: a hole a drill from the top cannot
/// make.
pub(super) fn block_with_holes(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    block_fixture(driver, setup)?;
    let top = |x: f64, y: f64| BLOCK.on_top(Point2 { x, y });
    hole(driver, top(8.0, 8.0), HoleSize { diameter: 6.0, depth: THROUGH })?;
    hole(driver, top(32.0, 8.0), HoleSize { diameter: 6.0, depth: THROUGH })?;
    hole(driver, top(20.0, 22.0), HoleSize { diameter: 10.0, depth: 5.0 })?;
    hole(driver, Point3 { x: 20.0, y: 0.0, z: 5.0 }, HoleSize { diameter: 4.0, depth: 5.0 })
}

/// A plate 60 x 40 x 10 with a boss R8, 20 high, standing on three of its corners - (0, 0), (60, 0), (30, 40) - and
/// joined to it: 34053.0965 mm^3.
pub(super) fn plate_with_bosses(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    new_part(driver, setup)?;
    block(driver, Corners { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 60.0, y: 40.0 } }, 10.0)?;
    // each boss a sketch of its own: a sketch of several closed contours takes none of them at once
    for centre in [Point2 { x: 0.0, y: 0.0 }, Point2 { x: 60.0, y: 0.0 }, Point2 { x: 30.0, y: 40.0 }] {
        cylinder(driver, Round { centre, radius: 8.0 }, 20.0)?;
    }
    Ok(())
}

/// The block with a boss 20 x 10 x 10 on its top at (10, 10) and a bore 4 across, 15 deep, down the middle of the boss.
pub(super) fn block_with_boss_and_bore(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    block_fixture(driver, setup)?;
    sketch_on(driver, Aim::Face(TOP))?;
    rectangle(driver, Corners { from: Point2 { x: 10.0, y: 10.0 }, to: Point2 { x: 30.0, y: 20.0 } })?;
    driver.finish_open()?;
    extrude(driver, 10.0)?;
    hole(driver, Point3 { x: 20.0, y: 15.0, z: 20.0 }, HoleSize { diameter: 4.0, depth: 15.0 })
}

/// The block drilled right through at (20, 15) with the tap drill of M20, 17.5 across.
pub(super) fn block_tapped_for_m20(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    block_fixture(driver, setup)?;
    hole(driver, TOP, HoleSize { diameter: 17.5, depth: THROUGH })
}

/// A cylinder 20 across and 10 high about (20, 15).
pub(super) fn cylinder_body(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    new_part(driver, setup)?;
    cylinder(driver, Round { centre: Point2 { x: 20.0, y: 15.0 }, radius: 10.0 }, 10.0)
}

/// The middles of the front uprights of the block, rounded by [`block_with_posts`].
pub(super) const UPRIGHTS: [Point3; 2] = [Point3 { x: 0.0, y: 0.0, z: 5.0 }, Point3 { x: 40.0, y: 0.0, z: 5.0 }];
/// The radius the uprights are rounded at, mm.
pub(super) const POSTS_RADIUS: f64 = 3.0;

/// The block with its front uprights rounded [`POSTS_RADIUS`], through the fillet tool.
pub(super) fn block_with_posts(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    block_fixture(driver, setup)?;
    let fillet = driver.tool(PART, code!("fillet"))?;
    driver.clear_selection()?;
    let picks = UPRIGHTS.iter().map(|at| Aim::Edge(*at)).collect();
    driver.use_tool(&ToolUse::of(fillet, picks, vec![Typed::number(code!("radius"), POSTS_RADIUS)]))
}

/// The block with its top and its front copied out as sheets.
pub(super) fn block_and_two_sheets(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    block_fixture(driver, setup)?;
    face_copy(driver, TOP)?;
    face_copy(driver, FRONT)
}

/// The block with its top copied out as a sheet, and a boss 10 across on the top at (20, 15) up to 20.
pub(super) fn block_sheet_and_boss(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    block_fixture(driver, setup)?;
    face_copy(driver, TOP)?;
    sketch_on(driver, Aim::Face(TOP))?;
    circle(driver, Point2 { x: 20.0, y: 15.0 }, 5.0)?;
    driver.finish_open()?;
    extrude(driver, 10.0)
}

/// The mesh of the block imported as a body of a mesh (an STL file the check writes, as a person brings one). The
/// mesh comes in as a part of its own, so a click on it selects it and takes no gizmo, as in the released program.
pub(super) fn mesh_of_block(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    new_part(driver, setup)?;
    let path = super::steps::written(driver, "block.stl", block_stl().as_bytes())?;
    driver.import(&path)?;
    // an STL file states no unit: the program asks at what scale it lands, and the person takes it as it is
    let take = driver.say(qymcad_phrase::key!("import-scale-import"));
    if driver.widget(&take).is_some() {
        driver.press_words(&take)?;
    }
    driver.settle()
}

/// The block 40 x 30 x 10 about the origin moved by nothing, opened from a file of the released program: a part
/// holding a box primitive and a Move node of zeros after it, which the released Part laid for a body of no part. The
/// file is a bundle of schema 2 (`meta.ron` and `document.ron`), written by the check as a person brings an older
/// file; it opens on its assembly, and the part is stepped into by its row. A named value asked for is made after.
pub(super) fn block_moved_in_file(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    opened_in_part(driver, setup, &released_bundle(&moved_block(""))?)
}

/// The block of [`block_moved_in_file`] with a datum plane given outright 5 above XY (`PlaneDef::Manual`), opened from
/// a file of the released program: a plane set by hand, or one whose face or plane was lost, the released Part kept so.
pub(super) fn plane_by_hand_in_file(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    opened_in_part(driver, setup, &released_bundle(&moved_block(PLANE_BY_HAND))?)
}

/// A bundle of the released program opened, the part it was saved in stepped into. A named value asked for is made
/// after.
fn opened_in_part(driver: &mut Driver, setup: Setup, bundle: &[u8]) -> Result<(), DriverError> {
    let path = super::steps::written(driver, "block-moved.qcad", bundle)?;
    driver.open(&path)?;
    // the file was saved stepped into the part (`active_component`), and opens there, as released
    let part = driver.last_component()?;
    let inside = driver.harness().read(|read| read.context().active()).flatten();
    if inside.map(AnyId::Component) != Some(part) {
        driver.open_row(part)?;
    }
    match setup.parameter {
        super::Parameter::None => Ok(()),
        super::Parameter::Named => super::steps::named_parameter(driver),
    }
}

/// The node and the record of a datum plane given outright, 5 above XY, as the released program wrote them.
const PLANE_BY_HAND: &str = r#"(id: 12, name: "Plane", kind: Plane(plane: 20), parent: Some(2)),
    ],
    planes: [
        (id: 20, name: "Plane 1", origin: (0.0, 0.0, 5.0), normal: (0.0, 0.0, 1.0), rot_deg: 0.0, def: Manual),"#;

/// The document of [`block_moved_in_file`] as the released program wrote it: the root assembly, one part, the box
/// 40 x 30 x 10 and its move by nothing, then `more` of the timeline and the records after it.
fn moved_block(more: &str) -> String {
    format!(
        r#"(
    next_id: 100,
    components: [
        (id: 1, name: "name-assembly", kind: Assembly, parent: None),
        (id: 2, name: "Block", kind: Part, parent: Some(1)),
    ],
    root: 1,
    active_component: Some(2),
    timeline: [
        (id: 10, name: "Box", kind: Box3(dx: 40.0, dy: 30.0, dz: 10.0, body: 10), parent: Some(2)),
        (id: 11, name: "feat-name-move", kind: Move(src: 10, mat: (1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0), body: 11), parent: Some(2)),
        {more}
    ],
)"#
    )
}

/// A bundle of schema 2 holding `document`: a zip of `meta.ron` naming the schema and `document.ron`.
fn released_bundle(document: &str) -> Result<Vec<u8>, DriverError> {
    use std::io::Write;
    let broken = |what: &str| DriverError::Folder { path: what.into(), kind: std::io::ErrorKind::InvalidData };
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    let entries = [("meta.ron", "(schema_version: 2)"), ("document.ron", document)];
    for (name, text) in entries {
        zip.start_file(name, options).map_err(|_| broken(name))?;
        zip.write_all(text.as_bytes()).map_err(|_| broken(name))?;
    }
    zip.finish().map(std::io::Cursor::into_inner).map_err(|_| broken("block-moved.qcad"))
}

/// A square of 10 on XY from the origin and a straight line of 40 up the front plane, both selected in that order.
pub(super) fn sweep_straight(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    new_part(driver, setup)?;
    sketch_on(driver, plane_xy())?;
    sized_rectangle(driver, Corners { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 10.0, y: 10.0 } })?;
    driver.finish_open()?;
    let profile = driver.last_node(Some(qymcad_doc::FeatureCode::Sketch))?;
    sketch_on(driver, plane_xz())?;
    super::steps::lines(driver, &[Point2 { x: 0.0, y: 0.0 }, Point2 { x: 0.0, y: 40.0 }])?;
    driver.finish_open()?;
    let path = driver.last_node(Some(qymcad_doc::FeatureCode::Sketch))?;
    select_rows(driver, &[profile, path])
}

/// The block, and a square of 4 on the side plane YZ over its top front edge, selected.
pub(super) fn square_over_edge(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    block_fixture(driver, setup)?;
    sketch_on(driver, plane_yz())?;
    let corners = Corners { from: Point2 { x: 0.0, y: BLOCK.height }, to: Point2 { x: 4.0, y: BLOCK.height + 4.0 } };
    rectangle(driver, corners)?;
    // the width laid above the square, clear of the edges of the block below it, which the dimension does not take
    dimension(driver, Point2 { x: 2.0, y: BLOCK.height + 4.0 }, Side::Above, 4.0)?;
    // the height clicked at the middle of the right side, as the width is: clicked higher it takes the corner of the
    // square, a point that waits for a second thing; its label right of it and above the square, clear of the block's
    // top edge so the label reads apart from it
    let height = driver.tool(SKETCH, code!("dim"))?;
    let at = |x: f64, rise: f64| Aim::Sheet(Point2 { x, y: BLOCK.height + rise });
    let clicks = vec![at(4.0, 2.0), at(12.0, 6.0)];
    driver.use_tool(&ToolUse::of(height, clicks, vec![Typed::number(code!("value"), 4.0)]))?;
    driver.finish_open()?;
    let profile = driver.last_node(Some(qymcad_doc::FeatureCode::Sketch))?;
    select_rows(driver, &[profile])
}

/// A square of 10 on XY from the origin and a square of 20 thirty above from (-5, -5) on a datum plane, both selected.
pub(super) fn loft_squares(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    new_part(driver, setup)?;
    sketch_on(driver, plane_xy())?;
    sized_rectangle(driver, Corners { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 10.0, y: 10.0 } })?;
    driver.finish_open()?;
    let lower = driver.last_node(Some(qymcad_doc::FeatureCode::Sketch))?;
    let datum = driver.tool(PART, code!("datum-plane"))?;
    driver.use_tool(&ToolUse::of(datum, vec![plane_xy()], vec![Typed::number(code!("offset"), LOFT_RISE)]))?;
    let plane = driver.last_node(None)?;
    let words = driver.row_words(plane)?;
    sketch_on(driver, Aim::Named(words))?;
    sized_rectangle(driver, Corners { from: Point2 { x: -5.0, y: -5.0 }, to: Point2 { x: 15.0, y: 15.0 } })?;
    driver.finish_open()?;
    let upper = driver.last_node(Some(qymcad_doc::FeatureCode::Sketch))?;
    select_rows(driver, &[lower, upper])
}

/// A 40 x 20 x 10 block from (200, -10) to (240, 10).
pub(super) fn block_off_axis(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    new_part(driver, setup)?;
    sketch_on(driver, plane_xy())?;
    rectangle(driver, OFF_AXIS)?;
    // the height is laid off the X axis of the sheet: the middle of the right side stands on it, and a label placed
    // there took the axis as the dimension's second curve
    width_dimension(driver, OFF_AXIS, 40.0)?;
    dimension(driver, Point2 { x: 240.0, y: 5.0 }, Side::Right, 20.0)?;
    driver.finish_open()?;
    extrude(driver, 10.0)
}

/// The corners of the block off the axis.
const OFF_AXIS: Corners = Corners { from: Point2 { x: 200.0, y: -10.0 }, to: Point2 { x: 240.0, y: 10.0 } };

/// The block split 5 below its top, the upper piece selected.
pub(super) fn overlapping_pieces_upper_picked(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    block_fixture(driver, setup)?;
    let split = driver.tool(PART, code!("split-body"))?;
    let shift = Typed::number(code!("offset"), -SPLIT_BELOW);
    // the top clicked once is the plane and, by its face, the body: a second click on it would let the plane go
    driver.use_tool(&ToolUse::of(split, vec![Aim::Face(TOP)], vec![shift]))?;
    // the pieces of a split only touch; a boss 20 x 10 pushed 8 down from the top over 10..30 x 10..20 joins the
    // lower piece and reaches 1000 mm^3 into the upper one, as the released fixture laid it
    sketch_on(driver, Aim::Face(TOP))?;
    rectangle(driver, Corners { from: Point2 { x: 10.0, y: 10.0 }, to: Point2 { x: 30.0, y: 20.0 } })?;
    driver.finish_open()?;
    let sketch = driver.last_node(Some(qymcad_doc::FeatureCode::Sketch))?;
    driver.select_row(sketch)?;
    let extrude = driver.tool(PART, code!("extrude"))?;
    // pushed down into the block: a negative length goes against the normal of the top
    let boss = ToolUse::of(extrude, Vec::new(), vec![Typed::number(code!("length"), -8.0)]);
    driver.use_tool(&boss)?;
    // a double click beside the boss takes the upper half whole, one click only its face
    driver.put_down()?;
    let upper = driver.aim(&Aim::Face(Point3 { x: 5.0, y: 15.0, z: 10.0 }))?;
    driver.double_click(upper)
}

/// The block 40 x 30 x 10 from the origin as an ASCII STL file: twelve triangles, each wound counter-clockwise seen
/// from outside.
fn block_stl() -> String {
    let corner = |x: f64, y: f64, z: f64| Point3 { x: x * 40.0, y: y * 30.0, z: z * 10.0 };
    let quads = [
        [corner(0.0, 0.0, 0.0), corner(0.0, 1.0, 0.0), corner(1.0, 1.0, 0.0), corner(1.0, 0.0, 0.0)],
        [corner(0.0, 0.0, 1.0), corner(1.0, 0.0, 1.0), corner(1.0, 1.0, 1.0), corner(0.0, 1.0, 1.0)],
        [corner(0.0, 0.0, 0.0), corner(1.0, 0.0, 0.0), corner(1.0, 0.0, 1.0), corner(0.0, 0.0, 1.0)],
        [corner(0.0, 1.0, 0.0), corner(0.0, 1.0, 1.0), corner(1.0, 1.0, 1.0), corner(1.0, 1.0, 0.0)],
        [corner(0.0, 0.0, 0.0), corner(0.0, 0.0, 1.0), corner(0.0, 1.0, 1.0), corner(0.0, 1.0, 0.0)],
        [corner(1.0, 0.0, 0.0), corner(1.0, 1.0, 0.0), corner(1.0, 1.0, 1.0), corner(1.0, 0.0, 1.0)],
    ];
    let mut lines = vec!["solid block".to_owned()];
    for [a, b, c, d] in quads {
        for triangle in [[a, b, c], [a, c, d]] {
            lines.push("facet normal 0 0 0".to_owned());
            lines.push("outer loop".to_owned());
            lines.extend(triangle.iter().map(|vertex| format!("vertex {} {} {}", vertex.x, vertex.y, vertex.z)));
            lines.push("endloop".to_owned());
            lines.push("endfacet".to_owned());
        }
    }
    lines.push("endsolid block".to_owned());
    lines.join("\n") + "\n"
}
