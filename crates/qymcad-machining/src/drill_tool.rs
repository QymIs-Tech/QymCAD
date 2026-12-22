//! The tool "Drill holes": the holes of a copy of a part drilled by one cutter fed down them - a drill, a spot drill,
//! a countersink, a tap, a reamer, a counterbore - in one cycle chosen on the bar, by the shortest way between them. A
//! hole is picked by its wall or by the circle of its rim; what was selected before the command is taken at once, and
//! with nothing selected the tool waits for a click on a hole. "Same diameter" on the bar takes every hole of the copy
//! of the diameter of the one picked. The drill's diameter, the peck, the pause and the width at the top stand in the
//! box at the holes; the cycle and the bottom are chosen on the bar. The path is drawn before Enter as the path is
//! computed ([`crate::path_view`]); a path refused is said and Enter makes nothing. The one job owned here: the tool,
//! its spec and its command; what it makes is a request on the Machining's section, read by [`crate::drills`].

use qymcad_cam::{DrillBottom, DrillCycleKind, DrillRates, OperationId, OperationKind};
use qymcad_doc::{Refusal, ValueInput};
use qymcad_math::Length;
use qymcad_phrase::key;
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxLayout, BoxPlace, CommandRow, Condition, ContextCase, ContextKind, Derived, Draft,
    Editing, Ends, FieldAnchor, FieldCase, FieldDefault, FieldKey, FieldSet, FieldSpec, FieldValue, FixtureCase, Flow,
    Follow, FrameHooks, HitAnswer, IconId, Made, ModeOutcome, Naming, OpCode, Outcome, Pick, PressAnswer, PressKey,
    PressSpec, PreviewKind, Product, ProductKind, ProductSet, RefusalKind, Remember, ReopenTarget, Reopens,
    SectionOutcome, Shown, SlotFill, SlotKey, TakenBy, Tool, ToolContract, ToolRead, ToolSpec, ToolStart, ToolState,
    WorkbenchId, WrongAim, usual,
};
use qymcad_value::Quantity;

use crate::chain::{ChainRead, SectionHeld};
use crate::command::{BarCommand, CamGroup, CommandHead, bar_row};
use crate::cuts::OperationAsked;
use crate::drills::{
    ACROSS, BOTTOM, BottomChoice, CYCLE, CycleChoice, DEPTH, DRILL_DIAMETER, DWELL, HOLES, PECK, fresh_across,
    holes_slot, same_diameter, walls_of,
};
use crate::kept::OwnSection;
use crate::named::{OperationSort, RowSort, kind_of, record_of};
use crate::op_bar::OpBar;
use crate::op_layout::lay_in_sections;
use crate::op_rates::Rates;
use crate::section::CamStep;
use crate::tool_parts::{
    CONTRACT_BUDGET, DraftAsk, Drafted, MOST_LENGTH, Opened, Ops, PreviewOf, Rest, bounded_spec, checked_each, kept,
    opened, operations_drafted, section_draft, with_rest,
};

/// The code of the tool and of its command.
pub(crate) const TOOL: &str = "drill";
/// The head of its command.
pub(crate) const HEAD: CommandHead =
    CommandHead { code: TOOL, word: key!("cam-drill"), icon: IconId::MachiningDrill, article: "machining/06-drill" };
/// The button of the bar that takes every hole of the diameter picked.
const SAME: &str = "same-diameter";
/// The longest pause typed, seconds: a minute, past any pause at the bottom of a hole.
const MOST_DWELL: f64 = 60.0;

/// The tool.
pub(crate) struct DrillTool {
    spec: ToolSpec,
    bench: WorkbenchId,
    holes: SlotKey,
    diameter: FieldKey,
    peck: FieldKey,
    dwell: FieldKey,
    across: FieldKey,
    depth: FieldKey,
    same: PressKey,
    add: OpCode,
    change: OpCode,
    section: OwnSection,
    bar: OpBar,
}

impl DrillTool {
    /// The preview of the tool in hand, before the choices of its tool are put on it ([`Tool::derive`]).
    fn preview(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let of = PreviewOf { bar: &self.bar, section: &self.section, state, read };
        let mut every = self.every_drafted(state, read).into_iter();
        let mut seen = match opened(of, every.next().unwrap_or(Ok(None))) {
            Opened::Drafted(seen) => seen,
            Opened::Shown(derived) => return *derived,
        };
        if let OperationKind::Drill(record) = &seen.op.kind
            && let Some(hole) = record.holes.holes.first()
        {
            // the drill the diameter of the holes, the peck a diameter of the drill as the reading takes it
            seen.derived.defaults = vec![
                FieldSet { field: self.diameter.clone(), input: ValueInput::Literal(hole.diameter.mm) },
                FieldSet { field: self.peck.clone(), input: ValueInput::Literal(seen.op.tool.diameter().mm) },
                FieldSet { field: self.dwell.clone(), input: ValueInput::Literal(crate::drills::FRESH_DWELL) },
                FieldSet { field: self.across.clone(), input: ValueInput::Literal(fresh_across(hole).mm) },
            ];
        }
        let path = seen.path(read.facts);
        // holes picked on several copies: a drilling to each, the path of every one drawn
        with_rest(seen.finished(&path), Rest { drafted: every.collect(), facts: read.facts })
    }

    /// The tool of the workbench `bench`.
    ///
    /// # Errors
    ///
    /// A code of the tool, its slot, fields, group, button or operation is no code: a fault of this crate's own data.
    pub(crate) fn new(bench: &WorkbenchId, section: &OwnSection) -> Result<DrillTool, KitFault> {
        let holes = SlotKey::new(HOLES)?;
        let diameter = FieldKey::new(DRILL_DIAMETER)?;
        let peck = FieldKey::new(PECK)?;
        let dwell = FieldKey::new(DWELL)?;
        let across = FieldKey::new(ACROSS)?;
        let depth = FieldKey::new(DEPTH)?;
        let same = PressKey::new(SAME)?;
        let add = OpCode::new(CamStep::Add(OperationSort::Drill).code())?;
        let change = OpCode::new(CamStep::Change(OperationSort::Drill).code())?;
        let picked = Condition::Filled(holes.clone());
        let pecks = Condition::Any(vec![CYCLE.is(CycleChoice::Peck)?, CYCLE.is(CycleChoice::ChipBreak)?]);
        let pauses = Condition::Any(vec![CYCLE.is(CycleChoice::Dwell)?, CYCLE.is(CycleChoice::ReamDwell)?]);
        let field = |key: &FieldKey, caption, value, shown| FieldSpec {
            key: key.clone(),
            caption: builtin(caption),
            value: FieldValue::Own(value),
            default: FieldDefault::Derived,
            anchor: FieldAnchor::InBox,
            naming: Naming::Plain,
            shown,
        };
        let mut spec = ToolSpec {
            id: qymcad_tool::kit::tool_id(bench, TOOL)?,
            head: HEAD.tool_head()?,
            flow: Flow::Command,
            modes: vec![CYCLE.spec()?, BOTTOM.spec()?],
            switches: Vec::new(),
            presses: vec![PressSpec {
                key: same.clone(),
                word: builtin(key!("cam-drill-same-diameter")),
                face: qymcad_tool::PressFace::Words,
                shown: Shown::When(picked.clone()),
                hint: Some(builtin(key!("cam-drill-same-diameter-hint"))),
            }],
            slots: vec![holes_slot(&holes, key!("cam-drill-ask"))],
            fields: vec![
                // the diameter of the holes picked, until the person types another drill
                field(
                    &diameter,
                    key!("cam-drill-diameter"),
                    bounded_spec(Quantity::Length, MOST_LENGTH),
                    Shown::When(picked.clone()),
                ),
                // a diameter, until the person types another peck
                field(
                    &peck,
                    key!("cam-drill-peck"),
                    bounded_spec(Quantity::Length, MOST_LENGTH),
                    Shown::When(Condition::All(vec![picked.clone(), pecks])),
                ),
                // half a second, until the person types another pause
                field(
                    &dwell,
                    key!("cam-drill-dwell"),
                    bounded_spec(Quantity::Plain, MOST_DWELL),
                    Shown::When(Condition::All(vec![picked.clone(), pauses])),
                ),
                // the top of the countersink, or the hole and a chamfer of 0.2 about it, until the person types another
                field(
                    &across,
                    key!("cam-drill-across"),
                    bounded_spec(Quantity::Length, MOST_LENGTH),
                    Shown::When(Condition::All(vec![picked.clone(), BOTTOM.is(BottomChoice::Across)?])),
                ),
                // the depth of the deepest hole, until the person types another
                field(
                    &depth,
                    key!("cam-drill-depth"),
                    bounded_spec(Quantity::Length, MOST_LENGTH),
                    Shown::When(Condition::All(vec![picked, BOTTOM.is(BottomChoice::Depth)?])),
                ),
            ],
            handles: Vec::new(),
            ends: Ends::ApplyCancel,
            after_apply: AfterApply::Fresh,
            product: ProductKind::Several(ProductSet::of(vec![
                ProductKind::Section(add.clone()),
                ProductKind::Section(change.clone()),
            ])?),
            // a drilling reopened by a double click on its row of the plan
            reopens: vec![Reopens::AddOn(kind_of::<OperationId>(RowSort::Operation(OperationSort::Drill)))],
            remembers: Remember::ModesAndFields,
            box_place: BoxPlace::ByPicks,
            preview: PreviewKind::InputsOnly,
            layout: BoxLayout::default(),
        };
        let bar = OpBar::put_on(&mut spec, &diameter, qymcad_toolpath::CutterUse::Hole)?;
        Rates::from(DrillRates::DEFAULT).put_on(&mut spec, &holes)?;
        crate::op_heights::put_on(&mut spec, &holes)?;
        lay_in_sections(&mut spec);
        let section = section.clone();
        Ok(DrillTool {
            spec,
            bench: bench.clone(),
            holes,
            diameter,
            peck,
            dwell,
            across,
            depth,
            same,
            add,
            change,
            section,
            bar,
        })
    }

    /// THE REQUEST THE TOOL HOLDS NOW, by the one making of the request of a tool of the section
    /// ([`section_draft`]): what Enter asks, and what the preview reads the operation from.
    fn drafted_request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let ops = Ops { add: &self.add, change: &self.change };
        let choices =
            CYCLE.chosen(state).into_iter().chain(BOTTOM.chosen(state)).chain(self.bar.asked(state)).collect();
        let switches = Vec::new();
        section_draft(
            state,
            read,
            DraftAsk {
                spec: &self.spec,
                bench: &self.bench,
                slot: &self.holes,
                also: Vec::new(),
                ops,
                choices,
                switches,
            },
        )
    }

    /// THE DRILLINGS THE TOOL HOLDS NOW: one to each copy its holes lie on ([`operations_drafted`]).
    fn every_drafted(
        &self,
        state: &ToolState,
        read: &ToolRead<'_>,
    ) -> Vec<Result<Option<Drafted<OperationAsked>>, Refusal>> {
        operations_drafted(self.drafted_request(state, read), read, &self.section, OperationSort::Drill)
    }
}

impl Tool for DrillTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// What was selected before the command is taken at once: the holes of it.
    fn start(&self, start: &ToolStart, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        Ok(usual::start_from_selection(&self.spec, start))
    }

    fn hit(&self, state: &ToolState, pick: &Pick, _read: &ToolRead<'_>) -> HitAnswer {
        usual::fill_by_wants(&self.spec, state, pick)
    }

    /// "Same diameter": every hole of the copy of the diameter of the holes picked put in the slot.
    fn pressed(&self, state: &ToolState, press: &PressKey, read: &ToolRead<'_>) -> PressAnswer {
        if *press != self.same {
            return PressAnswer::Pass;
        }
        let held = match self.section.held_in(read.doc) {
            Ok(held) => held,
            Err(refusal) => return PressAnswer::Refuse(refusal),
        };
        let chain_read = ChainRead::of_tool(read, SectionHeld { section: &held, own: &self.section });
        let request = match self.drafted_request(state, read) {
            Draft::Ready(Product::Section(request)) => request,
            Draft::Refused(refused) => return PressAnswer::Refuse(refused.refusal),
            Draft::Ready(_) | Draft::Waiting(_) | Draft::Settled(_) => return PressAnswer::Pass,
        };
        match same_diameter(&request, chain_read) {
            Ok(values) => {
                let mut next = state.clone();
                next.slots.insert(self.holes.clone(), SlotFill::of(values));
                PressAnswer::Replace(Box::new(next))
            }
            Err(refusal) => PressAnswer::Refuse(refusal),
        }
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    /// The live preview: the path computed as the view at rest computes it; the drill the diameter of the holes, the
    /// peck a diameter and the pause half a second while untyped. A drilling or a path refused is said in words.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        self.bar.listed(self.preview(state, read), state, read, &self.section)
    }

    /// The operation held, made as one request on the section; nothing while the path of any drilling it makes is
    /// refused ([`checked_each`]).
    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        checked_each(Rest { drafted: self.every_drafted(state, read), facts: read.facts }, || {
            self.drafted_request(state, read)
        })
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    /// The drilling made, the tool is put down: one drilling of these holes is what was asked.
    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    /// REOPENED ON A DRILLING, its row of the plan double-clicked: the walls of its holes in the slot, its drill, peck,
    /// pause and width at the top in their fields, its cycle and bottom chosen; Enter changes it as one step.
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let ReopenTarget::AddOn(item) = *target else { return Err(target.gone()) };
        let section = self.section.held_in(read.doc)?;
        let op = record_of::<OperationId>(item)
            .and_then(|named| section.operation(named.id))
            .ok_or_else(|| target.gone())?;
        let OperationKind::Drill(record) = &op.kind else { return Err(target.gone()) };
        let mut state = usual::reopen_state(&self.spec, read.settings);
        state.editing = Editing::AddOn(item);
        state.slots.insert(self.holes.clone(), SlotFill::of(walls_of(&self.section, &record.holes)));
        let tool = section.tool(op.tool).ok_or_else(|| target.gone())?;
        state.fields.insert(self.diameter.clone(), kept(tool.diameter().mm));
        match record.cycle {
            DrillCycleKind::Drill | DrillCycleKind::Tap | DrillCycleKind::Ream => {}
            DrillCycleKind::Dwell { seconds } | DrillCycleKind::ReamDwell { seconds } => {
                state.fields.insert(self.dwell.clone(), kept(seconds));
            }
            DrillCycleKind::Peck { step } | DrillCycleKind::ChipBreak { step } => {
                state.fields.insert(self.peck.clone(), kept(step.mm));
            }
        }
        let bottom = match record.heights.bottom {
            DrillBottom::AcrossMouth { across } => {
                state.fields.insert(self.across.clone(), kept(across.mm));
                BottomChoice::Across
            }
            DrillBottom::Depth { depth } => {
                state.fields.insert(self.depth.clone(), kept(depth.mm));
                BottomChoice::Depth
            }
            DrillBottom::HoleBottom | DrillBottom::TipThrough { .. } => BottomChoice::Hole,
        };
        let state = BOTTOM.put(CYCLE.put(state, CycleChoice::of(record.cycle)), bottom);
        let state = crate::op_heights::reopened(Rates::from(record.rates).reopened(state), &op.kind);
        Ok(self.bar.reopened(state, op))
    }

    fn hooks(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for DrillTool {
    /// A click on nothing is refused in words, the tool staying in hand.
    fn missed(&self, _state: &ToolState) -> Option<Refusal> {
        Some(Refusal::said(qymcad_phrase::Phrase::new(key!("cam-drill-missed")), qymcad_doc::RefusalPlace::Whole))
    }
}

/// A diameter the contract types: 10 mm, under the 20 mm of the hole of the block.
const TYPICAL_DIAMETER: Length = Length::mm(10.0);
/// A peck the contract types: 3 mm.
const TYPICAL_PECK: Length = Length::mm(3.0);
/// A pause the contract types: a second.
const TYPICAL_DWELL: f64 = 1.0;
/// A width at the top the contract types: 21 mm, a spot of 0.5 mm about the hole of 20.
const TYPICAL_ACROSS: f64 = 21.0;
/// A depth the contract types: 5 mm, short of the bottom of the block.
const TYPICAL_DEPTH: f64 = 5.0;

/// Where the contract clicks the hole of the block on its setup: the circle of its rim on the top, on its side
/// nearest the front, 20 across about (20, 15).
pub(crate) const HOLE_RIM: qymcad_math::Point3 =
    qymcad_math::Point3 { x: 20.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height };

/// Where the contract clicks the circle of the sketch on the top of the block: its rim farthest from the front, the
/// circle 6 across about (10, 10).
const SPOT_RIM: qymcad_math::Point3 = qymcad_math::Point3 { x: 10.0, y: 13.0, z: qymcad_tool::kit::BLOCK.height };
/// Where the contract clicks the lone point of the sketch on the top of the block.
const LONE_SPOT: qymcad_math::Point3 = qymcad_math::Point3 { x: 30.0, y: 20.0, z: qymcad_tool::kit::BLOCK.height };

impl DrillTool {
    /// The cases of the modes of the contract: every cycle and bottom chosen with the fresh drill - the cycles of a
    /// drill build, those of a tap and a reamer are refused it, and so is a bottom at a width at the top - and the
    /// choices of the bar.
    fn mode_cases(made: &Outcome) -> Result<Vec<qymcad_tool::ModeCase>, KitFault> {
        let refused = |key| ModeOutcome::Refuses(RefusalKind::Said(builtin(key)));
        let not_of_drill =
            [CYCLE.key_of(CycleChoice::Tap)?, CYCLE.key_of(CycleChoice::Ream)?, CYCLE.key_of(CycleChoice::ReamDwell)?];
        let across = BOTTOM.key_of(BottomChoice::Across)?;
        let cycles = CYCLE.cases(made)?.into_iter().map(|mut case| {
            if not_of_drill.contains(&case.mode.choice) {
                case.outcome = refused(key!("toolpath-cycle-not-of-cutter"));
            }
            case
        });
        let bottoms = BOTTOM.cases(made)?.into_iter().map(|mut case| {
            if case.mode.choice == across {
                case.outcome = refused(key!("toolpath-not-cone"));
            }
            case
        });
        Ok(cycles.chain(bottoms).chain(OpBar::cases(made, qymcad_toolpath::CutterUse::Hole)?).collect())
    }
}

impl crate::command::Offered for DrillTool {
    /// The command that takes the tool: on the bar of the Machining.
    ///
    /// # Errors
    ///
    /// A code of the command is no code.
    fn command(&self) -> Result<CommandRow, KitFault> {
        bar_row(&self.spec, &BarCommand { head: HEAD, hint: key!("cam-drill-hint"), group: CamGroup::Holes })
    }

    /// THE CONTRACT of the tool: on the block drilled through on its setup, a click on the rim of its hole makes a
    /// drilling of it - one record more in the section, no side file more, one step named "Add drilling"; a click on
    /// nothing is a miss; every field typed and every cycle of a drill chosen makes it as well, while the drill is
    /// refused the cycles of a tap and of a reamer and a bottom at a width at the top, which a cone stands at.
    ///
    /// # Errors
    ///
    /// The code of the fixture, a field or a choice is no code.
    fn contract(&self) -> Result<ToolContract, KitFault> {
        let made = Outcome::Section(SectionOutcome { code: crate::CODE.to_owned(), sides: 1, records: 3 });
        let typical = |key: &FieldKey| {
            if *key == self.peck {
                TYPICAL_PECK.mm
            } else if *key == self.dwell {
                TYPICAL_DWELL
            } else if *key == self.across {
                TYPICAL_ACROSS
            } else if *key == self.depth {
                TYPICAL_DEPTH
            } else {
                Rates::from(DrillRates::DEFAULT)
                    .typical(key)
                    .or_else(|| crate::op_heights::typical(key))
                    .unwrap_or(TYPICAL_DIAMETER.mm)
            }
        };
        Ok(ToolContract {
            tool: self.spec.id.clone(),
            taken: TakenBy::Command,
            fixture: qymcad_tool::kit::fixture("hole-block-on-setup")?,
            // a circle and a lone point of a sketch on the top of the block are places of holes alike
            fixtures: [Aim::Edge(SPOT_RIM), Aim::Vertex(LONE_SPOT)]
                .into_iter()
                .map(|aim| -> Result<FixtureCase, KitFault> {
                    Ok(FixtureCase {
                        fixture: qymcad_tool::kit::fixture("spotted-block-on-setup")?,
                        picks: vec![aim],
                        outcome: ModeOutcome::Builds(made.clone()),
                        mode: None,
                        setup: qymcad_tool::FixtureSetup::default(),
                    })
                })
                .collect::<Result<Vec<FixtureCase>, KitFault>>()?,
            picks: vec![Aim::Edge(HOLE_RIM)],
            wrong: vec![WrongAim { aim: Aim::Space(crate::setup_tool::ABOVE_THE_TABLE), refused: RefusalKind::Missed }],
            typical: self
                .spec
                .fields
                .iter()
                .map(|spec| FieldCase { field: spec.key.clone(), typical: typical(&spec.key), outcome: made.clone() })
                .collect(),
            items: Vec::new(),
            sequences: Vec::new(),
            reopened: Vec::new(),
            words: Vec::new(),
            modes: DrillTool::mode_cases(&made)?,
            switches: Vec::new(),
            result: made.clone(),
            node: None,
            undo: Some(builtin(CamStep::Add(OperationSort::Drill).name())),
            undo_steps: 1,
            kernel_refusal: None,
            upstream: None,
            dependency: None,
            contexts: vec![ContextCase { context: ContextKind::RootPart, outcome: ModeOutcome::Builds(made) }],
            curves: crate::sketch_holes::spot_cases(),
            budget: CONTRACT_BUDGET,
            skips: Vec::new(),
        })
    }
}
