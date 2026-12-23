//! What the three tool groups of the workbench share. The one job owned here: a helper two groups need is written
//! once: the code of the workbench and the ids of its tools, a name of a spec checked, the refusals every sketch tool
//! says in the same words, the wish of a slot over the sheet, the point of the sheet a click stands at, the request
//! that sets a value a record keeps, the "ref." of a value an item keeps, the dimension that holds the size of a round
//! curve, and the pieces of a contract every sketch tool fills alike.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use qymcad_doc::{
    ConstraintKind, ConstraintRec, DimMode, EntityKind, EntityRec, Id, Refusal, RefusalPlace, RoundSize,
    SketchItemValue, SketchPointRec, SketchRec, Store, ValueInput, ValueKey,
};
use qymcad_math::Point2;
use qymcad_math::work::{WorkKind, did};
use qymcad_ops::{Batch, BatchStep, OpRequest, SetValue, StepDoes, ValueOp};
use qymcad_phrase::{Arg, Key, Phrase, Tone, key};
use qymcad_pick::{EmptyPlace, Hit, PickScope, PlaceKind, SketchHit, SketchKind, WantKind, Wants};
use qymcad_tool::{
    Aim, Budget, CodeError, Draft, FieldKey, OpKind, Outcome, Pick, Product, ProductKind, ProductSet, RefusalKind,
    SheetPoint, SketchOutcome, SlotKey, SlotValue, SwitchKey, ToolId, ToolRead, ToolSpec, ToolStart, ToolState, Wanted,
    WorkbenchId, WrongAim,
};

pub(crate) use qymcad_tool::usual::{Referable, lit_of, lock_switched, mode_of, stored_key, when_existing};

use crate::names::SketchTool;
use qymcad_tool::kit::{self, KitFault};
pub(crate) use qymcad_tool::kit::{choice, fixture, hinted};

/// The code of the workbench: its id, the area its keys act in, the code of its settings record, the bench of every
/// one of its tools.
pub(crate) const BENCH: &str = "sketch";

/// The code of the auto-constraints switch of the workbench's path bar: the bench declares it, every drawing tool
/// reads it before it lays the ties of what it draws.
pub(crate) const AUTO_CONSTRAINTS: &str = "auto-constraints";
/// The code of construction: what a drawing tool draws is a construction aid, one mode of the sketch.
pub(crate) const CONSTRUCTION: &str = "construction";

/// The code of the "show constraints" switch of the workbench's path bar: the bench declares it, the badges of the
/// open sketch read it once when they are laid ([`crate::SketchBadges::lay`]).
pub(crate) const SHOW_CONSTRAINTS: &str = "show-constraints";
/// The code of the "show dimensions" switch of the sketch: the bench declares it, the dimensions of the open sketch
/// read it once when they are laid ([`crate::SketchDims::lay`]).
pub(crate) const SHOW_DIMENSIONS: &str = "show-dimensions";
/// The switch of the sketch that puts the bodies behind it aside.
pub(crate) const SHOW_BODIES: &str = qymcad_tool::SKETCH_BODIES_SWITCH;
/// The path switch that shows the other sketches of the part while a sketch is open; off, only the open one stands.
pub(crate) const SHOW_SKETCHES: &str = "show-sketches";

/// A name of the workbench checked: a literal that is no code is a fault of the program, said when it is listed.
pub(crate) fn named<T>(text: &'static str, make: impl Fn(&str) -> Result<T, CodeError>) -> Result<T, KitFault> {
    make(text).map_err(KitFault::from)
}

/// The id of the workbench.
pub(crate) fn bench_id() -> Result<WorkbenchId, KitFault> {
    kit::bench_id(BENCH)
}

/// The id of a tool of the workbench, as its command row and every stored name spell it.
pub(crate) fn tool_id(tool: SketchTool) -> Result<ToolId, KitFault> {
    kit::tool_id(&bench_id()?, tool.code())
}

/// Whether a point of `sketch` is held where it stands by something of its own: a point of the sketch's frame, or a
/// point pinned by a fix (a pin carries no coordinates: it holds the point where it is).
pub(crate) fn pinned(sketch: &SketchRec, point: Id<SketchPointRec>) -> bool {
    sketch.frame.holds(point)
        || sketch.constraints.iter().any(|c| matches!(c.kind, ConstraintKind::Fixed { point: p } if p == point))
}

/// A refusal of the person's request said in these words, about the tool as a whole.
pub(crate) fn said(phrase: Phrase) -> Refusal {
    Refusal::said(phrase, RefusalPlace::Whole)
}

/// Words of information said by a tool of the sketch: what a step came to, what Esc let go, the hint of a tool.
pub(crate) fn told(phrase: Phrase) -> qymcad_notice::Notice {
    qymcad_notice::Notice { tone: Tone::Info, phrase }
}

/// What a drawing or a dimension tool says when Esc or Close puts it down.
pub(crate) fn tool_put_down() -> qymcad_notice::Notice {
    told(Phrase::new(key!("in-tool-released")))
}

/// The words on the plate with the hint of a tool first, the one its released bar held while it was taken anew
/// (the hint of a tool stands on the plate); a tool reopened on a record says no hint of a take.
pub(crate) fn hint_first(
    state: &ToolState,
    hint: Key,
    mut says: Vec<qymcad_notice::Notice>,
) -> Vec<qymcad_notice::Notice> {
    if state.editing == qymcad_tool::Editing::New {
        says.insert(0, told(Phrase::new(hint)));
    }
    says
}

pub(crate) use qymcad_tool::usual::{pick_not_taken, pointer_on_sheet, reopens_no_record, sheet_point_at};

/// The sketch open for editing, or the refusal of a sketch tool taken outside one.
pub(crate) fn open_sketch(read: &ToolRead<'_>) -> Result<Id<SketchRec>, Refusal> {
    read.sketch.ok_or_else(|| said(Phrase::new(key!("sk-tool-outside-sketch"))))
}

/// THE START OF A SKETCH TOOL that takes what was selected and asks nothing more: refused outside an open sketch
/// ([`open_sketch`]), else in hand with the selection ([`qymcad_tool::usual::start_from_selection`]).
///
/// # Errors
///
/// `sk-tool-outside-sketch` when no sketch is open.
pub(crate) fn start_in_sketch(spec: &ToolSpec, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
    open_sketch(read)?;
    Ok(qymcad_tool::usual::start_from_selection(spec, start))
}

/// Whether a slot takes a click on empty sheet as a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EmptySheet {
    /// It does.
    Taken,
    /// It does not.
    Refused,
}

/// The wish of a slot over the sheet of the open sketch: these kinds of what is drawn, and a click on empty sheet as a
/// place when `place` says so.
pub(crate) fn sheet_wants(kinds: &[SketchKind], place: EmptySheet) -> Wants {
    let mut wants: Vec<WantKind> = kinds.iter().map(|kind| WantKind::Sketch(*kind)).collect();
    if place == EmptySheet::Taken {
        wants.push(WantKind::Place(PlaceKind::Sheet));
    }
    Wants { kinds: wants, scope: PickScope::InContext }
}

/// The point of the open sketch's sheet a click stands at, snapped to what the picker found under it, and what it
/// stood on: a point of the sketch where the point stands; a place on a curve, the middle of a line, a quadrant, a
/// crossing of two curves or a node of the grid where the picker put it; the
/// pointer itself over an axis or a size
/// caption; a click on empty sheet at its place. `None` for a click on a text, a note, a dimension or a badge, on
/// another sketch, or off the sheet.
pub(crate) fn sheet_point(pick: &Pick, sketch: &SketchRec) -> Option<SheetPoint> {
    match pick.on {
        Hit::Place { place: EmptyPlace::Sheet { sketch: on, at } } if on == sketch.id => {
            Some(SheetPoint { sketch: sketch.id, at, on: None })
        }
        Hit::Sketch { sketch: on, hit } if on == sketch.id => {
            let at = sheet_point_at(hit, pick.at, |id| sketch.point_at(id))?;
            Some(SheetPoint { sketch: sketch.id, at, on: Some(hit) })
        }
        Hit::Place { .. }
        | Hit::Sketch { .. }
        | Hit::Face { .. }
        | Hit::Edge { .. }
        | Hit::Corner { .. }
        | Hit::Body { .. }
        | Hit::Plane { .. }
        | Hit::Axis { .. }
        | Hit::DatumPoint { .. }
        | Hit::Contour { .. }
        | Hit::Glyph { .. }
        | Hit::Handle { .. }
        | Hit::Row { .. } => None,
    }
}

/// The curve a held value names: a curve selected, or clicked at a place on it or on its size caption.
pub(crate) fn curve_of(value: &SlotValue) -> Option<Id<EntityRec>> {
    if let Some(curve) = value.sketch_curve() {
        return Some(curve);
    }
    match value {
        SlotValue::Sheet(SheetPoint { on: Some(SketchHit::SizeCaption(curve)), .. }) => Some(*curve),
        SlotValue::Item(_) | SlotValue::Sheet(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_) => {
            None
        }
    }
}

/// THE CURVES A TOOL THAT CARRIES GEOMETRY TAKES: the curves `values` name, and every curve of a rectangle, a polygon
/// or a slot one of them belongs to:
/// a click on one side of a rectangle carried that side alone, and a turn of it was a turn of one line out
/// of a shape held square.
pub(crate) fn whole_figures(values: &[SlotValue], sketch: &SketchRec) -> Vec<Id<EntityRec>> {
    let mut out = curves(values);
    let picked = out.clone();
    for figure in sketch.figures.iter().filter(|f| f.curves.iter().any(|curve| picked.contains(curve))) {
        out.extend(figure.curves.iter().filter(|curve| !picked.contains(curve)));
    }
    out
}

/// The curves the values of a slot name, in the order picked, each once.
pub(crate) fn curves(values: &[SlotValue]) -> Vec<Id<EntityRec>> {
    let mut out = Vec::new();
    for curve in values.iter().filter_map(curve_of) {
        if !out.contains(&curve) {
            out.push(curve);
        }
    }
    out
}

/// Where the first point of the sheet a slot holds stands, in sketch units.
pub(crate) fn place_in(state: &ToolState, slot: &SlotKey) -> Option<Point2> {
    match state.values(slot).first() {
        Some(SlotValue::Sheet(point)) => Some(point.at),
        Some(SlotValue::Item(_) | SlotValue::Plane(_) | SlotValue::Axis(_) | SlotValue::Space(_)) | None => None,
    }
}

/// The budget of every sketch tool: a change of a sketch is solved, not built by the kernel, so an Apply is held to
/// the 10 s and a frame to the 2000 ms the sketch tools were held to.
pub(crate) const BUDGET: Budget = Budget { apply: Duration::from_secs(10), frame: Duration::from_millis(2000) };

/// A click on the empty sheet, as a contract names it among the wrong clicks: a miss, no fault - the tool says no
/// refusal of a pick and changes nothing ([`RefusalKind::Missed`]).
pub(crate) fn missed_at(at: Point2) -> WrongAim {
    WrongAim { aim: Aim::Sheet(at), refused: RefusalKind::Missed }
}

/// What the open sketch holds, counted, as a contract expects it; every kind not named is none.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Counted {
    /// Points.
    pub(crate) points: u32,
    /// Lines.
    pub(crate) lines: u32,
    /// Arcs.
    pub(crate) arcs: u32,
    /// Circles.
    pub(crate) circles: u32,
    /// Ellipses.
    pub(crate) ellipses: u32,
    /// Splines.
    pub(crate) splines: u32,
    /// Notes.
    pub(crate) notes: u32,
    /// Constraints, when the contract counts them.
    pub(crate) constraints: Option<u32>,
    /// The lengths of the lines summed, mm, when the contract measures them.
    pub(crate) line_length: Option<f64>,
}

impl Counted {
    /// The counts as the outcome of an Apply.
    pub(crate) fn outcome(self) -> Outcome {
        Outcome::Sketch(SketchOutcome {
            points: self.points,
            lines: self.lines,
            arcs: self.arcs,
            circles: self.circles,
            ellipses: self.ellipses,
            splines: self.splines,
            notes: self.notes,
            constraints: self.constraints,
            line_length: self.line_length,
        })
    }
}

/// What a tool of the sketch makes when it both lays and edits: a request of the sketch (a shape drawn, a dimension
/// laid, a figure resized, a text written anew), or the value of what it reopened set, a draft at a time.
///
/// # Errors
///
/// [`KitFault::Products`]: the two kinds are literals of this crate, so the fault is the program's.
pub(crate) fn sketch_or_value() -> Result<ProductKind, KitFault> {
    ProductSet::of(vec![ProductKind::Operation(OpKind::Sketch), ProductKind::Operation(OpKind::Value)])
        .map(ProductKind::Several)
        .map_err(|fault| KitFault::Products { fault })
}

/// The request that sets the value held under `key` to what is typed: a size in the box of a shape, the value of a
/// dimension reopened, the size of a curve a dimension holds already.
pub(crate) fn set_value(key: ValueKey, input: &ValueInput) -> OpRequest {
    OpRequest::Value(ValueOp::SetValue(SetValue { key, input: input.clone() }))
}

/// The request that sets what `field` of `spec` holds in the record the tool edits, as typed: the key of the value
/// is found by the one rule of the operations from a record and a field ([`usual::value_key`]). `None` while the tool
/// edits no record that keeps that value, or the field reads nothing.
pub(crate) fn set_stored(
    spec: &ToolSpec,
    state: &ToolState,
    read: &ToolRead<'_>,
    field: &FieldKey,
) -> Option<OpRequest> {
    Some(set_value(stored_key(spec, state, read, field)?, state.input(field)?))
}

/// The value of an item the field `field` of the record edited stands for; `None` for a field of another value.
pub(crate) fn item_of(
    spec: &ToolSpec,
    state: &ToolState,
    read: &ToolRead<'_>,
    field: &FieldKey,
) -> Option<SketchItemValue> {
    if let Some(ValueKey::SketchItem(at)) = stored_key(spec, state, read, field) { Some(at) } else { None }
}

/// A dimension holding the size of a round curve: which, how it measures the curve, and whether it drives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct HeldRound {
    /// The dimension.
    pub(crate) constraint: Id<ConstraintRec>,
    /// Radius or diameter.
    pub(crate) size: RoundSize,
    /// Driving, or a reference that shows what it measures.
    pub(crate) mode: DimMode,
}

/// The dimensions of the sketch that hold the size of the round curve about `centre`, in the order the sketch holds
/// them: what the box of a circle edits, what the radius tool sets instead of laying a second size, what equal on two
/// circles makes a reference.
pub(crate) fn round_dimensions(sketch: &SketchRec, centre: Id<SketchPointRec>) -> impl Iterator<Item = HeldRound> + '_ {
    sketch.constraints.iter().filter_map(move |c| match (&c.kind, &c.dimension) {
        (ConstraintKind::Diameter { centre: at, size }, Some(dimension)) if *at == centre => {
            Some(HeldRound { constraint: c.id, size: *size, mode: dimension.mode })
        }
        (_, _) => None,
    })
}

/// THE NAMES OF THE CURVES OF A SKETCH: each its kind and its number among the curves of its kind, in the order the
/// sketch holds them, and the curve each point is of, the first holding it. Counted
/// once for a sketch: counted for each curve named, the list of the 1 089 constraints of the sample of the report,
/// each naming its curves, took 0.38 s of every frame of the test build.
#[derive(Debug)]
pub(crate) struct CurveNames {
    /// The curves named: another value of the store is counted anew.
    of: Store<EntityRec>,
    numbers: HashMap<Id<EntityRec>, CurveNumber>,
    owners: HashMap<Id<SketchPointRec>, Id<EntityRec>>,
}

/// A curve's kind and its number among the curves of its kind, from 1.
#[derive(Clone, Copy, Debug)]
struct CurveNumber {
    kind: Key,
    n: i64,
}

impl CurveNames {
    /// The names of the curves of `sketch`.
    pub(crate) fn of(sketch: &SketchRec) -> CurveNames {
        let mut counted: HashMap<Key, i64> = HashMap::new();
        let mut numbers = HashMap::new();
        let mut owners = HashMap::new();
        for entity in sketch.entities.iter() {
            let kind = kind_key(&entity.kind);
            let n = counted.entry(kind).or_insert(0);
            *n = n.saturating_add(1);
            numbers.insert(entity.id, CurveNumber { kind, n: *n });
            for point in entity.kind.points() {
                owners.entry(point).or_insert(entity.id);
            }
        }
        did(WorkKind::RecordWalked, sketch.entities.len());
        CurveNames { of: sketch.entities.clone(), numbers, owners }
    }

    /// The name of `entity`.
    pub(crate) fn name(&self, entity: Id<EntityRec>) -> Option<Phrase> {
        let CurveNumber { kind, n } = *self.numbers.get(&entity)?;
        Some(
            Phrase::new(key!("ent-named"))
                .with("what", Arg::Phrase(Box::new(Phrase::new(kind))))
                .with("n", Arg::Count(n)),
        )
    }

    /// The first curve holding `point`.
    pub(crate) fn owner(&self, point: Id<SketchPointRec>) -> Option<Id<EntityRec>> {
        self.owners.get(&point).copied()
    }
}

/// The word of a curve's kind.
fn kind_key(kind: &EntityKind) -> Key {
    match kind {
        EntityKind::Line(_) => key!("ent-line"),
        EntityKind::Arc(_) => key!("ent-arc"),
        EntityKind::Circle { .. } => key!("ent-circle"),
        EntityKind::Ellipse { .. } => key!("ent-ellipse"),
        EntityKind::Spline { .. } => key!("ent-spline"),
    }
}

/// The draft of the steps a box makes: waiting for a value at `first` while nothing was changed, the one request of
/// a single step, a batch of more - one undo step either way. The box of a shape and the box of a dimension fold
/// their steps by it.
pub(crate) fn steps_draft(mut steps: Vec<BatchStep>, first: &FieldKey) -> Draft {
    let waiting = Draft::Waiting(Wanted::Field(first.clone()));
    if steps.len() > 1 {
        return Draft::Ready(Product::Operation(Box::new(OpRequest::Batch(Batch { steps }))));
    }
    match steps.pop().map(|step| step.does) {
        Some(StepDoes::Request(request)) => Draft::Ready(Product::Operation(Box::new(request))),
        Some(StepDoes::MadeValue(_) | StepDoes::OnMade(_)) | None => waiting,
    }
}

/// THE SWITCH `code` OF THE PATH BAR OF THE SKETCH, as a ref: what a row sets and what a button shows the light of.
///
/// # Errors
/// A fault of the kit for a code that is no code.
pub(crate) fn path_switch(code: &str) -> Result<qymcad_tool::PathSwitchRef, KitFault> {
    Ok(qymcad_tool::PathSwitchRef { bench: bench_id()?, key: SwitchKey::new(code)? })
}

/// What a point slot of a drawing tool takes: a point, a curve, the middle of a line, a quadrant, a crossing of two
/// curves, a node of the grid, an axis of the sheet, and the empty sheet - the places the shared snap finds.
pub(crate) fn point_wants() -> Wants {
    let kinds = [
        SketchKind::Point,
        SketchKind::Curve,
        SketchKind::Midpoint,
        SketchKind::Quadrant,
        SketchKind::Crossing,
        SketchKind::GridNode,
        SketchKind::Axis,
    ];
    sheet_wants(&kinds, EmptySheet::Taken)
}

/// How many sketches the names are kept of: the one open, and a closed one whose card stands beside it.
const NAMES_KEPT: usize = 2;

/// The names of the curves of the sketches shown, kept while their curves stand ([`CurveNames`]).
#[derive(Debug, Default)]
pub(crate) struct NamesKept {
    kept: Mutex<Vec<Arc<CurveNames>>>,
}

impl NamesKept {
    /// The names of the curves of `sketch`: counted now, or those counted while its curves were these.
    pub(crate) fn of(&self, sketch: &SketchRec) -> Arc<CurveNames> {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(names) = kept.iter().find(|names| names.of.shares(&sketch.entities)) {
            return Arc::clone(names);
        }
        let names = Arc::new(CurveNames::of(sketch));
        if kept.len() >= NAMES_KEPT {
            kept.remove(0);
        }
        kept.push(Arc::clone(&names));
        names
    }
}
