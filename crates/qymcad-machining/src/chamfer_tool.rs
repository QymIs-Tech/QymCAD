//! The tool "Chamfer": the edges at the top of the walls of a part brought in bevelled by the flanks of a cone - a
//! chamfer mill or a V-bit - outside them, or inside where its switch is on, climb or conventional by another. What was
//! selected before the command - a face or edges of a copy - is taken at once; with nothing selected the tool waits for
//! a click on a face or an edge of a copy. The width of the chamfer, how far the point of the cone goes under it and
//! the cutter's diameter stand in the box at the edges. The path is drawn before Enter as the path is computed
//! ([`crate::path_view`]); a path refused is said and Enter makes nothing. The one job owned here: the tool, its spec
//! and its command; what it makes is a request on the Machining's section, read by [`crate::chamfers`].

use qymcad_cam::{CamTool, ContourSide, OpRates, OperationId, OperationKind};
use qymcad_doc::Refusal;
use qymcad_phrase::key;
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxLayout, BoxPlace, CommandRow, ContextCase, ContextKind, Derived, Draft, Editing,
    Ends, FieldAnchor, FieldCase, FieldDefault, FieldKey, FieldSpec, FieldValue, Flow, Follow, FrameHooks, HitAnswer,
    IconId, Lit, Made, ModeOutcome, Naming, OpCode, Outcome, Pick, PressAnswer, PressKey, PreviewKind, ProductKind,
    ProductSet, RefusalKind, Remember, ReopenTarget, Reopens, SectionOutcome, Shown, SlotFill, SlotKey, SwitchCase,
    SwitchIs, SwitchKey, TakenBy, Tool, ToolContract, ToolRead, ToolSpec, ToolStart, ToolState, WorkbenchId, WrongAim,
    usual,
};
use qymcad_toolpath::CutterUse;
use qymcad_value::Quantity;

use crate::cam_step::CamStep;
use crate::chamfers::{TIP_OFFSET, WIDTH};
use crate::command::{BarCommand, CamGroup, CommandHead, bar_row};
use crate::cuts::{DIAMETER, INSIDE, OperationAsked};
use crate::kept::OwnSection;
use crate::named::{OperationSort, RowSort, kind_of, record_of};
use crate::op_bar::{OpBar, TwoClicks};
use crate::op_layout::lay_in_sections;
use crate::op_rates::Rates;
use crate::taken::{CURVES, curve_cases, curves_slot, picks_of};
use crate::tool_parts::{
    CONTRACT_BUDGET, DraftAsk, Drafted, MOST_LENGTH, Opened, Ops, PreviewOf, bounded_spec, checked, kept, opened,
    operation_drafted, section_draft, tick,
};

/// The code of the tool and of its command.
pub(crate) const TOOL: &str = "chamfer";
/// The head of its command.
pub(crate) const HEAD: CommandHead = CommandHead {
    code: TOOL,
    word: key!("cam-chamfer"),
    icon: IconId::MachiningChamfer,
    article: "machining/16-chamfer",
};

/// The tool.
pub(crate) struct ChamferTool {
    spec: ToolSpec,
    bench: WorkbenchId,
    chain: SlotKey,
    width: FieldKey,
    tip_offset: FieldKey,
    diameter: FieldKey,
    inside: SwitchKey,
    conventional: SwitchKey,
    add: OpCode,
    change: OpCode,
    section: OwnSection,
    bar: OpBar,
}

impl ChamferTool {
    /// The preview of the tool in hand, before the choices of its tool are put on it ([`Tool::derive`]).
    fn preview(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let of = PreviewOf { bar: &self.bar, section: &self.section, state, read };
        match opened(of, self.drafted(state, read)) {
            Opened::Drafted(seen) => {
                let path = seen.path(read.facts);
                seen.finished(&path)
            }
            Opened::Shown(derived) => *derived,
        }
    }

    /// The tool of the workbench `bench`.
    ///
    /// # Errors
    ///
    /// A code of the tool, its slot, fields, switch or operation is no code: a fault of this crate's own data.
    pub(crate) fn new(bench: &WorkbenchId, section: &OwnSection) -> Result<ChamferTool, KitFault> {
        let chain = SlotKey::new(CURVES)?;
        let width = FieldKey::new(WIDTH)?;
        let tip_offset = FieldKey::new(TIP_OFFSET)?;
        let diameter = FieldKey::new(DIAMETER)?;
        let inside = SwitchKey::new(INSIDE)?;
        let add = OpCode::new(CamStep::Add(OperationSort::Chamfer).code())?;
        let change = OpCode::new(CamStep::Change(OperationSort::Chamfer).code())?;
        let field = |key: &FieldKey, caption, first| FieldSpec {
            key: key.clone(),
            caption: builtin(caption),
            value: FieldValue::Own(bounded_spec(Quantity::Length, MOST_LENGTH)),
            default: FieldDefault::Kept { first },
            anchor: FieldAnchor::InBox,
            naming: Naming::Plain,
            shown: Shown::When(qymcad_tool::Condition::Filled(chain.clone())),
        };
        let spec = ToolSpec {
            id: qymcad_tool::kit::tool_id(bench, TOOL)?,
            head: HEAD.tool_head()?,
            flow: Flow::Command,
            modes: Vec::new(),
            switches: vec![tick(&inside, &crate::cut_tool::INSIDE_WORDS)],
            presses: Vec::new(),
            slots: vec![curves_slot(&chain, key!("cam-chamfer-ask"))],
            fields: vec![
                // the last width, offset and cutter come back on the next chamfer
                field(&width, key!("cam-chamfer-width"), qymcad_cam::FIRST_CHAMFER),
                field(&tip_offset, key!("cam-chamfer-tip-offset"), qymcad_cam::FIRST_TIP_OFFSET),
                field(&diameter, key!("cam-cutter-diameter"), CamTool::fresh_chamfer().diameter().mm),
            ],
            handles: Vec::new(),
            ends: Ends::ApplyCancel,
            after_apply: AfterApply::Fresh,
            product: ProductKind::Several(ProductSet::of(vec![
                ProductKind::Section(add.clone()),
                ProductKind::Section(change.clone()),
            ])?),
            // a chamfer reopened by a double click on its row of the plan
            reopens: vec![Reopens::AddOn(kind_of::<OperationId>(RowSort::Operation(OperationSort::Chamfer)))],
            remembers: Remember::ModesAndFields,
            box_place: BoxPlace::ByPicks,
            preview: PreviewKind::InputsOnly,
            layout: BoxLayout::default(),
        };
        let mut spec = spec;
        let conventional = crate::wall_fields::put_direction(&mut spec)?;
        let bar = OpBar::put_on(&mut spec, &diameter, CutterUse::Flank)?;
        Rates::from(OpRates::ENGRAVER).put_on(&mut spec, &chain)?;
        crate::op_heights::put_on(&mut spec, &chain, crate::op_heights::HeightsOf::NoTop)?;
        lay_in_sections(&mut spec);
        let section = section.clone();
        let bench = bench.clone();
        Ok(ChamferTool {
            spec,
            bench,
            chain,
            width,
            tip_offset,
            diameter,
            inside,
            conventional,
            add,
            change,
            section,
            bar,
        })
    }

    /// THE REQUEST THE TOOL HOLDS NOW, by the one making of the request of a tool of the section ([`section_draft`]).
    fn drafted_request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let ops = Ops { add: &self.add, change: &self.change };
        let ask = DraftAsk {
            spec: &self.spec,
            bench: &self.bench,
            slot: &self.chain,
            also: self.bar.picks(state),
            ops,
            choices: self.bar.asked(state).collect(),
            switches: [&self.inside, &self.conventional]
                .into_iter()
                .map(|key| SwitchIs { key: key.clone(), is: state.lit(key) })
                .collect(),
        };
        section_draft(state, read, ask)
    }

    /// THE CHAMFER THE TOOL HOLDS NOW, read off the section: what the preview draws. `Ok(None)` while the request
    /// waits for a pick; the refusal of a request that names no chamfer.
    fn drafted(&self, state: &ToolState, read: &ToolRead<'_>) -> Result<Option<Drafted<OperationAsked>>, Refusal> {
        operation_drafted(self.drafted_request(state, read), read, &self.section, OperationSort::Chamfer)
    }
}

impl Tool for ChamferTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// What was selected before the command is taken at once: a face or edges of a copy.
    fn start(&self, start: &ToolStart, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        Ok(OpBar::afresh(usual::start_from_selection(&self.spec, start)))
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

    /// The live preview: the path computed as the view at rest computes it. A chamfer or a path refused is said in
    /// words.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        self.bar.listed(self.preview(state, read), state, read, &self.section)
    }

    /// The chamfer held, made as one request on the section; nothing while its path is refused ([`checked`]).
    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        checked(self.drafted(state, read), read.facts, || self.drafted_request(state, read))
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    /// The chamfer made, the tool is put down.
    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    /// REOPENED ON A CHAMFER, its row of the plan double-clicked: its edges back in the slot, its width, offset and
    /// cutter in their fields, its side and its way of milling on their switches; Enter takes it again as one step.
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let ReopenTarget::AddOn(item) = *target else { return Err(target.gone()) };
        let section = self.section.held_in(read.doc)?;
        let op = record_of::<OperationId>(item)
            .and_then(|named| section.operation(named.id))
            .ok_or_else(|| target.gone())?;
        let OperationKind::Chamfer(record) = &op.kind else { return Err(target.gone()) };
        let mut state = usual::reopen_state(&self.spec, read.settings);
        state.editing = Editing::AddOn(item);
        let picks = record.curves.iter().flat_map(|curves| picks_of(&self.section, curves)).collect();
        state.slots.insert(self.chain.clone(), SlotFill::of(picks));
        let tool = section.tool(op.tool).ok_or_else(|| target.gone())?;
        state.fields.insert(self.diameter.clone(), kept(tool.diameter().mm));
        state.fields.insert(self.width.clone(), kept(record.width.mm));
        state.fields.insert(self.tip_offset.clone(), kept(record.tip_offset.mm));
        let inside = if record.side == ContourSide::Inside { Lit::On } else { Lit::Off };
        state.switches.insert(self.inside.clone(), inside);
        state.switches.insert(self.conventional.clone(), crate::wall_fields::direction_lit(record.direction));
        let state = crate::op_heights::reopened(Rates::from(record.rates).reopened(state), &op.kind);
        Ok(self.bar.reopened(state, op, &self.section))
    }

    fn hooks(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for ChamferTool {
    /// A click on nothing is refused in words, the tool staying in hand.
    fn missed(&self, _state: &ToolState) -> Option<Refusal> {
        Some(crate::taken::curves_missed())
    }
}

/// A length the contract types: 0.3 mm, a chamfer and an offset of its point a fresh cone takes.
const TYPICAL: f64 = 0.3;

impl ChamferTool {}

impl crate::command::Offered for ChamferTool {
    /// The command that takes the tool: on the bar of the Machining.
    ///
    /// # Errors
    ///
    /// A code of the command is no code.
    fn command(&self) -> Result<CommandRow, KitFault> {
        bar_row(&self.spec, &BarCommand { head: HEAD, hint: key!("cam-chamfer-hint"), group: CamGroup::Mill })
    }

    /// THE CONTRACT of the tool: on the block on its setup, a click on its top takes the outline of the top and makes
    /// a chamfer along it - one record more in the section, no side file more, one step named "Add chamfer"; a click
    /// on nothing is a miss; every field typed makes it as well, and so does a chamfer switched inside or conventional.
    ///
    /// # Errors
    ///
    /// The code of the fixture is no code.
    fn contract(&self) -> Result<ToolContract, KitFault> {
        let made = Outcome::Section(SectionOutcome { code: crate::CODE.to_owned(), sides: 1, records: 3 });
        Ok(ToolContract {
            tool: self.spec.id.clone(),
            taken: TakenBy::Command,
            fixture: qymcad_tool::kit::fixture("block-on-setup")?,
            fixtures: Vec::new(),
            picks: vec![Aim::Face(qymcad_tool::kit::BLOCK.top())],
            wrong: vec![WrongAim { aim: Aim::Space(crate::setup_tool::ABOVE_THE_TABLE), refused: RefusalKind::Missed }],
            typical: self
                .spec
                .fields
                .iter()
                .map(|spec| {
                    // the cone stays one a chamfer of the typed width fits on
                    let length =
                        if spec.key == self.diameter { CamTool::fresh_chamfer().diameter().mm } else { TYPICAL };
                    let typical = Rates::from(OpRates::ENGRAVER)
                        .typical(&spec.key)
                        .or_else(|| crate::op_heights::typical(&spec.key))
                        .unwrap_or(length);
                    FieldCase { field: spec.key.clone(), typical, outcome: made.clone() }
                })
                .collect(),
            items: Vec::new(),
            sequences: OpBar::sequences(
                &made,
                TwoClicks {
                    fixture: None,
                    first: Aim::Face(qymcad_tool::kit::BLOCK.top()),
                    touched: Aim::Face(qymcad_tool::kit::BLOCK.top()),
                },
            )?,
            reopened: Vec::new(),
            words: Vec::new(),
            modes: OpBar::cases(&made, CutterUse::Flank)?,
            switches: [&self.inside, &self.conventional]
                .into_iter()
                .map(|key| SwitchCase {
                    switch: SwitchIs { key: key.clone(), is: Lit::On },
                    mode: None,
                    outcome: ModeOutcome::Builds(made.clone()),
                })
                .collect(),
            result: made.clone(),
            node: None,
            undo: Some(builtin(CamStep::Add(OperationSort::Chamfer).name())),
            undo_steps: 1,
            kernel_refusal: None,
            upstream: None,
            dependency: None,
            contexts: vec![ContextCase { context: ContextKind::RootPart, outcome: ModeOutcome::Builds(made) }],
            // a curve of a sketch not on a part brought in is refused, as for a contour
            curves: curve_cases(),
            budget: CONTRACT_BUDGET,
            skips: Vec::new(),
        })
    }
}
