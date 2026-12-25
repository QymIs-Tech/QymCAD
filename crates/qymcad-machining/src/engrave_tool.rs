//! The tools "Engrave" - the curves of a sketch of a part brought in cut along by the centre of the cutter at a depth
//! below them: lines, outlines and text - and "V-carve" - the regions those curves close carved by the flanks of a
//! cone, each place as deep as its stroke is wide, no deeper than the depth typed. While one is in hand the sketches
//! of the parts brought in are shown, the CAD
//! standing aside, so their curves are seen and picked. What was selected before the command - a sketch selected by its
//! row of the tree in the CAD - is taken at once; with nothing selected the tool waits for a click on a curve, a
//! text or a region of such a sketch. The depth, the cutter's diameter and the step stand in the box at the curves. The
//! path is drawn before Enter as the path is computed ([`crate::path_view`]); a path refused is said and Enter makes
//! nothing. The one job owned here: the tool of each sort, its spec and its command; what it makes is a request on the
//! Machining's section, read by [`crate::engraves`].

use qymcad_cam::{HeightFrom, OpRates, OperationId};
use qymcad_doc::{Refusal, ValueInput};
use qymcad_phrase::{Key, key};
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxLayout, BoxPlace, CommandRow, Condition, ContextCase, ContextKind, Derived, Draft,
    Editing, Ends, FieldAnchor, FieldCase, FieldDefault, FieldKey, FieldSet, FieldSpec, FieldValue, FixtureCase, Flow,
    Follow, FrameHooks, HitAnswer, IconId, Made, ModeOutcome, Naming, OpCode, Outcome, Pick, PressAnswer, PressKey,
    PreviewKind, ProductKind, ProductSet, RefusalKind, Remember, ReopenTarget, Reopens, SectionOutcome, Shown,
    SlotFill, SlotKey, TakenBy, Tool, ToolContract, ToolRead, ToolSpec, ToolStart, ToolState, WorkbenchId, WrongAim,
    usual,
};
use qymcad_toolpath::CutterUse;
use qymcad_value::Quantity;

use crate::cam_step::CamStep;
use crate::command::{BarCommand, CamGroup, CommandHead, bar_row, on_a_sketch};
use crate::cuts::{DEPTH, DIAMETER, OperationAsked, STEP};
use crate::engraves::LineSort;
use crate::kept::OwnSection;
use crate::named::{RowSort, kind_of, record_of};
use crate::op_bar::{OpBar, TwoClicks};
use crate::op_between::BETWEEN;
use crate::op_heights::HeightsOf;
use crate::op_layout::lay_in_sections;
use crate::op_rates::Rates;
use crate::taken::{CURVES, curve_cases, curves_slot, picks_of};
use crate::tool_parts::{
    CONTRACT_BUDGET, DraftAsk, Drafted, MOST_LENGTH, Opened, Ops, PreviewOf, bounded_spec, checked, kept, opened,
    operation_drafted, section_draft,
};

/// The code of the tool and of its command.
pub(crate) const TOOL: &str = "engrave";
/// The head of its command.
pub(crate) const HEAD: CommandHead = CommandHead {
    code: TOOL,
    word: key!("cam-engrave"),
    icon: IconId::MachiningEngrave,
    article: "machining/07-engrave",
};
/// The code of the tool of a V-carving and of its command.
pub(crate) const V_CARVE: &str = "v-carve";
/// The head of the command of a V-carving.
pub(crate) const V_CARVE_HEAD: CommandHead = CommandHead {
    code: V_CARVE,
    word: key!("cam-v-carve"),
    icon: IconId::MachiningVCarve,
    article: "machining/15-v-carve",
};

/// What a tool of a sort is called and offers.
struct LineWords {
    head: CommandHead,
    hint: Key,
    ask: Key,
    /// The caption of its depth.
    depth: Key,
    /// The job it asks of its cutter.
    job: CutterUse,
}

/// The words of the tool of `sort` and the job it asks of its cutter: an engraver to a depth, a V-bit no deeper than.
fn words_of(sort: LineSort) -> LineWords {
    match sort {
        LineSort::Engrave => LineWords {
            head: HEAD,
            hint: key!("cam-engrave-hint"),
            ask: key!("cam-engrave-ask"),
            depth: key!("cam-cut-depth"),
            job: CutterUse::Engrave,
        },
        LineSort::VCarve => LineWords {
            head: V_CARVE_HEAD,
            hint: key!("cam-v-carve-hint"),
            ask: key!("cam-v-carve-ask"),
            depth: key!("cam-v-carve-depth"),
            job: CutterUse::Flank,
        },
    }
}

/// The heights the tool of `sort` asks: the top of an engraving at its curves until chosen; that of a V-carving is
/// their plane.
fn heights_of(sort: LineSort) -> HeightsOf {
    match sort {
        LineSort::Engrave => HeightsOf::Cut { top: HeightFrom::Chain },
        LineSort::VCarve => HeightsOf::NoTop,
    }
}

/// The tool.
pub(crate) struct EngraveTool {
    sort: LineSort,
    spec: ToolSpec,
    bench: WorkbenchId,
    curves: SlotKey,
    depth: FieldKey,
    diameter: FieldKey,
    step: FieldKey,
    add: OpCode,
    change: OpCode,
    section: OwnSection,
    bar: OpBar,
}

impl EngraveTool {
    /// The preview of the tool in hand, before the choices of its tool are put on it ([`Tool::derive`]).
    fn preview(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let of = PreviewOf { bar: &self.bar, section: &self.section, state, read };
        let mut seen = match opened(of, self.drafted(state, read)) {
            Opened::Drafted(seen) => seen,
            Opened::Shown(derived) => return *derived,
        };
        if let Some(record) = self.sort.record_of(&seen.op.kind)
            && record.heights.bottom.from == HeightFrom::Chain
        {
            let depth = -record.heights.bottom.offset.mm;
            seen.derived.defaults = vec![FieldSet { field: self.step.clone(), input: ValueInput::Literal(depth) }];
        }
        let path = seen.path(read.facts);
        seen.finished(&path)
    }

    /// The tool of `sort` of the workbench `bench`.
    ///
    /// # Errors
    ///
    /// A code of the tool, its slot, fields or operation is no code: a fault of this crate's own data.
    pub(crate) fn new(bench: &WorkbenchId, section: &OwnSection, sort: LineSort) -> Result<EngraveTool, KitFault> {
        let words = words_of(sort);
        let operation = sort.operation();
        let curves = SlotKey::new(CURVES)?;
        let depth = FieldKey::new(DEPTH)?;
        let diameter = FieldKey::new(DIAMETER)?;
        let step = FieldKey::new(STEP)?;
        let add = OpCode::new(CamStep::Add(operation).code())?;
        let change = OpCode::new(CamStep::Change(operation).code())?;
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
            id: qymcad_tool::kit::tool_id(bench, words.head.code)?,
            head: words.head.tool_head()?,
            flow: Flow::Command,
            modes: Vec::new(),
            switches: Vec::new(),
            presses: Vec::new(),
            slots: vec![curves_slot(&curves, words.ask)],
            fields: vec![
                // half a millimetre below the curves for an engraving, three at most for a V-carving, until the person
                // types another depth
                field(&depth, words.depth, FieldDefault::Kept { first: sort.first_depth() }),
                // the cutter of the last one comes back on the next
                field(
                    &diameter,
                    key!("cam-cutter-diameter"),
                    FieldDefault::Kept { first: sort.fresh_tool().diameter().mm },
                ),
                // the whole depth in one pass, until the person types another step
                field(&step, key!("cam-step-down"), FieldDefault::Offered),
            ],
            handles: Vec::new(),
            ends: Ends::ApplyCancel,
            after_apply: AfterApply::Fresh,
            product: ProductKind::Several(ProductSet::of(vec![
                ProductKind::Section(add.clone()),
                ProductKind::Section(change.clone()),
            ])?),
            // an engraving reopened by a double click on its row of the plan
            reopens: vec![Reopens::AddOn(kind_of::<OperationId>(RowSort::Operation(operation)))],
            remembers: Remember::ModesAndFields,
            box_place: BoxPlace::ByPicks,
            preview: PreviewKind::InputsOnly,
            layout: BoxLayout::default(),
        };
        let mut spec = spec;
        match sort {
            LineSort::Engrave => spec.modes.push(BETWEEN.spec()?),
            LineSort::VCarve => {}
        }
        let bar = OpBar::put_on(&mut spec, &diameter, words.job)?;
        Rates::from(OpRates::ENGRAVER).put_on(&mut spec, &curves)?;
        crate::op_heights::put_on(&mut spec, &curves, heights_of(sort))?;
        lay_in_sections(&mut spec);
        let section = section.clone();
        Ok(EngraveTool { sort, spec, bench: bench.clone(), curves, depth, diameter, step, add, change, section, bar })
    }

    /// THE REQUEST THE TOOL HOLDS NOW, by the one making of the request of a tool of the section ([`section_draft`]).
    fn drafted_request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let ops = Ops { add: &self.add, change: &self.change };
        let chosen = BETWEEN.chosen(state).into_iter().chain(crate::op_heights::chosen(state));
        let ask = DraftAsk {
            spec: &self.spec,
            bench: &self.bench,
            slot: &self.curves,
            also: self.bar.picks(state),
            ops,
            choices: self.bar.asked(state).chain(chosen).collect(),
            switches: Vec::new(),
        };
        section_draft(state, read, ask)
    }

    /// THE ENGRAVING THE TOOL HOLDS NOW, read off the section: what the preview draws. `Ok(None)` while the request
    /// waits for a pick; the refusal of a request that names no engraving.
    fn drafted(&self, state: &ToolState, read: &ToolRead<'_>) -> Result<Option<Drafted<OperationAsked>>, Refusal> {
        operation_drafted(self.drafted_request(state, read), read, &self.section, self.sort.operation())
    }
}

impl Tool for EngraveTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// What was selected before the command is taken at once: the curves, texts and regions of a sketch of it.
    fn start(&self, start: &ToolStart, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        Ok(crate::op_heights::afresh(
            OpBar::afresh(usual::start_from_selection(&self.spec, start)),
            heights_of(self.sort),
        ))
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
        self.bar.listed(self.preview(state, read), state, read, &self.section)
    }

    /// The engraving held, made as one request on the section; nothing while its path is refused ([`checked`]).
    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        checked(self.drafted(state, read), read.facts, || self.drafted_request(state, read))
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
        let section = self.section.held_in(read.doc)?;
        let op = record_of::<OperationId>(item)
            .and_then(|named| section.operation(named.id))
            .ok_or_else(|| target.gone())?;
        let Some(record) = self.sort.record_of(&op.kind) else { return Err(target.gone()) };
        let mut state = usual::reopen_state(&self.spec, read.settings);
        state.editing = Editing::AddOn(item);
        state.slots.insert(self.curves.clone(), SlotFill::of(picks_of(&self.section, &record.curves)));
        let tool = section.tool(op.tool).ok_or_else(|| target.gone())?;
        state.fields.insert(self.diameter.clone(), kept(tool.diameter().mm));
        state.fields.insert(self.step.clone(), kept(record.step_down.mm));
        if record.heights.bottom.from == HeightFrom::Chain {
            state.fields.insert(self.depth.clone(), kept(-record.heights.bottom.offset.mm));
        }
        let state = crate::op_heights::reopened(Rates::from(record.rates).reopened(state), &op.kind);
        let state = match self.sort {
            LineSort::Engrave => BETWEEN.put(state, record.between),
            LineSort::VCarve => state,
        };
        Ok(self.bar.reopened(state, op, &self.section))
    }

    fn hooks(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for EngraveTool {
    /// A click on nothing is refused in words, the tool staying in hand.
    fn missed(&self, _state: &ToolState) -> Option<Refusal> {
        Some(crate::taken::curves_missed())
    }
}

/// A length the contract types: 0.3 mm, a depth and a step an engraving and a V-carving take.
const TYPICAL: f64 = 0.3;

/// Where the contract clicks the line of the sketch on the top of the block on its setup.
pub(crate) const SKETCH_LINE: qymcad_math::Point3 =
    qymcad_math::Point3 { x: 15.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height };
/// Where the contract clicks the long side of the stroke of the sketch on the top of the block on its setup.
const SKETCH_STROKE: qymcad_math::Point3 = qymcad_math::Point3 { x: 15.0, y: 3.0, z: qymcad_tool::kit::BLOCK.height };

/// Where the contract clicks the top of the block away from its sketch: on its left, as the box of the tool lies over
/// the block on the right of the pick.
const BESIDE_THE_SKETCH: qymcad_math::Point3 =
    qymcad_math::Point3 { x: 3.0, y: 12.0, z: qymcad_tool::kit::BLOCK.height };

/// The fixtures of the contract of a sort: with its sketch selected, drawn alone, and where its curve is clicked.
struct Fixtures {
    selected: &'static str,
    drawn: &'static str,
    pick: qymcad_math::Point3,
}

impl EngraveTool {}

impl crate::command::Offered for EngraveTool {
    /// The command that takes the tool: on the bar of the Machining.
    ///
    /// # Errors
    ///
    /// A code of the command is no code.
    fn command(&self) -> Result<CommandRow, KitFault> {
        let words = words_of(self.sort);
        bar_row(&self.spec, &BarCommand { head: words.head, hint: words.hint, group: CamGroup::Mill }).map(on_a_sketch)
    }

    /// THE CONTRACT of the tool: on the block with a sketch on its top, on its setup, its sketch selected in the CAD,
    /// the tool takes its curves at once and makes its operation of them - an engraving along a line, a V-carving of a
    /// stroke - one record more in the section, no side file more, one step named for it; with nothing selected, a
    /// click on the curve makes it as well; a click on nothing is a miss; every field typed makes it as well.
    ///
    /// # Errors
    ///
    /// The code of the fixture is no code.
    fn contract(&self) -> Result<ToolContract, KitFault> {
        let made = Outcome::Section(SectionOutcome { code: crate::CODE.to_owned(), sides: 1, records: 3 });
        let fixtures = match self.sort {
            LineSort::Engrave => {
                Fixtures { selected: "line-selected-on-setup", drawn: "lined-block-on-setup", pick: SKETCH_LINE }
            }
            LineSort::VCarve => {
                Fixtures { selected: "stroke-selected-on-setup", drawn: "stroked-block-on-setup", pick: SKETCH_STROKE }
            }
        };
        Ok(ToolContract {
            tool: self.spec.id.clone(),
            taken: TakenBy::Command,
            fixture: qymcad_tool::kit::fixture(fixtures.selected)?,
            fixtures: vec![FixtureCase {
                fixture: qymcad_tool::kit::fixture(fixtures.drawn)?,
                picks: vec![Aim::Edge(fixtures.pick)],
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
                .map(|spec| {
                    // a V-bit stays one whose flanks reach the depth typed
                    let length = if spec.key == self.diameter { self.sort.fresh_tool().diameter().mm } else { TYPICAL };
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
                    fixture: Some(fixtures.drawn),
                    first: Aim::Edge(fixtures.pick),
                    touched: Aim::Face(BESIDE_THE_SKETCH),
                },
            )?,
            reopened: Vec::new(),
            words: Vec::new(),
            modes: match self.sort {
                LineSort::Engrave => [
                    OpBar::cases(&made, CutterUse::Engrave)?,
                    BETWEEN.cases(&made)?,
                    crate::op_heights::cases(heights_of(self.sort), &made)?,
                ]
                .concat(),
                LineSort::VCarve => OpBar::cases(&made, CutterUse::Flank)?,
            },
            switches: Vec::new(),
            result: made.clone(),
            node: None,
            undo: Some(builtin(CamStep::Add(self.sort.operation()).name())),
            undo_steps: 1,
            kernel_refusal: None,
            upstream: None,
            dependency: None,
            contexts: vec![ContextCase { context: ContextKind::RootPart, outcome: ModeOutcome::Builds(made.clone()) }],
            curves: curve_cases(self.sort.operation(), &made),
            budget: CONTRACT_BUDGET,
            skips: Vec::new(),
        })
    }
}
