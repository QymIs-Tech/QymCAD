//! The tool "Lay part": the copy of a part selected before the command is taken at once, the move gizmo in the middle
//! of its box - two arrows that move it along the table, a ring that turns it about its upright line, two that tip it
//! over onto another side - with their fields at them. With nothing selected the tool waits for a click on a copy. The
//! copy and its outline go with the handles live; Enter lays it there as one step, Esc lets it go. Each copy is laid
//! on its own: parts cut from one sheet are set side by side as the person wants them. The one job owned here: the tool, its spec, its command, its contract,
//! and the reading of its request ([`lay_asked`]).

use qymcad_cam::{CamRefusal, CamSection, ImportedPart, Lay, LayAsk, PartCopyId, PartExtent, TablePlace};
use qymcad_doc::{Axis3, Refusal, ValueInput};
use qymcad_math::{Angle, Length, Point3, Rotation3, Unit3, Vec3, XyzTurns};
use qymcad_ops::PlacementField;
use qymcad_phrase::key;
use qymcad_pick::{PickScope, WantKind, Wants};
use qymcad_raster::{Dash, OverDepth, Overlay, OverlayList, OverlayRole, Space, Stroke};
use qymcad_tool::kit::{KitFault, builtin};
use qymcad_tool::{
    After, AfterApply, Aim, Back, BoxLayout, BoxPlace, CommandRow, Condition, Derived, Draft, Ends, FieldCase,
    FieldDefault, FieldSet, FieldValue, Flow, Follow, FrameHooks, GizmoFrame, GizmoMoves, HitAnswer, IconId, Made,
    MoveGizmo, Naming, Need, OpCode, Outcome, Pick, PressAnswer, PressKey, PreviewKind, Product, ProductKind,
    RefusalKind, Remember, ReopenTarget, Reset, SectionOutcome, SectionRequest, Shown, SlotFill, SlotKey, SlotPut,
    SlotSpec, TakenBy, Takes, TakesBefore, Tool, ToolContract, ToolRead, ToolSpec, ToolStart, ToolState, Wanted,
    WorkbenchId, WrongAim, gizmo_typical, usual,
};
use qymcad_tool::{ContextCase, ContextKind, ModeOutcome, ProductSet};

use crate::command::{BarCommand, CamGroup, CommandHead, bar_row};
use crate::kept::OwnSection;
use crate::laid::{CopiesRead, copy_hit, copy_item, whole_copies};
use crate::named::picks_in;
use crate::section::{CamStep, told, typed};
use crate::setups::{SetupSaid, picked_copy, place_number, place_spec, placed_asked};
use crate::sketch_rows::KINDS;

/// The code of the tool and of its command.
pub(crate) const TOOL: &str = "lay-part";
/// The head of its command.
pub(crate) const HEAD: CommandHead = CommandHead {
    code: TOOL,
    word: key!("cam-lay-part"),
    icon: IconId::PartMoveBody,
    article: "machining/01-bring-in",
};
/// The slot of the copy laid.
const PART: &str = "part";
/// The width of the outline drawn where the copy will lie, points.
const OUTLINE_WIDTH: f64 = 2.0;

/// The tool.
pub(crate) struct LayTool {
    spec: ToolSpec,
    bench: WorkbenchId,
    part: SlotKey,
    /// The two arrows and the three rings of the move, with their fields.
    gizmo: MoveGizmo,
    op: OpCode,
    section: OwnSection,
}

impl LayTool {
    /// The tool of the workbench `bench`.
    ///
    /// # Errors
    ///
    /// A code of the tool, its slot, fields, handles or operation is no code: a fault of this crate's own data.
    pub(crate) fn new(bench: &WorkbenchId, section: &OwnSection) -> Result<LayTool, KitFault> {
        let part = SlotKey::new(PART)?;
        let gizmo = MoveGizmo::on_table()?;
        let op = OpCode::new(CamStep::LayPart.code())?;
        let spec = ToolSpec {
            id: qymcad_tool::kit::tool_id(bench, TOOL)?,
            head: HEAD.tool_head()?,
            flow: Flow::Command,
            modes: Vec::new(),
            switches: Vec::new(),
            presses: Vec::new(),
            slots: vec![part_slot(&part)],
            fields: gizmo.fields(&moves(&part)),
            handles: gizmo.handles(),
            ends: Ends::ApplyCancel,
            after_apply: AfterApply::Continue,
            // fields that say where the copy stands already make nothing
            product: ProductKind::Several(ProductSet::of(vec![
                ProductKind::Section(op.clone()),
                ProductKind::Nothing,
            ])?),
            reopens: Vec::new(),
            remembers: Remember::Nothing,
            box_place: BoxPlace::ByPicks,
            preview: PreviewKind::InputsOnly,
            layout: BoxLayout::default(),
        };
        Ok(LayTool { spec, bench: bench.clone(), part, gizmo, op, section: section.clone() })
    }

    /// THE REQUEST THE TOOL HOLDS NOW: the copy picked and the numbers its fields hold - where it is to stand; `None`
    /// while nothing is picked. A field that holds no number is left out, the copy staying where it stands along it.
    fn request_of(&self, state: &ToolState, read: &ToolRead<'_>) -> Option<SectionRequest> {
        let picks: Vec<SlotPut> =
            state.values(&self.part).iter().map(|value| SlotPut { slot: self.part.clone(), value: *value }).collect();
        if picks.is_empty() {
            return None;
        }
        let values = self
            .gizmo
            .numbers()
            .iter()
            .filter_map(|one| {
                let number = usual::field_number(state, &one.field, read)?;
                Some(FieldSet { field: one.field.clone(), input: ValueInput::Literal(number) })
            })
            .collect();
        Some(SectionRequest {
            bench: self.bench.clone(),
            op: self.op.clone(),
            choices: Vec::new(),
            switches: Vec::new(),
            values,
            words: Vec::new(),
            picks,
        })
    }

    /// The copy picked, as it stands now, and how the request of the fields lays it from there ([`lay_asked`]);
    /// `None` while nothing is picked or the request does not read.
    fn picked(&self, state: &ToolState, read: &ToolRead<'_>) -> Option<Picking> {
        let request = self.request_of(state, read)?;
        let section = self.section.held_in(read.doc).ok()?;
        let LayAsk { part, lay } = lay_asked(&request, &self.section, &section).ok()?;
        let held = section.part(part)?.clone();
        Some(Picking { part, now: standing(&held), held, lay })
    }

    /// The request of the tool for Enter; fields that say where the copy stands already move nothing and make no step.
    fn drafted_request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        let Some(request) = self.request_of(state, read) else {
            return Draft::Waiting(Wanted::Slot(self.part.clone()));
        };
        if self.picked(state, read).is_some_and(|picking| picking.lay.is_still()) {
            return usual::makes_nothing(&self.spec, state);
        }
        Draft::Ready(Product::Section(request))
    }
}

/// The slot of the copy: a copy laid on the table is picked whole; what was selected before the command is taken at
/// once.
fn part_slot(part: &SlotKey) -> SlotSpec {
    SlotSpec {
        key: part.clone(),
        ask: builtin(key!("cam-lay-part-ask")),
        readout: builtin(key!("opt-selected-n")),
        wants: Wants { kinds: vec![WantKind::Body, WantKind::Laid], scope: PickScope::AnyVisible },
        rows: KINDS.to_vec(),
        takes: Takes::One,
        need: Need::Required,
        before: TakesBefore::FromSelection,
        reset: Reset::Offered,
        shown: Shown::Always,
        picks: Shown::Always,
    }
}

/// What the gizmo moves: where the copy stands on the table - the middle of its box along X and Y, its tip over about X
/// and Y, and its turn - each showing where it stands now until something is typed or dragged.
fn moves(part: &SlotKey) -> GizmoMoves {
    GizmoMoves {
        value: |number| FieldValue::Own(place_spec(number)),
        naming: Naming::Plain,
        shown: Shown::When(Condition::Filled(part.clone())),
        default: FieldDefault::Derived,
    }
}

/// THE LAYING A REQUEST OF THE TOOL ASKS: the copy it picks laid where its fields say it stands - the middle of its
/// box along X and Y, in `held`, and its whole turn from the way it stood in the CAD as three turns about X, then Y,
/// then Z of the table ([`whole_turns`]) - each number not said where it stands now: tipped about X and Y
/// ([`ImportedPart::tip_to`]), then turned about its upright line.
///
/// # Errors
///
/// The pick is no copy of a part held, or a number is a formula over names.
pub(crate) fn lay_asked(request: &SectionRequest, own: &OwnSection, held: &CamSection) -> Result<LayAsk, Refusal> {
    let pick = picks_in(request, PART).into_iter().next();
    let part = pick.as_ref().and_then(|value| picked_copy(value, own)).ok_or_else(|| told(&SetupSaid::PickNoCopy))?;
    let copy = held.part(part).ok_or_else(|| told(&SetupSaid::PickNoCopy))?;
    let now = standing(copy);
    let asked = placed_asked(request, now, &CamRefusal::PlaceOutOfRange)?;
    let whole = whole_turns(copy);
    let tipped = |axis, kept: Angle| -> Result<Angle, Refusal> {
        let field = qymcad_tool::placement_code(PlacementField::Turn(axis));
        Ok(typed(request, field, &CamRefusal::PlaceOutOfRange)?.map_or(kept, Angle::degrees))
    };
    let x = tipped(Axis3::X, whole.x)?;
    let y = tipped(Axis3::Y, whole.y)?;
    let tip = copy.tip_to(Rotation3::from_turns(XyzTurns { x, y, z: Angle::ZERO }));
    Ok(LayAsk { part, lay: Relaid { now, asked, tip, turned: copy.turned }.lay() })
}

/// THE WHOLE TURN OF `copy` FROM THE WAY IT STOOD IN THE CAD, as three turns about X, then Y, then Z of the table: its
/// tip, then its turn about its upright line - the turns its fields show and its rings turn
/// ([`Rotation3::from_turns`]).
fn whole_turns(copy: &ImportedPart) -> XyzTurns {
    Rotation3::about(Unit3::Z, copy.turned).after(copy.tipped).turns()
}

/// The number of the field `which` while nothing is typed in it: where the copy `held` stands now ([`place_number`]),
/// its turns about X and Y in degrees as [`whole_turns`] reads them.
fn shown_number(held: &ImportedPart, now: TablePlace, which: PlacementField) -> f64 {
    let whole = whole_turns(held);
    match which {
        PlacementField::Turn(Axis3::X) => whole.x.to_degrees(),
        PlacementField::Turn(Axis3::Y) => whole.y.to_degrees(),
        PlacementField::Turn(Axis3::Z) | PlacementField::Shift(Axis3::X | Axis3::Y | Axis3::Z) => {
            place_number(now, which)
        }
    }
}

/// WHERE A COPY STANDS NOW, as the fields of the tool show it: the middle of its box on the table, and its turn about
/// Z of its whole turn ([`whole_turns`]) the short way round.
fn standing(copy: &ImportedPart) -> TablePlace {
    let middle = copy.middle();
    TablePlace { x: Length::mm(middle.x), y: Length::mm(middle.y), turn: whole_turns(copy).z.signed() }
}

/// A copy laid from where it stands to where it is asked to stand.
#[derive(Clone, Copy)]
struct Relaid {
    now: TablePlace,
    asked: TablePlace,
    /// The tip onto another side, about the axes of the table, from the side it lies on now.
    tip: Rotation3,
    /// How far it is turned about its upright line now ([`ImportedPart::turned`]).
    turned: Angle,
}

impl Relaid {
    /// The move and the turns that bring it there: tipped over onto the side asked, its middle moved by the
    /// difference, turned about the upright line through that middle until it is turned as far as asked.
    fn lay(self) -> Lay {
        let by = Vec3 { x: self.asked.x.mm - self.now.x.mm, y: self.asked.y.mm - self.now.y.mm, z: 0.0 };
        Lay { by, turn: Angle::radians(self.asked.turn.to_radians() - self.turned.to_radians()), tip: self.tip }
    }
}

/// The copy picked as it stands now, where that is, and how it is laid.
struct Picking {
    part: PartCopyId,
    held: ImportedPart,
    now: TablePlace,
    lay: Lay,
}

impl Tool for LayTool {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// What was selected before the command is taken at once: the first copy of it, whole.
    fn start(&self, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        let mut state = usual::start_from_selection(&self.spec, start);
        whole_copies(&mut state, &self.part, CopiesRead { doc: read.doc, own: &self.section });
        if let Some(first) = state.values(&self.part).first().copied() {
            state.slots.insert(self.part.clone(), SlotFill::of(vec![first]));
        }
        Ok(state)
    }

    /// A copy of a part brought in goes into the slot; anything else laid there (a stock, a clamp) is refused.
    fn hit(&self, state: &ToolState, pick: &Pick, read: &ToolRead<'_>) -> HitAnswer {
        copy_hit(&self.spec, state, pick, CopiesRead { doc: read.doc, own: &self.section })
    }

    fn pressed(&self, _state: &ToolState, _press: &PressKey, _read: &ToolRead<'_>) -> PressAnswer {
        PressAnswer::Pass
    }

    fn pointer(&self, _state: &ToolState, _at: &Pick, _read: &ToolRead<'_>) -> Follow {
        Follow::Nothing
    }

    /// The live preview: the copy carried where it will lie and its outline there, at its top; the arrows and the rings
    /// in the middle of its box there, along the axes of the table.
    fn derive(&self, state: &ToolState, read: &ToolRead<'_>) -> Derived {
        let Some(Picking { part, held, now, lay }) = self.picked(state, read) else { return Derived::default() };
        let defaults = self
            .gizmo
            .numbers()
            .iter()
            .map(|one| FieldSet {
                field: one.field.clone(),
                input: ValueInput::Literal(shown_number(&held, now, one.number)),
            })
            .collect();
        let laid = held.laid(lay);
        let PartExtent::Measured(span) = laid.extent else { return Derived::default() };
        let mut points: Vec<Point3> =
            laid.outline.iter().map(|at| Point3 { x: at.x, y: at.y, z: span.max.z }).collect();
        if points.is_empty() {
            points =
                [span.min, Point3 { x: span.max.x, ..span.min }, Point3 { x: span.max.x, y: span.max.y, ..span.min }]
                    .into_iter()
                    .chain(std::iter::once(Point3 { y: span.max.y, ..span.min }))
                    .map(|at| Point3 { z: span.max.z, ..at })
                    .collect();
        }
        if let Some(first) = points.first().copied() {
            points.push(first);
        }
        let stroke = Stroke { width: OUTLINE_WIDTH, dash: Dash::Solid, depth: OverDepth::OnTop };
        let outline = Overlay::Lines { space: Space::World, points, role: OverlayRole::Preview, stroke };
        let middle = span.centre();
        // the arrows stand along the axes of the table whatever the turn: the move is along them, and an arrow turned
        // with the part drove it across the way it was dragged
        let handles = self.gizmo.placed(GizmoFrame { at: middle, axes: Rotation3::IDENTITY });
        // the copy goes with its handles before Enter, drawn by the scene carried from where it stands to where it
        // will lie, as a body the move gizmo drags in the Part
        // drawn as `by.then(world)` with the world where it stands: `by` then the placement held is the one laid
        let by = laid.placed.then(held.placed.inverse());
        let item = qymcad_doc::ItemRef::Laid(copy_item(&self.section, part));
        let carried = vec![qymcad_scene::Carried { item, by }];
        Derived { defaults, inputs: OverlayList::default().with(outline), handles, carried, ..Derived::default() }
    }

    /// The copy laid, as one request on the section.
    fn request(&self, state: &ToolState, read: &ToolRead<'_>) -> Draft {
        self.drafted_request(state, read)
    }

    fn back(&self, state: &ToolState) -> Back {
        usual::release_every_pick(&self.spec, state)
    }

    /// The copy laid, the tool stays on it, its fields given back to it: they show where it stands now, and the next
    /// number typed lays it from there.
    fn after(&self, state: &ToolState, _applied: &Made, _read: &ToolRead<'_>) -> After {
        let mut next = state.clone();
        next.fields.clear();
        After::Continue(Box::new(next))
    }

    /// Nothing reopens it: a copy laid is laid again by a new take.
    fn reopen(&self, target: &ReopenTarget, _read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
        Err(target.gone())
    }

    fn hooks(&self) -> Option<&dyn FrameHooks> {
        Some(self)
    }
}

impl FrameHooks for LayTool {
    /// A click on nothing is refused in words, the tool staying in hand.
    fn missed(&self, _state: &ToolState) -> Option<Refusal> {
        Some(Refusal::said(qymcad_phrase::Phrase::new(key!("cam-lay-part-missed")), qymcad_doc::RefusalPlace::Whole))
    }
}

impl crate::command::Offered for LayTool {
    /// The command that takes the tool: on the bar of the Machining, beside the setup.
    ///
    /// # Errors
    ///
    /// A code of the command is no code.
    fn command(&self) -> Result<CommandRow, KitFault> {
        bar_row(&self.spec, &BarCommand { head: HEAD, hint: key!("cam-lay-part-hint"), group: CamGroup::Prepare })
    }

    /// THE CONTRACT of the tool: on the block brought into the Machining, a click on its copy and Enter leave it where
    /// it stands, no step made; a place or a turn typed lays it again - the section rewritten, no side file more; a
    /// click on nothing is a miss.
    ///
    /// # Errors
    ///
    /// The code of the fixture is no code.
    fn contract(&self) -> Result<ToolContract, KitFault> {
        let made = Outcome::Section(SectionOutcome { code: crate::CODE.to_owned(), sides: 1, records: 1 });
        Ok(ToolContract {
            tool: self.spec.id.clone(),
            taken: TakenBy::Command,
            fixture: qymcad_tool::kit::fixture("block-in-machining")?,
            fixtures: Vec::new(),
            picks: vec![Aim::Face(crate::setup_tool::CLEAR_OF_BALLS)],
            wrong: vec![WrongAim { aim: Aim::Space(crate::setup_tool::ABOVE_THE_TABLE), refused: RefusalKind::Missed }],
            typical: self
                .gizmo
                .numbers()
                .iter()
                .map(|one| FieldCase {
                    field: one.field.clone(),
                    typical: gizmo_typical(one.number),
                    outcome: made.clone(),
                })
                .collect(),
            items: Vec::new(),
            sequences: Vec::new(),
            reopened: Vec::new(),
            words: Vec::new(),
            modes: Vec::new(),
            switches: Vec::new(),
            // the copy picked and nothing given moves nothing and makes no step
            result: Outcome::Unchanged,
            node: None,
            undo: None,
            undo_steps: 0,
            kernel_refusal: None,
            upstream: None,
            dependency: None,
            contexts: vec![ContextCase {
                context: ContextKind::RootPart,
                outcome: ModeOutcome::Builds(Outcome::Unchanged),
            }],
            curves: Vec::new(),
            budget: crate::tool_parts::CONTRACT_BUDGET,
            skips: Vec::new(),
        })
    }
}
