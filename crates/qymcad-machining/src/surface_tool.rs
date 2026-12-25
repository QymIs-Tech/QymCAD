//! The tools of the cuts over a surface - "Rough 3D", "Waterline", "Parallel", "Project" and "Pencil" - one tool of
//! five sorts. A part selected before the command is taken whole at once, a face or an edge of it standing for it; a
//! drawing is taken by its curves. The values stand in the box, the path is drawn before Enter as it is computed off
//! the window's thread ([`crate::path_view`]); a path refused is said and Enter makes nothing. The one job owned here:
//! the tool of each sort, its spec, its command and its contract; what it makes is a request on the section, read by
//! [`crate::surfaces`].

use qymcad_cam::{GivenBy, HeightFrom, OpRates, OperationId, OperationKind, SurfaceRecord, SurfaceWay};
use qymcad_doc::{Refusal, ValueInput};
use qymcad_phrase::{Phrase, key};
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxLayout, BoxPlace, CommandRow, Condition, ContextCase, ContextKind, Derived, Draft,
    Editing, Ends, FieldAnchor, FieldCase, FieldDefault, FieldKey, FieldSet, FieldSpec, FieldValue, FixtureCase, Flow,
    Follow, FrameHooks, HitAnswer, Lit, Made, ModeOutcome, Naming, OpCode, Outcome, Pick, PressAnswer, PressKey,
    PreviewKind, ProductKind, ProductSet, RefusalKind, Remember, ReopenTarget, Reopens, SectionOutcome, Shown,
    SlotFill, SlotKey, SwitchIs, SwitchKey, TakenBy, Tool, ToolContract, ToolRead, ToolSpec, ToolStart, ToolState,
    WorkbenchId, WrongAim, usual,
};
use qymcad_value::Quantity;

use crate::cam_step::CamStep;
use crate::command::{BarCommand, CamGroup, bar_row};
use crate::cuts::{DEPTH, DIAMETER, OperationAsked};
use crate::kept::OwnSection;
use crate::laid::{CopiesRead, copy_hit, copy_whole, whole_copies};
use crate::named::{OperationSort, RowSort, kind_of, record_of};
use crate::op_bar::{OpBar, TwoClicks};
use crate::op_cuts::CUTS;
use crate::op_heights::HeightsOf;
use crate::op_layout::lay_in_sections;
use crate::op_rates::Rates;
use crate::surface_fields::{FLATS, LOW_BETWEEN, ORDER, ROWS, step_by, step_said};
use crate::surface_sorts::SurfaceSort;
use crate::taken::{CURVES, curve_cases, curves_slot, faces_slot, picks_of};
use crate::tool_parts::{
    CONTRACT_BUDGET, DraftAsk, Drafted, MOST_LENGTH, Opened, Ops, PreviewOf, bounded_spec, checked, kept, opened,
    operation_drafted, section_draft, with_number, with_switch,
};

/// The heights the tool of `sort` asks: its top that of the stock until chosen; none for passes laid on the surface
/// itself.
fn heights_of(sort: SurfaceSort) -> HeightsOf {
    match sort {
        SurfaceSort::Rough | SurfaceSort::Waterline | SurfaceSort::Pencil => {
            HeightsOf::Cut { top: HeightFrom::StockTop }
        }
        SurfaceSort::Parallel | SurfaceSort::Project => HeightsOf::NoTop,
    }
}

/// The tool.
pub(crate) struct SurfaceTool {
    sort: SurfaceSort,
    spec: ToolSpec,
    bench: WorkbenchId,
    picked: SlotKey,
    diameter: FieldKey,
    /// Of a sort whose teeth meet the material the one way or the other.
    conventional: Option<SwitchKey>,
    add: OpCode,
    change: OpCode,
    section: OwnSection,
    bar: OpBar,
}

/// The record of `kind`, when it is a cut over a surface of `sort`.
fn record_in(kind: &OperationKind, sort: SurfaceSort) -> Option<&SurfaceRecord> {
    let OperationKind::Surface(record) = kind else { return None };
    (SurfaceSort::of(&record.way) == sort).then_some(record)
}

/// The choices of `sort`, put on its spec; the key of the switch of conventional milling where it has one.
fn put_choices(spec: &mut ToolSpec, picked: &SlotKey, sort: SurfaceSort) -> Result<Option<SwitchKey>, KitFault> {
    if let Some(choice) = step_by(sort) {
        spec.modes.push(choice.spec()?);
    }
    match sort {
        SurfaceSort::Rough => {
            spec.modes.extend([CUTS.spec()?, crate::clear_fields::CLEARING.spec()?, FLATS.spec()?, ORDER.spec()?]);
            spec.modes.push(LOW_BETWEEN.spec()?);
            crate::entry_fields::put_down(spec, picked)?;
            crate::wall_fields::put_direction(spec).map(Some)
        }
        SurfaceSort::Waterline => {
            spec.modes.push(LOW_BETWEEN.spec()?);
            crate::wall_fields::put_direction(spec).map(Some)
        }
        SurfaceSort::Parallel => {
            spec.modes.push(ROWS.spec()?);
            Ok(None)
        }
        SurfaceSort::Project | SurfaceSort::Pencil => Ok(None),
    }
}

impl SurfaceTool {
    /// The tool of `sort` of the workbench `bench`.
    ///
    /// # Errors
    ///
    /// A code of the tool, its slot, fields or operation is no code: a fault of this crate's own data.
    pub(crate) fn new(bench: &WorkbenchId, section: &OwnSection, sort: SurfaceSort) -> Result<SurfaceTool, KitFault> {
        let words = sort.words();
        let picked = SlotKey::new(CURVES)?;
        let diameter = FieldKey::new(DIAMETER)?;
        let add = OpCode::new(words.add.code)?;
        let change = OpCode::new(words.change.code)?;
        let slot =
            if sort == SurfaceSort::Project { curves_slot(&picked, words.ask) } else { faces_slot(&picked, words.ask) };
        let mut spec = ToolSpec {
            id: qymcad_tool::kit::tool_id(bench, words.head.code)?,
            head: words.head.tool_head()?,
            flow: Flow::Command,
            modes: Vec::new(),
            switches: Vec::new(),
            presses: Vec::new(),
            slots: vec![slot],
            fields: vec![FieldSpec {
                key: diameter.clone(),
                caption: builtin(key!("cam-cutter-diameter")),
                value: FieldValue::Own(bounded_spec(Quantity::Length, MOST_LENGTH)),
                default: FieldDefault::Kept { first: sort.fresh_tool().diameter().mm },
                anchor: FieldAnchor::InBox,
                naming: Naming::Plain,
                shown: Shown::When(Condition::Filled(picked.clone())),
            }],
            handles: Vec::new(),
            ends: Ends::ApplyCancel,
            after_apply: AfterApply::Fresh,
            product: ProductKind::Several(ProductSet::of(vec![
                ProductKind::Section(add.clone()),
                ProductKind::Section(change.clone()),
            ])?),
            reopens: vec![Reopens::AddOn(kind_of::<OperationId>(RowSort::Operation(OperationSort::Surface(sort))))],
            remembers: Remember::ModesAndFields,
            box_place: BoxPlace::ByPicks,
            preview: PreviewKind::InputsOnly,
            layout: BoxLayout::default(),
        };
        crate::surface_fields::put_on(&mut spec, &picked, sort)?;
        let conventional = put_choices(&mut spec, &picked, sort)?;
        let bar = OpBar::put_on(&mut spec, &diameter, sort.job())?;
        Rates::from(OpRates::DEFAULT).put_on(&mut spec, &picked)?;
        crate::op_heights::put_on(&mut spec, &picked, heights_of(sort))?;
        lay_in_sections(&mut spec);
        let (bench, section) = (bench.clone(), section.clone());
        Ok(SurfaceTool { sort, spec, bench, picked, diameter, conventional, add, change, section, bar })
    }

    /// The preview of the tool in hand, before the choices of its tool are put on it ([`Tool::derive`]).
    fn preview(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let of = PreviewOf { bar: &self.bar, section: &self.section, state, read };
        let mut seen = match opened(of, self.drafted(state, read)) {
            Opened::Drafted(seen) => seen,
            Opened::Shown(derived) => return *derived,
        };
        if let Some(record) = record_in(&seen.op.kind, self.sort) {
            let depth = crate::surfaces::depth_of(record, seen.op.setup, &seen.held);
            let depth = depth.and_then(|depth| {
                Some(FieldSet { field: FieldKey::new(DEPTH).ok()?, input: ValueInput::Literal(depth.mm) })
            });
            let entry = match &record.way {
                SurfaceWay::Rough(_) => crate::entry_fields::down_offered(&seen.op.tool),
                SurfaceWay::Waterline(_) | SurfaceWay::Parallel(_) | SurfaceWay::Project(_) | SurfaceWay::Pencil(_) => {
                    None
                }
            };
            seen.derived.defaults = crate::surface_fields::offered(record).chain(depth).chain(entry).collect();
        }
        let path = seen.path(read.facts);
        seen.finished(&path)
    }

    /// The copies as a tool that takes them reads them.
    fn copies<'r>(&'r self, read: &ToolRead<'r>) -> CopiesRead<'r> {
        CopiesRead { doc: read.doc, own: &self.section }
    }

    /// THE REQUEST THE TOOL HOLDS NOW, by the one making of the request of a tool of the section ([`section_draft`]).
    fn drafted_request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let chosen = crate::op_heights::chosen(state)
            .chain(crate::entry_fields::chosen(state))
            .chain(crate::clear_fields::chosen(state))
            .chain([ROWS.chosen(state), FLATS.chosen(state), ORDER.chosen(state)].into_iter().flatten())
            .chain(step_by(self.sort).and_then(|choice| choice.chosen(state)));
        let switches = self.conventional.iter().map(|key| SwitchIs { key: key.clone(), is: state.lit(key) });
        let ask = DraftAsk {
            spec: &self.spec,
            bench: &self.bench,
            slot: &self.picked,
            also: self.bar.picks(state),
            ops: Ops { add: &self.add, change: &self.change },
            choices: self.bar.asked(state).chain(chosen).collect(),
            switches: switches.collect(),
        };
        section_draft(state, read, ask)
    }

    /// The operation the tool holds now, read off the section; `Ok(None)` while the request waits for a pick.
    fn drafted(&self, state: &ToolState, read: &ToolRead<'_>) -> Result<Option<Drafted<OperationAsked>>, Refusal> {
        let sort = OperationSort::Surface(self.sort);
        operation_drafted(self.drafted_request(state, read), read, &self.section, sort)
    }
}

impl Tool for SurfaceTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// What was selected before the command is taken at once: a part whole by any place of it, the curves of a drawing.
    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let mut state = usual::start_from_selection(&self.spec, start);
        if self.sort != SurfaceSort::Project {
            whole_copies(&mut state, &self.picked, self.copies(read));
        }
        Ok(crate::op_heights::afresh(OpBar::afresh(state), heights_of(self.sort)))
    }

    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        if self.sort == SurfaceSort::Project {
            return usual::fill_by_wants(&self.spec, state, pick);
        }
        copy_hit(&self.spec, state, pick, self.copies(read))
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    /// The live preview: the path as the view at rest computes it, nothing while a job computes it.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        self.bar.listed(self.preview(state, read), state, read, &self.section)
    }

    /// The operation held, made as one request; nothing while its path is computed or refused ([`checked`]).
    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        checked(self.drafted(state, read), read.facts, || self.drafted_request(state, read))
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    /// The operation made, the tool is put down.
    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    /// REOPENED ON ITS OPERATION, the row of the plan double-clicked: its parts or its curves in the slot, its values
    /// in their fields, its choices as they stood.
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let ReopenTarget::AddOn(item) = *target else { return Err(target.gone()) };
        let section = self.section.held_in(read.doc)?;
        let named = record_of::<OperationId>(item);
        let op = named.and_then(|named| section.operation(named.id)).ok_or_else(|| target.gone())?;
        let record = record_in(&op.kind, self.sort).ok_or_else(|| target.gone())?;
        let picks = match record.way.curves() {
            Some(curves) => picks_of(&self.section, curves),
            None => record.parts.iter().map(|part| copy_whole(&self.section, *part)).collect(),
        };
        let mut state = usual::reopen_state(&self.spec, read.settings);
        state.editing = Editing::AddOn(item);
        state.slots.insert(self.picked.clone(), SlotFill::of(picks));
        let tool = section.tool(op.tool).ok_or_else(|| target.gone())?;
        state.fields.insert(self.diameter.clone(), kept(tool.diameter().mm));
        let mut state = crate::surface_fields::reopened(state, record);
        if let Some((choice, step)) = step_by(self.sort).zip(record.way.step()) {
            state = choice.put(state, step_said(step));
        }
        // the foot of the parts offered stays offered: the field shows it, and new parts move it
        if record.heights.bottom_by == GivenBy::Typed
            && let Some(depth) = crate::surfaces::depth_of(record, op.setup, &section)
        {
            state = with_number(state, DEPTH, depth.mm);
        }
        let turned = |state, direction| {
            with_switch(state, crate::wall_fields::CONVENTIONAL, crate::wall_fields::direction_lit(direction))
        };
        let state = match &record.way {
            SurfaceWay::Rough(way) => {
                let state = crate::clear_fields::CLEARING.put(turned(state, way.direction), way.clearing);
                let state = LOW_BETWEEN.put(ORDER.put(FLATS.put(state, way.flats), way.order), way.between);
                let state = CUTS.put(state, way.cuts);
                crate::entry_fields::entry_again(state, way.entry)
            }
            SurfaceWay::Waterline(way) => LOW_BETWEEN.put(turned(state, way.direction), way.between),
            SurfaceWay::Parallel(way) => ROWS.put(state, way.rows),
            SurfaceWay::Project(_) | SurfaceWay::Pencil(_) => state,
        };
        let state = crate::op_heights::reopened(Rates::from(record.rates).reopened(state), &op.kind);
        Ok(self.bar.reopened(state, op, &self.section))
    }

    fn hooks(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for SurfaceTool {
    /// A click on nothing is refused in words, the tool staying in hand.
    fn missed(&self, _state: &ToolState) -> Option<Refusal> {
        if self.sort == SurfaceSort::Project {
            return Some(crate::taken::curves_missed());
        }
        Some(Refusal::said(Phrase::new(key!("cam-surface-missed")), qymcad_doc::RefusalPlace::Whole))
    }
}

/// Where the contract clicks the top of the block on its setup, away from the box of the tool.
const TOP: qymcad_math::Point3 = qymcad_math::Point3 { x: 3.0, y: 12.0, z: qymcad_tool::kit::BLOCK.height };

impl crate::command::Offered for SurfaceTool {
    fn command(&self) -> Result<CommandRow, KitFault> {
        let words = self.sort.words();
        bar_row(&self.spec, &BarCommand { head: words.head, hint: words.hint, group: CamGroup::Mill })
    }

    /// THE CONTRACT of the tool: on the block on its setup with nothing selected a click on the part takes it whole and
    /// makes the operation, one record more, one step named for it; a drawing with its sketch selected is taken at
    /// once. Every choice and every field typed makes it as well; a click on nothing is a miss.
    fn contract(&self) -> Result<ToolContract, KitFault> {
        let made = Outcome::Section(SectionOutcome { code: crate::CODE.to_owned(), sides: 1, records: 3 });
        let builds = || ModeOutcome::Builds(made.clone());
        let project = self.sort == SurfaceSort::Project;
        let drawn = match self.sort {
            SurfaceSort::Project => "lined-block-on-setup",
            // a pencil needs an inner corner: the rim of the foot of a hole 5 deep
            SurfaceSort::Pencil => "holes-block-on-setup",
            SurfaceSort::Rough | SurfaceSort::Waterline | SurfaceSort::Parallel => "block-on-setup",
        };
        let pick = if project { Aim::Edge(crate::engrave_tool::SKETCH_LINE) } else { Aim::Face(TOP) };
        let choices = match self.sort {
            SurfaceSort::Rough => {
                let own =
                    [CUTS.cases(&made)?, FLATS.cases(&made)?, ORDER.cases(&made)?, LOW_BETWEEN.cases(&made)?].concat();
                [crate::clear_fields::CLEARING.cases(&made)?, own, crate::entry_fields::down_cases(&made)?].concat()
            }
            SurfaceSort::Waterline => LOW_BETWEEN.cases(&made)?,
            SurfaceSort::Parallel => ROWS.cases(&made)?,
            SurfaceSort::Project | SurfaceSort::Pencil => Vec::new(),
        };
        let stepped = step_by(self.sort).map(|choice| choice.cases(&made)).transpose()?.unwrap_or_default();
        let typed = |spec: &FieldSpec| {
            let typical = crate::surface_fields::typical(self.sort, &spec.key)
                .or_else(|| Rates::from(OpRates::DEFAULT).typical(&spec.key))
                .or_else(|| crate::op_heights::typical(&spec.key))
                .or_else(|| crate::entry_fields::typical(&spec.key))
                .unwrap_or_else(|| self.sort.fresh_tool().diameter().mm);
            FieldCase { field: spec.key.clone(), typical, outcome: made.clone() }
        };
        let selected = if project { "line-selected-on-setup" } else { drawn };
        Ok(ToolContract {
            tool: self.spec.id.clone(),
            taken: TakenBy::Command,
            fixture: qymcad_tool::kit::fixture(selected)?,
            fixtures: vec![FixtureCase {
                fixture: qymcad_tool::kit::fixture(drawn)?,
                picks: vec![pick.clone()],
                outcome: builds(),
                mode: None,
                setup: qymcad_tool::FixtureSetup::default(),
            }],
            picks: if project { Vec::new() } else { vec![pick.clone()] },
            wrong: vec![WrongAim { aim: Aim::Space(crate::setup_tool::ABOVE_THE_TABLE), refused: RefusalKind::Missed }],
            typical: self.spec.fields.iter().map(typed).collect(),
            items: Vec::new(),
            sequences: OpBar::sequences(
                &made,
                TwoClicks { fixture: Some(drawn), first: pick, touched: Aim::Face(TOP) },
            )?,
            reopened: Vec::new(),
            words: Vec::new(),
            modes: [
                OpBar::cases(&made, self.sort.job())?,
                choices,
                stepped,
                crate::op_heights::cases(heights_of(self.sort), &made)?,
            ]
            .concat(),
            switches: self
                .conventional
                .iter()
                .map(|key| qymcad_tool::SwitchCase {
                    switch: SwitchIs { key: key.clone(), is: Lit::On },
                    mode: None,
                    outcome: builds(),
                })
                .collect(),
            result: made.clone(),
            node: None,
            undo: Some(builtin(CamStep::Add(OperationSort::Surface(self.sort)).name())),
            undo_steps: 1,
            kernel_refusal: None,
            upstream: None,
            dependency: None,
            contexts: vec![ContextCase { context: ContextKind::RootPart, outcome: builds() }],
            curves: if project { curve_cases(OperationSort::Surface(self.sort), &made) } else { Vec::new() },
            budget: CONTRACT_BUDGET,
            skips: Vec::new(),
        })
    }
}
