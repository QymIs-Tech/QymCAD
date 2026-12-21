//! THE PERSON'S STEPS THE FIXTURES ARE MADE OF: a sketch opened on a plane or a face, a rectangle, a circle and a run
//! of lines drawn by clicks on the sheet, a dimension laid by a click on a curve and one beside it, a region extruded,
//! a hole drilled, a face copied out, a part made in an assembly and stepped into. Each is a tool of the registry used
//! through the driver.

use qymcad_doc::AnyId;
use qymcad_math::{Point2, Point3};
use qymcad_tool::{Aim, ChoiceKey, Code, FieldKey, Lit, ModeIs, ModeKey, SwitchIs, SwitchKey, code};

use crate::driver::Driver;
use crate::error::DriverError;
use crate::person::{End, NewDoc, ToolUse, Typed};

/// The workbench of sketches.
pub(crate) const SKETCH: &str = "sketch";
/// The workbench of parts.
pub(crate) const PART: &str = "part";
/// The workbench of assemblies.
pub(crate) const ASSEMBLY: &str = "assembly";

/// How far beside a curve a dimension is laid, mm: clear of the curve by more than the reach of a pick at the zoom
/// a fixture is drawn at, so the click that places it takes no curve.
const DIMENSION_CLEAR: f64 = 8.0;

/// The base plane XY, clicked in the view where its square stands in front of the other two: at (15, -15) on it, on
/// the side of the camera's eye, so the ray of sight meets no other square first.
#[must_use]
pub fn plane_xy() -> Aim {
    Aim::Space(Point3 { x: 15.0, y: -15.0, z: 0.0 })
}

/// The base plane YZ, the side plane, clicked in the view at (0, -15, 15) on it, clear of a block standing from the
/// origin.
#[must_use]
pub fn plane_yz() -> Aim {
    Aim::Space(Point3 { x: 0.0, y: -15.0, z: 15.0 })
}

/// The base plane XZ, the front plane, clicked in the view at (15, 15) on it, on the side of the camera's eye.
#[must_use]
pub fn plane_xz() -> Aim {
    Aim::Space(Point3 { x: 15.0, y: 0.0, z: 15.0 })
}

/// Two opposite corners of a rectangle on the sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corners {
    /// The first corner clicked.
    pub from: Point2,
    /// The corner across from it.
    pub to: Point2,
}

/// A circle on the sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round {
    /// Its centre.
    pub centre: Point2,
    /// Its radius, mm.
    pub radius: f64,
}

/// The size of a hole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct HoleSize {
    /// Across, mm.
    pub(crate) diameter: f64,
    /// Deep, mm.
    pub(crate) depth: f64,
}

/// The two faces a joint stands on, by points seen through them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Faces {
    /// The face of the first end.
    pub(crate) first: Point3,
    /// The face of the second end.
    pub(crate) second: Point3,
}

/// The side of a curve a dimension is laid on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    /// Below a level curve.
    Below,
    /// Above a level curve: where what stands below it is near (the edges of a body the sketch stands over).
    Above,
    /// Right of an upright curve.
    Right,
}

/// WHERE A FIXTURE IS BUILT AND WHAT THE DOCUMENT HOLDS BEFORE IT: the contexts of a contract and the named value a
/// formula of a field reads are made by the same steps every fixture starts with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Setup {
    /// Where the fixture's work is done.
    pub place: Place,
    /// Whether a named value stands in the document before the fixture.
    pub parameter: Parameter,
}

impl Setup {
    /// A fixture as its contract names it: a new document of its kind, nothing before it.
    pub const PLAIN: Setup = Setup { place: Place::Root, parameter: Parameter::None };
}

/// Where the work of a fixture is done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// A new document of the fixture's kind.
    Root,
    /// A new part of a new assembly, stepped into: the work of a part fixture done in a part of an assembly. An
    /// assembly fixture is built at the root.
    PartInAssembly,
    /// A new sub-assembly of a new assembly, stepped into: the work of an assembly fixture done one level down, and a
    /// part fixture in a new part of that sub-assembly.
    Subassembly,
    /// A new part of a new assembly, the fixture built in it and the work done at the assembly over it: stepped back
    /// up when the fixture stands. An assembly fixture is built at the root, and nothing is stepped out of.
    AssemblyOverPart,
}

/// A named value standing in the document before the fixture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parameter {
    /// None.
    None,
    /// [`PARAMETER`] = [`PARAMETER_VALUE`], the value of a dimension named in its name row: a line of that length on
    /// XZ, apart from where the fixtures work, in a sketch of its own (in an assembly, in a part of its own).
    Named,
}

/// The name of the value a formula of a field reads.
pub const PARAMETER: &str = "lever";

/// The value of [`PARAMETER`], mm.
pub const PARAMETER_VALUE: f64 = 20.0;

/// The line [`PARAMETER`] measures, on the sheet of XZ: left of the origin and below the plane XY, where no fixture
/// clicks.
const PARAMETER_LINE: Corners = Corners { from: Point2 { x: -40.0, y: -20.0 }, to: Point2 { x: -20.0, y: -20.0 } };

/// A NEW PART as `setup` places it, with the named value it asks for: a new document, or a new part of a new assembly
/// (or of its new sub-assembly), stepped into.
pub(crate) fn new_part(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    match setup.place {
        Place::Root => driver.new_document(NewDoc::Part)?,
        Place::PartInAssembly | Place::AssemblyOverPart => {
            driver.new_document(NewDoc::Assembly)?;
            enter_new_part(driver)?;
        }
        Place::Subassembly => {
            driver.new_document(NewDoc::Assembly)?;
            driver.run_named(ASSEMBLY, code!("new-subassembly"))?;
            enter_new_part(driver)?;
        }
    }
    match setup.parameter {
        Parameter::None => Ok(()),
        Parameter::Named => named_parameter(driver),
    }
}

/// A NEW ASSEMBLY as `setup` places it, with the named value it asks for in a part of its own: a new document, or a
/// new sub-assembly of it, stepped into.
pub(crate) fn new_assembly(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    driver.new_document(NewDoc::Assembly)?;
    match setup.place {
        Place::Root | Place::PartInAssembly | Place::AssemblyOverPart => {}
        Place::Subassembly => driver.run_named(ASSEMBLY, code!("new-subassembly"))?,
    }
    match setup.parameter {
        Parameter::None => Ok(()),
        Parameter::Named => part_in_assembly(driver, named_parameter),
    }
}

/// A new part of the assembly worked in, entered by the command as it makes it.
fn enter_new_part(driver: &mut Driver) -> Result<(), DriverError> {
    driver.run_named(ASSEMBLY, code!("new-part"))
}

/// THE NAMED VALUE: a sketch on XZ holding [`PARAMETER_LINE`], its length given [`PARAMETER_VALUE`] by a dimension
/// named [`PARAMETER`] in its name row, finished.
pub(super) fn named_parameter(driver: &mut Driver) -> Result<(), DriverError> {
    sketch_on(driver, plane_xz())?;
    let Corners { from, to } = PARAMETER_LINE;
    lines(driver, &[from, to])?;
    let on = Point2 { x: f64::midpoint(from.x, to.x), y: from.y };
    let tool = driver.tool(SKETCH, code!("dim"))?;
    let place = Point2 { x: on.x, y: on.y - DIMENSION_CLEAR };
    let value = Typed::number(code!("value"), PARAMETER_VALUE);
    let using = ToolUse { end: End::InHand, ..ToolUse::of(tool, vec![Aim::Sheet(on), Aim::Sheet(place)], vec![value]) };
    driver.use_tool(&using)?;
    driver.name_field(&FieldKey::of(code!("value")), PARAMETER)?;
    driver.enter()?;
    driver.finish_open()
}

/// A NEW PART with a sketch opened on `place` (a plane's row, a face).
pub(crate) fn part_with_sketch_on(driver: &mut Driver, setup: Setup, place: Aim) -> Result<(), DriverError> {
    new_part(driver, setup)?;
    sketch_on(driver, place)
}

/// OPEN A NEW SKETCH on `place`: the sketch tool of the part, its click; applied by Enter if the click left it waiting.
///
/// # Errors
/// What the driver answers a step it could not take.
pub fn sketch_on(driver: &mut Driver, place: Aim) -> Result<(), DriverError> {
    let tool = driver.tool(PART, code!("sketch"))?;
    // a plane picked opens the sketch at once and puts the tool down: no tool stays in hand to be told the end
    match driver.use_tool(&ToolUse { end: End::InHand, ..ToolUse::of(tool, vec![place], Vec::new()) }) {
        Err(DriverError::NotTaken { .. }) if driver.view()?.sketch.is_some() => {}
        done => done?,
    }
    if driver.tool_in_hand().is_some() && driver.view()?.sketch.is_none() {
        driver.enter()?;
    }
    driver.put_down()
}

/// THE SWITCH "IN CONTEXT" OF THE PATH BAR PRESSED: on, the other parts are shown to be designed against; pressed
/// again, they are ghosts again.
pub(crate) fn in_context(driver: &mut Driver) -> Result<(), DriverError> {
    let switch = driver.say(qymcad_phrase::key!("wb-in-context"));
    driver.press_words(&switch)?;
    driver.settle()
}

/// DRAW A RECTANGLE on the open sketch by two opposite corners.
///
/// # Errors
/// What the driver answers a step it could not take.
pub fn rectangle(driver: &mut Driver, corners: Corners) -> Result<(), DriverError> {
    let tool = driver.tool(SKETCH, code!("rect"))?;
    driver.use_tool(&ToolUse::drawn(tool, vec![Aim::Sheet(corners.from), Aim::Sheet(corners.to)]))
}

/// DRAW A CIRCLE on the open sketch by its centre and a point of its rim.
///
/// # Errors
/// What the driver answers a step it could not take.
pub fn circle(driver: &mut Driver, centre: Point2, radius: f64) -> Result<(), DriverError> {
    let tool = driver.tool(SKETCH, code!("circle"))?;
    let rim = Point2 { x: centre.x + radius, y: centre.y };
    driver.use_tool(&ToolUse::drawn(tool, vec![Aim::Sheet(centre), Aim::Sheet(rim)]))
}

/// PUT A LONE POINT on the open sketch at `at`.
///
/// # Errors
/// What the driver answers a step it could not take.
pub fn point(driver: &mut Driver, at: Point2) -> Result<(), DriverError> {
    let tool = driver.tool(SKETCH, code!("point"))?;
    driver.use_tool(&ToolUse::drawn(tool, vec![Aim::Sheet(at)]))
}

/// DRAW A CHAIN OF LINES on the open sketch through `points`, ended by Esc.
///
/// # Errors
/// What the driver answers a step it could not take.
pub fn lines(driver: &mut Driver, points: &[Point2]) -> Result<(), DriverError> {
    let tool = driver.tool(SKETCH, code!("line"))?;
    driver.use_tool(&ToolUse::drawn(tool, points.iter().copied().map(Aim::Sheet).collect()))
}

/// A DIMENSION of the curve through `on`, laid beside it on `side`, given `value`.
pub(crate) fn dimension(driver: &mut Driver, on: Point2, side: Side, value: f64) -> Result<(), DriverError> {
    let tool = driver.tool(SKETCH, code!("dim"))?;
    let place = match side {
        Side::Below => Point2 { x: on.x, y: on.y - DIMENSION_CLEAR },
        Side::Above => Point2 { x: on.x, y: on.y + DIMENSION_CLEAR },
        Side::Right => Point2 { x: on.x + DIMENSION_CLEAR, y: on.y },
    };
    let using = ToolUse::of(tool, vec![Aim::Sheet(on), Aim::Sheet(place)], vec![Typed::number(code!("value"), value)]);
    driver.use_tool(&using)
}

/// THE SIZED RECTANGLE of the fixtures: two opposite corners, its width along X its first dimension, its height
/// the second.
pub(crate) fn sized_rectangle(driver: &mut Driver, corners: Corners) -> Result<(), DriverError> {
    rectangle(driver, corners)?;
    let Corners { from, to } = corners;
    width_dimension(driver, corners, (to.x - from.x).abs())?;
    height_dimension(driver, corners, (to.y - from.y).abs())
}

/// THE WIDTH of the rectangle drawn between `corners` given `width` by a dimension laid below its bottom side.
pub(crate) fn width_dimension(driver: &mut Driver, corners: Corners, width: f64) -> Result<(), DriverError> {
    let Corners { from, to } = corners;
    let along = off_the_axis(Span { from: from.x, to: to.x });
    dimension(driver, Point2 { x: along, y: from.y.min(to.y) }, Side::Below, width)
}

/// Where along a side its dimension is clicked and its label put: the middle, or a quarter along when the middle
/// stands on an axis of the sheet. A label put on an axis takes the axis as the second thing measured,
/// as a person who puts it there gets: the block of `block-off-axis`,
/// centred on the X axis, gave its height an axis to measure from and no box opened.
fn off_the_axis(span: Span) -> f64 {
    let middle = f64::midpoint(span.from, span.to);
    if middle.abs() <= ON_AN_AXIS { middle + (span.to - span.from).abs() / 4.0 } else { middle }
}

/// The ends of a side along one axis.
#[derive(Clone, Copy)]
struct Span {
    from: f64,
    to: f64,
}

/// How near an axis of the sheet the middle of a side stands on it, in mm: the reach of a guide, 6 points, is under a
/// millimetre at the scale a fixture's sketch opens at.
const ON_AN_AXIS: f64 = 1.0;

/// THE HEIGHT of the rectangle drawn between `corners` given `height` by a dimension laid right of its right side.
pub(crate) fn height_dimension(driver: &mut Driver, corners: Corners, height: f64) -> Result<(), DriverError> {
    let Corners { from, to } = corners;
    let along = off_the_axis(Span { from: from.y, to: to.y });
    dimension(driver, Point2 { x: from.x.max(to.x), y: along }, Side::Right, height)
}

/// EXTRUDE the last sketch made by `length`: its row selected in the tree, the extrusion taken (a sketch of one closed
/// contour selected before the take gives it at once; of several, none is taken), the length typed.
///
/// # Errors
/// What the driver answers a step it could not take.
pub fn extrude(driver: &mut Driver, length: f64) -> Result<(), DriverError> {
    let sketch = driver.last_node(Some(qymcad_doc::FeatureCode::Sketch))?;
    driver.select_row(sketch)?;
    let tool = driver.tool(PART, code!("extrude"))?;
    driver.use_tool(&ToolUse::of(tool, Vec::new(), vec![Typed::number(code!("length"), length)]))
}

/// A rectangle drawn on a face of the part worked in and extruded out of it.
#[derive(Clone, Debug)]
pub struct FaceDrawn {
    /// A place of the face.
    pub on: Point3,
    /// Its corners in the sketch on that face.
    pub corners: Corners,
    /// How far out of the face it goes, as typed: below zero into it.
    pub length: &'static str,
    /// What becomes of the body: `cut` or `add`.
    pub combine: Code,
}

/// EXTRUDE A RECTANGLE OUT OF A FACE: a sketch on the face, the rectangle of `drawn` in it, finished and extruded, what
/// becomes of the body chosen.
///
/// # Errors
/// What the driver answers a step it could not take.
pub fn extrude_on_face(driver: &mut Driver, drawn: FaceDrawn) -> Result<(), DriverError> {
    let FaceDrawn { on, corners, length, combine } = drawn;
    sketch_on(driver, Aim::Face(on))?;
    rectangle(driver, corners)?;
    driver.finish_open()?;
    let sketch = driver.last_node(Some(qymcad_doc::FeatureCode::Sketch))?;
    driver.select_row(sketch)?;
    driver.run_named(PART, code!("extrude"))?;
    driver.settle()?;
    driver.set_mode(&ModeIs { group: ModeKey::of(code!("combine")), choice: ChoiceKey::of(combine) })?;
    driver.type_field(&FieldKey::of(code!("length")), length)?;
    driver.enter()?;
    driver.settle()?;
    driver.put_down()
}

/// A BLOCK of the part worked in: a sketch on XY of the sized rectangle between `corners`, finished, its region
/// extruded `height`.
///
/// # Errors
/// What the driver answers a step it could not take.
pub fn block(driver: &mut Driver, corners: Corners, height: f64) -> Result<(), DriverError> {
    sketch_on(driver, plane_xy())?;
    sized_rectangle(driver, corners)?;
    driver.finish_open()?;
    extrude(driver, height)
}

/// A CYLINDER of the part worked in: a circle on XY, finished, extruded `height`.
///
/// # Errors
/// What the driver answers a step it could not take.
pub fn cylinder(driver: &mut Driver, round: Round, height: f64) -> Result<(), DriverError> {
    sketch_on(driver, plane_xy())?;
    let Round { centre, radius } = round;
    circle(driver, centre, radius)?;
    driver.finish_open()?;
    extrude(driver, height)
}

/// DRILL A HOLE of `size` into the face seen through `at`.
pub(crate) fn hole(driver: &mut Driver, at: Point3, size: HoleSize) -> Result<(), DriverError> {
    let tool = driver.tool(PART, code!("hole"))?;
    let values = vec![Typed::number(code!("diameter"), size.diameter), Typed::number(code!("depth"), size.depth)];
    driver.use_tool(&ToolUse::of(tool, vec![Aim::Face(at)], values))
}

/// COPY OUT THE FACE seen through `at` as a sheet.
pub(crate) fn face_copy(driver: &mut Driver, at: Point3) -> Result<(), DriverError> {
    let tool = driver.tool(PART, code!("face-copy"))?;
    driver.use_tool(&ToolUse::of(tool, vec![Aim::Face(at)], Vec::new()))
}

/// A NEW PART of the assembly worked in, stepped into, built by `build`, and left.
pub(crate) fn part_in_assembly(
    driver: &mut Driver,
    build: impl FnOnce(&mut Driver) -> Result<(), DriverError>,
) -> Result<(), DriverError> {
    driver.run_named(ASSEMBLY, code!("new-part"))?;
    build(driver)?;
    driver.finish_open()
}

/// A BLOCK 40 x 30 x 10 as a new part of the assembly worked in, standing `along` mm along X.
pub(crate) fn block_part(driver: &mut Driver, along: f64) -> Result<(), DriverError> {
    part_in_assembly(driver, |driver| {
        block(driver, Corners { from: Point2 { x: along, y: 0.0 }, to: Point2 { x: along + 40.0, y: 30.0 } }, 10.0)
    })
}

/// A BLOCK 40 x 30 x 10 DRILLED THROUGH as a new part of the assembly worked in, standing `along` mm along X: the hole
/// 20 across at (20, 15) of the block.
pub(crate) fn holed_block_part(driver: &mut Driver, along: f64) -> Result<(), DriverError> {
    part_in_assembly(driver, |driver| {
        let far = Point2 { x: along + qymcad_tool::kit::BLOCK.width, y: qymcad_tool::kit::BLOCK.depth };
        block(driver, Corners { from: Point2 { x: along, y: 0.0 }, to: far }, qymcad_tool::kit::BLOCK.height)?;
        let centre = Point3 { x: along + 20.0, y: 15.0, z: qymcad_tool::kit::BLOCK.height };
        hole(driver, centre, HoleSize { diameter: 20.0, depth: super::part::THROUGH })
    })
}

/// A JOINT of `kind` between two faces, held as the parts stand.
pub(crate) fn joint(driver: &mut Driver, kind: Code, faces: Faces) -> Result<(), DriverError> {
    let Faces { first, second } = faces;
    let tool = driver.tool(ASSEMBLY, code!("joint"))?;
    let mode = ModeIs { group: ModeKey::of(code!("kind")), choice: ChoiceKey::of(kind) };
    // held as built: the blocks stay where they were made, so the faces the next joint is made on are where they
    // were drawn
    let held = SwitchIs { key: SwitchKey::of(code!("as-built")), is: Lit::On };
    let using = ToolUse {
        modes: vec![mode],
        switches: vec![held],
        ..ToolUse::of(tool, vec![Aim::Face(first), Aim::Face(second)], Vec::new())
    };
    driver.use_tool(&using)?;
    // the joint made stays in hand reopened, for its flip and its roles: it is put down, so the next joint is a new one
    driver.put_down()
}

/// A file of `bytes` written as `name` in the home of the program run, its folder made first.
pub(crate) fn written(driver: &Driver, name: &str, bytes: &[u8]) -> Result<std::path::PathBuf, DriverError> {
    let path = driver.home().file(name);
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)
            .map_err(|error| DriverError::Folder { path: folder.to_path_buf(), kind: error.kind() })?;
    }
    std::fs::write(&path, bytes).map_err(|error| DriverError::Folder { path: path.clone(), kind: error.kind() })?;
    Ok(path)
}

/// SELECT TREE ROWS: the first alone, each next with Shift held.
///
/// # Errors
/// What the driver answers a step it could not take.
pub fn select_rows(driver: &mut Driver, rows: &[AnyId]) -> Result<(), DriverError> {
    driver.put_down()?;
    for (place, row) in rows.iter().enumerate() {
        let words = driver.row_words(*row)?;
        let at = driver.place_of(&words)?;
        if place == 0 {
            driver.click(at)?;
        } else {
            driver.click_holding(at, egui::Modifiers::SHIFT)?;
        }
    }
    Ok(())
}
