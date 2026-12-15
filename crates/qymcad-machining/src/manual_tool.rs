//! The tool "Manual step": words for the machinist put into the plan between the operations of a setup. It picks
//! nothing: its words are typed, the setup they stand in is chosen on its bar, the last one made first; Enter puts the
//! step after the last row of the plan, where it is dragged to its place. The one job owned here: the tool, its spec,
//! its command and its contract; what it makes is a request on the Machining's section, read by
//! [`crate::manuals::asked`].

use qymcad_cam::{CamSection, OperationId, SetupId};
use qymcad_doc::Refusal;
use qymcad_phrase::{DisplayName, Notice, Phrase, key};
use qymcad_tool::kit::{KitFault, builtin, head};
use qymcad_tool::{
    After, AfterApply, Back, BoxKeyboard, BoxLayout, BoxPlace, CommandRow, ContextCase, ContextKind, Derived, Draft,
    Editing, Ends, FieldAnchor, FieldDefault, FieldEntry, FieldKey, FieldOrigin, FieldSpec, FieldValue, Flow, Follow,
    HitAnswer, LiveChoice, LiveChoices, Made, ModeIs, ModeKey, ModeOutcome, Naming, OpCode, Outcome, Pick, PressAnswer,
    PressKey, PreviewKind, Product, ProductKind, ProductSet, RefusalKind, Remember, ReopenTarget, Reopens, SectionCode,
    SectionOutcome, SectionRequest, Shown, TakenBy, Tool, ToolContract, ToolRead, ToolSpec, ToolStart, ToolState,
    Wanted, WordsCase, WordsOutcome, WordsSet, WorkbenchId, usual,
};

use crate::command::{BarCommand, bar_row};
use crate::manuals::{LAST, ManualSaid, SETUP, WORDS, setup_key};
use crate::named::{PlanRecord, RowSort, kind_of, put_of, record_of, reopened, setup_name};
use crate::section::{CamStep, held_in, told};
use crate::tool_parts::FirstChoice;

/// The code of the tool and of its command.
pub(crate) const TOOL: &str = "manual";
/// The article of the help.
const ARTICLE: &str = "machining/08-manual-step";

/// The tool.
pub(crate) struct ManualTool {
    spec: ToolSpec,
    bench: WorkbenchId,
    words: FieldKey,
    setup: ModeKey,
    add: OpCode,
    change: OpCode,
    section: SectionCode,
}

impl ManualTool {
    /// The tool of the workbench `bench`.
    ///
    /// # Errors
    ///
    /// A code of the tool, its field, its group or its operations is no code: a fault of this crate's own data.
    pub(crate) fn new(bench: &WorkbenchId) -> Result<ManualTool, KitFault> {
        let words = FieldKey::new(WORDS)?;
        let setup = ModeKey::new(SETUP)?;
        let add = OpCode::new(CamStep::AddManual.code())?;
        let change = OpCode::new(CamStep::ChangeManual.code())?;
        // the spec holds the last setup made; the take lists the setups of the section in its place
        let setups = FirstChoice { code: LAST, word: key!("cam-manual-last-setup") };
        let spec = ToolSpec {
            id: qymcad_tool::kit::tool_id(bench, TOOL)?,
            head: head(key!("cam-manual"), OperationId::icon(RowSort::Manual), ARTICLE)?,
            flow: Flow::Command,
            modes: vec![setups.group(&setup, key!("cam-manual-setup"))?],
            switches: Vec::new(),
            presses: Vec::new(),
            slots: Vec::new(),
            fields: vec![FieldSpec {
                key: words.clone(),
                caption: builtin(key!("cam-manual-words")),
                value: FieldValue::Words,
                default: FieldDefault::Derived,
                anchor: FieldAnchor::InBox,
                naming: Naming::Plain,
                shown: Shown::Always,
            }],
            handles: Vec::new(),
            ends: Ends::ApplyCancel,
            after_apply: AfterApply::Continue,
            product: ProductKind::Several(ProductSet::of(vec![
                ProductKind::Section(add.clone()),
                ProductKind::Section(change.clone()),
            ])?),
            // a step reopened by a double click on its row of the plan
            reopens: vec![Reopens::AddOn(kind_of::<OperationId>(RowSort::Manual))],
            remembers: Remember::Nothing,
            box_place: BoxPlace::ViewCorner,
            preview: PreviewKind::InputsOnly,
            layout: BoxLayout::default(),
        };
        let section = SectionCode::new(crate::CODE)?;
        Ok(ManualTool { spec, bench: bench.clone(), words, setup, add, change, section })
    }

    /// The command that takes the tool: on the bar of the Machining.
    ///
    /// # Errors
    ///
    /// A code of the command is no code.
    pub(crate) fn command(&self) -> Result<CommandRow, KitFault> {
        bar_row(&self.spec, &BarCommand { code: TOOL, hint: key!("cam-manual-hint") })
    }

    /// The state with the setup `id` chosen on the bar.
    fn in_setup(&self, mut state: ToolState, id: SetupId) -> ToolState {
        if let Some(choice) = setup_key(id) {
            state.modes.insert(self.setup.clone(), choice);
        }
        state
    }

    /// The setups of `section` as the choices of the bar, each as its row of the plan names it.
    fn setups(&self, section: &CamSection, state: &ToolState) -> LiveChoices {
        let choices = section.setups().enumerate().filter_map(|(place, entry)| {
            Some(LiveChoice { key: setup_key(entry.id)?, name: DisplayName::Made(setup_name(place)) })
        });
        // the setup chosen removed while the tool is in hand: the bar says so, and the section refuses it
        let chosen = state.choice(&self.setup).map(|key| LiveChoice {
            key: key.clone(),
            name: DisplayName::Made(Phrase::new(key!("cam-manual-setup-removed"))),
        });
        LiveChoices::keeping(self.setup.clone(), choices.collect(), chosen)
    }
}

impl Tool for ManualTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// The words are the first thing the step needs: the keyboard stands in their field at once.
    fn keyboard_at_box(&self) -> BoxKeyboard {
        BoxKeyboard::FirstFieldOnce
    }

    /// The last setup made chosen; with no setup made the tool is not taken, and says what to do first.
    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let section = held_in(read.doc, &self.section)?;
        let last = section.setups().last().map(|entry| entry.id).ok_or_else(|| told(&ManualSaid::NoSetup))?;
        Ok(self.in_setup(usual::start_from_selection(&self.spec, start), last))
    }

    /// The tool picks nothing: a click in the view is not its own.
    fn hit(&self, _state: &ToolState, _pick: &Pick, _read: &ToolRead<'_>) -> HitAnswer {
        HitAnswer::Pass
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        match held_in(read.doc, &self.section) {
            Ok(section) => Derived { choices: vec![self.setups(&section, state)], ..Derived::default() },
            Err(refusal) => Derived { says: vec![Notice::of(&refusal)], ..Derived::default() },
        }
    }

    /// The words in the setup chosen, made as one request on the section; reopened on a step, it changes that step.
    fn request(&self, state: &ToolState, _read: &ToolRead<'_>) -> Draft {
        let Some(text) = state.words(&self.words) else {
            return Draft::Waiting(Wanted::Field(self.words.clone()));
        };
        let named = reopened::<OperationId>(state.editing).and_then(put_of);
        let op = if named.is_some() { &self.change } else { &self.add };
        let chosen = state.choice(&self.setup);
        let choices = chosen.map(|choice| ModeIs { group: self.setup.clone(), choice: choice.clone() });
        Draft::Ready(Product::Section(SectionRequest {
            choices: choices.into_iter().collect(),
            words: vec![WordsSet { field: self.words.clone(), text: text.to_owned() }],
            picks: named.into_iter().collect(),
            ..SectionRequest::of(&self.bench, op)
        }))
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    /// The step made, the next one is typed into the same setup; a step reopened and changed, the tool is put down.
    fn after(&self, state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        if reopened::<OperationId>(state.editing).is_some() {
            return After::PutDown;
        }
        let mut next = state.clone();
        next.fields.insert(self.words.clone(), FieldEntry::words("", FieldOrigin::Default));
        After::Continue(Box::new(next))
    }

    /// REOPENED ON A STEP, its row of the plan double-clicked: its words in the field, its setup chosen.
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let ReopenTarget::AddOn(item) = *target else { return Err(target.gone()) };
        let section = held_in(read.doc, &self.section)?;
        let row = record_of::<OperationId>(item).and_then(|named| section.row(named.id));
        let step = row.and_then(qymcad_cam::PlanRow::manual).ok_or_else(|| target.gone())?;
        let mut state = usual::reopen_state(&self.spec, read.settings);
        state.editing = Editing::AddOn(item);
        state.fields.insert(self.words.clone(), FieldEntry::words(step.words.as_str(), FieldOrigin::Reopened));
        Ok(self.in_setup(state, step.setup))
    }
}

impl ManualTool {
    /// THE CONTRACT of the tool: over the block on its setup, words typed make a step - one record more in the section,
    /// no side file more, one step named "Add manual step"; no words, or spaces alone, keep the tool asking for them.
    ///
    /// # Errors
    ///
    /// The code of the fixture is no code.
    pub(crate) fn contract(&self) -> Result<ToolContract, KitFault> {
        let made = Outcome::Section(SectionOutcome { code: crate::CODE.to_owned(), sides: 1, records: 3 });
        let asks = || WordsOutcome::Refused(RefusalKind::Said(builtin(key!("tool-wants-value"))));
        let words = |text: &str, outcome| WordsCase { field: self.words.clone(), text: text.to_owned(), outcome };
        Ok(ToolContract {
            tool: self.spec.id.clone(),
            taken: TakenBy::Command,
            fixture: qymcad_tool::kit::fixture("block-on-setup")?,
            fixtures: Vec::new(),
            picks: Vec::new(),
            wrong: Vec::new(),
            typical: Vec::new(),
            items: Vec::new(),
            sequences: Vec::new(),
            reopened: Vec::new(),
            words: vec![
                words("Turn the clamp", WordsOutcome::Takes(made.clone())),
                words("", asks()),
                words("   ", asks()),
                words(&"x".repeat(201), WordsOutcome::Refused(RefusalKind::Said(builtin(key!("cam-manual-too-long"))))),
            ],
            modes: Vec::new(),
            switches: Vec::new(),
            result: made.clone(),
            node: None,
            undo: Some(builtin(CamStep::AddManual.name())),
            undo_steps: 1,
            kernel_refusal: None,
            upstream: None,
            dependency: None,
            contexts: vec![ContextCase { context: ContextKind::RootPart, outcome: ModeOutcome::Builds(made) }],
            curves: Vec::new(),
            budget: crate::tool_parts::CONTRACT_BUDGET,
            skips: Vec::new(),
        })
    }
}
