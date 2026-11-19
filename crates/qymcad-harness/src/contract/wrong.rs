//! A WRONG PICK REFUSED: the clicks the contract names, each refused in words with the document as it was; on the
//! block one pick more than the ordinary ones, and the ordinary picks with the last step of the fixture undone under
//! them, each followed by Enter, lay nothing red.

use qymcad_doc::{Id, Node};
use qymcad_math::Point3;
use qymcad_tool::{Aim, FixtureRef, Flow, TakenBy};

use super::PointFault;
use super::flow::Run;
use super::points::Done;
use crate::check::{Snapshot, StepKind};
use crate::error::DriverError;

/// The fixtures the pick past the ordinary set is chosen on: the block, and the block with its hole.
const BLOCKS: [&str; 2] = ["block", "block-with-hole"];

/// The face of the block picked past faces: the front, y 0.
const FRONT: Point3 = Point3 { x: 20.0, y: 0.0, z: 5.0 };

/// The edge of the block picked past edges: the upper left one, x 0.
const LEFT: Point3 = Point3 { x: 0.0, y: 15.0, z: 10.0 };

impl Run<'_> {
    /// Every wrong click is refused with its cause, and changes nothing. For a tool taken by a press of the view the
    /// wrong press is the press itself: made there with nothing in hand, it takes no tool and changes nothing (a press
    /// on an empty sheet selects by a box, as in the released program, and says nothing).
    pub(super) fn wrong_picks(&mut self) -> Result<Done, DriverError> {
        let mut ran = false;
        let mut faults = Vec::new();
        if let TakenBy::Grab(by) | TakenBy::ShiftGrab(by) = self.contract.taken {
            let keys = super::flow::held_for(&self.contract.taken);
            for wrong in &self.contract.wrong.clone() {
                let before = self.fresh()?;
                let tool = self.contract.tool.clone();
                let press = crate::driver::Press { by, at: &wrong.aim, toward: None, keys };
                match self.driver.grab_with(&tool, &press) {
                    Err(DriverError::NotTaken { .. }) => {}
                    Ok(()) => faults.push(PointFault::NotRefused),
                    Err(error) => return Err(error),
                }
                self.watched("a wrong press", StepKind::Edit, Ok(()))?;
                faults.extend(self.unchanged(&before).err());
                self.down()?;
            }
            return Ok(Done::of(faults));
        }
        for wrong in &self.contract.wrong.clone() {
            let before = self.fresh()?;
            self.take()?;
            self.click(&wrong.aim)?;
            faults.extend(self.refused(&wrong.refused, &before).err());
            faults.extend(self.unchanged(&before).err());
            self.down()?;
            ran = true;
        }
        faults.extend(self.picked_past()?);
        faults.extend(self.picked_then_undone()?);
        if !ran {
            self.fresh()?;
        }
        Ok(Done::of(faults))
    }

    /// MORE PICKED THAN THE TOOL NEEDS, on the block: the ordinary picks, one more of their kind (the front face past
    /// faces, the upper left edge past edges), and Enter. The tool takes it, trades it or refuses it in words; it lays
    /// nothing red.
    pub(super) fn picked_past(&mut self) -> Result<Vec<PointFault>, DriverError> {
        let Some(more) = self.one_more() else { return Ok(Vec::new()) };
        self.fresh()?;
        self.take()?;
        let picks = self.picks_after_take();
        self.click_all(&picks)?;
        // a tool its own picks finish has nothing more to take
        let (Aim::Face(at) | Aim::Edge(at)) = more else { return Ok(Vec::new()) };
        if !self.in_hand() || self.driver.on_screen(at).is_none() {
            return Ok(Vec::new());
        }
        self.click(&more)?;
        let laid = self.nodes();
        self.enter()?;
        let faults = self.red_since(&laid, "one pick past the ordinary ones, then Enter");
        self.down()?;
        Ok(faults)
    }

    /// The pick past the ordinary ones, for a command on the block whose ordinary picks are all faces, or all edges.
    fn one_more(&self) -> Option<Aim> {
        let on_block = matches!(&self.contract.fixture, FixtureRef::Builtin(code) if BLOCKS.contains(&code.as_str()));
        let picks = &self.contract.picks;
        if self.spec.flow != Flow::Command || !on_block || picks.is_empty() {
            return None;
        }
        if picks.iter().all(|aim| matches!(aim, Aim::Face(at) if *at != FRONT)) {
            Some(Aim::Face(FRONT))
        } else if picks.iter().all(|aim| matches!(aim, Aim::Edge(at) if *at != LEFT)) {
            Some(Aim::Edge(LEFT))
        } else {
            None
        }
    }

    /// WHAT WAS PICKED TAKEN AWAY BY Ctrl+Z: the ordinary picks held, the last step of the fixture undone, and Enter.
    /// Whatever the tool does then - puts itself down, lets the picks go, or builds on what is left - it lays nothing
    /// red on what is gone.
    pub(super) fn picked_then_undone(&mut self) -> Result<Vec<PointFault>, DriverError> {
        if self.spec.flow != Flow::Command || self.contract.picks.is_empty() {
            return Ok(Vec::new());
        }
        let before = self.fresh()?;
        if before.undo == 0 {
            return Ok(Vec::new());
        }
        self.take()?;
        let picks = self.picks_after_take();
        self.click_all(&picks)?;
        // Ctrl+Z with the keyboard in a field of the box is the field's, its text taken back: the step of the fixture
        // stays, and nothing is gone under the picks to check
        let held = Snapshot::of(self.driver)?;
        let undone = self.driver.undo();
        let after = Snapshot::of(self.driver)?;
        let kind = if after.undo < held.undo { StepKind::Undo } else { StepKind::Edit };
        self.watched("Ctrl+Z with the picks held", kind, undone)?;
        if kind == StepKind::Edit {
            self.down()?;
            return Ok(Vec::new());
        }
        let laid = self.nodes();
        self.enter()?;
        let faults = self.red_since(&laid, "picked, then Ctrl+Z, then Enter");
        self.down()?;
        Ok(faults)
    }

    /// The nodes of the document now.
    fn nodes(&self) -> Vec<Id<Node>> {
        self.driver.harness().read(|read| read.doc().timeline().order().to_vec()).unwrap_or_default()
    }

    /// A fault for every node laid since `laid` that stands red, named by what was done.
    fn red_since(&self, laid: &[Id<Node>], after: &'static str) -> Vec<PointFault> {
        let red = self.nodes().into_iter().filter(|id| !laid.contains(id)).any(|id| self.red_with_cause(id));
        if red { vec![PointFault::BuiltRed { after }] } else { Vec::new() }
    }
}
