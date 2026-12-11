//! The tool "Bring part in": the bodies of parts selected before the command are brought into the machining at once,
//! as one step; with nothing selected, a click on a body brings that one in, and the tool waits for the next until
//! Esc. The one job owned here: the tool, its
//! spec, its command and its contract. What it makes is a request on the Machining's section ([`crate::section`]).

use qymcad_doc::Refusal;
use qymcad_phrase::key;
use qymcad_pick::{PickScope, WantKind, Wants};
use qymcad_tool::kit::{KitFault, builtin, head};
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxLayout, BoxPlace, Budget, CommandId, CommandPlace, CommandRow, ContextCase,
    ContextKind, ContractPoint, Derived, Draft, Ends, Flow, Follow, FrameHooks, HitAnswer, IconId, IconRef, LitBy,
    Made, ModeOutcome, Need, Needs, OpCode, Outcome, Pick, PressAnswer, PressKey, PreviewKind, Product, ProductKind,
    RefusalKind, Remember, ReopenTarget, Reset, Runs, SectionOutcome, SectionRequest, Shelf, Shown, Skip, SkipWhy,
    SlotKey, SlotPut, SlotSpec, TakenBy, Takes, TakesBefore, Tool, ToolContract, ToolRead, ToolRun, ToolSpec,
    ToolStart, ToolState, Wanted, WorkbenchId, WrongAim, usual,
};

/// The code of the tool and of its command.
pub(crate) const TOOL: &str = "bring-in";

/// The code of the slot of the bodies brought in.
const BODIES: &str = "bodies";

/// The tool.
pub(crate) struct BringIn {
    spec: ToolSpec,
    bench: WorkbenchId,
    bodies: SlotKey,
    op: OpCode,
}

impl BringIn {
    /// The tool of the workbench `bench`.
    ///
    /// # Errors
    ///
    /// A code of the tool, of its slot or of its operation is no code: a fault of this crate's own data.
    pub(crate) fn new(bench: &WorkbenchId) -> Result<BringIn, KitFault> {
        let bodies = SlotKey::new(BODIES)?;
        let op = OpCode::new(crate::section::CamStep::Import.code())?;
        let spec = ToolSpec {
            id: qymcad_tool::kit::tool_id(bench, TOOL)?,
            head: head(key!("cam-bring-in"), IconId::MachiningBringIn, "machining/01-bring-in")?,
            flow: Flow::Action,
            modes: Vec::new(),
            switches: Vec::new(),
            presses: Vec::new(),
            slots: vec![SlotSpec {
                key: bodies.clone(),
                ask: builtin(key!("cam-bring-in-ask")),
                readout: builtin(key!("opt-selected-n")),
                wants: Wants { kinds: vec![WantKind::Body], scope: PickScope::AnyVisible },
                // a part picked whole, as a click on a part of an assembly picks it
                rows: vec![qymcad_tool::RowKind::Component],
                takes: Takes::Many { max: None },
                need: Need::Required,
                before: TakesBefore::FromSelection,
                reset: Reset::Offered,
                shown: Shown::Always,
                picks: Shown::Always,
            }],
            fields: Vec::new(),
            handles: Vec::new(),
            ends: Ends::Close,
            after_apply: AfterApply::Fresh,
            product: ProductKind::Section(op.clone()),
            reopens: Vec::new(),
            remembers: Remember::Nothing,
            box_place: BoxPlace::ByPicks,
            preview: PreviewKind::InputsOnly,
            layout: BoxLayout::default(),
        };
        Ok(BringIn { spec, bench: bench.clone(), bodies, op })
    }

    /// The command that takes the tool: on the bar of the Machining.
    ///
    /// # Errors
    ///
    /// A code of the command is no code.
    pub(crate) fn command(&self) -> Result<CommandRow, KitFault> {
        Ok(CommandRow {
            id: CommandId { bench: self.bench.clone(), command: qymcad_value::Code::new(TOOL)? },
            name: builtin(key!("cam-bring-in")),
            hint: builtin(key!("cam-bring-in-hint")),
            icon: IconRef::Builtin(IconId::MachiningBringIn),
            help: qymcad_tool::kit::article("machining/01-bring-in")?,
            action: qymcad_tool::kit::action(&self.bench, TOOL)?,
            key: qymcad_tool::Binding::Unbound,
            group: None,
            shelf: Shelf::Bar,
            places: vec![CommandPlace::Toolbar],
            needs: Needs::Anything,
            runs: Runs::Tool(ToolRun { tool: self.spec.id.clone(), preset: None }),
            lit_by: LitBy::Tool,
        })
    }
}

impl Tool for BringIn {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// What was selected before the command is taken at once: the bodies of it.
    fn start(&self, start: &ToolStart, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        Ok(usual::start_from_selection(&self.spec, start))
    }

    fn hit(&self, state: &ToolState, pick: &Pick, _read: &ToolRead<'_>) -> HitAnswer {
        usual::fill_by_wants(&self.spec, state, pick)
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    fn derive(&self, _state: &ToolState, _read: &ToolRead<'_>) -> Derived {
        Derived::default()
    }

    /// The bodies picked, brought in as one request on the section; the section's own check judges them.
    fn request(&self, state: &ToolState, _read: &ToolRead<'_>) -> Draft {
        let picks: Vec<SlotPut> = state
            .values(&self.bodies)
            .iter()
            .map(|value| SlotPut { slot: self.bodies.clone(), value: *value })
            .collect();
        if picks.is_empty() {
            return Draft::Waiting(Wanted::Slot(self.bodies.clone()));
        }
        Draft::Ready(Product::Section(SectionRequest {
            bench: self.bench.clone(),
            op: self.op.clone(),
            choices: Vec::new(),
            switches: Vec::new(),
            values: Vec::new(),
            picks,
        }))
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    /// No chain goes on from a part brought in: the tool starts again empty for the next one ([`AfterApply::Fresh`]),
    /// a click at a time, until Esc.
    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    fn reopen(&self, target: &ReopenTarget, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        usual::reopens_no_record(target)
    }

    fn hooks(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for BringIn {
    /// A click on nothing is refused in words, the tool staying in hand.
    fn missed(&self, _state: &ToolState) -> Option<Refusal> {
        Some(Refusal::said(qymcad_phrase::Phrase::new(key!("cam-bring-in-missed")), qymcad_doc::RefusalPlace::Whole))
    }
}

/// How long Apply may take: a copy of a body as the kernel saves it and one step of the document, held to the budget the
/// tools of the Assembly hold.
const APPLY: std::time::Duration = std::time::Duration::from_secs(10);
/// How long one frame may take.
const FRAME: std::time::Duration = std::time::Duration::from_millis(2000);

impl BringIn {
    /// THE CONTRACT of the tool: on the block, a click on its top brings it in, one copy in the Machining's section, one
    /// step named "Bring parts into the machining"; a click on nothing is a miss.
    ///
    /// # Errors
    ///
    /// The code of the fixture is no code.
    pub(crate) fn contract(&self) -> Result<ToolContract, KitFault> {
        let brought = Outcome::Section(SectionOutcome { code: crate::CODE.to_owned(), sides: 1 });
        Ok(ToolContract {
            tool: self.spec.id.clone(),
            taken: TakenBy::Command,
            fixture: qymcad_tool::kit::fixture("block")?,
            fixtures: Vec::new(),
            picks: vec![Aim::Face(qymcad_tool::kit::BLOCK.top())],
            wrong: vec![WrongAim { aim: Aim::Space(qymcad_tool::kit::NOWHERE), refused: RefusalKind::Missed }],
            typical: Vec::new(),
            items: Vec::new(),
            sequences: Vec::new(),
            reopened: Vec::new(),
            words: Vec::new(),
            modes: Vec::new(),
            switches: Vec::new(),
            result: brought.clone(),
            node: None,
            undo: Some(builtin(key!("cam-step-import"))),
            undo_steps: 1,
            kernel_refusal: None,
            upstream: None,
            dependency: None,
            // a part at the root, and a part of an assembly brought in from the assembly over it, as a machining takes
            // a part out of a large assembly
            contexts: [ContextKind::RootPart, ContextKind::AssemblyOverPart]
                .into_iter()
                .map(|context| ContextCase { context, outcome: ModeOutcome::Builds(brought.clone()) })
                .collect(),
            curves: Vec::new(),
            budget: Budget { apply: APPLY, frame: FRAME },
            skips: vec![
                Skip { point: ContractPoint::ValidValues, why: SkipWhy::NoFields },
                Skip { point: ContractPoint::Reopen, why: SkipWhy::NoNode },
            ],
        })
    }
}
