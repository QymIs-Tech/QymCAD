//! The tools of the 2D cuts: "Cut contour" - the cutter run outside or inside a closed chain on a copy of a part - and
//! "Clear pocket" - the material inside the chain cleared round its islands - level by level, down from the top of the
//! stock of the part's setup. The chain is a flat face of the copy (its outer loop, its holes the islands of a pocket)
//! or edges that close into one loop. What was selected before the command is taken at once; with nothing selected the
//! tool waits for a click on a face or an edge of a copy. The depth stands at an arrow down at the chain, the cutter's
//! diameter, the step down and the stepover of a pocket in the box beside it, the side of a contour on the bar. The
//! path is drawn before Enter as the path is computed ([`crate::path_view`]); a path refused is said in words and Enter
//! makes nothing. The one job owned here: the tool of each sort, its spec and its command; what it makes is a request
//! on the Machining's section, read by [`crate::cuts`].

use qymcad_cam::{CamSection, ContourSide, Cutter, HeightAt, HeightFrom, OperationId, OperationKind};
use qymcad_doc::{ElementOf, ItemRef, Refusal, TopoKind, ValueInput};
use qymcad_math::{Length, Point3, Unit3, tol};
use qymcad_notice::Notice;
use qymcad_phrase::{Key, key};
use qymcad_pick::{PickScope, WantKind, Wants};
use qymcad_raster::OverlayList;
use qymcad_select::{Picked, SubRef};
use qymcad_tool::kit::{KitFault, builtin, head};
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxLayout, BoxPlace, Budget, CommandRow, Condition, ContextCase, ContextKind,
    Derived, Draft, DraftRefusal, Drives, Editing, Ends, FieldAnchor, FieldCase, FieldDefault, FieldEntry, FieldKey,
    FieldOrigin, FieldSet, FieldSpec, FieldValue, Flow, Follow, FrameHooks, HandleItem, HandleKey, HandleKind,
    HandlePlace, HandleRate, HandleSpec, HitAnswer, InputRef, Lit, Made, ModeOutcome, Naming, Need, OpCode, Outcome,
    Pick, PressAnswer, PressKey, PreviewKind, Product, ProductKind, ProductSet, RefusalKind, Remember, ReopenTarget,
    Reopens, Reset, SectionCode, SectionOutcome, SectionRequest, Shown, SlotFill, SlotKey, SlotPut, SlotSpec,
    SlotValue, SwitchCase, SwitchIs, SwitchKey, SwitchLook, SwitchSpec, TakenBy, Takes, TakesBefore, Tool,
    ToolContract, ToolRead, ToolSpec, ToolStart, ToolState, Wanted, WorkbenchId, WrongAim, usual,
};
use qymcad_value::{NumberKind, Quantity, Range, ValueSpec, ZeroRule};

use crate::chain::ChainRead;
use crate::command::{BarCommand, bar_row};
use crate::cuts::{CHAIN, CutAsked, DEPTH, DIAMETER, INSIDE, STEP, STEPOVER, cut_asked};
use crate::laid::copy_item;
use crate::named::{OperationSort, SectionRecord, kind_of, put_of, record_of, reopened};
use crate::path_view::path_in_world;
use crate::section::{CamStep, held_in};

/// The words and the article of the tool of a sort; its icon is the icon of its rows ([`SectionRecord::icon`]).
struct CutWords {
    /// The code of the tool and of its command.
    code: &'static str,
    /// Its name.
    name: Key,
    /// The hint of its command.
    hint: Key,
    /// What its slot asks for.
    ask: Key,
    /// What a click on nothing says.
    missed: Key,
    /// Its article of the help.
    article: &'static str,
}

/// The words of the tool of `sort`.
fn words_of(sort: OperationSort) -> CutWords {
    match sort {
        OperationSort::Contour => CutWords {
            code: "contour",
            name: key!("cam-contour"),
            hint: key!("cam-contour-hint"),
            ask: key!("cam-contour-ask"),
            missed: key!("cam-contour-missed"),
            article: "machining/03-contour",
        },
        OperationSort::Pocket => CutWords {
            code: "pocket",
            name: key!("cam-pocket"),
            hint: key!("cam-pocket-hint"),
            ask: key!("cam-pocket-ask"),
            missed: key!("cam-pocket-missed"),
            article: "machining/05-pocket",
        },
    }
}
/// The arrow down at the chain that drives the depth.
const DEPTH_ARROW: &str = "depth-arrow";
/// The most a length of the tool takes, mm: a metre, past any part of a router's table.
const MOST_LENGTH: f64 = 1000.0;

/// The tool of one sort of cut.
pub(crate) struct CutTool {
    sort: OperationSort,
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
    section: SectionCode,
}

impl CutTool {
    /// The tool of the cuts of `sort` of the workbench `bench`.
    ///
    /// # Errors
    ///
    /// A code of the tool, its slot, fields, switch, handle or operation is no code: a fault of this crate's own data.
    pub(crate) fn new(bench: &WorkbenchId, sort: OperationSort) -> Result<CutTool, KitFault> {
        let words = words_of(sort);
        let chain = SlotKey::new(CHAIN)?;
        let depth = FieldKey::new(DEPTH)?;
        let diameter = FieldKey::new(DIAMETER)?;
        let step = FieldKey::new(STEP)?;
        let stepover = FieldKey::new(STEPOVER)?;
        let inside = SwitchKey::new(INSIDE)?;
        let depth_arrow = HandleKey::new(DEPTH_ARROW)?;
        let add = OpCode::new(CamStep::AddCut(sort).code())?;
        let change = OpCode::new(CamStep::ChangeCut(sort).code())?;
        let keys =
            CutKeys { chain: &chain, depth: &depth, diameter: &diameter, step: &step, depth_arrow: &depth_arrow };
        let mut fields = fields_of(&keys);
        let mut switches = Vec::new();
        match sort {
            // the side of a contour on the bar
            OperationSort::Contour => switches.push(inside_switch(&inside)),
            // 0.4 of the diameter, until the person types another stepover; a pocket clears inside its chain
            OperationSort::Pocket => fields.push(field_of(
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
            id: qymcad_tool::kit::tool_id(bench, words.code)?,
            head: head(words.name, OperationId::icon(sort), words.article)?,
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
            reopens: vec![Reopens::AddOn(kind_of::<OperationId>(sort))],
            remembers: Remember::ModesAndFields,
            box_place: BoxPlace::ByPicks,
            preview: PreviewKind::InputsOnly,
            layout: BoxLayout::default(),
        };
        let section = SectionCode::new(crate::CODE)?;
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
        })
    }

    /// The command that takes the tool: on the bar of the Machining.
    ///
    /// # Errors
    ///
    /// A code of the command is no code.
    pub(crate) fn command(&self) -> Result<CommandRow, KitFault> {
        let words = words_of(self.sort);
        let named = BarCommand {
            code: words.code,
            name: words.name,
            hint: words.hint,
            icon: OperationId::icon(self.sort),
            article: words.article,
        };
        bar_row(&self.bench, &self.spec.id, &named)
    }

    /// THE REQUEST THE TOOL HOLDS NOW: the faces or edges picked, the numbers its fields read (a formula of the
    /// document's names worked out here, as the section reads no names), its switches. What Enter asks, and what the
    /// preview reads the cut from, by the one reading of the section ([`crate::cuts::cut_asked`]).
    fn drafted_request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let picks: Vec<SlotPut> =
            state.values(&self.chain).iter().map(|value| SlotPut { slot: self.chain.clone(), value: *value }).collect();
        if picks.is_empty() {
            return Draft::Waiting(Wanted::Slot(self.chain.clone()));
        }
        // a field not worked out yet (a derived one before the first preview) is left out: the reading takes its
        // default, the depth down to the chain, the step half the cutter, the stepover 0.4 of it
        let values = self
            .spec
            .fields
            .iter()
            .filter_map(|spec| {
                let number = usual::field_number(state, &spec.key, read)?;
                Some(FieldSet { field: spec.key.clone(), input: ValueInput::Literal(number) })
            })
            .collect();
        let switches = self
            .spec
            .switches
            .iter()
            .map(|spec| SwitchIs { key: spec.key.clone(), is: state.lit(&spec.key) })
            .collect();
        // reopened on a cut, it changes that cut, named in its slot; else it makes one
        let mut picks = picks;
        let op = match reopened::<OperationId>(state.editing).and_then(put_of) {
            Some(named) => {
                picks.push(named);
                self.change.clone()
            }
            None => self.add.clone(),
        };
        Draft::Ready(Product::Section(SectionRequest {
            bench: self.bench.clone(),
            op,
            choices: Vec::new(),
            switches,
            values,
            picks,
        }))
    }

    /// THE CUT THE TOOL HOLDS NOW, read off the section: what the preview draws. `Ok(None)` while the request waits
    /// for a pick; the refusal of a request that names no cut.
    fn drafted(&self, state: &ToolState, read: &ToolRead<'_>) -> Result<Option<Drafted>, Refusal> {
        let Draft::Ready(Product::Section(request)) = self.drafted_request(state, read) else { return Ok(None) };
        let held = held_in(read.doc, &self.section)?;
        let chain_read = ChainRead { doc: read.doc, facts: read.facts, section: &held, code: &self.section };
        let asked = cut_asked(&request, chain_read, self.sort)?;
        Ok(Some(Drafted { asked, held }))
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
        value: FieldValue::Own(length_spec()),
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
    let first = Cutter::DEFAULT.size.diameter.mm;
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

/// A cut the tool holds, with the data of the section it reads against.
struct Drafted {
    asked: CutAsked,
    held: CamSection,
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

/// The spec of a length of the tool: above 0 up to a metre.
fn length_spec() -> ValueSpec {
    // the range is a constant of this tool and always makes a range; were it to fail, the field would take any number
    // (the range of a parameter) and the section's check would refuse what the toolpath does not take
    let range = Range::new(tol::WELD.mm..=MOST_LENGTH).unwrap_or(qymcad_ops::param_spec().range);
    ValueSpec { quantity: Quantity::Length, range, number: NumberKind::Real, zero: ZeroRule::Refused }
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
        let drafted = match self.drafted(state, read) {
            Ok(Some(drafted)) => drafted,
            Ok(None) => return Derived::default(),
            Err(refusal) => return Derived { says: vec![Notice::of(&refusal)], ..Derived::default() },
        };
        let Drafted { asked, held } = drafted;
        let op = asked.operation();
        let mut derived = Derived::default();
        let laid = held.setup(asked.setup).and_then(|setup| held.measured(setup).ok());
        let chain = op.chain();
        let placed = held.part(chain.part).map(|part| part.placed);
        if let Some(laid) = laid
            && let Some(placed) = placed
        {
            let plane = chain.plane.moved(placed);
            let middle = chain.contour().ok().and_then(|contour| contour.centroid());
            let centre = middle.map_or(plane.origin, |at| placed.point(chain.plane.lift(at)));
            let to_chain = laid.stock.max.z - plane.origin.z;
            let diameter = op.cutter().size.diameter.mm;
            derived.defaults = vec![
                FieldSet { field: self.depth.clone(), input: ValueInput::Literal(to_chain) },
                FieldSet { field: self.step.clone(), input: ValueInput::Literal(op.cutter().radius().mm) },
            ];
            if self.sort == OperationSort::Pocket {
                let stepover = diameter * qymcad_cam::PocketRecord::STEPOVER_SHARE;
                derived.defaults.push(FieldSet { field: self.stepover.clone(), input: ValueInput::Literal(stepover) });
            }
            let bottom = laid.stock.max.z + op.heights().bottom.offset.mm;
            derived.handles = vec![HandlePlace {
                handle: self.depth_arrow.clone(),
                at: Point3 { z: bottom, ..centre },
                dir: Unit3::Z.reversed(),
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

    /// The cut held, made as one request on the section; nothing while its path is refused, which the plate says.
    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let refused = |refusal| Draft::Refused(DraftRefusal { refusal, at: InputRef::Whole });
        match self.drafted(state, read) {
            Ok(Some(drafted)) => match path_in_world(&drafted.asked.operation(), &drafted.held) {
                Ok(_) => self.drafted_request(state, read),
                Err(refusal) => refused(refusal),
            },
            Ok(None) => self.drafted_request(state, read),
            Err(refusal) => refused(refusal),
        }
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    /// The cut made, the tool is put down: one cut of this chain is what was asked.
    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    /// REOPENED ON A CUT, its row of the plan double-clicked: the edges of its chain in the slot, its depth (where one
    /// was typed), cutter and step in their fields, the stepover of a pocket, the side of a contour switched; Enter
    /// changes it as one step.
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let ReopenTarget::AddOn(item) = *target else { return Err(target.gone()) };
        let section = held_in(read.doc, &self.section)?;
        let op = record_of::<OperationId>(item)
            .and_then(|named| section.operation(named.id))
            .ok_or_else(|| target.gone())?;
        let mut state = usual::reopen_state(&self.spec, read.settings);
        state.editing = Editing::AddOn(item);
        let chain = op.chain();
        let copy = copy_item(&self.section, chain.part);
        let edges = chain.edges.iter().map(|edge| {
            let sub = SubRef::on(ElementOf::Laid(copy), TopoKind::Edge, edge.name);
            SlotValue::Item(Picked { item: ItemRef::Laid(copy), sub: Some(sub) })
        });
        state.slots.insert(self.chain.clone(), SlotFill::of(edges.collect()));
        let kept = |number: f64| FieldEntry::of_input(&ValueInput::Literal(number), FieldOrigin::Reopened);
        state.fields.insert(self.diameter.clone(), kept(op.cutter().size.diameter.mm));
        let HeightAt { from, offset } = op.heights().bottom;
        if from == HeightFrom::StockTop {
            state.fields.insert(self.depth.clone(), kept(-offset.mm));
        }
        match &op.kind {
            OperationKind::Contour(record) => {
                state.fields.insert(self.step.clone(), kept(record.step_down.mm));
                let inside = if record.side == ContourSide::Inside { Lit::On } else { Lit::Off };
                state.switches.insert(self.inside.clone(), inside);
            }
            OperationKind::Pocket(record) => {
                state.fields.insert(self.step.clone(), kept(record.step_down.mm));
                state.fields.insert(self.stepover.clone(), kept(record.stepover.mm));
            }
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
        Some(Refusal::said(qymcad_phrase::Phrase::new(missed), qymcad_doc::RefusalPlace::Whole))
    }
}

/// A length the contract types: 5 mm, a cut deeper than the 2 mm down to the chain and a cutter of 5 mm.
const TYPICAL: Length = Length::mm(5.0);
/// A stepover the contract types: 2 mm, under the radius of the cutter of 6 mm and of one of 5 mm.
const TYPICAL_STEPOVER: Length = Length::mm(2.0);
/// How long Apply may take: one step of the document's section, held to the budget of "Set up".
const APPLY: std::time::Duration = std::time::Duration::from_secs(10);
/// How long one frame may take.
const FRAME: std::time::Duration = std::time::Duration::from_millis(2000);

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
                    let typical = if spec.key == self.stepover { TYPICAL_STEPOVER } else { TYPICAL };
                    FieldCase { field: spec.key.clone(), typical: typical.mm, outcome: made.clone() }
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
            undo: Some(builtin(CamStep::AddCut(self.sort).name())),
            undo_steps: 1,
            kernel_refusal: None,
            upstream: None,
            dependency: None,
            contexts: vec![ContextCase { context: ContextKind::RootPart, outcome: ModeOutcome::Builds(made) }],
            curves: Vec::new(),
            budget: Budget { apply: APPLY, frame: FRAME },
            skips: Vec::new(),
        })
    }
}
