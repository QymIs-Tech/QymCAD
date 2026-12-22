//! The points of the cases a contract lists by number: a run of clicks from a fresh take - on the contract's own
//! document or another, a choice of the bar set first - and what follows it, and the tool on another document. The
//! one job owned here: a case of a list driven and judged.

use qymcad_tool::{About, CaseNumber, ModeOutcome, SequenceOutcome};

use super::{Done, Later, Run, Setting};
use crate::check::Snapshot;
use crate::contract::PointFault;
use crate::error::DriverError;

impl Run<'_> {
    /// A run of clicks leaves what the contract says.
    pub(super) fn sequence(&mut self, about: &About) -> Result<Done, DriverError> {
        let Some(case) = case_of(about).and_then(|number| self.contract.sequences.get(number)).cloned() else {
            return self.nothing();
        };
        let before = match &case.fixture {
            Some(fixture) => self.fresh_on(fixture)?,
            None => self.fresh()?,
        };
        self.take()?;
        // a choice of the popup a pick brings up is made after the first click, as a person comes to it
        let choice = case.mode.clone().map_or(Setting::None, Setting::Mode);
        let later = self.set_reachable(&choice)?;
        let before_it = usize::from(!matches!(later, Later::Nothing));
        let (first, rest) = case.clicks.split_at(case.clicks.len().min(before_it));
        self.click_all(first)?;
        self.set_later(&later)?;
        if let Some(switch) = &case.switch {
            self.switch(switch)?;
        }
        self.click_all(rest)?;
        let faults = self.judge_sequence(&case.outcome, &before)?;
        Ok(Done::of(faults))
    }

    /// What follows a run of clicks, judged against what the contract says: the values the slots hold, the edges lit,
    /// what it builds applied, or the refusal of its last click.
    fn judge_sequence(&mut self, outcome: &SequenceOutcome, before: &Snapshot) -> Result<Vec<PointFault>, DriverError> {
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        let mut faults = Vec::new();
        match outcome {
            SequenceOutcome::Holds(held) => {
                for slot in held {
                    let found = count(self.driver.held_count(slot.slot.as_str()));
                    if found != slot.count {
                        faults.push(PointFault::SlotHeld { expected: slot.count, found });
                    }
                }
                self.down()?;
            }
            SequenceOutcome::Takes { count: expected } => {
                self.driver.settle()?;
                let found = count(self.driver.edges_lit());
                if found != *expected {
                    faults.push(PointFault::Takes { expected: *expected, found });
                }
                self.down()?;
            }
            SequenceOutcome::Builds(built) => faults.extend(self.judge(&ModeOutcome::Builds(built.clone()), before)?),
            SequenceOutcome::Refuses(kind) => {
                faults.extend(self.refused(kind, before).err());
                faults.extend(self.unchanged(before).err());
                self.down()?;
            }
        }
        Ok(faults)
    }

    /// The tool works on another document as the contract says.
    pub(super) fn other_fixture(&mut self, about: &About) -> Result<Done, DriverError> {
        let Some(case) = case_of(about).and_then(|number| self.contract.fixtures.get(number)).cloned() else {
            return self.nothing();
        };
        let before = self.on_fixture(&case)?;
        let faults = self.judge(&case.outcome, &before)?;
        Ok(Done::of(faults))
    }
}

/// The case a point is about, as a place in its list.
fn case_of(about: &About) -> Option<usize> {
    match about {
        About::Case(CaseNumber { number }) => usize::try_from(*number).ok(),
        About::Tool
        | About::Field(_)
        | About::Slot(_)
        | About::Mode(_)
        | About::Switch(_)
        | About::Item(_)
        | About::Context(_)
        | About::Door(_)
        | About::Curve(_) => None,
    }
}
