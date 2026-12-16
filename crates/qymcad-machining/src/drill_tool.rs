//! The tool "Drill holes": the holes of a copy of a part drilled by one drill, in one cycle chosen on the bar, by the
//! shortest way between them. A hole is picked by its wall or by the circle of its rim; what was selected before the
//! command is taken at once, and with nothing selected the tool waits for a click on a hole. "Same diameter" on the
//! bar takes every hole of the copy of the diameter of the one picked. The drill's diameter, the peck and the pause
//! stand in the box at the holes; the cycle is chosen on the bar. The path is drawn before Enter as the path is
//! computed ([`crate::path_view`]); a path refused is said and Enter makes nothing. The one job owned here: the tool,
//! its spec and its command; what it makes is a request on the Machining's section, read by [`crate::drills`].

use qymcad_cam::{DrillCycleKind, DrillRates, OperationId, OperationKind};
use qymcad_doc::{ElementOf, ItemRef, Refusal, TopoKind, ValueInput};
use qymcad_math::Length;
use qymcad_notice::Notice;
use qymcad_phrase::{Key, key};
use qymcad_pick::{PickScope, WantKind, Wants};
use qymcad_raster::OverlayList;
use qymcad_select::{Picked, SubRef};
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxLayout, BoxPlace, ChoiceKey, CommandRow, Condition, ContextCase, ContextKind,
    Derived, Draft, Editing, Ends, FieldAnchor, FieldCase, FieldDefault, FieldEntry, FieldKey, FieldOrigin, FieldSet,
    FieldSpec, FieldValue, Flow, Follow, FrameHooks, HitAnswer, IconId, Made, ModeCase, ModeChoice, ModeGroup, ModeIs,
    ModeKey, ModeOutcome, Naming, Need, OpCode, Outcome, Pick, PressAnswer, PressKey, PressSpec, PreviewKind, Product,
    ProductKind, ProductSet, RefusalKind, Remember, ReopenTarget, Reopens, Reset, SectionOutcome, Shown, SlotFill,
    SlotKey, SlotSpec, SlotValue, TakenBy, Takes, TakesBefore, Tool, ToolContract, ToolRead, ToolSpec, ToolStart,
    ToolState, WorkbenchId, WrongAim, usual,
};
use qymcad_value::Quantity;

use crate::chain::{ChainRead, SectionHeld};
use crate::command::{BarCommand, CamGroup, CommandHead, bar_row};
use crate::cuts::OperationAsked;
use crate::drills::{CYCLE, CycleChoice, DRILL_DIAMETER, DWELL, HOLES, PECK, same_diameter};
use crate::kept::OwnSection;
use crate::kit::KitAt;
use crate::laid::copy_item;
use crate::named::{OperationSort, RowSort, kind_of, record_of};
use crate::op_bar::OpBar;
use crate::op_layout::lay_in_sections;
use crate::op_rates::Rates;
use crate::path_view::path_in_world;
use crate::section::CamStep;
use crate::tool_parts::{
    CONTRACT_BUDGET, DraftAsk, Drafted, MOST_LENGTH, Ops, bounded_spec, checked, operation_drafted, section_draft,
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
    cycle: ModeKey,
    same: PressKey,
    add: OpCode,
    change: OpCode,
    section: OwnSection,
    bar: OpBar,
}

impl DrillTool {
    /// The preview of the tool in hand, before the choices of its tool are put on it ([`Tool::derive`]).
    fn preview(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let drafted = match self.drafted(state, read) {
            Ok(Some(drafted)) => drafted,
            Ok(None) => return Derived::default(),
            Err(refusal) => return Derived { says: vec![Notice::of(&refusal)], ..Derived::default() },
        };
        let Drafted { asked, held } = drafted;
        let op = asked.operation();
        let mut derived = self.bar.shown_in(state, &held, KitAt::of_read(read, &self.section, op.setup));
        if let OperationKind::Drill(record) = &op.kind
            && let Some(hole) = record.holes.holes.first()
        {
            // the drill the diameter of the holes, the peck a diameter of the drill as the reading takes it
            derived.defaults = vec![
                FieldSet { field: self.diameter.clone(), input: ValueInput::Literal(hole.diameter.mm) },
                FieldSet { field: self.peck.clone(), input: ValueInput::Literal(op.tool.diameter().mm) },
                FieldSet { field: self.dwell.clone(), input: ValueInput::Literal(crate::drills::FRESH_DWELL) },
            ];
        }
        derived.defaults.extend(Rates::from(&op.kind).offered());
        derived.says.extend(asked.rates_said);
        match path_in_world(&op, &held) {
            Ok(lines) => derived.inputs = lines.into_iter().fold(OverlayList::default(), OverlayList::with),
            Err(refusal) => derived.says.push(Notice::of(&refusal)),
        }
        derived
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
        let cycle = ModeKey::new(CYCLE)?;
        let same = PressKey::new(SAME)?;
        let add = OpCode::new(CamStep::Add(OperationSort::Drill).code())?;
        let change = OpCode::new(CamStep::Change(OperationSort::Drill).code())?;
        let picked = Condition::Filled(holes.clone());
        let chosen = |choice: CycleChoice| -> Result<Condition, KitFault> {
            Ok(Condition::Mode(ModeIs { group: cycle.clone(), choice: ChoiceKey::new(choice.code())? }))
        };
        let pecks = Condition::Any(vec![chosen(CycleChoice::Peck)?, chosen(CycleChoice::ChipBreak)?]);
        let field = |key: &FieldKey, caption, value, shown| FieldSpec {
            key: key.clone(),
            caption: builtin(caption),
            value: FieldValue::Own(value),
            default: FieldDefault::Derived,
            anchor: FieldAnchor::InBox,
            naming: Naming::Plain,
            shown,
        };
        let spec = ToolSpec {
            id: qymcad_tool::kit::tool_id(bench, TOOL)?,
            head: HEAD.tool_head()?,
            flow: Flow::Command,
            modes: vec![cycle_group(&cycle)?],
            switches: Vec::new(),
            presses: vec![PressSpec {
                key: same.clone(),
                word: builtin(key!("cam-drill-same-diameter")),
                face: qymcad_tool::PressFace::Words,
                shown: Shown::When(picked.clone()),
                hint: Some(builtin(key!("cam-drill-same-diameter-hint"))),
            }],
            slots: vec![holes_slot(&holes)],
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
                    Shown::When(Condition::All(vec![picked, chosen(CycleChoice::Dwell)?])),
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
        let mut spec = spec;
        let bar = OpBar::put_on(&mut spec, &diameter, qymcad_toolpath::CutterUse::Hole)?;
        Rates::from(DrillRates::DEFAULT).put_on(&mut spec, &holes)?;
        lay_in_sections(&mut spec);
        let section = section.clone();
        Ok(DrillTool {
            spec,
            bench: bench.clone(),
            holes,
            diameter,
            peck,
            dwell,
            cycle,
            same,
            add,
            change,
            section,
            bar,
        })
    }

    /// The command that takes the tool: on the bar of the Machining.
    ///
    /// # Errors
    ///
    /// A code of the command is no code.
    pub(crate) fn command(&self) -> Result<CommandRow, KitFault> {
        bar_row(&self.spec, &BarCommand { head: HEAD, hint: key!("cam-drill-hint"), group: CamGroup::Holes })
    }

    /// THE REQUEST THE TOOL HOLDS NOW, by the one making of the request of a tool of the section
    /// ([`section_draft`]): what Enter asks, and what the preview reads the operation from.
    fn drafted_request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let ops = Ops { add: &self.add, change: &self.change };
        let choices = state.chosen(&self.cycle).into_iter().chain(self.bar.asked(state)).collect();
        let switches = Vec::new();
        section_draft(
            state,
            read,
            DraftAsk { spec: &self.spec, bench: &self.bench, slot: &self.holes, ops, choices, switches },
        )
    }

    /// THE DRILLING THE TOOL HOLDS NOW, read off the section: what the preview draws. `Ok(None)` while the request
    /// waits for a pick; the refusal of a request that names no drilling.
    fn drafted(&self, state: &ToolState, read: &ToolRead<'_>) -> Result<Option<Drafted<OperationAsked>>, Refusal> {
        operation_drafted(self.drafted_request(state, read), read, &self.section, OperationSort::Drill)
    }
}

/// The group of the cycle on the bar: by the depth of the holes first.
fn cycle_group(cycle: &ModeKey) -> Result<ModeGroup, KitFault> {
    let word = |choice: CycleChoice| -> Key {
        match choice {
            CycleChoice::ByDepth => key!("cam-drill-cycle-by-depth"),
            CycleChoice::Drill => key!("cam-drill-cycle-drill"),
            CycleChoice::Dwell => key!("cam-drill-cycle-dwell"),
            CycleChoice::Peck => key!("cam-drill-cycle-peck"),
            CycleChoice::ChipBreak => key!("cam-drill-cycle-chip-break"),
        }
    };
    let choices = CycleChoice::ALL
        .into_iter()
        .map(|choice| {
            Ok(ModeChoice { key: ChoiceKey::new(choice.code())?, word: builtin(word(choice)), icon: None, hint: None })
        })
        .collect::<Result<Vec<ModeChoice>, KitFault>>()?;
    let default = ChoiceKey::new(CycleChoice::ByDepth.code())?;
    Ok(ModeGroup {
        caption: Some(builtin(key!("cam-drill-cycle"))),
        ..ModeGroup::plain(cycle.clone(), choices, default)
    })
}

/// The slot of the holes: the wall of a hole of a copy or a circle of its rim; what was selected before the command is
/// taken at once.
fn holes_slot(holes: &SlotKey) -> SlotSpec {
    SlotSpec {
        key: holes.clone(),
        ask: builtin(key!("cam-drill-ask")),
        readout: builtin(key!("opt-selected-n")),
        wants: Wants { kinds: vec![WantKind::Face, WantKind::Edge, WantKind::Laid], scope: PickScope::AnyVisible },
        rows: Vec::new(),
        takes: Takes::Many { max: None },
        need: Need::Required,
        before: TakesBefore::FromSelection,
        reset: Reset::Offered,
        shown: Shown::Always,
        picks: Shown::Always,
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

    /// The operation held, made as one request on the section; nothing while its path is refused ([`checked`]).
    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        checked(self.drafted(state, read), || self.drafted_request(state, read))
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    /// The drilling made, the tool is put down: one drilling of these holes is what was asked.
    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    /// REOPENED ON A DRILLING, its row of the plan double-clicked: the walls of its holes in the slot, its drill, peck
    /// and pause in their fields, its cycle chosen; Enter changes it as one step.
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let ReopenTarget::AddOn(item) = *target else { return Err(target.gone()) };
        let section = self.section.held_in(read.doc)?;
        let op = record_of::<OperationId>(item)
            .and_then(|named| section.operation(named.id))
            .ok_or_else(|| target.gone())?;
        let OperationKind::Drill(record) = &op.kind else { return Err(target.gone()) };
        let mut state = usual::reopen_state(&self.spec, read.settings);
        state.editing = Editing::AddOn(item);
        let copy = copy_item(&self.section, record.holes.part);
        let walls = record.holes.holes.iter().flat_map(|hole| hole.faces.iter()).map(|face| {
            let sub = SubRef::on(ElementOf::Laid(copy), TopoKind::Face, *face);
            SlotValue::Item(Picked { item: ItemRef::Laid(copy), sub: Some(sub) })
        });
        state.slots.insert(self.holes.clone(), SlotFill::of(walls.collect()));
        let kept = |number: f64| FieldEntry::of_input(&ValueInput::Literal(number), FieldOrigin::Reopened);
        let tool = section.tool(op.tool).ok_or_else(|| target.gone())?;
        state.fields.insert(self.diameter.clone(), kept(tool.diameter().mm));
        match record.cycle {
            DrillCycleKind::Drill => {}
            DrillCycleKind::Dwell { seconds } => {
                state.fields.insert(self.dwell.clone(), kept(seconds));
            }
            DrillCycleKind::Peck { step } | DrillCycleKind::ChipBreak { step } => {
                state.fields.insert(self.peck.clone(), kept(step.mm));
            }
        }
        state.modes.insert(
            self.cycle.clone(),
            ChoiceKey::new(CycleChoice::of(record.cycle).code()).map_err(|_| target.gone())?,
        );
        Ok(self.bar.reopened(Rates::from(record.rates).reopened(state), op))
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

/// Where the contract clicks the hole of the block on its setup: the circle of its rim on the top, on its side
/// nearest the front, 20 across about (20, 15).
pub(crate) const HOLE_RIM: qymcad_math::Point3 =
    qymcad_math::Point3 { x: 20.0, y: 5.0, z: qymcad_tool::kit::BLOCK.height };

impl DrillTool {
    /// THE CONTRACT of the tool: on the block drilled through on its setup, a click on the rim of its hole makes a
    /// drilling of it - one record more in the section, no side file more, one step named "Add drilling"; a click on
    /// nothing is a miss; every field typed and every cycle chosen makes it as well.
    ///
    /// # Errors
    ///
    /// The code of the fixture, a field or a choice is no code.
    pub(crate) fn contract(&self) -> Result<ToolContract, KitFault> {
        let made = Outcome::Section(SectionOutcome { code: crate::CODE.to_owned(), sides: 1, records: 3 });
        let typical = |key: &FieldKey| {
            if *key == self.peck {
                TYPICAL_PECK.mm
            } else if *key == self.dwell {
                TYPICAL_DWELL
            } else {
                Rates::from(DrillRates::DEFAULT).typical(key).unwrap_or(TYPICAL_DIAMETER.mm)
            }
        };
        Ok(ToolContract {
            tool: self.spec.id.clone(),
            taken: TakenBy::Command,
            fixture: qymcad_tool::kit::fixture("hole-block-on-setup")?,
            fixtures: Vec::new(),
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
            modes: CycleChoice::ALL
                .into_iter()
                .map(|choice| {
                    let chosen = ModeIs { group: self.cycle.clone(), choice: ChoiceKey::new(choice.code())? };
                    Ok(ModeCase { mode: chosen, outcome: ModeOutcome::Builds(made.clone()) })
                })
                .collect::<Result<Vec<ModeCase>, KitFault>>()?,
            switches: Vec::new(),
            result: made.clone(),
            node: None,
            undo: Some(builtin(CamStep::Add(OperationSort::Drill).name())),
            undo_steps: 1,
            kernel_refusal: None,
            upstream: None,
            dependency: None,
            contexts: vec![ContextCase { context: ContextKind::RootPart, outcome: ModeOutcome::Builds(made) }],
            curves: Vec::new(),
            budget: CONTRACT_BUDGET,
            skips: Vec::new(),
        })
    }
}
