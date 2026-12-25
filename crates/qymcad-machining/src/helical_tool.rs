//! The tools "Bore" and "Mill a thread": round holes of a copy of a part, or circles of a sketch on it, gone round on a
//! helix - bored with an end mill from the top of the material down to the floor, or threaded with a thread mill from
//! the mouth down, in a hole or outside on a rod - by the shortest way between them. A hole is picked by its wall, by
//! the circle of its rim or by a circle of a sketch; what was selected before the command is taken at once, and with
//! nothing selected the tool waits for a click on a hole. The cutter's diameter, the pitch, the size of a thread and
//! its passes stand in the box at the holes; what a boring takes out and the hand of a thread are chosen on the bar,
//! conventional milling and the finishing pass of a boring switched. The path is drawn before Enter as the path is
//! computed ([`crate::path_view`]); a path refused is said and Enter makes nothing. The one job owned here: the two
//! tools, their specs and commands; what they make is a request on the Machining's section, read by
//! [`crate::helicals`].

use qymcad_cam::{OpRates, OperationId, OperationKind};
use qymcad_doc::{Refusal, ValueInput};
use qymcad_math::Length;
use qymcad_phrase::{Key, key};
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxLayout, BoxPlace, CommandRow, Condition, ContextCase, ContextKind, Derived, Draft,
    Editing, Ends, FieldAnchor, FieldCase, FieldDefault, FieldKey, FieldSet, FieldSpec, FieldValue, Flow, Follow,
    FrameHooks, HitAnswer, IconId, Lit, Made, ModeCase, ModeOutcome, Naming, OpCode, Outcome, Pick, PressAnswer,
    PressKey, PreviewKind, ProductKind, ProductSet, RefusalKind, Remember, ReopenTarget, Reopens, SectionOutcome,
    Shown, SlotFill, SlotKey, SwitchCase, SwitchIs, SwitchKey, TakenBy, Tool, ToolContract, ToolRead, ToolSpec,
    ToolStart, ToolState, WorkbenchId, WrongAim, usual,
};
use qymcad_toolpath::CutterUse;
use qymcad_value::Quantity;

use crate::cam_step::CamStep;
use crate::command::{BarCommand, CamGroup, CommandHead, bar_row};
use crate::cuts::{DIAMETER, OperationAsked};
use crate::drills::{HOLES, holes_slot, walls_of};
use crate::helicals::{CLEAR, HAND, HelicalSort, PASSES, PITCH, THREAD_SIDE, THREAD_SIZE};
use crate::kept::OwnSection;
use crate::named::{RowSort, kind_of, record_of};
use crate::op_bar::{OpBar, TwoClicks};
use crate::op_layout::lay_in_sections;
use crate::op_rates::Rates;
use crate::same_diameter::{Pressed, SameDiameter};
use crate::tool_parts::{
    CONTRACT_BUDGET, DraftAsk, Drafted, MOST_LENGTH, Opened, Ops, PreviewOf, Rest, bounded_spec, checked_each,
    count_spec, kept, opened, operations_drafted, section_draft, with_rest,
};

/// The head of the command of a boring.
pub(crate) const BORE_HEAD: CommandHead =
    CommandHead { code: "bore", word: key!("cam-bore"), icon: IconId::MachiningBore, article: "machining/17-bore" };
/// The head of the command of a thread milling.
pub(crate) const THREAD_HEAD: CommandHead = CommandHead {
    code: "thread-mill",
    word: key!("cam-thread-mill"),
    icon: IconId::MachiningThread,
    article: "machining/17-bore",
};

/// What a tool of a sort is called and asks of its cutter.
struct HelicalWords {
    head: CommandHead,
    hint: Key,
    ask: Key,
    job: CutterUse,
}

/// The words of the tool of `sort` and the job it asks of its cutter: the wall of an end mill, a thread mill.
fn words_of(sort: HelicalSort) -> HelicalWords {
    match sort {
        HelicalSort::Bore => HelicalWords {
            head: BORE_HEAD,
            hint: key!("cam-bore-hint"),
            ask: key!("cam-bore-ask"),
            job: CutterUse::Wall,
        },
        HelicalSort::Thread => HelicalWords {
            head: THREAD_HEAD,
            hint: key!("cam-thread-mill-hint"),
            ask: key!("cam-thread-mill-ask"),
            job: CutterUse::Thread,
        },
    }
}

/// The tool.
pub(crate) struct HelicalTool {
    sort: HelicalSort,
    spec: ToolSpec,
    bench: WorkbenchId,
    holes: SlotKey,
    diameter: FieldKey,
    pitch: FieldKey,
    size: FieldKey,
    passes: FieldKey,
    conventional: SwitchKey,
    /// Of a boring alone.
    finishing: Option<SwitchKey>,
    same: SameDiameter,
    add: OpCode,
    change: OpCode,
    section: OwnSection,
    bar: OpBar,
}

impl HelicalTool {
    /// The preview of the tool in hand, before the choices of its tool are put on it ([`Tool::derive`]).
    fn preview(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let of = PreviewOf { bar: &self.bar, section: &self.section, state, read };
        let mut every = self.every_drafted(state, read).into_iter();
        let mut seen = match opened(of, every.next().unwrap_or(Ok(None))) {
            Opened::Drafted(seen) => seen,
            Opened::Shown(derived) => return *derived,
        };
        let set = |field: &FieldKey, value: f64| FieldSet { field: field.clone(), input: ValueInput::Literal(value) };
        let diameter = set(&self.diameter, seen.op.tool.diameter().mm);
        seen.derived.defaults = match &seen.op.kind {
            OperationKind::Bore(record) => vec![diameter, set(&self.pitch, record.pitch.mm)],
            OperationKind::Thread(record) => vec![
                diameter,
                set(&self.pitch, record.thread.pitch.mm),
                set(&self.size, record.thread.nominal.mm),
                set(&self.passes, f64::from(record.passes)),
            ],
            OperationKind::Surface(_)
            | OperationKind::Contour(_)
            | OperationKind::Pocket(_)
            | OperationKind::Flats(_)
            | OperationKind::Face(_)
            | OperationKind::Slot(_)
            | OperationKind::Drill(_)
            | OperationKind::Engrave(_)
            | OperationKind::VCarve(_)
            | OperationKind::Chamfer(_) => Vec::new(),
        };
        let path = seen.path(read.facts);
        // holes picked on several copies: an operation to each, the path of every one drawn
        with_rest(seen.finished(&path), Rest { drafted: every.collect(), facts: read.facts })
    }

    /// The tool of `sort` of the workbench `bench`.
    ///
    /// # Errors
    ///
    /// A code of the tool, its slot, fields, groups or operation is no code: a fault of this crate's own data.
    pub(crate) fn new(bench: &WorkbenchId, section: &OwnSection, sort: HelicalSort) -> Result<HelicalTool, KitFault> {
        let words = words_of(sort);
        let operation = sort.operation();
        let holes = SlotKey::new(HOLES)?;
        let diameter = FieldKey::new(DIAMETER)?;
        let pitch = FieldKey::new(PITCH)?;
        let size = FieldKey::new(THREAD_SIZE)?;
        let passes = FieldKey::new(PASSES)?;
        let add = OpCode::new(CamStep::Add(operation).code())?;
        let change = OpCode::new(CamStep::Change(operation).code())?;
        let picked = Shown::When(Condition::Filled(holes.clone()));
        let field = |key: &FieldKey, caption, value| FieldSpec {
            key: key.clone(),
            caption: builtin(caption),
            value: FieldValue::Own(value),
            default: FieldDefault::Offered,
            anchor: FieldAnchor::InBox,
            naming: Naming::Plain,
            shown: picked.clone(),
        };
        let length = || bounded_spec(Quantity::Length, MOST_LENGTH);
        let mut fields = vec![field(&diameter, key!("cam-cutter-diameter"), length())];
        let modes = match sort {
            HelicalSort::Bore => {
                fields.push(field(&pitch, key!("cam-bore-pitch"), length()));
                vec![CLEAR.spec()?]
            }
            HelicalSort::Thread => {
                fields.push(field(&size, key!("cam-thread-size"), length()));
                fields.push(field(&pitch, key!("cam-lib-field-pitch"), length()));
                fields.push(field(
                    &passes,
                    key!("cam-thread-passes"),
                    count_spec(qymcad_toolpath::ThreadMillJob::MOST_PASSES),
                ));
                vec![THREAD_SIDE.spec()?, HAND.spec()?]
            }
        };
        let mut spec = ToolSpec {
            id: qymcad_tool::kit::tool_id(bench, words.head.code)?,
            head: words.head.tool_head()?,
            flow: Flow::Command,
            modes,
            switches: Vec::new(),
            presses: Vec::new(),
            slots: vec![holes_slot(&holes, words.ask)],
            fields,
            handles: Vec::new(),
            ends: Ends::ApplyCancel,
            after_apply: AfterApply::Fresh,
            product: ProductKind::Several(ProductSet::of(vec![
                ProductKind::Section(add.clone()),
                ProductKind::Section(change.clone()),
            ])?),
            // an operation reopened by a double click on its row of the plan
            reopens: vec![Reopens::AddOn(kind_of::<OperationId>(RowSort::Operation(operation)))],
            remembers: Remember::ModesAndFields,
            box_place: BoxPlace::ByPicks,
            preview: PreviewKind::InputsOnly,
            layout: BoxLayout::default(),
        };
        let conventional = crate::wall_fields::put_direction(&mut spec)?;
        let finishing = match sort {
            HelicalSort::Bore => Some(crate::wall_fields::put_finishing(&mut spec, &holes)?),
            HelicalSort::Thread => None,
        };
        let bar = OpBar::put_on(&mut spec, &diameter, words.job)?;
        Rates::from(OpRates::DEFAULT).put_on(&mut spec, &holes)?;
        crate::op_heights::put_on(&mut spec, &holes, crate::op_heights::HeightsOf::Helix)?;
        let same = SameDiameter::put_on(&mut spec, &holes)?;
        lay_in_sections(&mut spec);
        let section = section.clone();
        Ok(HelicalTool {
            sort,
            spec,
            bench: bench.clone(),
            holes,
            diameter,
            pitch,
            size,
            passes,
            conventional,
            finishing,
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
        let mode = match self.sort {
            HelicalSort::Bore => vec![CLEAR.chosen(state)],
            HelicalSort::Thread => vec![THREAD_SIDE.chosen(state), HAND.chosen(state)],
        };
        let choices = mode.into_iter().flatten().chain(self.bar.asked(state)).collect();
        let switches = std::iter::once(&self.conventional).chain(&self.finishing);
        let switches = switches.map(|key| SwitchIs { key: key.clone(), is: state.lit(key) }).collect();
        section_draft(
            state,
            read,
            DraftAsk {
                spec: &self.spec,
                bench: &self.bench,
                slot: &self.holes,
                also: self.bar.picks(state),
                ops,
                choices,
                switches,
            },
        )
    }

    /// THE OPERATIONS THE TOOL HOLDS NOW: one to each copy its holes lie on ([`operations_drafted`]).
    fn every_drafted(
        &self,
        state: &ToolState,
        read: &ToolRead<'_>,
    ) -> Vec<Result<Option<Drafted<OperationAsked>>, Refusal>> {
        operations_drafted(self.drafted_request(state, read), read, &self.section, self.sort.operation())
    }
}

impl Tool for HelicalTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// What was selected before the command is taken at once: the holes of it.
    fn start(&self, start: &ToolStart, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        Ok(OpBar::afresh(usual::start_from_selection(&self.spec, start)))
    }

    fn hit(&self, state: &ToolState, pick: &Pick, _read: &ToolRead<'_>) -> HitAnswer {
        usual::fill_by_wants(&self.spec, state, pick)
    }

    /// "Same diameter" ([`SameDiameter`]).
    fn pressed(&self, state: &ToolState, press: &PressKey, read: &ToolRead<'_>) -> PressAnswer {
        self.same.answer(Pressed { press, state, own: &self.section }, read, || self.drafted_request(state, read))
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    /// The live preview: the path computed as the view at rest computes it; the cutter, the pitch, the size of a
    /// thread and its passes as the operation takes them while untyped. An operation or a path refused is said.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        self.bar.listed(self.preview(state, read), state, read, &self.section)
    }

    /// The operation held, made as one request on the section; nothing while the path of any operation it makes is
    /// refused ([`checked_each`]).
    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        checked_each(Rest { drafted: self.every_drafted(state, read), facts: read.facts }, || {
            self.drafted_request(state, read)
        })
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    /// The operation made, the tool is put down: one of these holes is what was asked.
    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    /// REOPENED ON A BORING OR A THREAD MILLING, its row of the plan double-clicked: the walls of its holes in the
    /// slot, its cutter, pitch, size and passes in their fields, what it takes out or its hand chosen, the way round
    /// and the finishing pass switched; Enter changes it as one step.
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let ReopenTarget::AddOn(item) = *target else { return Err(target.gone()) };
        let section = self.section.held_in(read.doc)?;
        let op = record_of::<OperationId>(item)
            .and_then(|named| section.operation(named.id))
            .ok_or_else(|| target.gone())?;
        let mut state = usual::reopen_state(&self.spec, read.settings);
        state.editing = Editing::AddOn(item);
        let tool = section.tool(op.tool).ok_or_else(|| target.gone())?;
        state.fields.insert(self.diameter.clone(), kept(tool.diameter().mm));
        let lit = crate::wall_fields::direction_lit;
        let state = match &op.kind {
            OperationKind::Bore(record) if self.sort == HelicalSort::Bore => {
                state.slots.insert(self.holes.clone(), SlotFill::of(walls_of(&self.section, &record.holes)));
                state.fields.insert(self.pitch.clone(), kept(record.pitch.mm));
                state.switches.insert(self.conventional.clone(), lit(record.direction));
                let state = crate::wall_fields::with_finish(state, record.finish);
                Rates::from(record.rates).reopened(CLEAR.put(state, record.clear))
            }
            OperationKind::Thread(record) if self.sort == HelicalSort::Thread => {
                state.slots.insert(self.holes.clone(), SlotFill::of(walls_of(&self.section, &record.holes)));
                state.fields.insert(self.pitch.clone(), kept(record.thread.pitch.mm));
                state.fields.insert(self.size.clone(), kept(record.thread.nominal.mm));
                state.fields.insert(self.passes.clone(), kept(f64::from(record.passes)));
                state.switches.insert(self.conventional.clone(), lit(record.direction));
                let state = THREAD_SIDE.put(state, record.thread.side);
                Rates::from(record.rates).reopened(HAND.put(state, record.thread.hand))
            }
            OperationKind::Bore(_)
            | OperationKind::Thread(_)
            | OperationKind::Surface(_)
            | OperationKind::Contour(_)
            | OperationKind::Pocket(_)
            | OperationKind::Flats(_)
            | OperationKind::Face(_)
            | OperationKind::Slot(_)
            | OperationKind::Drill(_)
            | OperationKind::Engrave(_)
            | OperationKind::VCarve(_)
            | OperationKind::Chamfer(_) => return Err(target.gone()),
        };
        Ok(self.bar.reopened(crate::op_heights::reopened(state, &op.kind), op, &self.section))
    }

    fn hooks(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for HelicalTool {
    /// A click on nothing is refused in words, the tool staying in hand.
    fn missed(&self, _state: &ToolState) -> Option<Refusal> {
        Some(Refusal::said(qymcad_phrase::Phrase::new(key!("cam-drill-missed")), qymcad_doc::RefusalPlace::Whole))
    }
}

/// What the contract types into the fields: a cutter of 10 mm in the hole of 20 of the block, a pitch of 1.5 mm, a
/// thread of 22, two passes.
const TYPICAL_DIAMETER: Length = Length::mm(10.0);
/// See [`TYPICAL_DIAMETER`].
const TYPICAL_PITCH: f64 = 1.5;
/// See [`TYPICAL_DIAMETER`].
const TYPICAL_SIZE: f64 = 22.0;
/// See [`TYPICAL_DIAMETER`].
const TYPICAL_PASSES: f64 = 2.0;

impl crate::command::Offered for HelicalTool {
    /// The command that takes the tool: on the bar of the Machining, among the holes.
    ///
    /// # Errors
    ///
    /// A code of the command is no code.
    fn command(&self) -> Result<CommandRow, KitFault> {
        let words = words_of(self.sort);
        bar_row(&self.spec, &BarCommand { head: words.head, hint: words.hint, group: CamGroup::Holes })
    }

    /// THE CONTRACT of the tool: on the block drilled through on its setup, a click on the rim of its hole makes a
    /// boring or a thread milling of it - one record more in the section, no side file more, one step named for it; a
    /// click on nothing is a miss; every field typed and every choice made makes it as well.
    ///
    /// # Errors
    ///
    /// The code of the fixture, a field or a choice is no code.
    fn contract(&self) -> Result<ToolContract, KitFault> {
        let made = Outcome::Section(SectionOutcome { code: crate::CODE.to_owned(), sides: 1, records: 3 });
        let typical = |key: &FieldKey| {
            if *key == self.pitch {
                TYPICAL_PITCH
            } else if *key == self.size {
                TYPICAL_SIZE
            } else if *key == self.passes {
                TYPICAL_PASSES
            } else {
                Rates::from(OpRates::DEFAULT)
                    .typical(key)
                    .or_else(|| crate::op_heights::typical(key))
                    .or_else(|| crate::wall_fields::finish_typical(key))
                    .unwrap_or(TYPICAL_DIAMETER.mm)
            }
        };
        let modes = match self.sort {
            HelicalSort::Bore => CLEAR.cases(&made)?,
            HelicalSort::Thread => {
                let mut cases = HAND.cases(&made)?;
                // the hole of the fixture is no rod
                let on_rod = THREAD_SIDE.key_of(qymcad_curve2::thread::ThreadSide::External)?;
                cases.extend(THREAD_SIDE.cases(&made)?.into_iter().map(|case| {
                    let no_rod = RefusalKind::Said(builtin(key!("cam-thread-not-a-rod")));
                    let refused = case.mode.choice == on_rod;
                    let outcome = if refused { ModeOutcome::Refuses(no_rod) } else { case.outcome };
                    ModeCase { outcome, ..case }
                }));
                cases
            }
        };
        Ok(ToolContract {
            tool: self.spec.id.clone(),
            taken: TakenBy::Command,
            fixture: qymcad_tool::kit::fixture("hole-block-on-setup")?,
            fixtures: Vec::new(),
            picks: vec![Aim::Edge(crate::drill_tool::HOLE_RIM)],
            wrong: vec![WrongAim { aim: Aim::Space(crate::setup_tool::ABOVE_THE_TABLE), refused: RefusalKind::Missed }],
            typical: self
                .spec
                .fields
                .iter()
                .map(|spec| FieldCase { field: spec.key.clone(), typical: typical(&spec.key), outcome: made.clone() })
                .collect(),
            items: Vec::new(),
            sequences: OpBar::sequences(
                &made,
                TwoClicks {
                    fixture: None,
                    first: Aim::Edge(crate::drill_tool::HOLE_RIM),
                    touched: Aim::Face(crate::drill_tool::BESIDE_THE_HOLE),
                },
            )?,
            reopened: Vec::new(),
            words: Vec::new(),
            modes: modes.into_iter().chain(OpBar::cases(&made, words_of(self.sort).job)?).collect(),
            switches: self
                .spec
                .switches
                .iter()
                .map(|spec| SwitchCase {
                    switch: SwitchIs { key: spec.key.clone(), is: Lit::On },
                    mode: None,
                    outcome: ModeOutcome::Builds(made.clone()),
                })
                .collect(),
            result: made.clone(),
            node: None,
            undo: Some(builtin(CamStep::Add(self.sort.operation()).name())),
            undo_steps: 1,
            kernel_refusal: None,
            upstream: None,
            dependency: None,
            contexts: vec![ContextCase { context: ContextKind::RootPart, outcome: ModeOutcome::Builds(made.clone()) }],
            curves: crate::sketch_holes::spot_cases(&made),
            budget: CONTRACT_BUDGET,
            skips: Vec::new(),
        })
    }
}
