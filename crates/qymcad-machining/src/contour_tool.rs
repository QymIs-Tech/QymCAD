//! The tool "Contour": the cutter run outside or inside a closed chain on a copy of a part - a flat face of the copy
//! (its outer loop) or edges that close into one loop - level by level, down from the top of the stock of the part's
//! setup. What was selected before the command is taken at once; with nothing selected the tool waits for a click on
//! a face or an edge of a copy. The depth stands at an arrow down at the chain, the cutter's diameter and the step down
//! in the box beside it, the side on the bar. The path is drawn before Enter as the path is computed
//! ([`qymcad_cam::contour_path`]); a path refused is said in words and Enter makes nothing. The one job owned here: the
//! tool, its spec and its command; what it makes is a request on the Machining's section, read by
//! [`crate::contours`].

use qymcad_cam::{CamSection, ContourSide, HeightFrom, OperationId, OperationKind, PathInput, contour_path};
use qymcad_doc::{ElementOf, ItemRef, Refusal, TopoKind, ValueInput};
use qymcad_math::{Length, Point3, Unit3, tol};
use qymcad_notice::Notice;
use qymcad_phrase::key;
use qymcad_pick::{PickScope, WantKind, Wants};
use qymcad_raster::{Dash, OverDepth, Overlay, OverlayList, OverlayRole, Space, Stroke};
use qymcad_select::{Picked, SubRef};
use qymcad_tool::kit::{KitFault, builtin, head};
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxLayout, BoxPlace, Budget, CommandRow, Condition, ContextCase, ContextKind,
    Derived, Draft, DraftRefusal, Drives, Editing, Ends, FieldAnchor, FieldCase, FieldDefault, FieldEntry, FieldKey,
    FieldOrigin, FieldSet, FieldSpec, FieldValue, Flow, Follow, FrameHooks, HandleItem, HandleKey, HandleKind,
    HandlePlace, HandleRate, HandleSpec, HitAnswer, IconId, InputRef, Lit, Made, ModeOutcome, Naming, Need, OpCode,
    Outcome, Pick, PressAnswer, PressKey, PreviewKind, Product, ProductKind, ProductSet, RefusalKind, Remember,
    ReopenTarget, Reopens, Reset, SectionCode, SectionOutcome, SectionRequest, Shown, SlotFill, SlotKey, SlotPut,
    SlotSpec, SlotValue, SwitchCase, SwitchIs, SwitchKey, SwitchLook, SwitchSpec, TakenBy, Takes, TakesBefore, Tool,
    ToolContract, ToolRead, ToolSpec, ToolStart, ToolState, Wanted, WorkbenchId, WrongAim, usual,
};
use qymcad_toolpath::RunKind;
use qymcad_value::{NumberKind, Quantity, Range, ValueSpec, ZeroRule};

use crate::chain::ChainRead;
use crate::command::{BarCommand, bar_row};
use crate::contours::{CHAIN, ContourAsked, DEPTH, DIAMETER, INSIDE, STEP, contour_asked};
use crate::laid::copy_item;
use crate::named::{kind_of, put_of, record_of, reopened};
use crate::section::{CamStep, held_in};

/// The code of the tool and of its command.
pub(crate) const TOOL: &str = "contour";
/// The arrow down at the chain that drives the depth.
const DEPTH_ARROW: &str = "depth-arrow";
/// The width of the lines of the path drawn, points: a line of a sketch at rest, so the path reads beside the edges.
const PATH_LINE: f64 = 1.5;
/// The dash of a rapid, points: the rapids of a path read apart from its cuts as a broken line.
const RAPID_DASH: f64 = 4.0;
/// The cutter of a first contour, mm: the common end mill of a router.
const FIRST_DIAMETER: f64 = 6.0;
/// The most a length of the tool takes, mm: a metre, past any part of a router's table.
const MOST_LENGTH: f64 = 1000.0;

/// The tool.
pub(crate) struct ContourTool {
    spec: ToolSpec,
    bench: WorkbenchId,
    chain: SlotKey,
    depth: FieldKey,
    diameter: FieldKey,
    step: FieldKey,
    inside: SwitchKey,
    depth_arrow: HandleKey,
    add: OpCode,
    change: OpCode,
    section: SectionCode,
}

impl ContourTool {
    /// The tool of the workbench `bench`.
    ///
    /// # Errors
    ///
    /// A code of the tool, its slot, fields, switch, handle or operation is no code: a fault of this crate's own data.
    pub(crate) fn new(bench: &WorkbenchId) -> Result<ContourTool, KitFault> {
        let chain = SlotKey::new(CHAIN)?;
        let depth = FieldKey::new(DEPTH)?;
        let diameter = FieldKey::new(DIAMETER)?;
        let step = FieldKey::new(STEP)?;
        let inside = SwitchKey::new(INSIDE)?;
        let depth_arrow = HandleKey::new(DEPTH_ARROW)?;
        let add = OpCode::new(CamStep::AddContour.code())?;
        let change = OpCode::new(CamStep::ChangeContour.code())?;
        let field = |key: &FieldKey, caption, default, anchor| FieldSpec {
            key: key.clone(),
            caption: builtin(caption),
            value: FieldValue::Own(length_spec()),
            default,
            anchor,
            naming: Naming::Plain,
            shown: Shown::When(Condition::Filled(chain.clone())),
        };
        let spec = ToolSpec {
            id: qymcad_tool::kit::tool_id(bench, TOOL)?,
            head: head(key!("cam-contour"), IconId::MachiningContour, "machining/03-contour")?,
            flow: Flow::Command,
            modes: Vec::new(),
            switches: vec![SwitchSpec {
                key: inside.clone(),
                word: builtin(key!("cam-contour-inside")),
                default: Lit::Off,
                shown: Shown::Always,
                hint: Some(builtin(key!("cam-contour-inside-hint"))),
                look: SwitchLook::Tick,
            }],
            presses: Vec::new(),
            slots: vec![chain_slot(&chain)],
            fields: vec![
                // down from the top of the stock to the chain, until the person types another depth
                field(
                    &depth,
                    key!("cam-contour-depth"),
                    FieldDefault::Derived,
                    FieldAnchor::AtHandle(depth_arrow.clone()),
                ),
                // the cutter of the last contour comes back on the next
                field(
                    &diameter,
                    key!("cam-cutter-diameter"),
                    FieldDefault::Kept { first: FIRST_DIAMETER },
                    FieldAnchor::InBox,
                ),
                // half the diameter, until the person types another step
                field(&step, key!("cam-step-down"), FieldDefault::Derived, FieldAnchor::InBox),
            ],
            handles: vec![HandleSpec::of_command(&depth_arrow, HandleKind::Arrow, Drives::Field(depth.clone()))],
            ends: Ends::ApplyCancel,
            after_apply: AfterApply::Fresh,
            product: ProductKind::Several(ProductSet::of(vec![
                ProductKind::Section(add.clone()),
                ProductKind::Section(change.clone()),
            ])?),
            // a contour reopened by a double click on its row of the plan
            reopens: vec![Reopens::AddOn(kind_of::<OperationId>())],
            remembers: Remember::ModesAndFields,
            box_place: BoxPlace::ByPicks,
            preview: PreviewKind::InputsOnly,
            layout: BoxLayout::default(),
        };
        let section = SectionCode::new(crate::CODE)?;
        Ok(ContourTool {
            spec,
            bench: bench.clone(),
            chain,
            depth,
            diameter,
            step,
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
        let named = BarCommand {
            code: TOOL,
            name: key!("cam-contour"),
            hint: key!("cam-contour-hint"),
            icon: IconId::MachiningContour,
            article: "machining/03-contour",
        };
        bar_row(&self.bench, &self.spec.id, &named)
    }

    /// THE REQUEST THE TOOL HOLDS NOW: the faces or edges picked, the numbers the fields read (a formula of the
    /// document's names worked out here, as the section reads no names), the side switched. What Enter asks, and what
    /// the preview reads the contour from, by the one reading of the section ([`crate::contours::contour_asked`]).
    fn drafted_request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let picks: Vec<SlotPut> =
            state.values(&self.chain).iter().map(|value| SlotPut { slot: self.chain.clone(), value: *value }).collect();
        if picks.is_empty() {
            return Draft::Waiting(Wanted::Slot(self.chain.clone()));
        }
        // a field not worked out yet (a derived one before the first preview) is left out: the reading takes its
        // default, the depth down to the chain and the step half the cutter
        let values = [&self.depth, &self.diameter, &self.step]
            .into_iter()
            .filter_map(|field| {
                let number = usual::field_number(state, field, read)?;
                Some(FieldSet { field: field.clone(), input: ValueInput::Literal(number) })
            })
            .collect();
        let switches = vec![SwitchIs { key: self.inside.clone(), is: state.lit(&self.inside) }];
        // reopened on a contour, it changes that contour, named in its slot; else it makes one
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

    /// THE CONTOUR THE TOOL HOLDS NOW, read off the section: what the preview draws. `Ok(None)` while the request
    /// waits for a pick; the refusal of a request that names no contour.
    fn drafted(&self, state: &ToolState, read: &ToolRead<'_>) -> Result<Option<Drafted>, Refusal> {
        let Draft::Ready(Product::Section(request)) = self.drafted_request(state, read) else { return Ok(None) };
        let held = held_in(read.doc, &self.section)?;
        let chain_read = ChainRead { doc: read.doc, facts: read.facts, section: &held, code: &self.section };
        let asked = contour_asked(&request, chain_read)?;
        Ok(Some(Drafted { asked, held }))
    }
}

/// A contour the tool holds, with the data of the section it reads against.
struct Drafted {
    asked: ContourAsked,
    held: CamSection,
}

/// The slot of the chain: a flat face of a copy or its edges; what was selected before the command is taken at once.
fn chain_slot(chain: &SlotKey) -> SlotSpec {
    SlotSpec {
        key: chain.clone(),
        ask: builtin(key!("cam-contour-ask")),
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

/// The look of a run of a path: its role by its kind, the rapids dashed, hidden where the part stands in front.
fn run_look(kind: RunKind) -> RunLook {
    let solid = Stroke { width: PATH_LINE, dash: Dash::Solid, depth: OverDepth::Hidden };
    match kind {
        RunKind::Cut => RunLook { role: OverlayRole::PathCut, stroke: solid },
        RunKind::Rapid => RunLook {
            role: OverlayRole::PathRapid,
            stroke: Stroke { dash: Dash::Dashed { length: RAPID_DASH }, ..solid },
        },
        RunKind::Lead => RunLook { role: OverlayRole::PathLead, stroke: solid },
        RunKind::Plunge => RunLook { role: OverlayRole::PathPlunge, stroke: solid },
    }
}

/// How a run of a path is drawn.
#[derive(Clone, Copy, Debug)]
struct RunLook {
    /// Its colour by role.
    role: OverlayRole,
    /// Its line.
    stroke: Stroke,
}

/// THE PATH OF A CONTOUR as the section holds its setup and its part ([`contour_path`]): the one computing of it for
/// the preview, the view at rest and the program written.
///
/// # Errors
///
/// The setup or the part is gone, the setup does not measure, the path is refused.
pub(crate) fn path_of(asked: &ContourAsked, held: &CamSection) -> Result<qymcad_cam::PathOf, Refusal> {
    let told = |refusal: qymcad_cam::CamRefusal| crate::section::told(&refusal);
    let setup = asked.setup;
    let setup = held.setup(setup).ok_or_else(|| told(qymcad_cam::CamRefusal::NoSuchSetup { setup }))?;
    let laid = held.measured(setup).map_err(told)?;
    let part = held.part(asked.record.chain.part).ok_or_else(|| told(qymcad_cam::CamRefusal::ChainNotOfCopy))?;
    contour_path(PathInput { contour: &asked.record, setup: laid, part }).map_err(told)
}

/// THE PATH OF A CONTOUR LAID IN THE WORLD: every run of the path computed ([`contour_path`]) drawn by the toolpath's
/// one drawing, its points carried from the frame of the setup to the world by the setup's zero - the preview of the
/// tool and the path of an operation at rest drawn alike. The refusal of a path that is not computed.
pub(crate) fn path_in_world(asked: &ContourAsked, held: &CamSection) -> Result<Vec<Overlay>, Refusal> {
    let path = path_of(asked, held)?;
    let zero = path.zero.to_vec();
    Ok(path
        .toolpath
        .drawn(tol::SAG_MAX)
        .into_iter()
        .map(|run| {
            let look = run_look(run.kind);
            let points = run.points.into_iter().map(|p| p + zero).collect();
            Overlay::Lines { space: Space::World, points, role: look.role, stroke: look.stroke }
        })
        .collect())
}

impl Tool for ContourTool {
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
    /// its tip at the bottom of the cut. A contour or a path refused is said in words on the plate.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let drafted = match self.drafted(state, read) {
            Ok(Some(drafted)) => drafted,
            Ok(None) => return Derived::default(),
            Err(refusal) => return Derived { says: vec![Notice::of(&refusal)], ..Derived::default() },
        };
        let Drafted { asked, held } = drafted;
        let mut derived = Derived::default();
        let laid = held.setup(asked.setup).and_then(|setup| held.measured(setup).ok());
        let placed = held.part(asked.record.chain.part).map(|part| part.placed);
        if let Some(laid) = laid
            && let Some(placed) = placed
        {
            let chain = &asked.record.chain;
            let plane = chain.plane.moved(placed);
            let middle = chain.contour().ok().and_then(|contour| contour.centroid());
            let centre = middle.map_or(plane.origin, |at| placed.point(chain.plane.lift(at)));
            let to_chain = laid.stock.max.z - plane.origin.z;
            let diameter = asked.record.cutter.size.diameter.mm;
            derived.defaults = vec![
                FieldSet { field: self.depth.clone(), input: ValueInput::Literal(to_chain) },
                FieldSet { field: self.step.clone(), input: ValueInput::Literal(diameter / 2.0) },
            ];
            let bottom = laid.stock.max.z + asked.record.heights.bottom.offset.mm;
            derived.handles = vec![HandlePlace {
                handle: self.depth_arrow.clone(),
                at: Point3 { z: bottom, ..centre },
                dir: Unit3::Z.reversed(),
                rate: HandleRate::AsDragged,
                item: HandleItem::Whole,
            }];
        }
        match path_in_world(&asked, &held) {
            Ok(lines) => derived.inputs = lines.into_iter().fold(OverlayList::default(), OverlayList::with),
            Err(refusal) => derived.says.push(Notice::of(&refusal)),
        }
        derived
    }

    /// The contour held, made as one request on the section; nothing while its path is refused, which the plate says.
    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let refused = |refusal| Draft::Refused(DraftRefusal { refusal, at: InputRef::Whole });
        match self.drafted(state, read) {
            Ok(Some(drafted)) => match path_in_world(&drafted.asked, &drafted.held) {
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

    /// The contour made, the tool is put down: one contour of this chain is what was asked.
    fn after(&self, _state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        After::PutDown
    }

    /// REOPENED ON A CONTOUR, its row of the plan double-clicked: the edges of its chain in the slot, its depth (where
    /// one was typed), cutter and step in their fields, its side switched; Enter changes it as one step.
    fn reopen(&self, target: &ReopenTarget, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let ReopenTarget::AddOn(item) = *target else { return Err(target.gone()) };
        let section = held_in(read.doc, &self.section)?;
        let op = record_of::<OperationId>(item).and_then(|id| section.operation(id)).ok_or_else(|| target.gone())?;
        let OperationKind::Contour(record) = &op.kind;
        let mut state = usual::reopen_state(&self.spec, read.settings);
        state.editing = Editing::AddOn(item);
        let copy = copy_item(&self.section, record.chain.part);
        let edges = record.chain.edges.iter().map(|edge| {
            let sub = SubRef::on(ElementOf::Laid(copy), TopoKind::Edge, edge.name);
            SlotValue::Item(Picked { item: ItemRef::Laid(copy), sub: Some(sub) })
        });
        state.slots.insert(self.chain.clone(), SlotFill::of(edges.collect()));
        let kept = |number: f64| FieldEntry::of_input(&ValueInput::Literal(number), FieldOrigin::Reopened);
        state.fields.insert(self.diameter.clone(), kept(record.cutter.size.diameter.mm));
        state.fields.insert(self.step.clone(), kept(record.step_down.mm));
        if record.heights.bottom.from == HeightFrom::StockTop {
            state.fields.insert(self.depth.clone(), kept(-record.heights.bottom.offset.mm));
        }
        let inside = if record.side == ContourSide::Inside { Lit::On } else { Lit::Off };
        state.switches.insert(self.inside.clone(), inside);
        Ok(state)
    }

    fn hooks(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for ContourTool {
    /// A click on nothing is refused in words, the tool staying in hand.
    fn missed(&self, _state: &ToolState) -> Option<Refusal> {
        Some(Refusal::said(qymcad_phrase::Phrase::new(key!("cam-contour-missed")), qymcad_doc::RefusalPlace::Whole))
    }
}

/// A length the contract types: 5 mm, a cut deeper than the 2 mm down to the chain and a cutter of 5 mm.
const TYPICAL: Length = Length::mm(5.0);
/// How long Apply may take: one step of the document's section, held to the budget of "Set up".
const APPLY: std::time::Duration = std::time::Duration::from_secs(10);
/// How long one frame may take.
const FRAME: std::time::Duration = std::time::Duration::from_millis(2000);

impl ContourTool {
    /// THE CONTRACT of the tool: on the block on its setup, a click on the top of its copy makes a contour of its
    /// outline - one record more in the section, no side file more, one step named "Contour"; a click on nothing is a
    /// miss; a depth, a cutter and a step typed make it as well, and so does the side switched inside.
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
            typical: [&self.depth, &self.diameter, &self.step]
                .into_iter()
                .map(|field| FieldCase { field: field.clone(), typical: TYPICAL.mm, outcome: made.clone() })
                .collect(),
            items: Vec::new(),
            sequences: Vec::new(),
            reopened: Vec::new(),
            words: Vec::new(),
            modes: Vec::new(),
            switches: vec![SwitchCase {
                switch: SwitchIs { key: self.inside.clone(), is: Lit::On },
                mode: None,
                outcome: ModeOutcome::Builds(made.clone()),
            }],
            result: made.clone(),
            node: None,
            undo: Some(builtin(key!("cam-step-contour"))),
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
