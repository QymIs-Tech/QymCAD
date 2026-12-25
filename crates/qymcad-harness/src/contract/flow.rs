//! THE MOVES THE POINTS OF A CONTRACT ARE MADE OF: the contract's fixture built afresh, the tool taken, its clicks
//! made, applied the way its flow applies (a drawing by its clicks, a command by Enter), a refusal read off the tool
//! and the board, the node it made reopened by a double click on its row.
//!
//! Every move is a step watched as the steps of a chain are ([`Watch`]): what holds after every step is checked after
//! each of them, with the kind of the step (an edit, an undo, a file), and the faults gathered for the point.

use qymcad_notice::Told;
use qymcad_phrase::Tone;
use std::path::Path;

use qymcad_doc::AnyId;
use qymcad_math::Point2;
use qymcad_settings::hotkeys::Binding;
use qymcad_tool::{
    Aim, FieldKey, FixtureRef, GrabBy, ItemField, ModeIs, RefusalKind, Reopens, SketchReopen, Stage, SwitchIs, TakenBy,
    ToolContract, ToolId, ToolSpec,
};

use super::PointFault;
use crate::check::{Snapshot, StepFault, StepKind, Watch};
use crate::driver::{Driver, KeyGiven, Press};
use crate::error::DriverError;
use crate::fixture::{Fixture, Setup};
use crate::person::ToolUse;

/// How Apply is given: by its key, or by the bar's button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ApplyBy {
    /// Enter.
    Key,
    /// The Apply button of the bar.
    Button,
}

/// Whether Apply was given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Applied {
    /// Given by its key or its button.
    Given,
    /// Not needed: the tool applied by its own clicks, or was put down.
    NotNeeded,
}

/// A contract being run: the driver, the contract and the tool's spec.
pub(super) struct Run<'a> {
    /// The program.
    pub(super) driver: &'a mut Driver,
    /// The contract.
    pub(super) contract: &'a ToolContract,
    /// The spec of its tool.
    pub(super) spec: &'a ToolSpec,
    /// The watch over the steps since the last fixture was built.
    pub(super) watch: Option<Watch>,
    /// The faults of the watches of the fixtures built before the last, in the same point.
    pub(super) earlier: Vec<StepFault>,
}

impl<'a> Run<'a> {
    /// A run of `contract` on the driver, the spec of its tool read; no fixture built yet.
    pub(super) fn new(driver: &'a mut Driver, contract: &'a ToolContract, spec: &'a ToolSpec) -> Run<'a> {
        Run { driver, contract, spec, watch: None, earlier: Vec::new() }
    }
}

impl Run<'_> {
    /// THE CONTRACT'S FIXTURE built afresh; the program as it stands then.
    pub(super) fn fresh(&mut self) -> Result<Snapshot, DriverError> {
        let fixture = self.contract.fixture.clone();
        self.fresh_on(&fixture)
    }

    /// ANOTHER FIXTURE built afresh.
    pub(super) fn fresh_on(&mut self, fixture: &FixtureRef) -> Result<Snapshot, DriverError> {
        self.fresh_fixture_in(Fixture::named(fixture)?, Setup::PLAIN)
    }

    /// A FIXTURE OF THE HARNESS built afresh.
    pub(super) fn fresh_fixture(&mut self, fixture: Fixture) -> Result<Snapshot, DriverError> {
        self.fresh_fixture_in(fixture, Setup::PLAIN)
    }

    /// A FIXTURE OF THE HARNESS built afresh as `setup` places it.
    pub(super) fn fresh_fixture_in(&mut self, fixture: Fixture, setup: Setup) -> Result<Snapshot, DriverError> {
        self.driver.put_down()?;
        self.driver.close_windows_left_open()?;
        // a section another tool left on stands over the next document until it is closed, its box over the model
        if self.driver.view().is_ok_and(|view| view.scene.section().is_some()) {
            self.driver.press(qymcad_phrase::key!("cmd-close-esc"))?;
        }
        fixture.build_in(self.driver, setup)?;
        self.watch_from_here()
    }

    /// The fixture of the contract as the harness builds it; `None` for a document of a plugin's archive, which no
    /// setup places anywhere but where it was saved.
    pub(super) fn own_fixture(&self) -> Option<Fixture> {
        Fixture::of(&self.contract.fixture)
    }

    /// THE ORDINARY USE up to Apply on the contract's fixture built as `setup` places it.
    pub(super) fn ordinary_in(&mut self, fixture: Fixture, setup: Setup) -> Result<Snapshot, DriverError> {
        let before = self.fresh_fixture_in(fixture, setup)?;
        self.take()?;
        let picks = self.picks_after_take();
        self.click_all(&picks)?;
        Ok(before)
    }

    /// The name typed into the name row of a field of the tool in hand.
    pub(super) fn name_field(&mut self, field: &FieldKey, name: &str) -> Result<(), DriverError> {
        let done = self.driver.name_field(field, name);
        self.watched("a name typed", StepKind::Edit, done)
    }

    /// ANOTHER DOCUMENT OF THE CONTRACT SET UP AS ITS CASE SAYS: built afresh, the tool taken, the mode chosen, the
    /// clicks made, the switch set and the numbers of single values typed; the program as it stood before the take.
    /// The switch comes after the clicks: the box of a tool stands once its slot holds a pick, and a switch folded in
    /// it is not there to tick before.
    pub(super) fn on_fixture(&mut self, case: &qymcad_tool::FixtureCase) -> Result<Snapshot, DriverError> {
        let before = self.fresh_on(&case.fixture)?;
        self.take()?;
        if let Some(mode) = &case.mode {
            self.mode(mode)?;
        }
        self.click_all(&case.picks)?;
        if let Some(switch) = &case.setup.switch {
            self.switch(switch)?;
        }
        for item in &case.setup.items {
            self.type_item_number(&item.at, item.value)?;
        }
        Ok(before)
    }

    /// The number `value` typed into the row of one value of a field of the tool in hand, in the unit the field is
    /// shown in ([`qymcad_tool::shown_text`]).
    pub(super) fn type_item_number(&mut self, at: &ItemField, value: f64) -> Result<(), DriverError> {
        let text = qymcad_tool::shown_text(self.field_spec(&at.field).as_ref(), value);
        self.type_item(at, &text)
    }

    /// Text typed into the row of one value of a field of the tool in hand.
    pub(super) fn type_item(&mut self, at: &ItemField, text: &str) -> Result<(), DriverError> {
        let done = self.driver.type_item(at, text);
        self.watched("a value of one item typed", StepKind::Edit, done)
    }

    /// The watch started afresh over the document just built, the build checked as a step of its own; the program as
    /// it stands then.
    fn watch_from_here(&mut self) -> Result<Snapshot, DriverError> {
        self.driver.settle()?;
        let mut watch = Watch::start(self.driver)?;
        watch.step(self.driver, "the fixture built", Ok(StepKind::File));
        if let Some(old) = self.watch.replace(watch) {
            self.earlier.extend(old.into_faults());
        }
        Snapshot::of(self.driver)
    }

    /// Every fault the watches of the point found, the watch ended.
    pub(super) fn step_faults(&mut self) -> Vec<StepFault> {
        let mut faults = std::mem::take(&mut self.earlier);
        if let Some(watch) = self.watch.take() {
            faults.extend(watch.into_faults());
        }
        faults
    }

    /// A MOVE DONE: what holds after every step checked after it, as a step of `kind`. A move that could not be made
    /// ends the point with its own fault.
    pub(super) fn watched(
        &mut self,
        step: &str,
        kind: StepKind,
        done: Result<(), DriverError>,
    ) -> Result<(), DriverError> {
        done?;
        if let Some(watch) = self.watch.as_mut() {
            watch.step(self.driver, step, Ok(kind));
        }
        Ok(())
    }

    /// A MOVE THAT ANSWERS SOMETHING DONE: checked after as [`Run::watched`] checks a move, its answer kept.
    pub(super) fn watched_answer<T>(&mut self, step: &str, done: Result<T, DriverError>) -> Result<T, DriverError> {
        let answer = done?;
        if let Some(watch) = self.watch.as_mut() {
            watch.step(self.driver, step, Ok(StepKind::Edit));
        }
        Ok(answer)
    }

    /// THE TOOL TAKEN as its contract says it comes into hand: by its command, or by its press of the view on the first
    /// ordinary pick ([`TakenBy::Grab`]), which the press gives the tool.
    pub(super) fn take(&mut self) -> Result<(), DriverError> {
        let done = match &self.contract.taken {
            TakenBy::Command => self.take_command(),
            TakenBy::Grab(by) | TakenBy::ShiftGrab(by) => self.grabbed_on(*by, &self.contract.picks),
            TakenBy::Panel(words) => self.driver.take_by_panel(&self.contract.tool, words),
            TakenBy::Reopen(kind) => self.take_by_reopen(*kind),
        };
        self.watched("the tool taken", StepKind::Edit, done)?;
        self.words_first()
    }

    /// The tool taken by a press of the view on the first of `aims`, towards the second.
    fn grabbed_on(&mut self, by: GrabBy, aims: &[Aim]) -> Result<(), DriverError> {
        let Some((first, rest)) = aims.split_first() else {
            return Err(DriverError::NotTaken { tool: self.contract.tool.clone() });
        };
        let keys = held_for(&self.contract.taken);
        let press = Press { by, at: first, toward: rest.first(), keys };
        self.driver.grab_with(&self.contract.tool, &press)
    }

    /// THE TOOL TAKEN FOR THE CLICKS `aims` of a case of its own, answering those still to make: by its command, all of
    /// them; by a press of the view, the first clicked before, which selects what stands there, then pressed on (no tool
    /// taken by a press has words to type first).
    pub(super) fn take_on<'a>(&mut self, aims: &'a [Aim]) -> Result<&'a [Aim], DriverError> {
        let (TakenBy::Grab(by) | TakenBy::ShiftGrab(by)) = self.contract.taken else {
            return self.take().map(|()| aims);
        };
        if let Some(first) = aims.first() {
            self.select(std::slice::from_ref(first))?;
        }
        let done = self.grabbed_on(by, aims);
        self.watched("the tool taken", StepKind::Edit, done)?;
        Ok(aims.get(1..).unwrap_or_default())
    }

    /// THE TOOL TAKEN BY THE COMMAND THAT NAMES `mode`, a mode no list offers ([`qymcad_tool::Shown::ByCommand`]).
    pub(super) fn take_named(&mut self, mode: &ModeIs) -> Result<(), DriverError> {
        let done = self.driver.take_named(&self.contract.tool, mode);
        self.watched("the tool taken", StepKind::Edit, done)
    }

    /// The tool taken by the double click on the row of the last node of `kind`: in hand after it, or not taken.
    fn take_by_reopen(&mut self, kind: qymcad_doc::FeatureCode) -> Result<(), DriverError> {
        let node = self.driver.last_node(Some(kind))?;
        self.driver.open_row(node)?;
        if self.in_hand() { Ok(()) } else { Err(DriverError::NotTaken { tool: self.contract.tool.clone() }) }
    }

    /// The tool taken by its command. An action taken with a selection its slots take acts on it at once and is put
    /// down, as the released Delete acted on the curves selected (`try_modify`): the document changed is its take.
    fn take_command(&mut self) -> Result<(), DriverError> {
        let head = |driver: &Driver| driver.harness().read(|read| read.head().key);
        let before = head(self.driver);
        // a section an earlier point left on is put away by the first press of its command,
        // and the second takes the tool, as a person turns the old section off first
        let standing =
            self.spec.product == qymcad_tool::ProductKind::View && self.driver.view()?.scene.section().is_some();
        match self.driver.take(&self.contract.tool) {
            Err(DriverError::NotTaken { .. })
                if self.spec.flow == qymcad_tool::Flow::Action && head(self.driver) != before =>
            {
                Ok(())
            }
            Err(DriverError::NotTaken { .. }) if standing => self.driver.take(&self.contract.tool),
            other => other,
        }
    }

    /// THE WORDS OF A TOOL OF WORDS typed before its clicks: the first text of the contract its field takes, as a person
    /// types the words of a text on the bar before placing them - the released text tool refused a click with no words
    /// ("sk-text-needs-string").
    fn words_first(&mut self) -> Result<(), DriverError> {
        let first = self.contract.words.iter().find(|case| matches!(case.outcome, qymcad_tool::WordsOutcome::Takes(_)));
        let Some(case) = first.cloned() else { return Ok(()) };
        let shown = self.driver.harness().held(|tool| tool.shown_fields().iter().any(|field| field.key == case.field));
        if shown != Some(true) {
            return Ok(());
        }
        self.type_text(&case.field, &case.text)
    }

    /// The ordinary picks left after the take: all of them for a tool taken by its command, all but the first for a
    /// tool its press of the view took on the first.
    pub(super) fn picks_after_take(&self) -> Vec<Aim> {
        match self.contract.taken {
            TakenBy::Command | TakenBy::Panel(_) | TakenBy::Reopen(_) => self.contract.picks.clone(),
            TakenBy::Grab(_) | TakenBy::ShiftGrab(_) => self.contract.picks.iter().skip(1).cloned().collect(),
        }
    }

    /// Another tool taken by its command.
    pub(super) fn take_other(&mut self, tool: &ToolId) -> Result<(), DriverError> {
        let done = self.driver.take(tool);
        self.watched("another tool taken", StepKind::Edit, done)
    }

    /// A click made where the contract aims it.
    pub(super) fn click(&mut self, aim: &Aim) -> Result<(), DriverError> {
        let done = self.driver.click_past_box(aim);
        self.watched("a click", StepKind::Edit, done)
    }

    /// Clicks made where the contract aims them.
    pub(super) fn click_all(&mut self, aims: &[Aim]) -> Result<(), DriverError> {
        for aim in aims {
            self.click(aim)?;
        }
        Ok(())
    }

    /// The tool in hand put down.
    pub(super) fn down(&mut self) -> Result<(), DriverError> {
        // a tool holding a step it made until Enter takes it back as it is put down
        let kind = if self.driver.holds_made_step() { StepKind::TakeBack } else { StepKind::Edit };
        let done = self.driver.put_down();
        self.watched("the tool put down", kind, done)
    }

    /// Enter.
    pub(super) fn enter(&mut self) -> Result<(), DriverError> {
        let done = self.driver.enter();
        self.watched("Enter", StepKind::Edit, done)
    }

    /// A key pressed and let go.
    pub(super) fn key(&mut self, key: egui::Key) -> Result<(), DriverError> {
        // Esc on a tool holding a step it made until Enter takes that step back as it puts the tool down; Esc in a new
        // sketch left empty takes back the step that made it
        let esc = key == egui::Key::Escape;
        let waits = esc && self.driver.holds_made_step();
        let empty_sketch = esc && self.driver.esc_takes_back_sketch();
        let done = self.driver.key(key);
        let kind = if (waits && !self.in_hand()) || empty_sketch { StepKind::TakeBack } else { StepKind::Edit };
        self.watched("a key", kind, done)
    }

    /// A binding of the settings pressed.
    pub(super) fn binding(&mut self, binding: &Binding) -> Result<KeyGiven, DriverError> {
        let given = self.driver.binding(binding)?;
        self.watched("the key of the command", StepKind::Edit, Ok(()))?;
        Ok(given)
    }

    /// One step undone.
    pub(super) fn undo_once(&mut self) -> Result<(), DriverError> {
        let done = self.driver.undo();
        self.watched("undo", StepKind::Undo, done)
    }

    /// The document saved as `path`, then opened from it.
    pub(super) fn save_and_open(&mut self, path: &Path) -> Result<(), DriverError> {
        let saved = self.driver.save_as(path);
        self.watched("saved", StepKind::Look, saved)?;
        let opened = self.driver.open(path);
        self.watched("opened", StepKind::File, opened)
    }

    /// A mode chosen on the bar.
    pub(super) fn mode(&mut self, mode: &ModeIs) -> Result<(), DriverError> {
        let done = self.driver.set_mode(mode);
        self.watched("a mode chosen", StepKind::Edit, done)
    }

    /// A switch set on the bar.
    pub(super) fn switch(&mut self, switch: &SwitchIs) -> Result<(), DriverError> {
        let done = self.driver.set_switch(switch);
        self.watched("a switch set", StepKind::Edit, done)
    }

    /// A row of the tree double-clicked.
    pub(super) fn open_row(&mut self, item: AnyId) -> Result<(), DriverError> {
        let done = self.driver.open_row(item);
        self.watched("a row double-clicked", StepKind::Edit, done)
    }

    /// Another tool used.
    pub(super) fn use_tool(&mut self, using: &ToolUse) -> Result<(), DriverError> {
        let done = self.driver.use_tool(using);
        self.watched("another tool used", StepKind::Edit, done)
    }

    /// A selection made with nothing in hand.
    pub(super) fn select(&mut self, aims: &[Aim]) -> Result<(), DriverError> {
        let done = self.driver.select(aims);
        self.watched("a selection", StepKind::Edit, done)
    }

    /// Text typed into a field of the tool in hand.
    pub(super) fn type_text(&mut self, field: &FieldKey, text: &str) -> Result<(), DriverError> {
        self.reveal(field)?;
        let done = self.driver.type_field(field, text);
        self.watched("a value typed", StepKind::Edit, done)
    }

    /// THE ORDINARY USE up to Apply: the fixture fresh, the tool taken, the ordinary clicks made - and, when the
    /// values the tool stands on are refused after them, its typical values typed, as a person types the value a
    /// tool cannot build without: a split stands on its plane with no shift, which cuts nothing, and the released
    /// acceptance typed its shift before Enter (`When::Before`).
    pub(super) fn ordinary(&mut self) -> Result<Snapshot, DriverError> {
        let before = self.fresh()?;
        self.take()?;
        let picks = self.picks_after_take();
        self.click_all(&picks)?;
        self.typed_when_refused(None)?;
        Ok(before)
    }

    /// The first typical value of each field typed when, after its clicks, the tool in hand that is no drawing is
    /// refused on the values it stands on, says in red on its plate what of them it cannot give, or waits for a value:
    /// a split with no shift cuts nothing, a turn waits for its angle (the released turn stood on 0 and turned
    /// nothing), a thread at the fresh clearance of 0.2 on M20 x 2.5 says it is capped, and the released acceptance
    /// typed the value before Enter (`When::Before`). A field not shown then is not typed. A drawing's box left
    /// untouched lays its shape free: a size not typed holds nothing. The field `but`, typed already, keeps its text: a
    /// tab as high as the cut the clicks made is deep asks for a deeper cut.
    pub(super) fn typed_when_refused(&mut self, but: Option<&FieldKey>) -> Result<(), DriverError> {
        if matches!(self.spec.flow, qymcad_tool::Flow::Drawing(_)) {
            return Ok(());
        }
        let wants = self
            .driver
            .harness()
            .held(|tool| {
                matches!(tool.stage, Stage::Refused { .. } | Stage::Waiting { wanted: qymcad_tool::Wanted::Field(_) })
                    || tool.derived.says.iter().any(|notice| notice.tone == Tone::Refusal)
            })
            .unwrap_or(false);
        if wants {
            // a field the tool does not show now (the pitch of a thread with no pitch of its own) is not typed
            let shown: Vec<FieldKey> = self
                .driver
                .harness()
                .held(|tool| tool.shown_fields().iter().map(|field| field.key.clone()).collect())
                .unwrap_or_default();
            let mut typed: Vec<FieldKey> = but.cloned().into_iter().collect();
            for case in self.contract.typical.clone() {
                if !typed.contains(&case.field) && shown.contains(&case.field) {
                    self.type_number(&case.field, case.typical)?;
                    typed.push(case.field);
                }
            }
        }
        Ok(())
    }

    /// THE ORDINARY USE, and the document a step back, a Cancel or another tool taken must leave as it stands: the
    /// fixture as it was built - or, for a drawing tool that lays each shape on the click that completes it and for an
    /// action that acted on its clicks, the document with that laid. A shape laid is a step of its own, as each segment
    /// of a chain was in the released program: Esc closes its box and puts the tool down, and the shape stays.
    pub(super) fn ordinary_kept(&mut self) -> Result<Snapshot, DriverError> {
        let before = self.ordinary()?;
        match self.spec.flow {
            qymcad_tool::Flow::Drawing(qymcad_tool::Drawing { lays: qymcad_tool::Lays::EachShape, .. }) => {
                Snapshot::of(self.driver)
            }
            // A drawing laid once when it finishes (a spline) is finished by the first Esc with what its clicks laid,
            // as the released program did (`end_construction`: a spline of two nodes or more laid open, the tool
            // kept); the document with it laid is what the next Esc and a Cancel keep.
            qymcad_tool::Flow::Drawing(qymcad_tool::Drawing { lays: qymcad_tool::Lays::AtFinish, .. }) => {
                self.key(egui::Key::Escape)?;
                Snapshot::of(self.driver)
            }
            // An action acts as soon as its picks are complete and stays in hand for the next (Delete takes the side
            // clicked at once, as the released one did), and a command whose last click finishes it acts on that click
            // (the extension of a curve, released `extend_click`): what its clicks laid is a step of its own, as a
            // shape's.
            // a step its clicks made that waits for Enter (a joint made at its second click) is taken back by a
            // Cancel: the program as it stood before the take is what a Cancel keeps
            qymcad_tool::Flow::Command if self.driver.holds_made_step() => Ok(before),
            qymcad_tool::Flow::Action | qymcad_tool::Flow::Command
                if self.driver.harness().read(|read| read.head().key) != Some(before.key) =>
            {
                Snapshot::of(self.driver)
            }
            qymcad_tool::Flow::Command | qymcad_tool::Flow::Action | qymcad_tool::Flow::Drag => Ok(before),
        }
    }

    /// APPLY as the tool's flow applies: a drawing or an action has applied by its clicks; a tool still in hand with
    /// the document as it was is applied by Enter, and put down after.
    pub(super) fn apply(&mut self, before: &Snapshot) -> Result<(), DriverError> {
        let done = self.enter_if_waiting(before);
        self.watched("applied", StepKind::Edit, done)
    }

    /// Enter pressed when the tool is still in hand with the document as it was at `before`, or holding a step it made
    /// until Enter (a joint made at its second click); not watched, so the time of an Apply is measured without the
    /// checks after it.
    pub(super) fn enter_if_waiting(&mut self, before: &Snapshot) -> Result<(), DriverError> {
        self.apply_if_waiting(before, ApplyBy::Key).map(|_| ())
    }

    /// Apply given by `by` when the tool is still in hand with the document as it was at `before`, or holding a step it
    /// made until Apply; not watched. Answers whether it was given: a tool that applied by its own clicks needs none.
    pub(super) fn apply_if_waiting(&mut self, before: &Snapshot, by: ApplyBy) -> Result<Applied, DriverError> {
        let now = Snapshot::of(self.driver)?;
        if !(self.in_hand() && (now.key == before.key || self.driver.holds_made_step())) {
            return Ok(Applied::NotNeeded);
        }
        match by {
            ApplyBy::Key => self.driver.enter()?,
            ApplyBy::Button => self.driver.press(qymcad_phrase::key!("cmd-apply-enter"))?,
        }
        Ok(Applied::Given)
    }

    /// The ordinary use applied; the program as it stood before the take.
    pub(super) fn applied(&mut self) -> Result<Snapshot, DriverError> {
        let before = self.ordinary()?;
        self.apply(&before)?;
        Ok(before)
    }

    /// Whether the contract's tool is in hand.
    pub(super) fn in_hand(&self) -> bool {
        self.driver.tool_in_hand().as_ref() == Some(&self.contract.tool)
    }

    /// The number `value` typed into a field of the tool in hand as a person types it there, in the unit the field
    /// is shown in ([`qymcad_tool::shown_text`]): the share 0.5 is typed `50`.
    pub(super) fn type_number(&mut self, field: &FieldKey, value: f64) -> Result<(), DriverError> {
        let text = qymcad_tool::shown_text(self.field_spec(field).as_ref(), value);
        self.type_text(field, &text)
    }

    /// EVERY REFUSAL SAID since `before`: by the stage of the tool in hand (its cause), by the words on its plate and
    /// on the board (their keys).
    pub(super) fn refusals(&self, before: &Snapshot) -> Vec<RefusalKind> {
        let harness = self.driver.harness();
        let mut kinds: Vec<RefusalKind> = Vec::new();
        // a refusal of the kernel is read by its reason as well, said inside the name of the operation it stopped
        let stage: Vec<RefusalKind> = harness
            .held(|tool| match tool.stage {
                Stage::Refused { refusal, .. } => RefusalKind::every_of(&refusal.cause),
                Stage::Waiting { .. } | Stage::Checking { .. } | Stage::Ready { .. } | Stage::Applying { .. } => {
                    Vec::new()
                }
            })
            .unwrap_or_default();
        kinds.extend(stage);
        let plate: Vec<RefusalKind> = harness
            .held(|tool| {
                tool.told
                    .iter()
                    .filter(|notice| notice.tone == Tone::Refusal)
                    .map(|notice| RefusalKind::Said(notice.phrase.key.clone()))
                    .collect()
            })
            .unwrap_or_default();
        kinds.extend(plate);
        kinds.extend(board_refusals(self.driver, before));
        kinds
    }

    /// WHETHER A REFUSAL OF `expected` WAS SAID since `before`; for a click on nothing ([`RefusalKind::Missed`]),
    /// that no refusal of a pick was said, the tool's own words of a miss allowed.
    pub(super) fn refused(&self, expected: &RefusalKind, before: &Snapshot) -> Result<(), PointFault> {
        let kinds = self.refusals(before);
        // the tool's own words of a miss are a phrase; the refusal of a pick, a refused stage or a cause of another
        // family is no miss
        // (read from the words said since `before` only: a stage the take left refused is no answer to the click)
        if *expected == RefusalKind::Missed {
            let pick = RefusalKind::pick_not_taken();
            let mut said = board_refusals(self.driver, before);
            let plate = self.driver.harness().held(|tool| {
                tool.told
                    .iter()
                    .filter(|notice| notice.tone == Tone::Refusal && !before.plate.contains(notice))
                    .map(|notice| RefusalKind::Said(notice.phrase.key.clone()))
                    .collect::<Vec<_>>()
            });
            said.extend(plate.unwrap_or_default());
            let own = said.iter().all(|kind| matches!(kind, RefusalKind::Said(_)) && *kind != pick);
            return if own { Ok(()) } else { Err(PointFault::OtherRefusal { said }) };
        }
        if kinds.is_empty() {
            Err(PointFault::NotRefused)
        } else if kinds.contains(expected) {
            Ok(())
        } else {
            Err(PointFault::OtherRefusal { said: kinds })
        }
    }

    /// Whether the document is as it was at `before`: the head, a draft a gesture of the tool shows being no change.
    pub(super) fn unchanged(&self, before: &Snapshot) -> Result<(), PointFault> {
        let key = self.driver.harness().read(|read| read.head().key);
        if key == Some(before.key) { Ok(()) } else { Err(PointFault::Changed) }
    }

    /// REOPEN WHAT THE ORDINARY USE MADE, as a person reopens it: a node by a double click on the row of the last node
    /// of its kind; a shape of a sketch - no row of the tree - by a double click a quarter along the last curve laid.
    pub(super) fn reopen(&mut self) -> Result<(), DriverError> {
        let words = [SketchReopen::Text, SketchReopen::Note];
        if words.iter().any(|kind| self.spec.reopens.contains(&Reopens::SketchItem(*kind))) {
            let done = self.reopen_words();
            return self.watched("words double-clicked", StepKind::Edit, done);
        }
        if self.spec.reopens.iter().copied().any(reopened_on_the_sheet) {
            let done = self.reopen_on_the_sheet();
            return self.watched("a shape double-clicked", StepKind::Edit, done);
        }
        // a dimension is reopened by a double click on its label, which stands where the last click of the ordinary
        // use put it, as the released double click on a dimension opened its box (`open_dim_box`)
        let dimension = self.spec.reopens.contains(&Reopens::SketchItem(SketchReopen::Dimension));
        if dimension && let Some(label) = self.contract.picks.last().cloned() {
            let done = self.driver.put_down().and_then(|()| {
                let at = self.driver.aim(&label)?;
                self.driver.double_click(at)
            });
            return self.watched("a label double-clicked", StepKind::Edit, done);
        }
        // a joint, a mate or a relation stands as a row of the list of the panel of joints, no row of the tree
        if let Some(rule) = self.last_rule() {
            let done = self.driver.open_list_row(rule);
            return self.watched("a row of the list double-clicked", StepKind::Edit, done);
        }
        // a connector stands as an item of the list of the panel of joints, and a click on it reopens it
        if self.spec.reopens.contains(&Reopens::Connector) {
            let last = self.driver.harness().read(|read| read.doc().connectors().ids().max()).flatten();
            if let Some(connector) = last {
                let done = self.driver.pick_list_row(AnyId::Connector(connector));
                return self.watched("an item of the list clicked", StepKind::Edit, done);
            }
        }
        let node = self.driver.last_node(self.contract.node)?;
        self.open_row(node)
    }

    /// The last joint, mate or relation made, when the tool reopens records of that kind; one allocator makes every id,
    /// so the last made has the greatest.
    fn last_rule(&self) -> Option<AnyId> {
        let reopens = &self.spec.reopens;
        self.driver
            .harness()
            .read(|read| {
                let doc = read.doc();
                let joint = || doc.joints().iter().map(|joint| joint.id).max().map(AnyId::Joint);
                let mate = || doc.mates().iter().map(|mate| mate.id).max().map(AnyId::Mate);
                let relation = || doc.relations().iter().map(|relation| relation.id).max().map(AnyId::Relation);
                reopens.iter().find_map(|reopens| match reopens {
                    Reopens::Joint => joint(),
                    Reopens::Mate(_) => mate(),
                    Reopens::Relation => relation(),
                    Reopens::Node(_)
                    | Reopens::Primitive(_)
                    | Reopens::SketchItem(_)
                    | Reopens::CompPattern
                    | Reopens::Connector
                    | Reopens::AddOn(_) => None,
                })
            })
            .flatten()
    }

    /// A DOUBLE CLICK ON THE LAST CURVE OF THE OPEN SKETCH that is no construction aid, nothing in hand, as a person
    /// double-clicks the line of a shape: at its middle, and where something else stands there - the label of a
    /// dimension of the curve, a corner of a short side - a little to either side of it, then the same zoomed in,
    /// until the tool is in hand.
    /// The released double click took a label, then the shape (`dim_at` before `open_shape_size`), as the program
    /// does; a person moves the pointer off the label and tries again.
    fn reopen_on_the_sheet(&mut self) -> Result<(), DriverError> {
        self.driver.put_down()?;
        let sketch = self.driver.view()?.sketch.ok_or(DriverError::NoOpenSketch)?;
        let places = self
            .driver
            .harness()
            .read(|read| {
                let held = read.doc().sketch(sketch)?;
                // a side of the shape, never the construction circle a polygon is drawn in: a person double-clicks
                // the shape's own line, and the middle of a polygon's circle stands on one of its corners
                let curve = held
                    .entities
                    .iter()
                    .filter(|entity| entity.usage == qymcad_doc::EntityUse::Geometry)
                    .filter_map(|entity| held.curve(entity))
                    .last()?;
                let span = curve.range();
                Some(REOPEN_ALONG.map(|share| curve.at(span.from + (span.to - span.from) * share)))
            })
            .flatten()
            .ok_or(DriverError::NoOpenSketch)?;
        // a curve too small to be told from the marks about it on screen is zoomed in on first, as a person does
        for zoom in [0.0, REOPEN_ZOOM] {
            if zoom > 0.0 {
                let middle = self.driver.aim(&Aim::Sheet(places[0]))?;
                self.driver.wheel(middle, zoom)?;
            }
            for place in places {
                let at = self.driver.aim(&Aim::Sheet(place))?;
                self.driver.double_click(at)?;
                if self.in_hand() {
                    return Ok(());
                }
                self.driver.put_down()?;
            }
        }
        Ok(())
    }
}

/// Where along the curve a double click reopens a shape, tried in this order: the middle, then off it either way.
const REOPEN_ALONG: [f64; 5] = [0.5, 0.375, 0.625, 0.3, 0.7];

/// The lines of the wheel a double click on a shape too small zooms in by before it tries again.
const REOPEN_ZOOM: f32 = 20.0;

impl Run<'_> {
    /// A DOUBLE CLICK ON THE WORDS LAST LAID: a text inside the box of its outlines, 1 mm up and along from where it
    /// starts (the box of a text of any height the contracts lay holds that place), else a note on its words where it
    /// stands; as a person double-clicks a label to write it anew.
    fn reopen_words(&mut self) -> Result<(), DriverError> {
        self.driver.put_down()?;
        let sketch = self.driver.view()?.sketch.ok_or(DriverError::NoOpenSketch)?;
        let place = self
            .driver
            .harness()
            .read(|read| {
                let held = read.doc().sketch(sketch)?;
                let text = held.texts.iter().max_by_key(|text| text.id).map(|text| {
                    let (sin, cos) = text.turn.to_radians().sin_cos();
                    Point2 { x: text.at.x + cos - sin, y: text.at.y + sin + cos }
                });
                text.or_else(|| held.notes.iter().max_by_key(|note| note.id).map(|note| note.at))
            })
            .flatten()
            .ok_or(DriverError::NoOpenSketch)?;
        let at = self.driver.aim(&Aim::Sheet(place))?;
        self.driver.double_click(at)
    }
}

/// The keys a press of the view that takes a tool is made with.
pub(crate) fn held_for(taken: &TakenBy) -> egui::Modifiers {
    match taken {
        TakenBy::ShiftGrab(_) => egui::Modifiers::SHIFT,
        TakenBy::Command | TakenBy::Grab(_) | TakenBy::Panel(_) | TakenBy::Reopen(_) => egui::Modifiers::NONE,
    }
}

/// Whether a tool reopens records of this kind by a double click on their curves in the sheet: the shapes and the
/// patterns a drawing laid, which stand as no row of the tree.
fn reopened_on_the_sheet(reopens: Reopens) -> bool {
    matches!(
        reopens,
        Reopens::SketchItem(
            SketchReopen::Line
                | SketchReopen::Arc
                | SketchReopen::Rounding
                | SketchReopen::Circle
                | SketchReopen::Ellipse
                | SketchReopen::Spline
                | SketchReopen::Rectangle
                | SketchReopen::Polygon
                | SketchReopen::Slot
                | SketchReopen::LinearPattern
                | SketchReopen::CircularPattern
                | SketchReopen::PathPattern
                | SketchReopen::Mirror
        )
    )
}

/// The refusals the board said since `before`, by their keys.
fn board_refusals(driver: &Driver, before: &Snapshot) -> Vec<RefusalKind> {
    let history: Vec<Told> =
        driver.harness().read(|read| read.board().history().cloned().collect()).unwrap_or_default();
    let start =
        before.last_told.as_ref().and_then(|last| history.iter().rposition(|told| told == last)).map_or(0, |at| at + 1);
    history
        .get(start..)
        .unwrap_or_default()
        .iter()
        .filter(|told| told.notice.tone == Tone::Refusal)
        .map(|told| RefusalKind::Said(told.notice.phrase.key.clone()))
        .collect()
}

/// A gesture that failed, as a fault of a point.
pub(super) fn gesture(error: DriverError) -> PointFault {
    PointFault::Driver { error }
}

/// The faults of a result against `outcome`, measured from `before`: one fault naming every mismatch, none when it
/// holds.
pub(super) fn outcome_faults(
    driver: &mut Driver,
    outcome: &qymcad_tool::Outcome,
    before: &Snapshot,
) -> Vec<PointFault> {
    crate::measure::outcome_holds(driver, outcome, before)
        .err()
        .map(|mismatches| PointFault::Outcome { mismatches })
        .into_iter()
        .collect()
}
