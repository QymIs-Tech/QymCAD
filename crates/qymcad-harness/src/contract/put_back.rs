//! THE CHOICES OF THE TOOLS' BARS PUT BACK on a fresh take's before a fixture is laid: the one door that drives the
//! bars back, and what a run's fixtures do with the choices the tools keep.

use qymcad_tool::{ModeIs, ToolContract, ToolSpec};

use super::flow::Run;
use crate::driver::Driver;
use crate::error::DriverError;

/// What a fixture does with the choices of their bars the tools keep from their last use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kept {
    /// Put back on a fresh take's before the fixture is laid.
    PutBack,
    /// Left as they stand: the run that puts them back lays its own fixtures.
    AsTheyStand,
}

/// EVERY TOOL'S BAR PUT BACK ON A FRESH TAKE'S CHOICES before a fixture is laid: a tool keeps the choices it was put
/// down with until its next take, and the gestures of a fixture take them - a dimension kept on the arc length refuses
/// the line of a block, a rectangle kept from its centre lays a plane 80 x 30 where 40 x 30 was meant. Each tool the
/// program names ([`qymcad::harness::Harness::kept_off_fresh`]) is taken on its contract's fixture and the groups it
/// shows there pressed back; the fixtures this lays leave the other tools as they stand. A turn that puts back fewer
/// tools than it began with is [`DriverError::ChoicesKept`] - a group the put-back's state does not show stays as it
/// was kept - and a gesture of a turn that cannot be driven ends the put-back with its error.
///
/// # Errors
/// What a put-back could not drive, or [`DriverError::ChoicesKept`] for a bar no turn puts back.
pub(crate) fn put_back_kept(driver: &mut Driver) -> Result<(), DriverError> {
    let mut left = driver.harness().kept_off_fresh();
    while let Some(first) = left.first().cloned() {
        let contracts = driver.harness().contracts();
        for tool in &left {
            let Some(spec) = driver.harness().spec(tool) else { continue };
            let Some(contract) = contracts.iter().find(|contract| contract.tool == *tool) else { continue };
            Run::putting_back(driver, contract, &spec).modes_to_defaults()?;
        }
        let after = driver.harness().kept_off_fresh();
        if after.len() >= left.len() {
            return Err(DriverError::ChoicesKept { tool: after.first().cloned().unwrap_or(first) });
        }
        left = after;
    }
    Ok(())
}

impl<'a> Run<'a> {
    /// The run that puts the bar of the tool of `contract` back, its fixtures laid with the tools as they stand.
    fn putting_back(driver: &'a mut Driver, contract: &'a ToolContract, spec: &'a ToolSpec) -> Run<'a> {
        Run { driver, contract, spec, watch: None, earlier: Vec::new(), kept: Kept::AsTheyStand }
    }
}

impl Run<'_> {
    /// The choices of the tool's bar put back on the choices of a fresh take, on a fixture of its own. A tool keeps
    /// the choice it is put down with until its next take, and the fixtures built after it take it: a dimension kept
    /// on the arc length refuses the line of the next tool's block. The choices are put back where the
    /// walk of the modes chooses them ([`ContractPoint::ModeWalk`](qymcad_tool::ContractPoint::ModeWalk)): a drawing
    /// on the fresh take, before its shape is begun; any other tool after its ordinary clicks, as a dimension shows the
    /// kinds it measures only with a curve picked. A tool with no modes takes no fixture.
    fn modes_to_defaults(&mut self) -> Result<(), DriverError> {
        if self.spec.modes.is_empty() {
            return Ok(());
        }
        if matches!(self.spec.flow, qymcad_tool::Flow::Drawing(_)) {
            let _fixture = self.fresh()?;
            self.take()?;
        } else {
            let _fixture = self.ordinary()?;
        }
        self.shown_modes_to_defaults()?;
        self.down()
    }

    /// The mode groups the tool in hand shows now, each off its fresh choice, put back on it.
    fn shown_modes_to_defaults(&mut self) -> Result<(), DriverError> {
        let changed: Vec<ModeIs> = self
            .driver
            .harness()
            .held(|tool| {
                tool.spec
                    .modes
                    .iter()
                    .filter(|mode| mode.shown.holds(tool.state) && tool.chosen(mode) != &mode.default)
                    .map(|mode| ModeIs { group: mode.key.clone(), choice: mode.default.clone() })
                    .collect()
            })
            .unwrap_or_default();
        for mode in &changed {
            self.mode(mode)?;
        }
        Ok(())
    }
}
