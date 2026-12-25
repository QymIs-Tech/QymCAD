//! The tools of the 2D cuts: "Cut contour" - the cutter run outside or inside a closed chain on a copy of a part -
//! and "Clear pocket" - the material inside the chain cleared round its islands - and "Face" - the whole top of the
//! stock taken off down to a face - and "Cut slot" - the cutter run along curves that close or not - level by level,
//! down from the top of the stock of the part's setup. The chain is a flat face of the copy (its outer loop, the
//! islands of a pocket what stands up inside it) or edges that close into one loop, round the loops of its islands
//! for a pocket. What was selected before the command is taken at once; with nothing selected the tool waits for a
//! click on a face or an edge of a copy. The depth stands at an arrow down at the chain, the cutter's diameter, the
//! step down and the stepover of a pocket in the box beside it, the side of a contour at its arrow. The path is drawn
//! before Enter as the path is computed ([`crate::path_view`]); a path refused is said in words and Enter makes
//! nothing. The one job owned here: the tool of each sort, its spec and its command; what it makes is a request on
//! the Machining's section, read by [`crate::cuts`].

use qymcad_cam::{
    CamOperation, CamRefusal, CamSection, CurvesTaken, FaceRecord, FaceTo, GivenBy, HeightAt, HeightFrom, HeightRefs,
    OpHeights, OpRates, OperationId, OperationKind, PartEntry, SetupId,
};
use qymcad_doc::{Refusal, ValueInput};
use qymcad_math::{Length, Point2, Point3, Unit3};
use qymcad_phrase::{Key, key};
use qymcad_raster::{Overlay, OverlayList};
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxLayout, BoxPlace, CommandRow, Condition, ContextCase, ContextKind, Derived, Draft,
    Drives, Editing, Ends, FieldAnchor, FieldCase, FieldDefault, FieldKey, FieldSet, FieldSpec, FieldValue, Flow,
    Follow, FrameHooks, HandleKey, HandleKind, HandleRate, HandleSpec, HitAnswer, IconId, Lit, Made, ModeOutcome,
    Naming, OpCode, Outcome, Pick, PressAnswer, PressKey, PreviewKind, ProductKind, ProductSet, RefusalKind, Remember,
    ReopenTarget, Reopens, SectionOutcome, Shown, SlotFill, SlotKey, SlotSpec, SwitchCase, SwitchIs, SwitchKey,
    SwitchSpec, TakenBy, Tool, ToolContract, ToolRead, ToolSpec, ToolStart, ToolState, WorkbenchId, WrongAim, usual,
};
use qymcad_toolpath::FaceRows;
use qymcad_value::Quantity;

use crate::box_arrows::{ArrowOnBox, arrow_handle};
use crate::cam_step::CamStep;
use crate::chain::{ChainRead, ChainSaid, SectionHeld, copy_drawn};
use crate::command::{BarCommand, CamGroup, CommandHead, bar_row, on_a_sketch};
use crate::cuts::{CutSort, DEPTH, DIAMETER, ONE_WAY, OperationAsked, STEP, STEPOVER};
use crate::entry_fields;
use crate::flats;
use crate::foot;
use crate::kept::OwnSection;
use crate::laid::copy_whole;
use crate::named::{RowSort, kind_of, record_of};
use crate::op_bar::{OpBar, TwoClicks};
use crate::op_heights::HeightsOf;
use crate::op_layout::lay_in_sections;
use crate::op_rates::Rates;
use crate::past_part::{CutAt, PastPart, in_the_way, into_part_on_ways, levelled, own_of};
use crate::section::told;
use crate::start_pick;
use crate::tab_fields;
use crate::taken::{CURVES, curve_cases, curves_slot, picks_of};
use crate::tool_parts::{
    CONTRACT_BUDGET, DraftAsk, Drafted, MOST_LENGTH, Opened, Ops, PreviewOf, TickWords, bounded_spec, checked, kept,
    opened, operation_drafted, section_draft, tick,
};
use crate::wall_fields;

/// The heights a cut asks: its top from the top of the stock until chosen.
const HEIGHTS: HeightsOf = HeightsOf::Cut { top: HeightFrom::StockTop };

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

/// The code of the tool of a slot.
pub(crate) const SLOT: &str = "slot";
/// What the tool of a slot is called by: its code, word and icon.
pub(crate) const SLOT_HEAD: CommandHead =
    CommandHead { code: SLOT, word: key!("cam-slot"), icon: IconId::MachiningSlot, article: "machining/13-slot" };
/// The code of the tool of flat areas and of its command.
pub(crate) const FLATS: &str = "flats";
/// The head of the command of flat areas.
pub(crate) const FLATS_HEAD: CommandHead =
    CommandHead { code: FLATS, word: key!("cam-flats"), icon: IconId::MachiningFlats, article: "machining/14-flats" };
/// The code of the tool of a facing and of its command.
pub(crate) const FACE: &str = "face";
/// The head of the command of a facing.
pub(crate) const FACE_HEAD: CommandHead =
    CommandHead { code: FACE, word: key!("cam-face"), icon: IconId::MachiningFace, article: "machining/12-face" };

/// The head and the words of the tool of a sort.
struct CutWords {
    /// The head of the tool and of its command.
    head: CommandHead,
    /// The hint of its command.
    hint: Key,
    /// What its slot asks for.
    ask: Key,
}

/// The words of the tool of `sort`.
fn words_of(sort: CutSort) -> CutWords {
    match sort {
        CutSort::Contour => {
            CutWords { head: CONTOUR_HEAD, hint: key!("cam-contour-hint"), ask: key!("cam-contour-ask") }
        }
        CutSort::Pocket => CutWords { head: POCKET_HEAD, hint: key!("cam-pocket-hint"), ask: key!("cam-pocket-ask") },
        CutSort::Flats => CutWords { head: FLATS_HEAD, hint: key!("cam-flats-hint"), ask: key!("cam-flats-ask") },
        CutSort::Face => CutWords { head: FACE_HEAD, hint: key!("cam-face-hint"), ask: key!("cam-face-ask") },
        CutSort::Slot => CutWords { head: SLOT_HEAD, hint: key!("cam-slot-hint"), ask: key!("cam-slot-ask") },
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
    one_way: SwitchKey,
    depth_arrow: HandleKey,
    add: OpCode,
    change: OpCode,
    section: OwnSection,
    bar: OpBar,
}

impl CutTool {
    /// THE DEPTH OF THE CUT `op` REOPENED in `state`, from the top of the stock as it stands now down to its bottom.
    /// The chain its bottom is kept against is the one it keeps; of a part brought in again since, the one its picks
    /// make on the copy held now, and where they make none, the one it kept. `None` for a bottom where a
    /// fresh cut of these picks is offered it, which follows them as a fresh one does, and in a setup that does not
    /// measure.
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
        let section = self.section.held_in(read.doc)?;
        let again = self.drafted(state, read).ok().flatten();
        let offered = again.as_ref().and_then(|again| again.asked.bottom).unwrap_or(OpHeights::DEFAULT.bottom);
        // a facing down to the top of a part counts its depth from that top as the part stands now
        if let OperationKind::Face(FaceRecord { to: FaceTo::TopOf(part), heights, .. }) = &op.kind {
            let typed = typed_bottom(heights, offered);
            return Ok(typed.and_then(|bottom| section.top_refs(op.setup, *part).ok().map(|refs| refs.depth(bottom))));
        }
        // a pocket of several takings follows what it is offered only where every bottom of it does
        let each_offered = again.as_ref().is_none_or(|again| bottoms_of(&again.asked.kind) == bottoms_of(&op.kind));
        let own = |heights: &OpHeights| heights.bottom_by == GivenBy::Typed && !each_offered;
        let given = |heights: &OpHeights| typed_bottom(heights, offered).is_some() || own(heights);
        let Some(cut) = op.kind.cut().filter(|cut| given(&cut.heights)) else { return Ok(None) };
        let refs = match (section.height_refs(op.setup, cut.curves), section.part(cut.curves.part)) {
            (Err(CamRefusal::ChainNotOfCopy), Some(part)) => {
                let held = SectionHeld { section: &section, own: &self.section };
                let entry = PartEntry { id: cut.curves.part, part };
                if matches!(copy_drawn(entry, ChainRead::of_tool(read, held)), Err(ChainSaid::CopyDrawing)) {
                    return Err(told(&ChainSaid::CopyDrawing));
                }
                if let Some(Drafted { asked, held, .. }) = again {
                    asked.kind.cut().and_then(|again| held.height_refs(asked.setup, again.curves).ok())
                } else {
                    section.height_refs(op.setup, &cut.curves.as_of(part.imports)).ok()
                }
            }
            (refs, _) => refs.ok(),
        };
        Ok(refs.map(|refs| refs.depth(cut.heights.bottom)))
    }

    /// The preview of the tool in hand, before the choices of its tool are put on it ([`Tool::derive`]).
    fn preview(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let of = PreviewOf { bar: &self.bar, section: &self.section, state, read };
        let mut boxed = match opened(of, self.drafted(state, read)) {
            Opened::Drafted(seen) => seen,
            Opened::Shown(derived) => return *derived,
        };
        let path = boxed.path(read.facts);
        let found = match &path {
            crate::derived::Seen::Ready(found) => Some(&found.path),
            crate::derived::Seen::Waiting | crate::derived::Seen::Refused(_) => None,
        };
        let start = start_pick::start_of(&boxed.op.kind).and_then(|start| start_pick::in_world(start, &boxed.held));
        let seen = &mut *boxed;
        let derived = &mut seen.derived;
        let asked = &seen.asked;
        let held = &seen.held;
        let op = &seen.op;
        let laid = held.setup(asked.setup).and_then(|setup| held.measured(setup).ok());
        let from = held.side_of(asked.setup);
        if let Some(laid) = laid
            && let Some(DepthShown { refs, centre, bottom, under }) = depth_shown(&op.kind, asked.setup, held)
        {
            let depth = refs.depth(asked.bottom.unwrap_or(OpHeights::DEFAULT.bottom)).mm;
            derived.defaults = vec![
                FieldSet { field: self.depth.clone(), input: ValueInput::Literal(depth) },
                FieldSet { field: self.step.clone(), input: ValueInput::Literal(op.tool.step_down().mm) },
            ];
            derived.defaults.extend(entry_fields::offered(self.sort, &op.tool));
            derived.defaults.extend(wall_fields::offered(self.sort, &op.tool));
            let set = |step: Length| FieldSet { field: self.stepover.clone(), input: ValueInput::Literal(step.mm) };
            derived.defaults.extend(self.sort.usual_stepover(&op.tool).map(set));
            // the arrow of the depth over the middle of the chain, down the Z of the setup
            let bottom = refs.level(bottom);
            let on_ways = found.and_then(|path| into_part_on_ways(asked, path, from));
            let at = CutAt { refs, under, sort: self.sort };
            let standing = asked
                .part_at
                .and_then(|stands| PastPart::of(stands.over, own_of(op, stands.place, held).unwrap_or(at)));
            let past = PastPart::worst(standing.into_iter().chain(on_ways.and_then(|over| PastPart::of(over, at))));
            derived.says.extend(past.map(|past| past.notice()));
            let arrow = ArrowOnBox { at: Point3 { z: bottom, ..laid.in_setup(centre) }, dir: Unit3::Z.reversed() };
            derived.handles = vec![arrow_handle(&self.depth_arrow, arrow, laid.frame, HandleRate::AsDragged)];
        }
        let in_way = found.and_then(|path| in_the_way(asked, path, from));
        derived.says.extend(in_way);
        derived.says.extend(levelled(state, op, held));
        derived.says.extend(flats::said_of(op, held));
        derived.says.extend(foot::left_by(op, held));
        derived.says.extend(found.and_then(|_| crate::aside_fields::walls_said(op, held)));
        derived.handles.extend(crate::cut_side::arrow(op, held));
        let mut derived = boxed.finished(&path);
        if let Some(at) = start {
            derived.inputs = Overlay::snap_mark(at).into_iter().fold(derived.inputs, OverlayList::with);
        }
        derived
    }

    /// The sorts of operation a tool of cutting along a chain makes: one tool each.
    pub(crate) const SORTS: [CutSort; 5] =
        [CutSort::Face, CutSort::Contour, CutSort::Pocket, CutSort::Flats, CutSort::Slot];

    /// The tool of the cuts of `sort` of the workbench `bench`.
    ///
    /// # Errors
    ///
    /// A code of the tool, its slot, fields, switch, handle or operation is no code: a fault of this crate's own data.
    pub(crate) fn new(bench: &WorkbenchId, section: &OwnSection, sort: CutSort) -> Result<CutTool, KitFault> {
        let words = words_of(sort);
        let chain = SlotKey::new(CURVES)?;
        let depth = FieldKey::new(DEPTH)?;
        let diameter = FieldKey::new(DIAMETER)?;
        let step = FieldKey::new(STEP)?;
        let stepover = FieldKey::new(STEPOVER)?;
        let one_way = SwitchKey::new(ONE_WAY)?;
        let depth_arrow = HandleKey::new(DEPTH_ARROW)?;
        let add = OpCode::new(CamStep::Add(sort.operation()).code())?;
        let change = OpCode::new(CamStep::Change(sort.operation()).code())?;
        let keys = CutKeys {
            chain: &chain,
            depth: &depth,
            diameter: &diameter,
            step: &step,
            stepover: &stepover,
            one_way: &one_way,
            depth_arrow: &depth_arrow,
        };
        let SortParts { slot, fields, switches, handles } = parts_of(sort, &keys)?;
        let mut spec = ToolSpec {
            id: qymcad_tool::kit::tool_id(bench, words.head.code)?,
            head: words.head.tool_head()?,
            flow: Flow::Command,
            modes: Vec::new(),
            switches,
            presses: Vec::new(),
            slots: vec![slot],
            fields,
            handles,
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
        match sort {
            CutSort::Contour => {
                crate::cut_side::put_on(&mut spec)?;
                tab_fields::put_on(&mut spec, &chain)?;
                start_pick::put_on(&mut spec, &chain)?;
            }
            CutSort::Pocket | CutSort::Flats | CutSort::Face | CutSort::Slot => {}
        }
        wall_fields::put_on(&mut spec, &chain, sort)?;
        entry_fields::put_on(&mut spec, &chain, sort)?;
        crate::clear_fields::put_on(&mut spec, sort)?;
        crate::aside_fields::put_on(&mut spec, &chain, sort)?;
        let bar = OpBar::put_on(&mut spec, &diameter, sort.job())?;
        Rates::from(OpRates::DEFAULT).put_on(&mut spec, &chain)?;
        crate::op_heights::put_on(&mut spec, &chain, HEIGHTS)?;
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
            one_way,
            depth_arrow,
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
        let ways = crate::clear_fields::chosen(state).chain(crate::aside_fields::chosen(state));
        let chosen = entry_fields::chosen(state).chain(ways);
        let chosen = chosen.chain(crate::cut_side::chosen(state));
        let choices = self.bar.asked(state).chain(chosen).chain(crate::op_heights::chosen(state)).collect();
        let also = start_pick::picks(state).into_iter().chain(self.bar.picks(state)).collect();
        let switches = self
            .spec
            .switches
            .iter()
            .map(|spec| SwitchIs { key: spec.key.clone(), is: state.lit(&spec.key) })
            .collect();
        section_draft(
            state,
            read,
            DraftAsk { spec: &self.spec, bench: &self.bench, slot: &self.chain, also, ops, choices, switches },
        )
    }

    /// THE CUT THE TOOL HOLDS NOW, read off the section: what the preview draws. `Ok(None)` while the request waits
    /// for a pick; the refusal of a request that names no cut.
    fn drafted(&self, state: &ToolState, read: &ToolRead<'_>) -> Result<Option<Drafted<OperationAsked>>, Refusal> {
        operation_drafted(self.drafted_request(state, read), read, &self.section, self.sort.operation())
    }
}

/// The bottoms the takings of `kind` have of their own: those of a pocket ([`qymcad_cam::PocketRecord::bottoms`]).
fn bottoms_of(kind: &OperationKind) -> &[Length] {
    if let OperationKind::Pocket(pocket) = kind { &pocket.bottoms } else { &[] }
}

/// The bottom of `heights` the field of the depth opens on: one the person gave, unless it is the one `offered` now - a
/// file that kept no mark of who gave it reads as typed. `None` leaves the field to the offer, which new curves move.
fn typed_bottom(heights: &OpHeights, offered: HeightAt) -> Option<HeightAt> {
    (heights.bottom_by == GivenBy::Typed && heights.bottom != offered).then_some(heights.bottom)
}

/// Where the depth of a cut is shown and counted: the heights of its setup, the middle of what it cuts in the world,
/// its bottom as typed and the lowest its cutter goes.
struct DepthShown {
    refs: HeightRefs,
    centre: Point3,
    bottom: HeightAt,
    under: HeightAt,
}

/// THE DEPTH OF A CUT OF `kind` IN `setup` AS ITS TOOL SHOWS IT in `held`: over the middle of its curves, or of the
/// part whose top a facing goes down to ([`FaceTo::TopOf`]). `None` for an operation of no such cut, or on a part gone
/// or not measured.
fn depth_shown(kind: &OperationKind, setup: SetupId, held: &CamSection) -> Option<DepthShown> {
    if let OperationKind::Face(FaceRecord { to: FaceTo::TopOf(part), heights, .. }) = kind {
        let span = held.part(*part)?.extent;
        let refs = held.top_refs(setup, *part).ok()?;
        return Some(DepthShown { refs, centre: span.centre(), bottom: heights.bottom, under: heights.bottom });
    }
    let cut = kind.cut()?;
    let placed = held.part(cut.curves.part)?.placed;
    let refs = held.height_refs(setup, cut.curves).ok()?;
    let curves = cut.curves;
    let centre = middle_of(curves).map_or(curves.plane.moved(placed).origin, |at| placed.point(curves.plane.lift(at)));
    Some(DepthShown { refs, centre, bottom: cut.heights.bottom, under: cut.under().bottom })
}

/// Where the arrow of the depth stands in the plane of `curves`: over the middle of the first region they bound; of
/// curves that bound none, half way along the first of them.
fn middle_of(curves: &CurvesTaken) -> Option<Point2> {
    let bound = curves.regions().ok().and_then(|regions| regions.first()?.outer.centroid());
    bound.or_else(|| {
        let first = curves.contours().ok()?.into_iter().next()?;
        let half = first.edges().get(first.edges().len() / 2)?;
        let range = half.curve.range();
        Some(half.curve.at(f64::midpoint(range.from, range.to)))
    })
}

/// What of the spec of a cut its sort decides.
struct SortParts {
    slot: SlotSpec,
    fields: Vec<FieldSpec>,
    switches: Vec<SwitchSpec>,
    handles: Vec<HandleSpec>,
}

/// The slot, the fields, the switches and the arrow of the depth of a cut of `sort`: a pocket, a facing and flat areas
/// step over, and flat areas are each cut down to themselves, so there is no one depth to ask.
///
/// # Errors
///
/// A code of a switch is no code.
fn parts_of(sort: CutSort, keys: &CutKeys<'_>) -> Result<SortParts, KitFault> {
    let ask = words_of(sort).ask;
    let mut fields = fields_of(keys);
    let mut switches = Vec::new();
    match sort {
        CutSort::Contour | CutSort::Slot => {}
        CutSort::Pocket => fields.push(stepover_field(keys, keys.stepover)),
        CutSort::Face => {
            fields.push(stepover_field(keys, keys.stepover));
            switches.push(tick(keys.one_way, &ONE_WAY_WORDS));
        }
        CutSort::Flats => {
            fields.retain(|field| field.key != *keys.depth);
            fields.push(stepover_field(keys, keys.stepover));
            switches.push(tick(&SwitchKey::new(flats::PICKED)?, &PICKED_WORDS));
            switches.push(tick(&SwitchKey::new(flats::LAST)?, &LAST_WORDS));
        }
    }
    let handles = match sort {
        CutSort::Flats => Vec::new(),
        CutSort::Contour | CutSort::Pocket | CutSort::Face | CutSort::Slot => {
            vec![HandleSpec::of_command(keys.depth_arrow, HandleKind::Arrow, Drives::Field(keys.depth.clone()))]
        }
    };
    let slot = match sort {
        CutSort::Flats => crate::taken::faces_slot(keys.chain, ask),
        CutSort::Contour | CutSort::Pocket | CutSort::Face => crate::taken::loops_slot(keys.chain, ask),
        CutSort::Slot => curves_slot(keys.chain, ask),
    };
    Ok(SortParts { slot, fields, switches, handles })
}

/// The keys the fields of a cut are shown by: once its chain is picked, the depth at its arrow.
struct CutKeys<'a> {
    chain: &'a SlotKey,
    depth: &'a FieldKey,
    diameter: &'a FieldKey,
    step: &'a FieldKey,
    stepover: &'a FieldKey,
    one_way: &'a SwitchKey,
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
/// of the last cut coming back on the next, the step down of
/// [`qymcad_cam::CamTool::step_down`] until typed.
fn fields_of(keys: &CutKeys<'_>) -> Vec<FieldSpec> {
    let ask = |key, caption, default, anchor| FieldAsk { key, caption, default, anchor };
    let first = qymcad_cam::CamTool::fresh_end_mill().diameter().mm;
    vec![
        field_of(
            keys,
            ask(
                keys.depth,
                key!("cam-cut-depth"),
                FieldDefault::Offered,
                FieldAnchor::AtHandle(keys.depth_arrow.clone()),
            ),
        ),
        field_of(
            keys,
            ask(keys.diameter, key!("cam-cutter-diameter"), FieldDefault::Kept { first }, FieldAnchor::InBox),
        ),
        field_of(keys, ask(keys.step, key!("cam-step-down"), FieldDefault::Offered, FieldAnchor::InBox)),
    ]
}

/// The field of the stepover: a share of the diameter, until the person types another.
fn stepover_field(keys: &CutKeys<'_>, stepover: &FieldKey) -> FieldSpec {
    let caption = key!("cam-stepover");
    field_of(keys, FieldAsk { key: stepover, caption, default: FieldDefault::Offered, anchor: FieldAnchor::InBox })
}

/// The switch "One way" of a facing: off, its rows there and back.
const ONE_WAY_WORDS: TickWords = TickWords { word: key!("cam-face-one-way"), hint: key!("cam-face-one-way-hint") };

/// The switch "Only those picked" of flat areas: off, every area of the parts picked.
const PICKED_WORDS: TickWords = TickWords { word: key!("cam-flats-picked"), hint: key!("cam-flats-picked-hint") };
/// The switch "Last pass only" of flat areas: off, level by level from the top of the stock.
const LAST_WORDS: TickWords = TickWords { word: key!("cam-flats-last"), hint: key!("cam-flats-last-hint") };

impl Tool for CutTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// What was selected before the command is taken at once: the faces and edges of it.
    fn start(&self, start: &ToolStart, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        Ok(crate::op_heights::afresh(OpBar::afresh(usual::start_from_selection(&self.spec, start)), HEIGHTS))
    }

    fn hit(&self, state: &ToolState, pick: &Pick, _read: &ToolRead<'_>) -> HitAnswer {
        start_pick::hit(&self.spec, state, pick).unwrap_or_else(|| usual::fill_by_wants(&self.spec, state, pick))
    }

    /// The arrow on the contour clicked: the cutter on its other side.
    fn handle_clicked(&self, state: &ToolState, click: &qymcad_tool::HandleClick) -> Option<ToolState> {
        crate::cut_side::clicked(state, click)
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    /// The live preview: the path computed as the view at rest computes it; the depth down from the top of the stock
    /// to the chain and the step of
    /// [`qymcad_cam::CamTool::step_down`] while untyped; the arrow of the depth down at the middle of the chain,
    /// its tip at the bottom of the cut. A cut or a path refused is said in words on the plate.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let mut derived = self.bar.listed(self.preview(state, read), state, read, &self.section);
        derived.words.extend(entry_fields::words(state));
        derived.words.extend(crate::clear_fields::words(state));
        derived.words.extend(start_pick::words(&self.spec, state));
        derived
    }

    /// The operation held, made as one request on the section; nothing while its path is refused ([`checked`]).
    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        checked(self.drafted(state, read), read.facts, || self.drafted_request(state, read))
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    /// The cut made, the tool is put down: one cut of this chain is what was asked.
    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    /// REOPENED ON A CUT, its row of the plan double-clicked: the edges of its chain in the slot, its depth as it
    /// stands now ([`CutTool::depth_again`]), cutter and step in their fields, the stepover of a pocket, the side of a
    /// contour chosen; Enter changes it as one step.
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let ReopenTarget::AddOn(item) = *target else { return Err(target.gone()) };
        let section = self.section.held_in(read.doc)?;
        let op = record_of::<OperationId>(item)
            .and_then(|named| section.operation(named.id))
            .ok_or_else(|| target.gone())?;
        let picks = if let OperationKind::Face(FaceRecord { to: FaceTo::TopOf(part), .. }) = &op.kind {
            vec![copy_whole(&self.section, *part)]
        } else {
            op.kind.curves().into_iter().flat_map(|curves| picks_of(&self.section, curves)).collect()
        };
        let mut state = usual::reopen_state(&self.spec, read.settings);
        state.editing = Editing::AddOn(item);
        state.slots.insert(self.chain.clone(), SlotFill::of(picks));
        let tool = section.tool(op.tool).ok_or_else(|| target.gone())?;
        state.fields.insert(self.diameter.clone(), kept(tool.diameter().mm));
        let rates = match &op.kind {
            OperationKind::Contour(record) => {
                state.fields.insert(self.step.clone(), kept(record.step_down.mm));
                state = tab_fields::reopened(crate::cut_side::reopened(state, record.side), record.tabs);
                record.rates
            }
            OperationKind::Surface(_)
            | OperationKind::Drill(_)
            | OperationKind::Bore(_)
            | OperationKind::Thread(_)
            | OperationKind::Engrave(_)
            | OperationKind::VCarve(_)
            | OperationKind::Chamfer(_) => return Err(target.gone()),
            OperationKind::Pocket(record) => {
                state.fields.insert(self.step.clone(), kept(record.step_down.mm));
                state.fields.insert(self.stepover.clone(), kept(record.stepover.mm));
                record.rates
            }
            OperationKind::Flats(record) => {
                state.fields.insert(self.step.clone(), kept(record.step_down.mm));
                state.fields.insert(self.stepover.clone(), kept(record.stepover.mm));
                state = flats::reopened(state, record);
                record.rates
            }
            OperationKind::Face(record) => {
                state.fields.insert(self.step.clone(), kept(record.step_down.mm));
                state.fields.insert(self.stepover.clone(), kept(record.stepover.mm));
                let one_way = match record.rows {
                    FaceRows::OneWay(_) => Lit::On,
                    FaceRows::BothWays => Lit::Off,
                };
                state.switches.insert(self.one_way.clone(), one_way);
                record.rates
            }
            OperationKind::Slot(record) => {
                state.fields.insert(self.step.clone(), kept(record.step_down.mm));
                record.rates
            }
        };
        let state = entry_fields::reopened(wall_fields::reopened(state, &op.kind), &op.kind);
        let state = crate::aside_fields::reopened(crate::clear_fields::reopened(state, &op.kind), &op.kind);
        let start = start_pick::start_of(&op.kind).and_then(|start| start_pick::in_world(start, &section));
        let state = start_pick::reopened(state, start);
        let state = crate::op_heights::reopened(Rates::from(rates).reopened(state), &op.kind);
        let mut state = self.bar.reopened(state, op, &self.section);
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
        Some(crate::taken::curves_missed())
    }
}

/// A length the contract types: 5 mm, a cut deeper than the 2 mm down to the chain and a cutter of 5 mm.
const TYPICAL: Length = Length::mm(5.0);
/// A stepover the contract types: 2 mm, under the radius of the cutter of 6 mm and of one of 5 mm.
const TYPICAL_STEPOVER: Length = Length::mm(2.0);

impl crate::command::Offered for CutTool {
    /// The command that takes the tool: on the bar of the Machining.
    ///
    /// # Errors
    ///
    /// A code of the command is no code.
    fn command(&self) -> Result<CommandRow, KitFault> {
        let words = words_of(self.sort);
        let row = bar_row(&self.spec, &BarCommand { head: words.head, hint: words.hint, group: CamGroup::Mill })?;
        Ok(match self.sort {
            CutSort::Contour | CutSort::Pocket | CutSort::Slot => on_a_sketch(row),
            CutSort::Flats | CutSort::Face => row,
        })
    }

    /// THE CONTRACT of the tool: on the block on its setup, a click on the top of its copy makes a cut of its outline -
    /// one record more in the section, no side file more, one step named after the sort; a click on nothing is a miss;
    /// every field typed makes it as well, and so does a contour inside.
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
                    let length = if spec.key == self.stepover { TYPICAL_STEPOVER } else { TYPICAL };
                    let own = Rates::from(OpRates::DEFAULT)
                        .typical(&spec.key)
                        .or_else(|| crate::op_heights::typical(&spec.key))
                        .or_else(|| tab_fields::typical(&spec.key))
                        .or_else(|| wall_fields::typical(&spec.key, self.sort))
                        .or_else(|| entry_fields::typical(&spec.key));
                    let typical = own.unwrap_or(length.mm);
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
            modes: [
                OpBar::cases(&made, self.sort.job())?,
                match self.sort {
                    CutSort::Contour => crate::cut_side::cases(&made)?,
                    CutSort::Pocket | CutSort::Face | CutSort::Flats | CutSort::Slot => Vec::new(),
                },
                entry_fields::cases(self.sort, &made)?,
                crate::clear_fields::cases(self.sort, &made)?,
                crate::aside_fields::cases(self.sort, &made)?,
                crate::op_heights::cases(HEIGHTS, &made)?,
            ]
            .concat(),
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
            curves: match self.sort {
                // no curve of a sketch is taken
                CutSort::Flats => Vec::new(),
                CutSort::Contour | CutSort::Pocket | CutSort::Face | CutSort::Slot => {
                    curve_cases(self.sort.operation(), &made)
                }
            },
            budget: CONTRACT_BUDGET,
            skips: Vec::new(),
        })
    }
}
