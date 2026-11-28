//! THE FIXTURES OF THE ASSEMBLY'S CONTRACTS: a new assembly and its parts, each made by the assembly's own command,
//! stepped into, built and left; blocks 60 apart along X, a shaft, two uprights and a tab, joints between blocks, a
//! part made as a copy of another, a sketch of the assembly extruded into a part.

use qymcad_doc::{AnyId, ComponentKind, ComponentRec, Id};
use qymcad_math::{Point2, Point3};
use qymcad_phrase::key;
use qymcad_tool::{Aim, code};

use super::steps::{
    ASSEMBLY, Corners, Faces, PART, Round, Setup, block, block_part, cylinder, joint, new_assembly, part_in_assembly,
    plane_xy, sized_rectangle, sketch_on,
};
use crate::driver::Driver;
use crate::error::DriverError;
use crate::person::{ToolUse, Typed};

/// How far along X each next block of the fixtures stands from the one before, mm.
const BLOCK_STEP: f64 = 60.0;

/// The top of the first block.
const FIRST_TOP: Point3 = qymcad_tool::kit::BLOCK.top();
/// The top of the second block.
const SECOND_TOP: Point3 = Point3 { x: 80.0, y: 15.0, z: 10.0 };
/// The front of the second block.
const SECOND_FRONT: Point3 = Point3 { x: 80.0, y: 0.0, z: 5.0 };
/// The front of the third block.
const THIRD_FRONT: Point3 = Point3 { x: 140.0, y: 0.0, z: 5.0 };

impl Driver {
    /// THE PARTS OF THE ROOT ASSEMBLY, in their order: what an assembly fixture made, for a check to step into or
    /// pick.
    ///
    /// # Errors
    /// [`DriverError::NotRunning`] when the program does not answer.
    pub fn root_parts(&self) -> Result<Vec<Id<ComponentRec>>, DriverError> {
        self.harness()
            .read(|read| {
                let doc = read.doc();
                doc.components().children(doc.root()).filter(|c| c.kind == ComponentKind::Part).map(|c| c.id).collect()
            })
            .ok_or(DriverError::NotRunning)
    }
}

/// A new assembly, nothing in it.
pub(super) fn empty_assembly(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    new_assembly(driver, setup)
}

/// An assembly of `count` blocks, each [`BLOCK_STEP`] along X from the one before; nothing grounded.
fn blocks(driver: &mut Driver, setup: Setup, count: u32) -> Result<(), DriverError> {
    empty_assembly(driver, setup)?;
    for place in 0..count {
        block_part(driver, BLOCK_STEP * f64::from(place))?;
    }
    Ok(())
}

/// One block in an assembly.
pub(super) fn block_in_assembly(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    blocks(driver, setup, 1)
}

/// One block in an assembly, picked.
pub(super) fn block_in_assembly_picked(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    blocks(driver, setup, 1)?;
    driver.select(&[Aim::Face(FIRST_TOP)])
}

/// Two blocks, the second 60 along X.
pub(super) fn two_blocks_in_assembly(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    blocks(driver, setup, 2)
}

/// Three blocks 60 apart.
pub(super) fn three_blocks_in_assembly(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    blocks(driver, setup, 3)
}

/// The block and a shaft 20 across and 10 high about (70, 20).
pub(super) fn block_and_shaft_in_assembly(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    blocks(driver, setup, 1)?;
    part_in_assembly(driver, |driver| {
        cylinder(driver, Round { centre: Point2 { x: 70.0, y: 20.0 }, radius: 10.0 }, 10.0)
    })
}

/// Two uprights 10 thick and 40 high standing 40 apart along X, a tab 20 x 30 x 10 between them.
pub(super) fn two_walls_and_a_tab(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    empty_assembly(driver, setup)?;
    part_in_assembly(driver, |driver| {
        block(driver, Corners { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 10.0, y: 30.0 } }, 40.0)
    })?;
    part_in_assembly(driver, |driver| {
        block(driver, Corners { from: Point2 { x: 50.0, y: 0.0 }, to: Point2 { x: 60.0, y: 30.0 } }, 40.0)
    })?;
    part_in_assembly(driver, |driver| {
        block(driver, Corners { from: Point2 { x: 20.0, y: 0.0 }, to: Point2 { x: 40.0, y: 30.0 } }, 10.0)
    })
}

/// Three blocks joined by two revolute joints, held where the blocks were made; nothing left selected, so the joint
/// made last is not taken by a tool that takes the joints selected (the relation, as released `held`).
pub(super) fn two_hinges_in_assembly(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    blocks(driver, setup, 3)?;
    joint(driver, code!("revolute"), Faces { first: FIRST_TOP, second: SECOND_TOP })?;
    joint(driver, code!("revolute"), Faces { first: SECOND_FRONT, second: THIRD_FRONT })?;
    driver.clear_selection()
}

/// Three blocks joined by a revolute joint and a slider, held where the blocks were made; nothing left selected.
pub(super) fn hinge_and_slider_in_assembly(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    blocks(driver, setup, 3)?;
    joint(driver, code!("revolute"), Faces { first: FIRST_TOP, second: SECOND_TOP })?;
    joint(driver, code!("slider"), Faces { first: SECOND_FRONT, second: THIRD_FRONT })?;
    driver.clear_selection()
}

/// The file of a product placed twice the insert of the fixtures brings: an assembly of two plates 10 x 20 x 5,
/// one at the origin and its repeat 30 along X, and a group holding a pin standing on the first plate.
const TWO_PLATES_STEP: &[u8] = include_bytes!("../../tests/data/assembly.step");

/// A file brought into the assembly worked in by its Insert command, as released: the command puts up the chooser, the
/// file is chosen, and the window about how it lands (its unit, its scale) is taken as it stands.
fn inserted(driver: &mut Driver, name: &str, bytes: &[u8]) -> Result<(), DriverError> {
    let path = super::steps::written(driver, name, bytes)?;
    driver.run_named(ASSEMBLY, code!("insert"))?;
    driver.answer_file(&path)?;
    // each window it puts up taken as it stands, as many as it asks (the unit, the scale), so none is left over the
    // window for the next step: a window left standing took the click on the View menu that frames the plates
    for _ in 0..INSERT_ASKS {
        let asked =
            driver.harness().read(|read| read.pending().is_some() || !read.dialogs().is_empty()).unwrap_or(false);
        if !asked {
            break;
        }
        driver.enter()?;
        driver.settle()?;
    }
    Ok(())
}

/// The most windows an insert puts up before the file lands: its unit and its scale, and one more for good measure.
const INSERT_ASKS: usize = 3;

/// A block 60 along X, then the plates of a file inserted by the Insert command - the second a copy of the first, as the
/// file repeats its product - the view fitted to all of it, and the copy stepped into as a person steps down, by the
/// row of the file's assembly and then by its own row, where the row of the copy's node stands in the tree.
pub(super) fn block_and_copy_in_assembly(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    empty_assembly(driver, setup)?;
    block_part(driver, BLOCK_STEP)?;
    inserted(driver, "two-plates.step", TWO_PLATES_STEP)?;
    driver.menu(&[key!("menu-view"), key!("menu-fit-view")])?;
    driver.settle()?;
    let copy = driver.last_node(Some(qymcad_doc::FeatureCode::Instance))?;
    let way = driver
        .harness()
        .read(|read| {
            let doc = read.doc();
            let AnyId::Node(node) = copy else { return None };
            let part = doc.node(node)?.part;
            let group = doc.component(part)?.parent?;
            Some([AnyId::Component(group), AnyId::Component(part)])
        })
        .flatten()
        .ok_or(DriverError::NoSuchNode { kind: qymcad_doc::FeatureCode::Instance })?;
    for step in way {
        driver.open_row(step)?;
    }
    Ok(())
}

/// A sketch of a first part of the assembly, a rectangle 40 x 30 on XY, finished; a second part, "In context" on, the
/// extrusion taken with nothing selected and the rectangle's region clicked in the view, extruded 10 into the second,
/// as a person extrudes the sketch of a part beside it. The assembly itself holds no sketch: no command draws one at
/// its root.
pub(super) fn sketch_of_a_neighbour_extruded(driver: &mut Driver, setup: Setup) -> Result<(), DriverError> {
    empty_assembly(driver, setup)?;
    part_in_assembly(driver, |driver| {
        sketch_on(driver, plane_xy())?;
        sized_rectangle(driver, Corners { from: Point2 { x: 0.0, y: 0.0 }, to: Point2 { x: 40.0, y: 30.0 } })?;
        driver.finish_open()
    })?;
    // the second part, "In context" on so that the first and its sketch stand beside it as ghosts; the extrusion taken
    // with nothing selected, the region of the first part's rectangle clicked in the view, the length typed
    part_in_assembly(driver, |driver| {
        let switch = driver.say(key!("wb-in-context"));
        driver.press_words(&switch)?;
        driver.settle()?;
        let tool = driver.tool(PART, code!("extrude"))?;
        driver.use_tool(&ToolUse::of(
            tool,
            vec![Aim::Space(Point3 { x: 20.0, y: 15.0, z: 0.0 })],
            vec![Typed::number(code!("length"), 10.0)],
        ))
    })
}
