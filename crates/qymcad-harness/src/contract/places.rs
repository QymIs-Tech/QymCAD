//! WHERE AND HOW A TOOL IS USED: taken by each door of its command (its button, its key, its name in the search, a
//! double click on a node it made); its ordinary use in each context of work its contract lists (the fixture in a part
//! of an assembly, in a sub-assembly, after another tool of the workbench was taken, used and put down); its ordinary
//! use on a sketch holding one curve of each kind.

use qymcad_tool::{About, Aim, ContextKind, EntryDoor, Flow, ModeOutcome, Outcome, SkipWhy};

use super::flow::Run;
use super::points::{Done, unless};
use super::{Gap, PointFault};
use crate::check::StepKind;
use crate::driver::DoorTaken;
use crate::error::DriverError;
use crate::fixture::{Fixture, Parameter, Place, Setup};

impl Run<'_> {
    /// THE TOOL IS TAKEN BY A DOOR and stands in hand after it; a door its command does not have is skipped with the
    /// reason, found as the point runs.
    pub(super) fn entry(&mut self, about: &About) -> Result<Done, DriverError> {
        let About::Door(door) = about else { return self.nothing() };
        if *door == EntryDoor::Reopen {
            self.applied()?;
            self.down()?;
            self.reopen()?;
            let faults = unless((!self.in_hand()).then_some(PointFault::NotInHand));
            self.down()?;
            return Ok(Done::of(faults));
        }
        self.fresh()?;
        let taken = match (door, self.contract.picks.first()) {
            (EntryDoor::CanvasMenu, Some(over)) => self.driver.take_from_view_menu(&self.contract.tool, over),
            (EntryDoor::CanvasMenu, None) => Ok(DoorTaken::NoDoor),
            _ => self.driver.take_by(&self.contract.tool, *door),
        };
        let taken = self.watched_answer("the tool taken by a door", taken)?;
        let faults = match taken {
            DoorTaken::Taken if !self.in_hand() => vec![PointFault::NotInHand],
            DoorTaken::Taken if *door == EntryDoor::Button => self.pressed_again()?,
            DoorTaken::Taken => Vec::new(),
            DoorTaken::OffWindow => vec![PointFault::ButtonOffWindow],
            DoorTaken::NoDoor => {
                self.down()?;
                let why = match door {
                    EntryDoor::Key => SkipWhy::NoKey,
                    EntryDoor::Menu | EntryDoor::RowMenu | EntryDoor::CanvasMenu => SkipWhy::NoMenu,
                    EntryDoor::Button | EntryDoor::Search | EntryDoor::Reopen => SkipWhy::NoButton,
                };
                return Ok(Done::Skipped(why));
            }
        };
        self.down()?;
        Ok(Done::of(faults))
    }

    /// THE BUTTON PRESSED AGAIN with the tool in hand puts it down, as every button of a tool does; a tool that takes
    /// the press to go on to its next step (a mirror that took what was selected and asks for its axis) changes its
    /// state instead, which counts.
    fn pressed_again(&mut self) -> Result<Vec<PointFault>, DriverError> {
        let tool = self.contract.tool.clone();
        let name = self.driver.harness().commands().into_iter().find_map(|row| match &row.runs {
            qymcad_tool::Runs::Tool(run) if run.tool == tool && run.preset.is_none() => Some(row.name),
            qymcad_tool::Runs::Tool(_) | qymcad_tool::Runs::Action(_) | qymcad_tool::Runs::Press(_) => None,
        });
        let at = name.and_then(|name| {
            self.driver.command_buttons().into_iter().find(|button| button.words == name).map(|button| button.at)
        });
        let Some(at) = at else { return Ok(Vec::new()) };
        let held = self.driver.harness().held(|view| view.state.clone());
        let pressed = self.driver.click(at.center());
        self.watched("the button of the tool pressed again", StepKind::Edit, pressed)?;
        let stays = self.in_hand() && self.driver.harness().held(|view| view.state.clone()) == held;
        Ok(unless(stays.then_some(PointFault::PressedAgainStays)))
    }

    /// THE TOOL WORKS IN A CONTEXT as its contract says: the ordinary clicks and values make the context's outcome
    /// there.
    pub(super) fn context(&mut self, about: &About) -> Result<Done, DriverError> {
        let About::Context(kind) = about else { return self.nothing() };
        let Some(case) = self.contract.contexts.iter().find(|case| case.context == *kind).cloned() else {
            return self.nothing();
        };
        let placed = |place| Setup { place, parameter: Parameter::None };
        let before = match kind {
            ContextKind::RootPart => self.fresh()?,
            ContextKind::PartInAssembly | ContextKind::Subassembly | ContextKind::AssemblyOverPart => {
                let Some(fixture) = self.own_fixture() else { return Ok(Done::Gap(Gap::NoContextFixture)) };
                let place = match kind {
                    ContextKind::Subassembly => Place::Subassembly,
                    ContextKind::AssemblyOverPart => Place::AssemblyOverPart,
                    ContextKind::PartInAssembly | ContextKind::RootPart | ContextKind::AfterTool => {
                        Place::PartInAssembly
                    }
                };
                self.fresh_fixture_in(fixture, placed(place))?
            }
            ContextKind::AfterTool => {
                let before = self.fresh()?;
                self.other_tool_first()?;
                before
            }
        };
        let mut faults: Vec<PointFault> = self.unchanged(&before).err().into_iter().collect();
        self.take()?;
        let picks = self.picks_after_take();
        self.click_all(&picks)?;
        self.typed_when_refused(None)?;
        faults.extend(self.judge(&case.outcome, &before)?);
        Ok(Done::of(faults))
    }

    /// ANOTHER TOOL OF THE WORKBENCH USED FIRST and let go: taken by its command, given this contract's ordinary clicks
    /// (each taken or refused by it), and put down by Esc. The other tool is one that applies only by Enter, so its
    /// clicks change nothing - unless it came into hand holding the selection, when a click may finish it (an extension
    /// of the line selected): then it is only put down. With no such tool, the first other tool of the workbench is
    /// taken and put down. Only a tool whose command may run where the fixture leaves the person is used - inside a part
    /// the commands of the assembly are refused - and only one a command takes: a tool reached by reopening its node alone (the insert
    /// of an assembly) has no button to take it by.
    fn other_tool_first(&mut self) -> Result<(), DriverError> {
        let bench = self.contract.tool.bench.clone();
        let contracts = self.driver.harness().contracts();
        let others: Vec<_> = contracts
            .iter()
            .map(|contract| contract.tool.clone())
            .filter(|tool| *tool != self.contract.tool && self.driver.may_take(tool))
            .collect();
        let by_enter = others.iter().find(|tool| {
            tool.bench == bench && self.driver.harness().spec(tool).is_some_and(|spec| spec.flow == Flow::Command)
        });
        let Some(other) = by_enter.or_else(|| others.iter().find(|tool| tool.bench == bench)).cloned() else {
            return Ok(());
        };
        self.take_other(&other)?;
        let holds_selection = self
            .driver
            .harness()
            .spec(&other)
            .is_some_and(|spec| spec.slots.iter().any(|slot| self.driver.held_count(slot.key.as_str()) > 0));
        if by_enter.is_some() && !holds_selection {
            // the clicks on the model, not the presses of a button: a button of this tool (the "Add point" of a
            // rounding) stands on the bar of this tool alone, not on the other's
            let clicks: Vec<Aim> =
                self.contract.picks.iter().filter(|aim| !matches!(aim, Aim::Press(_))).cloned().collect();
            for aim in &clicks {
                // what the other tool draws (the copies a pattern previews) may stand before a later click: a person
                // stops there too, and the other tool is put down as it stands
                match self.click(aim) {
                    Err(DriverError::Hidden { .. }) => break,
                    clicked => clicked?,
                }
            }
        }
        self.down()
    }

    /// THE TOOL ON A SKETCH OF ONE CURVE OF A KIND: the case's clicks on that curve make what the case says. A tool of an
    /// add-on works on the curve drawn on the part it is set up on.
    pub(super) fn curve_kind(&mut self, about: &About) -> Result<Done, DriverError> {
        let About::Curve(curve) = about else { return self.nothing() };
        let Some(case) = self.contract.curves.iter().find(|case| case.curve == *curve).cloned() else {
            return self.nothing();
        };
        let fixture = match self.contract.result {
            Outcome::Section(_) => Fixture::of_curve_on_setup(*curve),
            Outcome::Body(_)
            | Outcome::Pieces(_)
            | Outcome::Bodies(_)
            | Outcome::Sheet(_)
            | Outcome::Parts(_)
            | Outcome::Sketch(_)
            | Outcome::Datum(_)
            | Outcome::Unchanged
            | Outcome::Within(_) => Fixture::of_curve(*curve),
        };
        let before = self.fresh_fixture(fixture)?;
        let left = match (self.take_on(&case.picks), &case.outcome) {
            // the command itself refuses on a drawing of one curve (a pattern of a body where the part has none)
            (Err(DriverError::NotTaken { .. }), ModeOutcome::Refuses(kind)) => {
                let mut faults: Vec<PointFault> = self.refused(kind, &before).err().into_iter().collect();
                faults.extend(self.unchanged(&before).err());
                return Ok(Done::of(faults));
            }
            (taken, _) => taken?,
        };
        self.click_all(left)?;
        let faults = self.judge(&case.outcome, &before)?;
        Ok(Done::of(faults))
    }
}
