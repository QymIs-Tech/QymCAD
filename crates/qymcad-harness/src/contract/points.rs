//! WHAT EACH POINT OF A CONTRACT DOES AND CHECKS, driven through the window from a fresh fixture. A point answers
//! the faults it found, or the door of the window it could not be driven through.

use std::time::{Duration, Instant};

use qymcad_tool::{About, AfterApply, Aim, ContractPoint, FieldKey, Keyboard, ModeOutcome, Outcome, SkipWhy, TakenBy};

use super::flow::{Applied, ApplyBy, Run, gesture, outcome_faults};
use super::{AfterSeen, Gap, PointAnswer, PointFault, answered};
use crate::check::{Snapshot, StepKind};
use crate::driver::KeyGiven;
use crate::error::DriverError;
use crate::person::Reached;

mod cases;

/// What a point came to; the checks after each of its steps are gathered by the run's watch.
pub(super) enum Done {
    /// It was driven: what failed.
    Driven {
        /// What failed.
        faults: Vec<PointFault>,
    },
    /// It could not be driven.
    Gap(Gap),
    /// It does not apply, for a reason found as it ran (a command with no key bound).
    Skipped(SkipWhy),
}

impl Done {
    /// A point driven, with the faults it found.
    pub(super) fn of(faults: Vec<PointFault>) -> Done {
        Done::Driven { faults }
    }
}

/// The fault found, as the faults of a point.
pub(super) fn unless(fault: Option<PointFault>) -> Vec<PointFault> {
    fault.into_iter().collect()
}

impl Run<'_> {
    /// The mode or the switch of `case` set now where it stands on screen; what is not on screen yet - a group shown
    /// once a vertex or a point is picked, a group or a switch of the popup the picks bring up - is left for after the
    /// picks, as a person reaches it.
    fn set_reachable(&mut self, case: &Setting) -> Result<Later, DriverError> {
        match case {
            Setting::Mode(mode) => {
                // a group hidden until another choice shows it: that choice made first, as a person makes it
                self.reveal_group(&mode.group)?;
                match self.driver.set_mode_if_shown(mode)? {
                    Reached::Set => self.watched("a mode chosen", StepKind::Edit, Ok(())).map(|()| Later::Nothing),
                    Reached::NotShown => Ok(Later::Mode(mode.clone())),
                }
            }
            Setting::Switch(switch) => self.switch_reachable(switch),
            Setting::None => Ok(Later::Nothing),
        }
    }

    /// The switch of a case set now where it stands on screen, the choice of the bar it needs chosen first; left for
    /// after the picks when the popup they bring up holds it.
    fn switch_reachable(&mut self, switch: &qymcad_tool::SwitchIs) -> Result<Later, DriverError> {
        let mode = self.contract.switches.iter().find(|one| one.switch == *switch).and_then(|one| one.mode.clone());
        if let Some(mode) = &mode {
            self.mode(mode)?;
        }
        match self.driver.set_switch_if_shown(switch)? {
            Reached::Set => self.watched("a switch set", StepKind::Edit, Ok(())).map(|()| Later::Nothing),
            Reached::NotShown => Ok(Later::Switch(switch.clone())),
        }
    }

    /// What `set_reachable` left for after the picks, set now.
    fn set_later(&mut self, later: &Later) -> Result<(), DriverError> {
        match later {
            Later::Mode(mode) => self.mode(mode),
            Later::Switch(switch) => self.switch(switch),
            Later::Nothing => Ok(()),
        }
    }

    /// DRIVE ONE POINT and answer what it came to.
    pub(super) fn point(&mut self, point: ContractPoint, about: &About) -> PointAnswer {
        let done = match point {
            ContractPoint::Entry => self.entry(about),
            ContractPoint::Bar => self.bar(),
            ContractPoint::Picks => self.picks(),
            ContractPoint::WrongPicks => self.wrong_picks(),
            ContractPoint::ValidValues => self.valid_values(about),
            ContractPoint::InvalidValues => self.invalid_values(about),
            ContractPoint::Preview => self.preview(),
            ContractPoint::PreviewIsResult => self.preview_is_result(),
            ContractPoint::Apply => self.apply_point(),
            ContractPoint::ApplyByButton => self.apply_by_button(),
            ContractPoint::CancelByButton => self.cancel_by_button(),
            ContractPoint::Cancel | ContractPoint::CancelLeavesNoTrace => self.cancel(),
            ContractPoint::Result => self.result(about),
            ContractPoint::Undo => self.undo(),
            ContractPoint::SaveOpen => self.save_open(),
            ContractPoint::Reopen => self.reopen_point(),
            ContractPoint::ReopenRoundTrip => self.reopen_round_trip(),
            ContractPoint::ReopenedValues => self.reopened_values(about),
            ContractPoint::Upstream => self.upstream(),
            ContractPoint::Dependency => self.dependency(),
            ContractPoint::BaseGone => self.base_gone(),
            ContractPoint::ByParameter => self.by_parameter(about),
            ContractPoint::Contexts => self.context(about),
            ContractPoint::KernelRefusal => self.kernel_refusal(),
            ContractPoint::Budget => self.budget(),
            ContractPoint::Help => self.help(),
            ContractPoint::TakenBefore => self.taken_before(),
            ContractPoint::AtGeometry => self.at_geometry(),
            ContractPoint::Tab => self.tab(),
            ContractPoint::EscSteps => self.esc_steps(),
            ContractPoint::EnterWaits => self.enter_waits(),
            ContractPoint::BarStays => self.bar_stays(),
            ContractPoint::FormulaKept => self.formula_kept(about),
            ContractPoint::EveryField => self.every_field(),
            ContractPoint::KeyEqualsButton => self.key_equals_button(),
            ContractPoint::LanguageKeepsBox => self.language_keeps_box(),
            ContractPoint::Exclusive => self.exclusive(),
            ContractPoint::ItemValues => self.item_values(about),
            ContractPoint::Sequence => self.sequence(about),
            ContractPoint::OtherFixture => self.other_fixture(about),
            ContractPoint::ModeWalk => self.mode_walk(),
            ContractPoint::CurveKinds => self.curve_kind(about),
        };
        let steps = self.step_faults();
        match done {
            Ok(Done::Driven { faults }) => answered(faults, steps),
            Ok(Done::Gap(gap)) => PointAnswer::NotDriven { gap },
            Ok(Done::Skipped(why)) => PointAnswer::Skipped { why },
            Err(error) => {
                let _down = self.driver.put_down();
                answered(vec![gesture(error)], steps)
            }
        }
    }

    /// A point with nothing of the contract to drive: the fixture built and checked, no fault of its own.
    pub(super) fn nothing(&mut self) -> Result<Done, DriverError> {
        self.fresh()?;
        Ok(Done::of(Vec::new()))
    }

    /// Its bar shows: the tool's name stands on screen while it is in hand.
    fn bar(&mut self) -> Result<Done, DriverError> {
        self.fresh()?;
        self.take()?;
        let name = self.driver.say_message(&self.spec.head.name);
        let faults = unless(self.driver.widget(&name).is_none().then_some(PointFault::NotInHand));
        self.down()?;
        Ok(Done::of(faults))
    }

    /// Apply works: the document changes by one step, or stays for a tool whose result is unchanged; and what follows
    /// Apply is what the spec says: put down, or in hand again empty, a selection left or none.
    fn apply_point(&mut self) -> Result<Done, DriverError> {
        let before = self.applied()?;
        let seen = self.after_seen();
        self.down()?;
        let after = Snapshot::of(self.driver)?;
        let changes = self.contract.result != Outcome::Unchanged;
        let fact = if changes { after.key != before.key } else { after.key == before.key };
        let mut faults = unless((!fact).then_some(PointFault::Changed));
        faults.extend(seen.map(|seen| PointFault::AfterApplyOtherwise { spec: self.spec.after_apply.clone(), seen }));
        Ok(Done::of(faults))
    }

    /// What the tool does after Apply where its spec says otherwise; `None` where they agree, and for a tool whose
    /// `after` hook says what follows (a drawing chain).
    fn after_seen(&self) -> Option<AfterSeen> {
        let in_hand = self.in_hand();
        let holding = self.driver.values_held().unwrap_or(0);
        let selected = self.driver.harness().read(|read| !read.selection().items().is_empty()).unwrap_or(false);
        match &self.spec.after_apply {
            AfterApply::Continue => None,
            AfterApply::PutDown => in_hand.then_some(AfterSeen::InHand),
            // a contract runs at the factory settings, where a switch that keeps a tool in hand is off
            AfterApply::PutDownEmpty | AfterApply::AsTheSettingSays { .. } => {
                in_hand.then_some(AfterSeen::InHand).or_else(|| selected.then_some(AfterSeen::Selected))
            }
            AfterApply::Fresh => {
                (!in_hand).then_some(AfterSeen::PutDown).or_else(|| (holding > 0).then_some(AfterSeen::Holding))
            }
            AfterApply::FreshEmpty => (!in_hand)
                .then_some(AfterSeen::PutDown)
                .or_else(|| (holding > 0).then_some(AfterSeen::Holding))
                .or_else(|| selected.then_some(AfterSeen::Selected)),
        }
    }

    /// THE APPLY BUTTON: the ordinary use, then the bar's Apply button pressed instead of Enter, makes what Enter makes.
    /// Run on a bar that ends in Apply and Cancel, for a tool left waiting for Apply; a tool its own clicks put down
    /// (a copy taken by its base point, a sketch laid on the face clicked) has no Apply left to press.
    fn apply_by_button(&mut self) -> Result<Done, DriverError> {
        let before = self.ordinary()?;
        if !self.in_hand() {
            return Ok(Done::Gap(Gap::PutDownByUse));
        }
        if self.ends_now() != Some(qymcad_tool::Ends::ApplyCancel) {
            return Ok(Done::Gap(Gap::NoEndButtons));
        }
        let pressed = self.apply_if_waiting(&before, ApplyBy::Button);
        let given = self.watched_answer("the Apply button pressed", pressed)?;
        if given == Applied::NotNeeded {
            return Ok(Done::Gap(Gap::AppliedByClicks));
        }
        self.down()?;
        Ok(Done::of(outcome_faults(self.driver, &self.contract.result, &before)))
    }

    /// THE CANCEL BUTTON: the ordinary use, then the bar's Cancel button pressed (Close on a bar that ends in Close)
    /// instead of Esc, puts the tool down and leaves the document as it was at the take. A tool its own clicks put down
    /// has no bar left to cancel by. A tool whose Cancel steps back as Esc does ([`qymcad_tool::BoxCancel::StepBack`])
    /// closes its box on Cancel and stays in hand, as the released sketch's Cancel closed the box of a shape or a
    /// dimension and kept the tool; its bar then ends in Close, which puts it down. A tool whose Cancel puts it down is
    /// down after the one press.
    fn cancel_by_button(&mut self) -> Result<Done, DriverError> {
        let before = self.ordinary_kept()?;
        let button = match self.ends_now() {
            None => return Ok(Done::Gap(Gap::PutDownByUse)),
            Some(qymcad_tool::Ends::ApplyCancel) => qymcad_phrase::key!("cmd-cancel-esc"),
            Some(qymcad_tool::Ends::Close) => qymcad_phrase::key!("cmd-close-esc"),
            Some(qymcad_tool::Ends::Nothing | qymcad_tool::Ends::ByBox) => return Ok(Done::Gap(Gap::NoEndButtons)),
        };
        let steps_back =
            self.driver.harness().held(|tool| tool.derived.box_cancel) == Some(qymcad_tool::BoxCancel::StepBack);
        let kind = if self.driver.holds_made_step() { StepKind::TakeBack } else { StepKind::Edit };
        let pressed = self.driver.press_on_command_bar(button);
        self.watched("the Cancel button pressed", kind, pressed)?;
        if steps_back && self.in_hand() && self.ends_now() == Some(qymcad_tool::Ends::Close) {
            let kind = if self.driver.holds_made_step() { StepKind::TakeBack } else { StepKind::Edit };
            let closed = self.driver.press(qymcad_phrase::key!("cmd-close-esc"));
            self.watched("the Close button pressed", kind, closed)?;
        }
        let mut faults = unless(self.in_hand().then_some(PointFault::StillInHand));
        faults.extend(self.unchanged(&before).err());
        Ok(Done::of(faults))
    }

    /// What the bar of the tool in hand ends in now; `None` with no tool in hand.
    fn ends_now(&self) -> Option<qymcad_tool::Ends> {
        // A path to the method would bind the view's lifetime early, and `held` lends a view of any lifetime.
        fn ends(tool: &qymcad_tool::ToolView<'_>) -> qymcad_tool::Ends {
            tool.ends()
        }
        self.driver.harness().held(ends)
    }

    /// THE WALK OF A MODE GROUP: the ordinary use on the fixture, a mode chosen, another of its group, then the first
    /// again, twice; the modes and the picks stand as the first choice left them, nothing of the second hanging on,
    /// and the walk changes nothing of the document. A choice the tool shows dimmed after the picks is not walked to.
    fn mode_walk(&mut self) -> Result<Done, DriverError> {
        let Some(pair) = qymcad_tool::mode_walk_pair(self.contract) else { return self.nothing() };
        let second = pair.second();
        self.ordinary()?;
        if !self.in_hand() {
            return Ok(Done::Gap(Gap::PutDownByUse));
        }
        // the way of a drawing stands on the bar while the shape is new: a shape laid keeps the way it was drawn, so its
        // group is walked on a fresh take, before the shape is begun
        let group = second.group.clone();
        let shown = self.driver.mode_shown(&group);
        if matches!(self.spec.flow, qymcad_tool::Flow::Drawing(_)) && shown == Some(false) {
            self.down()?;
            self.take()?;
        }
        let at = Snapshot::of(self.driver)?;
        self.mode(&pair.start)?;
        let dimmed = self.driver.harness().held(|tool| tool.derived.unavailable.contains(&second));
        if dimmed == Some(true) {
            self.down()?;
            return Ok(Done::of(Vec::new()));
        }
        let at_first = self.driver.harness().held(Stood::of);
        let mut taken = true;
        for _ in 0..2 {
            self.mode(&second)?;
            let chosen = self.driver.harness().held(|tool| tool.state.choice(&second.group) == Some(&second.choice));
            taken &= chosen == Some(true);
            self.mode(&pair.start)?;
        }
        let mut faults = unless((!taken).then_some(PointFault::DoorShut { door: "the choice of a mode on the bar" }));
        if self.driver.harness().held(Stood::of) != at_first {
            faults.push(PointFault::ModeHanging);
        }
        faults.extend(self.unchanged(&at).err());
        self.down()?;
        Ok(Done::of(faults))
    }

    /// Cancel puts the tool down and leaves the document as it was at the take.
    fn cancel(&mut self) -> Result<Done, DriverError> {
        let before = self.ordinary_kept()?;
        self.down()?;
        let mut faults = unless(self.in_hand().then_some(PointFault::StillInHand));
        faults.extend(self.unchanged(&before).err());
        Ok(Done::of(faults))
    }

    /// What the ordinary use makes, or what a mode or a switch case makes.
    fn result(&mut self, about: &About) -> Result<Done, DriverError> {
        let case = match about {
            About::Mode(mode) => Setting::Mode(mode.clone()),
            About::Switch(switch) => Setting::Switch(switch.clone()),
            About::Tool
            | About::Field(_)
            | About::Slot(_)
            | About::Item(_)
            | About::Case(_)
            | About::Context(_)
            | About::Door(_)
            | About::Curve(_) => Setting::None,
        };
        let expected = match &case {
            Setting::Mode(mode) => {
                self.contract.modes.iter().find(|case| case.mode == *mode).map(|case| case.outcome.clone())
            }
            Setting::Switch(switch) => {
                self.contract.switches.iter().find(|case| case.switch == *switch).map(|case| case.outcome.clone())
            }
            Setting::None => Some(ModeOutcome::Builds(self.contract.result.clone())),
        };
        let Some(expected) = expected else { return self.nothing() };
        let before = self.fresh()?;
        self.take()?;
        let later = self.set_reachable(&case)?;
        let picks = self.picks_after_take();
        self.click_all(&picks)?;
        self.set_later(&later)?;
        self.typed_when_refused(None)?;
        let mut faults = Vec::new();
        if let (Setting::Mode(mode), ModeOutcome::Unavailable) = (&case, &expected) {
            let taken = self.driver.harness().held(|tool| tool.state.choice(&mode.group) == Some(&mode.choice));
            faults.extend(unless((taken == Some(true)).then_some(PointFault::UnavailableTaken)));
        }
        faults.extend(self.judge(&expected, &before)?);
        Ok(Done::of(faults))
    }

    /// Apply, then what `expected` says: a body built, or a refusal and no change.
    pub(super) fn judge(&mut self, expected: &ModeOutcome, before: &Snapshot) -> Result<Vec<PointFault>, DriverError> {
        let mut faults = Vec::new();
        match expected {
            ModeOutcome::Builds(outcome) => {
                self.apply(before)?;
                self.down()?;
                faults.extend(outcome_faults(self.driver, outcome, before));
            }
            ModeOutcome::Refuses(kind) => {
                self.enter()?;
                faults.extend(self.refused(kind, before).err());
                faults.extend(self.unchanged(before).err());
                self.down()?;
            }
            // the choice in force stays, so the ordinary result is built
            ModeOutcome::Unavailable => {
                let ordinary = ModeOutcome::Builds(self.contract.result.clone());
                return self.judge(&ordinary, before);
            }
        }
        Ok(faults)
    }

    /// One undo step per Apply, named as the contract says; undo brings the document back.
    fn undo(&mut self) -> Result<Done, DriverError> {
        let before = self.applied()?;
        self.down()?;
        // an Apply that opened the sketch it made is finished first, as a person finishes it: undo inside the sketch
        // stops at its floor, the step that made it, which one undo takes back once the sketch is finished; a line
        // drawn in it so it is not taken back empty folds into that one step
        if Snapshot::of(self.driver)?.scope != before.scope {
            self.finish_open_sketch()?;
        }
        let names = self.driver.harness().read(|read| read.names()).ok_or(DriverError::NotRunning)?;
        let made = self.driver.undo_steps()?.saturating_sub(before.undo);
        let mut faults = Vec::new();
        if made != usize::try_from(self.contract.undo_steps).unwrap_or(usize::MAX) {
            faults.push(PointFault::UndoSteps { expected: self.contract.undo_steps, found: made });
        }
        let first_step = names.undo.first().map(|name| name.phrase.key.clone());
        if self.contract.undo.is_some() && first_step != self.contract.undo {
            faults.push(PointFault::UndoName { expected: self.contract.undo.clone(), found: first_step });
        }
        for _ in 0..made {
            self.undo_once()?;
        }
        faults.extend(self.unchanged(&before).err().map(|_| PointFault::UndoNotBack));
        Ok(Done::of(faults))
    }

    /// What it made survives a save and an open.
    fn save_open(&mut self) -> Result<Done, DriverError> {
        self.applied()?;
        self.down()?;
        let path = self.driver.home().file("save-open.qcad");
        let made = Snapshot::of(self.driver)?;
        self.save_and_open(&path)?;
        let mut faults = Vec::new();
        let expected = (self.contract.result != Outcome::Unchanged).then(|| self.contract.result.clone());
        if let Some(expected) = expected {
            faults.extend(outcome_faults(self.driver, &expected, &made));
        }
        faults.extend(self.unchanged(&made).err());
        Ok(Done::of(faults))
    }

    /// A double click on the row of the node it made takes the tool again.
    fn reopen_point(&mut self) -> Result<Done, DriverError> {
        self.applied()?;
        self.down()?;
        self.reopen()?;
        let faults = unless((!self.in_hand()).then_some(PointFault::NotInHand));
        self.down()?;
        Ok(Done::of(faults))
    }

    /// Reopened and applied unchanged, the record is as it was.
    fn reopen_round_trip(&mut self) -> Result<Done, DriverError> {
        self.applied()?;
        self.down()?;
        let made = Snapshot::of(self.driver)?;
        self.reopen()?;
        self.enter()?;
        self.down()?;
        Ok(Done::of(self.unchanged(&made).err().into_iter().collect()))
    }

    /// A value typed on the reopened record makes what the contract says.
    fn reopened_values(&mut self, about: &About) -> Result<Done, DriverError> {
        let field = field_of(about);
        let cases: Vec<_> =
            self.contract.reopened.iter().filter(|case| Some(&case.field) == field.as_ref()).cloned().collect();
        let mut faults = Vec::new();
        let before = self.applied()?;
        for case in cases {
            self.down()?;
            self.reopen()?;
            self.type_number(&case.field, case.typical)?;
            self.enter()?;
            self.down()?;
            faults.extend(outcome_faults(self.driver, &case.outcome, &before));
        }
        Ok(Done::of(faults))
    }

    /// A value the kernel refuses is said, and changes nothing.
    fn kernel_refusal(&mut self) -> Result<Done, DriverError> {
        let Some(case) = self.contract.kernel_refusal.clone() else { return self.nothing() };
        let before = self.ordinary()?;
        self.type_number(&case.field, case.value)?;
        self.enter()?;
        let mut faults: Vec<PointFault> = self.refused(&case.refused, &before).err().into_iter().collect();
        faults.extend(self.unchanged(&before).err());
        self.down()?;
        Ok(Done::of(faults))
    }

    /// Apply and every frame keep within the budget, in the tier of time of a release build
    /// ([`qymcad_math::work::measures_time`]); below it the point holds nothing.
    fn budget(&mut self) -> Result<Done, DriverError> {
        let before = self.ordinary()?;
        self.driver.calm_frames();
        let began = Instant::now();
        self.enter_if_waiting(&before)?;
        let took = began.elapsed();
        let worst = self.driver.worst_frame();
        self.watched("applied", StepKind::Edit, Ok(()))?;
        self.down()?;
        let mut faults = Vec::new();
        if !qymcad_math::work::measures_time() {
            return Ok(Done::of(faults));
        }
        if took > self.contract.budget.apply {
            faults.push(over(&Spent { took, allowed: self.contract.budget.apply }));
        }
        if worst > self.contract.budget.frame {
            faults.push(over(&Spent { took: worst, allowed: self.contract.budget.frame }));
        }
        Ok(Done::of(faults))
    }

    /// F1 opens the help while the tool is in hand.
    fn help(&mut self) -> Result<Done, DriverError> {
        self.fresh()?;
        self.take()?;
        self.key(egui::Key::F1)?;
        let open = self.driver.harness().dialog_open(HELP_DIALOG);
        self.key(egui::Key::Escape)?;
        self.down()?;
        self.driver.close_windows_left_open()?;
        Ok(Done::of(unless((!open).then_some(PointFault::HelpNotOpen))))
    }

    /// What was selected before the take fills the slots that take a selection.
    fn taken_before(&mut self) -> Result<Done, DriverError> {
        // What the fixture selected is taken first: a contract whose ordinary clicks come after a selection (the base
        // point and the place of a copy of the curves selected) stands on it, and selecting those clicks would let
        // the selection go. When the fixture selected nothing the tool takes, the ordinary clicks are selected first.
        self.fresh()?;
        let selected = self.driver.harness().read(|read| !read.selection().items().is_empty()).unwrap_or(false);
        // what a person selects before the tool is what its clicks take before a press of its bar sends a click
        // elsewhere: the faces of a draft, not its neutral face, which waits for the press of "Neutral face"
        let picks: Vec<Aim> =
            self.contract.picks.iter().take_while(|pick| !matches!(pick, Aim::Press(_))).cloned().collect();
        let mut held = 0;
        if selected || picks.is_empty() {
            held = self.held_on_take()?;
        }
        if held == 0 && !picks.is_empty() {
            self.fresh()?;
            self.select(&picks)?;
            // a click on a thing of a part in an assembly selects the whole part (the gizmo taken on it): a tool taking
            // no part by its row has nothing selected before it, and the point does not apply
            if self.selects_whole_parts() {
                self.down()?;
                return Ok(Done::of(Vec::new()));
            }
            held = self.held_on_take()?;
        }
        Ok(Done::of(unless((held == 0).then_some(PointFault::SlotHeld { expected: 1, found: 0 }))))
    }

    /// Whether the clicks just made selected whole parts only and no slot of the tool takes any of them, by its wish
    /// or by its rows ([`qymcad_tool::usual::slots_accept`], the door a take reads the selection by).
    fn selects_whole_parts(&self) -> bool {
        use qymcad_select::Accepts;
        let selected: Vec<qymcad_select::Picked> =
            self.driver.harness().read(|read| read.selection().items().to_vec()).unwrap_or_default();
        let whole = !selected.is_empty()
            && selected
                .iter()
                .all(|picked| matches!(picked.item, qymcad_doc::ItemRef::Record(qymcad_doc::AnyId::Component(_))));
        let accepts = qymcad_tool::usual::slots_accept(self.spec);
        whole && !selected.iter().any(|picked| accepts.accepts(picked))
    }

    /// The values the slots of the tool hold when it is taken, the tool put down after.
    fn held_on_take(&mut self) -> Result<usize, DriverError> {
        let before = self.driver.harness().read(|read| read.head().key);
        self.take()?;
        let held = self.driver.values_held().unwrap_or(0);
        // an action that acted on the selection at its take has taken it: the document changed by it, the tool put
        // down (a delete) or left in hand for the next click (the ground, `AfterApply::Fresh`)
        let acted = self.driver.harness().read(|read| read.head().key) != before;
        self.down()?;
        Ok(if acted { held.max(1) } else { held })
    }

    /// Tab goes round the fields: the keyboard moves to another field when there are two or more.
    fn tab(&mut self) -> Result<Done, DriverError> {
        self.ordinary()?;
        let fields = self.driver.harness().held(|tool| tool.shown_fields().len()).unwrap_or(0);
        let first = self.keyboard();
        self.key(egui::Key::Tab)?;
        let second = self.keyboard();
        self.down()?;
        let moved = fields < 2 || first != second;
        Ok(Done::of(unless((!moved).then_some(PointFault::TabStayed))))
    }

    /// The field holding the keyboard.
    fn keyboard(&self) -> Option<Keyboard> {
        self.driver.harness().held(|tool| tool.keyboard.clone())
    }

    /// Esc steps back, then cancels: the first Esc after a click keeps the tool while it holds something to step back from,
    /// the next ones put it down.
    fn esc_steps(&mut self) -> Result<Done, DriverError> {
        let before = self.ordinary_kept()?;
        // a tool its own clicks put down into a new sketch left empty (a sketch laid on the face clicked) has no Esc of
        // its own left: an Esc then is the sketch's, which takes the sketch back
        if !self.in_hand() && self.driver.esc_takes_back_sketch() {
            return Ok(Done::Gap(Gap::PutDownByUse));
        }
        let mut faults = Vec::new();
        // the one Esc ladder: list, field, a step back, the tool - a field holding the keyboard gives it up first and
        // the tool stays, but for a record the first Esc lets go (`ToolView::lets_go_at_esc`), field and all
        let field_first = self.driver.harness().held(|tool| !tool.lets_go_at_esc()).unwrap_or(true);
        if field_first && matches!(self.keyboard(), Some(Keyboard::InField(_))) {
            self.key(egui::Key::Escape)?;
            faults.extend(unless((!self.in_hand()).then_some(PointFault::NotInHand)));
        }
        // a tool that holds no pick and no record after its ordinary use (a point laid on its click), one with no step
        // back (a pattern of a sketch, put down with what it picked), one holding a step it made until Enter (its Esc
        // takes the step back), one a click on the selection took (the gizmo: Esc lets it go with the selection
        // it was drawn on, as the released gizmo went with the selection), and a record reopened that the first Esc
        // lets go (`ToolView::lets_go_at_esc`) are put down by their Esc
        let grabbed = self.contract.taken == TakenBy::Grab(qymcad_tool::GrabBy::Click);
        let holds = !grabbed
            && !self.driver.holds_made_step()
            && self
                .driver
                .harness()
                .held(|tool| {
                    !tool.lets_go_at_esc()
                        && tool.steps_back
                        && (tool.state.slots.values().any(|fill| !fill.values().is_empty())
                            || tool.state.editing.kind() == qymcad_tool::EditingKind::Existing)
                })
                .unwrap_or(false);
        self.key(egui::Key::Escape)?;
        if holds {
            faults.extend(unless((!self.in_hand()).then_some(PointFault::NotInHand)));
            self.down()?;
        }
        faults.extend(unless(self.in_hand().then_some(PointFault::StillInHand)));
        if grabbed {
            let kept =
                self.driver.harness().read(|read| !read.selection().is_empty()).ok_or(DriverError::NotRunning)?;
            faults.extend(unless(kept.then_some(PointFault::SelectionKept)));
        }
        faults.extend(self.unchanged(&before).err());
        Ok(Done::of(faults))
    }

    /// Enter with nothing picked says what is missing and keeps the tool: the selection the fixture made let go first
    /// (a click on empty space with nothing in hand), so nothing is taken before.
    fn enter_waits(&mut self) -> Result<Done, DriverError> {
        let before = self.fresh()?;
        let cleared = self.driver.clear_selection();
        self.watched("the selection let go", StepKind::Look, cleared)?;
        self.take()?;
        let waits = self
            .driver
            .harness()
            .held(|tool| matches!(tool.stage, qymcad_tool::Stage::Waiting { .. }))
            .unwrap_or(false);
        let last = self.driver.harness().read(|read| read.board().history().last().cloned()).flatten();
        self.enter()?;
        let mut faults = unless((!self.in_hand()).then_some(PointFault::NotInHand));
        faults.extend(self.unchanged(&before).err());
        if waits {
            // what it waits for is said once, on the status line, and the plate does not say it again
            let refused = self
                .driver
                .harness()
                .read(|read| {
                    let history: Vec<_> = read.board().history().collect();
                    let start = last.as_ref().and_then(|last| history.iter().rposition(|told| *told == last));
                    history[start.map_or(0, |at| at + 1)..]
                        .iter()
                        .filter(|told| told.notice.tone == qymcad_phrase::Tone::Refusal)
                        .count()
                })
                .unwrap_or(0);
            if refused != 1 {
                faults.push(PointFault::RefusalNotSaidOnce { said: refused });
            }
            let on_plate = self
                .driver
                .harness()
                .held(|tool| tool.told.iter().any(|notice| notice.tone == qymcad_phrase::Tone::Refusal))
                .unwrap_or(false);
            if on_plate {
                faults.push(PointFault::RefusalOnPlate);
            }
        }
        self.down()?;
        Ok(Done::of(faults))
    }

    /// The key of its command takes it as its button does.
    fn key_equals_button(&mut self) -> Result<Done, DriverError> {
        self.fresh()?;
        let binding = self.driver.harness().commands().into_iter().find_map(|row| match &row.runs {
            qymcad_tool::Runs::Tool(run) if run.tool == self.contract.tool && run.preset.is_none() => Some(row.key),
            qymcad_tool::Runs::Tool(_) | qymcad_tool::Runs::Action(_) | qymcad_tool::Runs::Press(_) => None,
        });
        let Some(binding) = binding else { return Ok(Done::of(Vec::new())) };
        let faults = match self.binding(&binding)? {
            KeyGiven::Pressed => unless((!self.in_hand()).then_some(PointFault::NotInHand)),
            KeyGiven::Unbound => Vec::new(),
        };
        self.down()?;
        Ok(Done::of(faults))
    }

    /// Taking another tool puts this one down and leaves no trace.
    fn exclusive(&mut self) -> Result<Done, DriverError> {
        // Another tool of the workbench taken by its command that takes nothing of the selection: what the ordinary use
        // selected (the face a click on a body selects) would make a tool that takes it act at once (a sketch opened
        // on the face), and no tool would stand in hand to show this one was put down.
        let harness = self.driver.harness();
        let takes_nothing = |tool: &qymcad_tool::ToolId| {
            harness.spec(tool).is_some_and(|spec| {
                !spec.slots.is_empty() && spec.slots.iter().all(|slot| slot.before == qymcad_tool::TakesBefore::Never)
            })
        };
        let others: Vec<qymcad_tool::ToolId> = harness
            .contracts()
            .into_iter()
            .filter(|contract| contract.taken == TakenBy::Command)
            .map(|contract| contract.tool)
            .filter(|tool| {
                *tool != self.contract.tool
                    && tool.bench == self.contract.tool.bench
                    && takes_nothing(tool)
                    && self.driver.commands_take(tool)
            })
            .collect();
        let before = self.ordinary_kept()?;
        if self.take_first_not_refused(&others)?.is_none() {
            self.down()?;
            return Ok(Done::of(Vec::new()));
        }
        let mut faults = unless(self.in_hand().then_some(PointFault::NotExclusive));
        faults.extend(self.unchanged(&before).err());
        self.down()?;
        Ok(Done::of(faults))
    }

    /// THE FIRST OF `tools` WHOSE TAKE IS NOT REFUSED, taken: a tool that refuses its take in words on this document (a
    /// clamp before any setup is made) is passed over for the next, as a person who reads why takes another; `None`
    /// when every one refuses.
    fn take_first_not_refused(
        &mut self,
        tools: &[qymcad_tool::ToolId],
    ) -> Result<Option<qymcad_tool::ToolId>, DriverError> {
        for tool in tools {
            match self.take_other(tool) {
                Err(DriverError::NotTaken { .. }) => {}
                done => return done.map(|()| Some(tool.clone())),
            }
        }
        Ok(None)
    }
}

/// The id of the help dialog of the window.
const HELP_DIALOG: &str = "help";

/// What a mode or a switch case leaves to set after the picks.
enum Later {
    Mode(qymcad_tool::ModeIs),
    Switch(qymcad_tool::SwitchIs),
    Nothing,
}

/// A mode or a switch a result is checked with.
enum Setting {
    /// Neither: the ordinary use.
    None,
    /// A mode chosen.
    Mode(qymcad_tool::ModeIs),
    /// A switch set.
    Switch(qymcad_tool::SwitchIs),
}

/// The field a point is about.
pub(super) fn field_of(about: &About) -> Option<FieldKey> {
    match about {
        About::Field(field) => Some(field.clone()),
        About::Tool
        | About::Slot(_)
        | About::Mode(_)
        | About::Switch(_)
        | About::Item(_)
        | About::Case(_)
        | About::Context(_)
        | About::Door(_)
        | About::Curve(_) => None,
    }
}

/// A budget overrun as a fault.
fn over(spent: &Spent) -> PointFault {
    PointFault::OverBudget { took_ms: spent.took.as_millis(), budget_ms: spent.allowed.as_millis() }
}

/// A time taken against the time allowed.
struct Spent {
    took: Duration,
    allowed: Duration,
}

/// What a mode walk compares of the tool in hand: its modes and what its slots hold.
#[derive(PartialEq)]
struct Stood {
    /// The choice of each mode group.
    modes: std::collections::BTreeMap<qymcad_tool::ModeKey, qymcad_tool::ChoiceKey>,
    /// What each slot holds.
    slots: std::collections::BTreeMap<qymcad_tool::SlotKey, qymcad_tool::SlotFill>,
}

impl Stood {
    /// The modes and the slots of `tool`.
    fn of(tool: &qymcad_tool::ToolView<'_>) -> Self {
        Self { modes: tool.state.modes.clone(), slots: tool.state.slots.clone() }
    }
}
