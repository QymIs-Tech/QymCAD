//! The tool "Engrave": the curves of a sketch of a part brought in cut along by the centre of the cutter at a depth
//! below them - lines, outlines and text. While it is in hand the sketches of the parts brought in are shown, the CAD
//! standing aside, so their curves are seen and picked. What was selected before the command - a sketch selected by its
//! row of the tree in the CAD - is taken at once; with nothing selected the tool waits for a click on a curve, a
//! text or a region of such a sketch. The depth, the cutter's diameter and the step stand in the box at the curves. The
//! path is drawn before Enter as the path is computed ([`crate::path_view`]); a path refused is said and Enter makes
//! nothing. The one job owned here: the tool, its spec and its command; what it makes is a request on the Machining's
//! section, read by [`crate::engraves`].

use qymcad_cam::{HeightFrom, OperationId, OperationKind};
use qymcad_doc::{ItemRef, Refusal, ValueInput};
use qymcad_notice::Notice;
use qymcad_phrase::key;
use qymcad_pick::{PickScope, SketchKind, WantKind, Wants};
use qymcad_raster::OverlayList;
use qymcad_select::Picked;
use qymcad_tool::kit::{KitFault, builtin, head};
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxLayout, BoxPlace, CommandRow, Condition, ContextCase, ContextKind, CurveCase,
    CurveKind, Derived, Draft, Editing, Ends, FieldAnchor, FieldCase, FieldDefault, FieldEntry, FieldKey, FieldOrigin,
    FieldSet, FieldSpec, FieldValue, FixtureCase, Flow, Follow, FrameHooks, HitAnswer, Made, ModeKey, ModeOutcome,
    Naming, Need, OpCode, Outcome, Pick, PressAnswer, PressKey, PreviewKind, ProductKind, ProductSet, RefusalKind,
    Remember, ReopenTarget, Reopens, Reset, SectionCode, SectionOutcome, Shown, SlotFill, SlotKey, SlotSpec, SlotValue,
    TakenBy, Takes, TakesBefore, Tool, ToolContract, ToolRead, ToolSpec, ToolStart, ToolState, WorkbenchId, WrongAim,
    usual,
};
use qymcad_value::Quantity;

use crate::chain::{ChainRead, SectionHeld};
use crate::command::{BarCommand, bar_row};
use crate::cuts::{DEPTH, DIAMETER, STEP};
use crate::engraves::{CURVES, engrave_asked};
use crate::named::{OperationSort, PlanRecord, RowSort, kind_of, record_of};
use crate::path_view::path_in_world;
use crate::section::{CamStep, held_in};
use crate::tool_parts::{CONTRACT_BUDGET, DraftAsk, Drafted, MOST_LENGTH, Ops, bounded_spec, checked, section_draft};

/// The code of the tool and of its command.
pub(crate) const TOOL: &str = "engrave";
/// The article of the help.
const ARTICLE: &str = "machining/07-engrave";
/// The cutter of a first engraving, mm: an engraver of 1 mm.
const FIRST_DIAMETER: f64 = 1.0;

/// The tool.
pub(crate) struct EngraveTool {
    spec: ToolSpec,
    bench: WorkbenchId,
    tool: ModeKey,
    curves: SlotKey,
    depth: FieldKey,
    diameter: FieldKey,
    step: FieldKey,
    add: OpCode,
    change: OpCode,
    section: SectionCode,
}

impl EngraveTool {
    /// The preview of the tool in hand, before the choices of its tool are put on it ([`Tool::derive`]).
    fn preview(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let drafted = match self.drafted(state, read) {
            Ok(Some(drafted)) => drafted,
            Ok(None) => return Derived::default(),
            Err(refusal) => return Derived { says: vec![Notice::of(&refusal)], ..Derived::default() },
        };
        let op = drafted.asked.operation();
        let mut derived = Derived::default();
        if let OperationKind::Engrave(record) = &op.kind
            && record.heights.bottom.from == HeightFrom::Chain
        {
            let depth = -record.heights.bottom.offset.mm;
            derived.defaults = vec![FieldSet { field: self.step.clone(), input: ValueInput::Literal(depth) }];
        }
        match path_in_world(&op, &drafted.held) {
            Ok(lines) => derived.inputs = lines.into_iter().fold(OverlayList::default(), OverlayList::with),
            Err(refusal) => derived.says.push(Notice::of(&refusal)),
        }
        derived
    }

    /// The tool of the workbench `bench`.
    ///
    /// # Errors
    ///
    /// A code of the tool, its slot, fields or operation is no code: a fault of this crate's own data.
    pub(crate) fn new(bench: &WorkbenchId) -> Result<EngraveTool, KitFault> {
        let curves = SlotKey::new(CURVES)?;
        let depth = FieldKey::new(DEPTH)?;
        let diameter = FieldKey::new(DIAMETER)?;
        let step = FieldKey::new(STEP)?;
        let add = OpCode::new(CamStep::Add(OperationSort::Engrave).code())?;
        let change = OpCode::new(CamStep::Change(OperationSort::Engrave).code())?;
        let field = |key: &FieldKey, caption, default| FieldSpec {
            key: key.clone(),
            caption: builtin(caption),
            value: FieldValue::Own(bounded_spec(Quantity::Length, MOST_LENGTH)),
            default,
            anchor: FieldAnchor::InBox,
            naming: Naming::Plain,
            shown: Shown::When(Condition::Filled(curves.clone())),
        };
        let spec = ToolSpec {
            id: qymcad_tool::kit::tool_id(bench, TOOL)?,
            head: head(key!("cam-engrave"), OperationId::icon(RowSort::Operation(OperationSort::Engrave)), ARTICLE)?,
            flow: Flow::Command,
            modes: Vec::new(),
            switches: Vec::new(),
            presses: Vec::new(),
            slots: vec![SlotSpec {
                key: curves.clone(),
                ask: builtin(key!("cam-engrave-ask")),
                readout: builtin(key!("opt-selected-n")),
                wants: Wants {
                    kinds: vec![
                        WantKind::Sketch(SketchKind::Curve),
                        WantKind::Sketch(SketchKind::Text),
                        WantKind::Contour,
                    ],
                    scope: PickScope::AnyVisible,
                },
                // a sketch selected by its row of the tree: every curve and text of it
                rows: vec![qymcad_tool::RowKind::Sketch],
                takes: Takes::Many { max: None },
                need: Need::Required,
                before: TakesBefore::FromSelection,
                reset: Reset::Offered,
                shown: Shown::Always,
                picks: Shown::Always,
            }],
            fields: vec![
                // half a millimetre below the curves, until the person types another depth
                field(&depth, key!("cam-cut-depth"), FieldDefault::Kept { first: qymcad_cam::FIRST_DEPTH }),
                // the engraver of the last engraving comes back on the next
                field(&diameter, key!("cam-cutter-diameter"), FieldDefault::Kept { first: FIRST_DIAMETER }),
                // the whole depth in one pass, until the person types another step
                field(&step, key!("cam-step-down"), FieldDefault::Derived),
            ],
            handles: Vec::new(),
            ends: Ends::ApplyCancel,
            after_apply: AfterApply::Fresh,
            product: ProductKind::Several(ProductSet::of(vec![
                ProductKind::Section(add.clone()),
                ProductKind::Section(change.clone()),
            ])?),
            // an engraving reopened by a double click on its row of the plan
            reopens: vec![Reopens::AddOn(kind_of::<OperationId>(RowSort::Operation(OperationSort::Engrave)))],
            remembers: Remember::ModesAndFields,
            box_place: BoxPlace::ByPicks,
            preview: PreviewKind::InputsOnly,
            layout: BoxLayout::default(),
        };
        let mut spec = spec;
        let tool = crate::tools::with_tool_group(&mut spec, &diameter)?;
        let section = SectionCode::new(crate::CODE)?;
        Ok(EngraveTool { spec, bench: bench.clone(), tool, curves, depth, diameter, step, add, change, section })
    }

    /// The command that takes the tool: on the bar of the Machining.
    ///
    /// # Errors
    ///
    /// A code of the command is no code.
    pub(crate) fn command(&self) -> Result<CommandRow, KitFault> {
        bar_row(&self.spec, &BarCommand { code: TOOL, hint: key!("cam-engrave-hint") })
    }

    /// THE REQUEST THE TOOL HOLDS NOW, by the one making of the request of a tool of the section ([`section_draft`]).
    fn drafted_request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let ops = Ops { add: &self.add, change: &self.change };
        let ask = DraftAsk {
            spec: &self.spec,
            bench: &self.bench,
            slot: &self.curves,
            ops,
            choices: crate::tools::tool_choice(state, &self.tool).into_iter().collect(),
            switches: Vec::new(),
        };
        section_draft(state, read, ask)
    }

    /// THE ENGRAVING THE TOOL HOLDS NOW, read off the section: what the preview draws. `Ok(None)` while the request
    /// waits for a pick; the refusal of a request that names no engraving.
    fn drafted(&self, state: &ToolState, read: &ToolRead<'_>) -> Result<Option<Drafted>, Refusal> {
        let Draft::Ready(qymcad_tool::Product::Section(request)) = self.drafted_request(state, read) else {
            return Ok(None);
        };
        let held = held_in(read.doc, &self.section)?;
        let chain_read = ChainRead::of_tool(read, SectionHeld { section: &held, code: &self.section });
        let asked = engrave_asked(&request, chain_read)?;
        Ok(Some(Drafted { asked, held }))
    }
}

impl Tool for EngraveTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// What was selected before the command is taken at once: the curves, texts and regions of a sketch of it.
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

    /// The live preview: the path computed as the view at rest computes it; the step the whole depth while untyped.
    /// An engraving or a path refused is said in words.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let at =
            crate::tools::OfferAt { group: &self.tool, code: &self.section, job: qymcad_toolpath::CutterUse::Engrave };
        let choices = crate::tools::offered(state, read, at);
        Derived { choices, ..self.preview(state, read) }
    }

    /// The engraving held, made as one request on the section; nothing while its path is refused ([`checked`]).
    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        checked(self.drafted(state, read), || self.drafted_request(state, read))
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    /// The engraving made, the tool is put down.
    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    /// REOPENED ON AN ENGRAVING, its row of the plan double-clicked: what was picked of its sketch back in the slot -
    /// read as the sketch stands now - its depth, cutter and step in their fields; Enter takes it again as one step.
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let ReopenTarget::AddOn(item) = *target else { return Err(target.gone()) };
        let section = held_in(read.doc, &self.section)?;
        let op = record_of::<OperationId>(item)
            .and_then(|named| section.operation(named.id))
            .ok_or_else(|| target.gone())?;
        let OperationKind::Engrave(record) = &op.kind else { return Err(target.gone()) };
        let mut state = usual::reopen_state(&self.spec, read.settings);
        state.editing = Editing::AddOn(item);
        if let Some(key) = crate::tools::table_key(op.tool) {
            state.modes.insert(self.tool.clone(), key);
        }
        let picks =
            record.curves.source.picks.iter().map(|pick| SlotValue::Item(Picked::whole(ItemRef::Record(pick.id()))));
        state.slots.insert(self.curves.clone(), SlotFill::of(picks.collect()));
        let kept = |number: f64| FieldEntry::of_input(&ValueInput::Literal(number), FieldOrigin::Reopened);
        let tool = section.tool(op.tool).ok_or_else(|| target.gone())?;
        state.fields.insert(self.diameter.clone(), kept(tool.diameter().mm));
        state.fields.insert(self.step.clone(), kept(record.step_down.mm));
        if record.heights.bottom.from == HeightFrom::Chain {
            state.fields.insert(self.depth.clone(), kept(-record.heights.bottom.offset.mm));
        }
        Ok(state)
    }

    fn hooks(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for EngraveTool {
    /// A click on nothing is refused in words, the tool staying in hand.
    fn missed(&self, _state: &ToolState) -> Option<Refusal> {
        Some(Refusal::said(qymcad_phrase::Phrase::new(key!("cam-engrave-missed")), qymcad_doc::RefusalPlace::Whole))
    }
}

/// A length the contract types: 0.3 mm, a depth, an engraver and a step an engraving takes.
const TYPICAL: f64 = 0.3;

/// Where the contract clicks the line of the sketch on the top of the block on its setup.
pub(crate) const SKETCH_LINE: qymcad_math::Point3 =
    qymcad_math::Point3 { x: 15.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height };

impl EngraveTool {
    /// THE CONTRACT of the tool: on the block with a sketch on its top, on its setup, its line selected in the CAD, the
    /// tool takes the line at once and makes an engraving along it - one record more in the section, no side file
    /// more, one step named "Add engraving"; with nothing selected, a click on the line makes it as well; a click on
    /// nothing is a miss; every field typed makes it as well.
    ///
    /// # Errors
    ///
    /// The code of the fixture is no code.
    pub(crate) fn contract(&self) -> Result<ToolContract, KitFault> {
        let made = Outcome::Section(SectionOutcome { code: crate::CODE.to_owned(), sides: 1, records: 3 });
        Ok(ToolContract {
            tool: self.spec.id.clone(),
            taken: TakenBy::Command,
            fixture: qymcad_tool::kit::fixture("line-selected-on-setup")?,
            fixtures: vec![FixtureCase {
                fixture: qymcad_tool::kit::fixture("lined-block-on-setup")?,
                picks: vec![Aim::Edge(SKETCH_LINE)],
                outcome: ModeOutcome::Builds(made.clone()),
                mode: None,
                setup: qymcad_tool::FixtureSetup::default(),
            }],
            picks: Vec::new(),
            wrong: vec![WrongAim { aim: Aim::Space(crate::setup_tool::ABOVE_THE_TABLE), refused: RefusalKind::Missed }],
            typical: self
                .spec
                .fields
                .iter()
                .map(|spec| FieldCase { field: spec.key.clone(), typical: TYPICAL, outcome: made.clone() })
                .collect(),
            items: Vec::new(),
            sequences: Vec::new(),
            reopened: Vec::new(),
            words: Vec::new(),
            modes: Vec::new(),
            switches: Vec::new(),
            result: made.clone(),
            node: None,
            undo: Some(builtin(CamStep::Add(OperationSort::Engrave).name())),
            undo_steps: 1,
            kernel_refusal: None,
            upstream: None,
            dependency: None,
            contexts: vec![ContextCase { context: ContextKind::RootPart, outcome: ModeOutcome::Builds(made) }],
            // on the sketch of one curve of each kind of the harness, in a part brought into no machining, the curve
            // clicked is refused in words: its sketch is on no part brought in
            curves: CurveKind::ALL
                .into_iter()
                .map(|curve| CurveCase {
                    curve,
                    picks: vec![Aim::OnCurve(qymcad_math::Point2 { x: 10.0, y: 0.0 })],
                    outcome: ModeOutcome::Refuses(RefusalKind::Said(builtin(key!("cam-sketch-not-of-part")))),
                })
                .collect(),
            budget: CONTRACT_BUDGET,
            skips: Vec::new(),
        })
    }
}
