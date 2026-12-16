//! The tools of the 2D cuts: "Cut contour" - the cutter run outside or inside a closed chain on a copy of a part - and
//! "Clear pocket" - the material inside the chain cleared round its islands - level by level, down from the top of the
//! stock of the part's setup. The chain is a flat face of the copy (its outer loop, the islands of a pocket what stands
//! up inside it) or edges that close into one loop, round the loops of its islands for a pocket. What was selected
//! before the command is taken at once; with nothing selected the tool waits for a click on a face or an edge of a
//! copy. The depth stands at an arrow down at the chain, the cutter's diameter, the step down and the stepover of a
//! pocket in the box beside it, the side of a contour on the bar. The path is drawn before Enter as the path is
//! computed ([`crate::path_view`]); a path refused is said in words and Enter makes nothing. The one job owned here:
//! the tool of each sort, its spec and its command; what it makes is a request on the Machining's section, read by
//! [`crate::cuts`].

use qymcad_cam::{
    CamOperation, CamRefusal, ChainTaken, ContourSide, HeightAt, HeightFrom, OpRates, OperationId, OperationKind,
    PartEntry,
};
use qymcad_doc::{ElementOf, ItemRef, Refusal, TopoKind, ValueInput};
use qymcad_math::{Length, Point3, Unit3, tol};
use qymcad_notice::Notice;
use qymcad_phrase::{Arg, Key, Phrase, Tone, key};
use qymcad_pick::{PickScope, WantKind, Wants};
use qymcad_raster::OverlayList;
use qymcad_select::{Picked, SubRef};
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxLayout, BoxPlace, CommandRow, Condition, ContextCase, ContextKind, Derived, Draft,
    Drives, Editing, Ends, FieldAnchor, FieldCase, FieldDefault, FieldEntry, FieldKey, FieldOrigin, FieldSet,
    FieldSpec, FieldValue, Flow, Follow, FrameHooks, HandleItem, HandleKey, HandleKind, HandlePlace, HandleRate,
    HandleSpec, HitAnswer, IconId, Lit, Made, ModeOutcome, Naming, Need, OpCode, Outcome, Pick, PressAnswer, PressKey,
    PreviewKind, ProductKind, ProductSet, RefusalKind, Remember, ReopenTarget, Reopens, Reset, SectionOutcome, Shown,
    SlotFill, SlotKey, SlotSpec, SlotValue, SwitchCase, SwitchIs, SwitchKey, SwitchLook, SwitchSpec, TakenBy, Takes,
    TakesBefore, Tool, ToolContract, ToolRead, ToolSpec, ToolStart, ToolState, WorkbenchId, WrongAim, usual,
};
use qymcad_value::Quantity;

use crate::chain::{ChainRead, ChainSaid, SectionHeld, copy_drawn};
use crate::command::{BarCommand, CamGroup, CommandHead, bar_row};
use crate::cuts::{CHAIN, CutSort, DEPTH, DIAMETER, INSIDE, OperationAsked, STEP, STEPOVER, operation_asked};
use crate::kept::OwnSection;
use crate::laid::copy_item;
use crate::named::{RowSort, kind_of, record_of};
use crate::op_bar::OpBar;
use crate::op_layout::lay_in_sections;
use crate::op_rates::Rates;
use crate::path_view::path_in_world;
use crate::section::{CamStep, told};
use crate::tool_parts::{
    CONTRACT_BUDGET, DraftAsk, Drafted, MOST_LENGTH, Ops, bounded_spec, checked, drafted, section_draft,
};

/// The code of the tool of a contour and of its command.
pub(crate) const CONTOUR: &str = "contour";
/// The head of the command of a contour.
pub(crate) const CONTOUR_HEAD: CommandHead = CommandHead {
    code: CONTOUR,
    word: key!("cam-contour"),
    icon: IconId::MachiningContour,
    article: "machining/03-contour",
};
/// The code of the tool of a pocket and of its command.
pub(crate) const POCKET: &str = "pocket";
/// The head of the command of a pocket.
pub(crate) const POCKET_HEAD: CommandHead = CommandHead {
    code: POCKET,
    word: key!("cam-pocket"),
    icon: IconId::MachiningPocket,
    article: "machining/05-pocket",
};

/// The head and the words of the tool of a sort.
struct CutWords {
    /// The head of the tool and of its command.
    head: CommandHead,
    /// The hint of its command.
    hint: Key,
    /// What its slot asks for.
    ask: Key,
    /// What a click on nothing says.
    missed: Key,
}

/// The words of the tool of `sort`.
fn words_of(sort: CutSort) -> CutWords {
    match sort {
        CutSort::Contour => CutWords {
            head: CONTOUR_HEAD,
            hint: key!("cam-contour-hint"),
            ask: key!("cam-contour-ask"),
            missed: key!("cam-contour-missed"),
        },
        CutSort::Pocket => CutWords {
            head: POCKET_HEAD,
            hint: key!("cam-pocket-hint"),
            ask: key!("cam-pocket-ask"),
            missed: key!("cam-pocket-missed"),
        },
    }
}
/// The arrow down at the chain that drives the depth.
const DEPTH_ARROW: &str = "depth-arrow";

/// The tool of one sort of cut.
pub(crate) struct CutTool {
    sort: CutSort,
    spec: ToolSpec,
    bench: WorkbenchId,
    chain: SlotKey,
    depth: FieldKey,
    diameter: FieldKey,
    step: FieldKey,
    stepover: FieldKey,
    inside: SwitchKey,
    depth_arrow: HandleKey,
    add: OpCode,
    change: OpCode,
    section: OwnSection,
    bar: OpBar,
}

/// The bottom at the chain itself: the depth a cut is offered.
const AT_CHAIN: HeightAt = HeightAt { from: HeightFrom::Chain, offset: Length::mm(0.0) };

/// A cut that goes into the part.
struct PastPart {
    /// How far it goes into it.
    into: Length,
    /// The depth that stops at the part under the cutter.
    to_face: Length,
}

impl PastPart {
    /// WHAT IS SAID OF IT: how far it goes into the part and the depth that stops at it; where the part stands at the
    /// top of the stock, with nothing over it to take away, what to cut instead. Reported behaviour: a pocket on the
    /// whole top face of a part was cut far below it, the part went away layer by layer, and the first word of it came
    /// from the simulation, the part not seen there.
    fn notice(&self) -> Notice {
        let phrase = if self.to_face.mm > tol::WELD.mm {
            Phrase::new(key!("cam-cut-into-part")).with("depth", Arg::length(self.to_face.mm))
        } else {
            Phrase::new(key!("cam-cut-into-bare-part"))
        };
        Notice { tone: Tone::Warning, phrase: phrase.with("into", Arg::length(self.into.mm)) }
    }
}

impl CutTool {
    /// THE DEPTH OF THE CUT `op` REOPENED in `state`, from the top of the stock as it stands now down to its bottom. The
    /// chain its bottom is kept against is the one it keeps; of a part brought in again since, the one its picks make
    /// on the copy held now, and where they make none, the one it kept. `None` for a bottom at the chain, which follows
    /// the chain as a fresh one does, and in a setup that does not measure.
    ///
    /// # Errors
    ///
    /// The part was brought in again and its copy is still being drawn: the depth is not known yet, and one taken
    /// short of it would move the bottom of the cut.
    fn depth_again(
        &self,
        op: &CamOperation,
        state: &ToolState,
        read: &ToolRead<'_>,
    ) -> Result<Option<Length>, Refusal> {
        let Some(cut) = op.kind.cut().filter(|cut| cut.heights.bottom != AT_CHAIN) else { return Ok(None) };
        let section = self.section.held_in(read.doc)?;
        let refs = match (section.height_refs(op.setup, cut.chain), section.part(cut.chain.part)) {
            (Err(CamRefusal::ChainNotOfCopy), Some(part)) => {
                let held = SectionHeld { section: &section, own: &self.section };
                let entry = PartEntry { id: cut.chain.part, part };
                if matches!(copy_drawn(entry, ChainRead::of_tool(read, held)), Err(ChainSaid::CopyDrawing)) {
                    return Err(told(&ChainSaid::CopyDrawing));
                }
                if let Ok(Some(Drafted { asked, held })) = self.drafted(state, read) {
                    asked.kind.cut().and_then(|again| held.height_refs(asked.setup, again.chain).ok())
                } else {
                    let kept = ChainTaken { imports: part.imports, ..cut.chain.clone() };
                    section.height_refs(op.setup, &kept).ok()
                }
            }
            (refs, _) => refs.ok(),
        };
        Ok(refs.map(|refs| refs.depth(cut.heights.bottom)))
    }

    /// The preview of the tool in hand, before the choices of its tool are put on it ([`Tool::derive`]).
    fn preview(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let drafted = match self.drafted(state, read) {
            Ok(Some(drafted)) => drafted,
            Ok(None) => return Derived::default(),
            Err(refusal) => return Derived { says: vec![Notice::of(&refusal)], ..Derived::default() },
        };
        let Drafted { asked, held } = drafted;
        let op = asked.operation();
        let mut derived = Derived::default();
        derived.says.extend(self.bar.elsewhere(state, &held, op.setup));
        let laid = held.setup(asked.setup).and_then(|setup| held.measured(setup).ok());
        let cut = op.kind.cut();
        let placed = cut.and_then(|cut| held.part(cut.chain.part)).map(|part| part.placed);
        if let Some(laid) = laid
            && let Some(placed) = placed
            && let Some(cut) = cut
            && let Ok(refs) = held.height_refs(asked.setup, cut.chain)
        {
            let chain = cut.chain;
            let plane = chain.plane.moved(placed);
            let middle = chain.contour().ok().and_then(|contour| contour.centroid());
            let centre = middle.map_or(plane.origin, |at| placed.point(chain.plane.lift(at)));
            let diameter = op.tool.diameter().mm;
            derived.defaults = vec![
                FieldSet { field: self.depth.clone(), input: ValueInput::Literal(refs.depth(AT_CHAIN).mm) },
                FieldSet { field: self.step.clone(), input: ValueInput::Literal(op.tool.radius().mm) },
            ];
            if self.sort == CutSort::Pocket {
                let stepover = diameter * qymcad_cam::PocketRecord::STEPOVER_SHARE;
                derived.defaults.push(FieldSet { field: self.stepover.clone(), input: ValueInput::Literal(stepover) });
            }
            // the arrow of the depth over the middle of the chain, down the Z of the setup
            let bottom = refs.level(cut.heights.bottom);
            if let Some(over) = asked.part_at {
                let face = HeightAt { from: HeightFrom::Chain, offset: over };
                let into = refs.level(face) - bottom;
                if into > tol::HELD.mm {
                    derived.says.push(PastPart { into: Length::mm(into), to_face: refs.depth(face) }.notice());
                }
            }
            derived.handles = vec![HandlePlace {
                handle: self.depth_arrow.clone(),
                at: laid.frame.point(Point3 { z: bottom, ..laid.in_setup(centre) }),
                dir: laid.frame.rotation.apply_unit(Unit3::Z.reversed()),
                rate: HandleRate::AsDragged,
                item: HandleItem::Whole,
            }];
        }
        match path_in_world(&op, &held) {
            Ok(lines) => derived.inputs = lines.into_iter().fold(OverlayList::default(), OverlayList::with),
            Err(refusal) => derived.says.push(Notice::of(&refusal)),
        }
        derived
    }

    /// The sorts of operation a tool of cutting along a chain makes: one tool each.
    pub(crate) const SORTS: [CutSort; 2] = [CutSort::Contour, CutSort::Pocket];

    /// The tool of the cuts of `sort` of the workbench `bench`.
    ///
    /// # Errors
    ///
    /// A code of the tool, its slot, fields, switch, handle or operation is no code: a fault of this crate's own data.
    pub(crate) fn new(bench: &WorkbenchId, section: &OwnSection, sort: CutSort) -> Result<CutTool, KitFault> {
        let words = words_of(sort);
        let chain = SlotKey::new(CHAIN)?;
        let depth = FieldKey::new(DEPTH)?;
        let diameter = FieldKey::new(DIAMETER)?;
        let step = FieldKey::new(STEP)?;
        let stepover = FieldKey::new(STEPOVER)?;
        let inside = SwitchKey::new(INSIDE)?;
        let depth_arrow = HandleKey::new(DEPTH_ARROW)?;
        let add = OpCode::new(CamStep::Add(sort.operation()).code())?;
        let change = OpCode::new(CamStep::Change(sort.operation()).code())?;
        let keys =
            CutKeys { chain: &chain, depth: &depth, diameter: &diameter, step: &step, depth_arrow: &depth_arrow };
        let mut fields = fields_of(&keys);
        let mut switches = Vec::new();
        match sort {
            // the side of a contour on the bar
            CutSort::Contour => switches.push(inside_switch(&inside)),
            // 0.4 of the diameter, until the person types another stepover; a pocket clears inside its chain
            CutSort::Pocket => fields.push(field_of(
                &keys,
                FieldAsk {
                    key: &stepover,
                    caption: key!("cam-stepover"),
                    default: FieldDefault::Derived,
                    anchor: FieldAnchor::InBox,
                },
            )),
        }
        let spec = ToolSpec {
            id: qymcad_tool::kit::tool_id(bench, words.head.code)?,
            head: words.head.tool_head()?,
            flow: Flow::Command,
            modes: Vec::new(),
            switches,
            presses: Vec::new(),
            slots: vec![chain_slot(&chain, words.ask)],
            fields,
            handles: vec![HandleSpec::of_command(&depth_arrow, HandleKind::Arrow, Drives::Field(depth.clone()))],
            ends: Ends::ApplyCancel,
            after_apply: AfterApply::Fresh,
            product: ProductKind::Several(ProductSet::of(vec![
                ProductKind::Section(add.clone()),
                ProductKind::Section(change.clone()),
            ])?),
            // a cut of the sort reopened by a double click on its row of the plan
            reopens: vec![Reopens::AddOn(kind_of::<OperationId>(RowSort::Operation(sort.operation())))],
            remembers: Remember::ModesAndFields,
            box_place: BoxPlace::ByPicks,
            preview: PreviewKind::InputsOnly,
            layout: BoxLayout::default(),
        };
        let mut spec = spec;
        let bar = OpBar::put_on(&mut spec, &diameter, qymcad_toolpath::CutterUse::Wall)?;
        Rates::from(OpRates::DEFAULT).put_on(&mut spec, &chain)?;
        lay_in_sections(&mut spec);
        let section = section.clone();
        Ok(CutTool {
            sort,
            spec,
            bench: bench.clone(),
            chain,
            depth,
            diameter,
            step,
            stepover,
            inside,
            depth_arrow,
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
        let words = words_of(self.sort);
        bar_row(&self.spec, &BarCommand { head: words.head, hint: words.hint, group: CamGroup::Mill })
    }

    /// THE EDGES A CUT KEEPS AS PICKS, each on its copy: picked again, they make its chains again - of a pocket, the
    /// loops inside its outline its islands.
    fn picks_of(&self, kind: &OperationKind) -> Vec<SlotValue> {
        let picked = |part: qymcad_cam::PartCopyId, edges: &[qymcad_cam::ChainEdge]| {
            let copy = copy_item(&self.section, part);
            let of_edge = |edge: &qymcad_cam::ChainEdge| {
                let sub = SubRef::on(ElementOf::Laid(copy), TopoKind::Edge, edge.name);
                SlotValue::Item(Picked { item: ItemRef::Laid(copy), sub: Some(sub) })
            };
            edges.iter().map(of_edge).collect::<Vec<SlotValue>>()
        };
        match kind {
            OperationKind::Contour(record) => {
                record.chains.iter().flat_map(|chain| picked(chain.part, &chain.edges)).collect()
            }
            OperationKind::Pocket(record) => {
                let part = record.outline.part;
                let round = record.islands.iter().flat_map(|island| picked(part, &island.edges));
                picked(part, &record.outline.edges).into_iter().chain(round).collect()
            }
            OperationKind::Drill(_) | OperationKind::Engrave(_) => Vec::new(),
        }
    }

    /// THE REQUEST THE TOOL HOLDS NOW, by the one making of the request of a tool of the section
    /// ([`section_draft`]): what Enter asks, and what the preview reads the operation from.
    fn drafted_request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let ops = Ops { add: &self.add, change: &self.change };
        let choices = self.bar.asked(state).collect();
        let switches = self
            .spec
            .switches
            .iter()
            .map(|spec| SwitchIs { key: spec.key.clone(), is: state.lit(&spec.key) })
            .collect();
        section_draft(
            state,
            read,
            DraftAsk { spec: &self.spec, bench: &self.bench, slot: &self.chain, ops, choices, switches },
        )
    }

    /// THE CUT THE TOOL HOLDS NOW, read off the section: what the preview draws. `Ok(None)` while the request waits
    /// for a pick; the refusal of a request that names no cut.
    fn drafted(&self, state: &ToolState, read: &ToolRead<'_>) -> Result<Option<Drafted<OperationAsked>>, Refusal> {
        drafted(self.drafted_request(state, read), read, &self.section, |request, chain| {
            operation_asked(request, chain, self.sort.operation())
        })
    }
}

/// The keys the fields of a cut are shown by: once its chain is picked, the depth at its arrow.
struct CutKeys<'a> {
    chain: &'a SlotKey,
    depth: &'a FieldKey,
    diameter: &'a FieldKey,
    step: &'a FieldKey,
    depth_arrow: &'a HandleKey,
}

/// One length field asked of a cut.
struct FieldAsk<'a> {
    key: &'a FieldKey,
    caption: Key,
    default: FieldDefault,
    anchor: FieldAnchor,
}

/// The length field `ask`, shown once the chain of `keys` is picked.
fn field_of(keys: &CutKeys<'_>, ask: FieldAsk<'_>) -> FieldSpec {
    FieldSpec {
        key: ask.key.clone(),
        caption: builtin(ask.caption),
        value: FieldValue::Own(bounded_spec(Quantity::Length, MOST_LENGTH)),
        default: ask.default,
        anchor: ask.anchor,
        naming: Naming::Plain,
        shown: Shown::When(Condition::Filled(keys.chain.clone())),
    }
}

/// The fields every cut has: the depth at its arrow down from the top of the stock to the chain until typed, the cutter
/// of the last cut coming back on the next, the step down half the cutter until typed.
fn fields_of(keys: &CutKeys<'_>) -> Vec<FieldSpec> {
    let ask = |key, caption, default, anchor| FieldAsk { key, caption, default, anchor };
    let first = qymcad_cam::CamTool::fresh_end_mill().diameter().mm;
    vec![
        field_of(
            keys,
            ask(
                keys.depth,
                key!("cam-cut-depth"),
                FieldDefault::Derived,
                FieldAnchor::AtHandle(keys.depth_arrow.clone()),
            ),
        ),
        field_of(
            keys,
            ask(keys.diameter, key!("cam-cutter-diameter"), FieldDefault::Kept { first }, FieldAnchor::InBox),
        ),
        field_of(keys, ask(keys.step, key!("cam-step-down"), FieldDefault::Derived, FieldAnchor::InBox)),
    ]
}

/// The switch "Inside" of a contour: off, the cutter outside the chain.
fn inside_switch(inside: &SwitchKey) -> SwitchSpec {
    SwitchSpec {
        key: inside.clone(),
        word: builtin(key!("cam-contour-inside")),
        default: Lit::Off,
        shown: Shown::Always,
        hint: Some(builtin(key!("cam-contour-inside-hint"))),
        look: SwitchLook::Tick,
    }
}

/// The slot of the chain, asking with `ask`: a flat face of a copy or its edges; what was selected before the command
/// is taken at once.
fn chain_slot(chain: &SlotKey, ask: Key) -> SlotSpec {
    SlotSpec {
        key: chain.clone(),
        ask: builtin(ask),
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

impl Tool for CutTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// What was selected before the command is taken at once: the faces and edges of it.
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

    /// The live preview: the path computed as the view at rest computes it; the depth down from the top of the stock
    /// to the chain and the step half the cutter while untyped; the arrow of the depth down at the middle of the chain,
    /// its tip at the bottom of the cut. A cut or a path refused is said in words on the plate.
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

    /// The cut made, the tool is put down: one cut of this chain is what was asked.
    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    /// REOPENED ON A CUT, its row of the plan double-clicked: the edges of its chain in the slot, its depth as it stands
    /// now ([`CutTool::depth_again`]), cutter and step in their fields, the stepover of a pocket, the side of a contour
    /// switched; Enter changes it as one step.
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let ReopenTarget::AddOn(item) = *target else { return Err(target.gone()) };
        let section = self.section.held_in(read.doc)?;
        let op = record_of::<OperationId>(item)
            .and_then(|named| section.operation(named.id))
            .ok_or_else(|| target.gone())?;
        let mut state = usual::reopen_state(&self.spec, read.settings);
        state.editing = Editing::AddOn(item);
        state.slots.insert(self.chain.clone(), SlotFill::of(self.picks_of(&op.kind)));
        let kept = |number: f64| FieldEntry::of_input(&ValueInput::Literal(number), FieldOrigin::Reopened);
        let tool = section.tool(op.tool).ok_or_else(|| target.gone())?;
        state.fields.insert(self.diameter.clone(), kept(tool.diameter().mm));
        let rates = match &op.kind {
            OperationKind::Contour(record) => {
                state.fields.insert(self.step.clone(), kept(record.step_down.mm));
                let inside = if record.side == ContourSide::Inside { Lit::On } else { Lit::Off };
                state.switches.insert(self.inside.clone(), inside);
                record.rates
            }
            OperationKind::Drill(_) | OperationKind::Engrave(_) => return Err(target.gone()),
            OperationKind::Pocket(record) => {
                state.fields.insert(self.step.clone(), kept(record.step_down.mm));
                state.fields.insert(self.stepover.clone(), kept(record.stepover.mm));
                record.rates
            }
        };
        let mut state = self.bar.reopened(Rates::from(rates).reopened(state), op);
        if let Some(depth) = self.depth_again(op, &state, read)? {
            state.fields.insert(self.depth.clone(), kept(depth.mm));
        }
        Ok(state)
    }

    fn hooks(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for CutTool {
    /// A click on nothing is refused in words, the tool staying in hand.
    fn missed(&self, _state: &ToolState) -> Option<Refusal> {
        let missed = words_of(self.sort).missed;
        Some(Refusal::said(Phrase::new(missed), qymcad_doc::RefusalPlace::Whole))
    }
}

/// A length the contract types: 5 mm, a cut deeper than the 2 mm down to the chain and a cutter of 5 mm.
const TYPICAL: Length = Length::mm(5.0);
/// A stepover the contract types: 2 mm, under the radius of the cutter of 6 mm and of one of 5 mm.
const TYPICAL_STEPOVER: Length = Length::mm(2.0);

impl CutTool {
    /// THE CONTRACT of the tool: on the block on its setup, a click on the top of its copy makes a cut of its outline -
    /// one record more in the section, no side file more, one step named after the sort; a click on nothing is a miss;
    /// every field typed makes it as well, and so does a contour switched inside.
    ///
    /// # Errors
    ///
    /// The code of the fixture is no code.
    pub(crate) fn contract(&self) -> Result<ToolContract, KitFault> {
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
                    let length = if spec.key == self.stepover { TYPICAL_STEPOVER } else { TYPICAL };
                    let typical = Rates::from(OpRates::DEFAULT).typical(&spec.key).unwrap_or(length.mm);
                    FieldCase { field: spec.key.clone(), typical, outcome: made.clone() }
                })
                .collect(),
            items: Vec::new(),
            sequences: Vec::new(),
            reopened: Vec::new(),
            words: Vec::new(),
            modes: Vec::new(),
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
            contexts: vec![ContextCase { context: ContextKind::RootPart, outcome: ModeOutcome::Builds(made) }],
            curves: Vec::new(),
            budget: CONTRACT_BUDGET,
            skips: Vec::new(),
        })
    }
}
