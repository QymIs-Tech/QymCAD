//! The tool "Bring part in": the bodies of parts selected before the command are brought into the machining at once,
//! as one step; with nothing selected, a click on a body brings that one in, and the tool waits for the next until
//! Esc. A part too small to find by eye in a large assembly is searched by its name: the field of the box lists the
//! names of the parts not yet brought in that hold what is typed, and Enter on a name whole - typed, or its row
//! pressed - brings in every such part of that name. A name never takes a part by itself while it is typed: "Part 1"
//! is the start of "Part 12". The one job owned here: the tool, its spec, its command and its contract. What it makes
//! is a request on the Machining's section ([`crate::section`]).

use std::collections::BTreeSet;

use qymcad_doc::{AnyId, ComponentKind, ComponentRec, Id, ItemRef, Refusal, display_name};
use qymcad_phrase::{DisplayName, key};
use qymcad_pick::{PickScope, WantKind, Wants};
use qymcad_select::Picked;
use qymcad_tool::kit::{KitFault, builtin, head};
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxLayout, BoxPlace, Budget, CommandId, CommandPlace, CommandRow, ContextCase,
    ContextKind, ContractPoint, Derived, Draft, Ends, FieldAnchor, FieldDefault, FieldKey, FieldSpec, FieldValue, Flow,
    Follow, FrameHooks, HitAnswer, IconId, IconRef, LitBy, Made, ModeOutcome, Naming, Need, Needs, OpCode, Outcome,
    Pick, PressAnswer, PressKey, PreviewKind, Product, ProductKind, RefusalKind, Remember, ReopenTarget, Reset, Runs,
    SectionCode, SectionOutcome, SectionRequest, Shelf, Shown, Skip, SkipWhy, SlotKey, SlotPut, SlotSpec, SlotValue,
    TakenBy, Takes, TakesBefore, Tool, ToolContract, ToolRead, ToolRun, ToolSpec, ToolStart, ToolState, Wanted,
    WordsCase, WordsList, WordsOutcome, WorkbenchId, WrongAim, usual,
};

/// The code of the tool and of its command.
pub(crate) const TOOL: &str = "bring-in";

/// The code of the slot of the bodies brought in.
const BODIES: &str = "bodies";

/// The code of the field the name of a part is searched by.
const NAME: &str = "part-name";

/// The tool.
pub(crate) struct BringIn {
    spec: ToolSpec,
    bench: WorkbenchId,
    bodies: SlotKey,
    name: FieldKey,
    op: OpCode,
    section: SectionCode,
}

impl BringIn {
    /// The tool of the workbench `bench`.
    ///
    /// # Errors
    ///
    /// A code of the tool, of its slot or of its operation is no code: a fault of this crate's own data.
    pub(crate) fn new(bench: &WorkbenchId) -> Result<BringIn, KitFault> {
        let bodies = SlotKey::new(BODIES)?;
        let name = FieldKey::new(NAME)?;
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
            fields: vec![FieldSpec {
                key: name.clone(),
                caption: builtin(key!("cam-bring-in-name")),
                value: FieldValue::Words,
                default: FieldDefault::Derived,
                anchor: FieldAnchor::InBox,
                naming: Naming::Plain,
                shown: Shown::Always,
            }],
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
        let section = SectionCode::new(crate::CODE)?;
        Ok(BringIn { spec, bench: bench.clone(), bodies, name, op, section })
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

    /// The names of the parts not yet brought in, listed under the field of the name, each once, in the order of the
    /// tree's store.
    fn derive(&self, _state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let found = self.parts(read);
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        let items: Vec<DisplayName> =
            found.iter().filter(|one| seen.insert(one.name.as_str())).map(|one| one.shown.clone()).collect();
        Derived { lists: vec![WordsList { field: self.name.clone(), items }], ..Derived::default() }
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

/// A part of the document that may be brought in, the name it is shown by, and its words.
struct NamedPart {
    part: Id<ComponentRec>,
    shown: DisplayName,
    name: String,
}

impl BringIn {
    /// The parts of the document with a body not yet brought into the Machining, each with its shown name.
    fn parts(&self, read: &ToolRead<'_>) -> Vec<NamedPart> {
        let held = crate::section::held_in(read.doc, &self.section).ok();
        let fresh = |body| held.as_ref().is_none_or(|section| section.part_of(body).is_none());
        read.doc
            .components()
            .store()
            .iter()
            .filter(|part| part.kind == ComponentKind::Part)
            .filter(|part| read.facts.part_body(part.id).is_some_and(fresh))
            .map(|part| {
                let shown = display_name(&read.doc, AnyId::Component(part.id));
                NamedPart { part: part.id, name: read.words.name(&shown), shown }
            })
            .collect()
    }
}

impl FrameHooks for BringIn {
    /// Enter with nothing in hand puts in hand every part not yet brought in whose shown name is the whole of what the
    /// field of the name holds, as a click on its row of the tree puts it, and the tool brings them in; a field empty
    /// or holding a share of a name moves nothing, and Enter asks for a part.
    fn forward(&self, state: &ToolState, read: &ToolRead<'_>) -> Option<ToolState> {
        if !state.values(&self.bodies).is_empty() {
            return None;
        }
        let typed = state.words(&self.name).map(str::trim).filter(|typed| !typed.is_empty())?;
        let named: Vec<SlotValue> = self
            .parts(read)
            .into_iter()
            .filter(|one| one.name == typed)
            .map(|one| SlotValue::Item(Picked::whole(ItemRef::Record(AnyId::Component(one.part)))))
            .collect();
        if named.is_empty() {
            return None;
        }
        let mut next = state.clone();
        next.slots.entry(self.bodies.clone()).or_default().values_mut().extend(named);
        Some(next)
    }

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
            // a share of the name narrows the list and takes nothing, so the click after it brings the block in
            words: vec![WordsCase {
                field: self.name.clone(),
                text: "Blo".to_owned(),
                outcome: WordsOutcome::Takes(brought.clone()),
            }],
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
            skips: vec![Skip { point: ContractPoint::Reopen, why: SkipWhy::NoNode }],
        })
    }
}
