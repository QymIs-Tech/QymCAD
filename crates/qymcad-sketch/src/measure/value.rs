//! What every dimension tool of the group shares: the value field, the reference switch, the draft of a dimension laid
//! on the sketch's own geometry or of the value of one reopened, and the value the field offers before anything is
//! typed. The one job owned here: a dimension is laid, kept as a
//! reference or set again by one set of rules, whichever tool lays it.

use qymcad_doc::{AnyId, ConstraintKind, DimMode, DimensionKind, DimensionValue, InputSlot, RoundSize, ValueInput};
use qymcad_math::Point2;
use qymcad_notice::Notice;
use qymcad_ops::{
    AddDimension, BatchStep, DimStanding, HeldSize, OpRequest, SetDimMode, SketchOp, StepDoes, dimension_misfit,
    dimension_standing,
};
use qymcad_phrase::{Arg, Phrase, Tone, key};
use qymcad_tool::{
    BoxCell, BoxField, BoxLayout, BoxRow, BoxSection, BoxUndo, Condition, Derived, Draft, EditingKind, FactKey,
    FieldAnchor, FieldDefault, FieldKey, FieldSet, FieldSpec, FieldValue, HitAnswer, Lit, NameReach, Naming, OpField,
    Product, Shown, SlotKey, SlotValue, SwitchKey, SwitchSpec, ToolRead, ToolSpec, ToolState, Wanted,
};

use super::geometry;
use super::shared::{Sheet, builtin, note};
use crate::common::{set_stored, steps_draft};

/// The field of the value of a dimension of `kind`: its range is the operation's declaration of that kind, its default
/// what the sketch measures, a name may be given with it.
pub(super) fn value_field(key: FieldKey, kind: DimensionKind, at: SlotKey) -> FieldSpec {
    FieldSpec {
        key,
        caption: builtin(caption_of(kind)),
        value: FieldValue::Op(OpField::Dimension(kind)),
        default: FieldDefault::Derived,
        anchor: FieldAnchor::AtSlot(at),
        naming: Naming::Nameable(NameReach::Number),
        shown: Shown::Always,
    }
}

/// The caption of the value of a dimension in its box, as the dimension is named: an angle by its word, a round size
/// by its word, every length a dimension, an edge distance by its short word.
fn caption_of(kind: DimensionKind) -> qymcad_phrase::Key {
    match kind {
        DimensionKind::Angle | DimensionKind::AngleLines => key!("sk-angle"),
        DimensionKind::Diameter => key!("sk-diameter"),
        DimensionKind::EdgeDistance => key!("sk-tangent-short"),
        DimensionKind::Distance
        | DimensionKind::DistancePL
        | DimensionKind::CurveDistance
        | DimensionKind::ArcLength => key!("sk-dim"),
    }
}

/// THE VALUE OF A DIMENSION LAID NEW SHOWS ONCE ITS LABEL IS PUT - the click that put it a fact of the tool (`put`),
/// the label following the pointer before it - and at once on a dimension reopened: the released box of a length
/// opened only after the click that put the label (`dims.rs`, "place it and go straight into typing the value"), so
/// that click lands on the sheet and the box never stands where the label is put. Reported behaviour: the box of a
/// width stood 1 to 22 mm under the side picked and caught the click that put the label below it, the width standing
/// on its line.
pub(super) fn after_label(put: &FactKey) -> Shown {
    Shown::When(Condition::Any(vec![Condition::Editing(EditingKind::Existing), Condition::Fact(put.clone())]))
}

/// Shown while the tool lays a new dimension, hidden on a dimension reopened: what it measures stays.
pub(super) fn new_only() -> Shown {
    Shown::When(Condition::Editing(EditingKind::New))
}

/// The switch that lays the dimension as a reference: it shows what it measures, "(50.0)", and holds nothing. On a
/// dimension reopened it stands as the dimension does and switches it.
pub(super) fn reference_switch(key: SwitchKey) -> SwitchSpec {
    SwitchSpec {
        look: qymcad_tool::SwitchLook::Tick,
        key,
        word: builtin(key!("sk-ref-short")),
        default: Lit::Off,
        shown: Shown::Always,
        hint: None,
    }
}

/// The mode of the dimension `record` is, when it is one.
pub(super) fn held_mode(record: AnyId, read: &ToolRead<'_>) -> Option<DimMode> {
    let AnyId::Constraint(constraint) = record else { return None };
    let sketch = read.doc.sketch(read.doc.sketch_of(record)?)?;
    Some(sketch.constraints.get(constraint)?.dimension.as_ref()?.mode)
}

/// The "ref." of a dimension reopened set as the dimension stands: on for a reference.
pub(super) fn read_reference(state: &mut ToolState, reference: &SwitchKey, read: &ToolRead<'_>) {
    let Some(record) = state.editing.record() else { return };
    let lit = match held_mode(record, read) {
        Some(DimMode::Driven) => Lit::On,
        Some(DimMode::Driving) | None => Lit::Off,
    };
    state.switches.insert(reference.clone(), lit);
}

/// THE BOX OF A DIMENSION: each value a row of its own, its "ref." switch beside its name - on, the value is laid as a
/// reference and shows in brackets in the place of its field - as the released box of a dimension laid it, not on the
/// bar.
pub(super) fn reference_layout(values: &[&FieldKey], reference: &SwitchKey) -> BoxLayout {
    let row = |key: &&FieldKey| BoxRow {
        caption: None,
        cells: vec![BoxCell::Field(BoxField { key: (*key).clone(), tag: None, reference: Some(reference.clone()) })],
    };
    BoxLayout { sections: vec![BoxSection::plain(values.iter().map(row).collect())], foot: Vec::new() }
}

/// A dimension the picks make: what it measures and where its label is put.
pub(super) struct Laid {
    /// What it measures.
    pub(super) kind: ConstraintKind,
    /// Where its label is put, when a place was clicked.
    pub(super) place: Option<Point2>,
}

/// The spec, fields and switch of a dimension tool by which the draft is made.
pub(super) struct ValueKeys<'k> {
    /// The spec of the tool, whose value field names the value a dimension reopened keeps.
    pub(super) spec: &'k ToolSpec,
    /// The value field.
    pub(super) value: &'k FieldKey,
    /// The reference switch.
    pub(super) reference: &'k SwitchKey,
    /// The size the sign of a round dimension reopened shows ([`super::sign::RoundSign`]): the dimension is switched
    /// to it when it measures the other; `None` for a dimension with no sign.
    pub(super) round: Option<RoundSize>,
    /// The switch of the edges of a gap between circles ([`super::gap::GapEdges`]); `None` for a tool with none.
    pub(super) gap: Option<&'k super::gap::GapEdges>,
}

/// On a dimension reopened, the request that sets its value, found by the one rule from the record and the field
/// ([`set_stored`]); `None` for a tool that lays a new one.
pub(super) fn edited(keys: &ValueKeys<'_>, state: &ToolState, read: &ToolRead<'_>) -> Option<Draft> {
    let record @ AnyId::Constraint(constraint) = state.editing.record()? else { return None };
    let mode = mode_of(state, keys.reference, Repeat::No);
    let at = || Some(InputSlot { code: keys.value.code().clone() });
    let mut steps = Vec::new();
    // the size the sign shows, switched first: the value typed is of that size
    let dimension = DimensionValue { sketch: read.doc.sketch_of(record)?, constraint };
    steps.extend(super::sign::switch_step(dimension, keys.round, keys.value, read));
    // the edges of a gap turned first too: the value typed is measured at the edges asked
    steps.extend(keys.gap.and_then(|gap| gap.step(state, dimension, keys.value, read)));
    // a reference shows what it measures: no value is set into it
    if mode == DimMode::Driving
        && let Some(request) = set_stored(keys.spec, state, read, keys.value)
    {
        steps.push(BatchStep { at: at(), does: StepDoes::Request(request) });
    }
    if let (Some(held), Some(sketch)) = (held_mode(record, read), read.doc.sketch_of(record))
        && held != mode
    {
        let switched = OpRequest::Sketch(SketchOp::SetDriven(SetDimMode { sketch, constraint, mode }));
        steps.push(BatchStep { at: at(), does: StepDoes::Request(switched) });
    }
    Some(steps_draft(steps, keys.value))
}

/// The draft of a request.
pub(super) fn ready(request: OpRequest) -> Draft {
    Draft::Ready(Product::Operation(Box::new(request)))
}

/// The mode a new dimension is laid in: a reference when the switch says so or when it repeats one held, else
/// driving.
pub(super) fn mode_of(state: &ToolState, reference: &SwitchKey, repeat: Repeat) -> DimMode {
    match (state.lit(reference), repeat) {
        (Lit::On, Repeat::No | Repeat::Yes) | (Lit::Off, Repeat::Yes) => DimMode::Driven,
        (Lit::Off, Repeat::No) => DimMode::Driving,
    }
}

/// Whether a dimension repeats one the sketch holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Repeat {
    /// It does: it is laid as a reference.
    Yes,
    /// It does not.
    No,
}

impl Repeat {
    /// Whether a dimension of `kind` laid on the sketch would repeat one the sketch holds: the same measure of the
    /// same points ([`Sheet::holds_kind`], the one reading of a repeat). A repeat holds nothing the first does not, so
    /// it is laid as a reference showing what it measures; a dimension held by the others otherwise is found so by the
    /// rank the operation judges it by ([`qymcad_ops::HeldSize::Reference`]).
    pub(super) fn of(sheet: Sheet<'_>, kind: &ConstraintKind) -> Repeat {
        if sheet.holds_kind(kind) { Repeat::Yes } else { Repeat::No }
    }
}

/// The draft of a dimension tool: on a dimension reopened, its value set; else the dimension the picks make, laid
/// driving or as a reference by the switch (or as a reference when it repeats one held), its label where it was put.
pub(super) fn dimension_draft(
    state: &ToolState,
    read: &ToolRead<'_>,
    keys: &ValueKeys<'_>,
    laid: Result<Laid, Wanted>,
) -> Draft {
    if let Some(draft) = edited(keys, state, read) {
        return draft;
    }
    let laid = match laid {
        Ok(laid) => laid,
        Err(wanted) => return Draft::Waiting(wanted),
    };
    let Some(sheet) = Sheet::open(read) else { return Draft::Waiting(Wanted::Field(keys.value.clone())) };
    let Some(input) = state.input(keys.value) else { return Draft::Waiting(Wanted::Field(keys.value.clone())) };
    // A DIMENSION THE OTHERS HOLD AS IT STANDS IS A REFERENCE, whatever is typed: the released tool made it one at
    // the pick, measuring the geometry (`finish_dim`, `auto_driven`), and a number typed into a reference drove
    // nothing; laid driving at the number typed it would argue with what holds it
    let measured = geometry::measured(sheet, &laid.kind);
    let at_measured = measured.map(|number| standing_of(read, sheet, &laid, &ValueInput::Literal(number)));
    let held = measured.filter(|_| at_measured == Some(DimStanding::Reference));
    let repeat = if held.is_some() { Repeat::Yes } else { Repeat::of(sheet, &laid.kind) };
    let mode = mode_of(state, keys.reference, repeat);
    // A NUMBER PAST WHAT THE SKETCH REACHES IS ROLLED BACK: a dimension the others do not hold, which drives the sketch
    // as it measures, is laid at what it measures when the number typed leaves the sketch unsolved - the released tool
    // laid it at the pick and took a value that did not solve back (`solve_or_roll_back`, `sk-dim-incompatible`)
    let drives = mode == DimMode::Driving && at_measured == Some(DimStanding::Driving);
    let rolled_back = measured.filter(|_| drives && past_reach(read, sheet, &laid, input));
    let value = held.or(rolled_back).map_or_else(|| input.clone(), ValueInput::Literal);
    let label = geometry::label(sheet, &laid.kind, laid.place);
    ready(OpRequest::Sketch(SketchOp::Dimension(AddDimension {
        sketch: sheet.rec().id,
        kind: laid.kind,
        value,
        mode,
        label,
        name: None,
        // a dimension the sketch holds already, by the rank of its rows and not only a repeat, is kept as a
        // reference showing what it measures, as the dimension tool always kept one
        if_held: HeldSize::Reference,
    })))
}

/// The note on the plate of a dimension that repeats one held: it is laid as a reference, its value agreeing.
pub(super) fn repeat_note() -> Notice {
    note(Phrase::new(key!("sk-redundant-n")).with("n", Arg::Count(1)))
}

/// What every tool of a dimension declares to the frame alike, over what it worked out: Esc and Close say the tool was
/// put down, and Undo with its box up is meant for the dimension, not the text of its field.
pub(super) fn as_a_dimension(derived: Derived) -> Derived {
    Derived { said_cancelled: Some(crate::common::tool_put_down()), box_undo: BoxUndo::TakesTheBox, ..derived }
}

/// What the field of a dimension tool offers before anything is typed: what the dimension the picks make measures;
/// and on the plate, that it is laid as a reference when it repeats one held, or when the other constraints hold what
/// it measures already - by the rank of the rows of the sketch with it laid, the one judgement its write lays it by
/// ([`qymcad_ops::dimension_standing`] over the read's trials), so the note stands before Apply and not only after.
/// A dimension that argues with the others as it measures is laid all the same; `conflict`, the words of the tool for
/// it, is said once on the status line as a refusal while the picks make it, as the released tool said it at the pick
/// (`sk-length-conflict`, `sk-dim-conflict`, `sk-angle-conflict`), and again when it is applied. `None`: the tool says
/// no conflict (the released radius tool said none). A number typed past what the sketch reaches on one that drives
/// it as it measures is rolled back at Apply and the misfit said (`sk-dim-incompatible`), by every tool.
pub(super) fn measured_default(read: &ToolRead<'_>, state: &ToolState, measuring: Measuring<'_>) -> Derived {
    let Measuring { value, laid, conflict } = measuring;
    let Some(sheet) = Sheet::open(read) else { return Derived::default() };
    let number = laid.and_then(|laid| geometry::measured(sheet, &laid.kind));
    let measured =
        laid.and_then(|laid| number.map(|number| standing_of(read, sheet, laid, &ValueInput::Literal(number))));
    let repeat = laid.is_some_and(|laid| sheet.holds_kind(&laid.kind));
    let held = repeat || measured == Some(DimStanding::Reference);
    let says = if held { vec![repeat_note()] } else { Vec::new() };
    let mut derived = offered(value, number, says);
    // a number typed past what the sketch reaches on a dimension that drives it as it measures is rolled back to what
    // it measures, and the misfit it left said at Apply, by every dimension tool
    if !held && measured == Some(DimStanding::Driving) {
        let typed = state.past_default(value);
        if let Some(misfit) = laid.and_then(|laid| typed.and_then(|typed| misfit_of(read, sheet, laid, typed))) {
            derived.said_done = Some(incompatible(misfit));
            return derived;
        }
    }
    // a dimension the others hold as it stands is laid as a reference, which argues with nothing
    let Some(conflict) = conflict.filter(|_| measured != Some(DimStanding::Reference)) else { return derived };
    let argues = |standing: Option<DimStanding>| standing == Some(DimStanding::Argues);
    let said = Notice { tone: Tone::Refusal, phrase: Phrase::new(conflict) };
    // a dimension that argues with the others as it measures is said at the pick as the released tool said it
    // (`finish_dim` made driven only one that agreed), and again when it is applied; a repeat of it measures the
    // geometry left between them and argues too, and is laid as a reference
    if argues(measured) {
        derived.said_once = Some(said.clone());
    }
    // a field holding a default reads, once this derive puts it in, what the dimension measures: judged as typed, a
    // default left from the pick before (the semi-axis of an ellipse, before the line was picked) cost a solve of the
    // sketch pulled to it - 11 s in the test build for an ellipse and a line
    let typed = laid.and_then(|laid| state.past_default(value).map(|typed| standing_of(read, sheet, laid, typed)));
    if !repeat && argues(typed.or(measured)) {
        derived.said_done = Some(said);
    }
    derived
}

/// The words of a value rolled back: `sk-dim-incompatible` with the misfit it left, to two digits, as a refusal.
fn incompatible(misfit: f64) -> Notice {
    let r = Arg::Number(qymcad_phrase::Measure { value: misfit, precision: qymcad_phrase::Precision::Hundredths });
    Notice { tone: Tone::Refusal, phrase: Phrase::new(key!("sk-dim-incompatible")).with("r", r) }
}

/// Whether `typed` on a driving dimension of `laid` leaves the sketch unsolved, where what it measures does not.
fn past_reach(read: &ToolRead<'_>, sheet: Sheet<'_>, laid: &Laid, typed: &ValueInput) -> bool {
    misfit_of(read, sheet, laid, typed).is_some()
}

/// The misfit `typed` on a driving dimension of `laid` leaves in the sketch, when the sketch does not hold with it:
/// it argues with the others at that value ([`DimStanding::Argues`]) while it drives them at what it measures.
fn misfit_of(read: &ToolRead<'_>, sheet: Sheet<'_>, laid: &Laid, typed: &ValueInput) -> Option<f64> {
    if standing_of(read, sheet, laid, typed) != DimStanding::Argues {
        return None;
    }
    let add = driving_add(sheet, laid, typed);
    Some(dimension_misfit(read.doc, &add, read.probe).unwrap_or_default())
}

/// What a dimension tool measures with: its value field, the dimension its picks make, and its words of a conflict.
#[derive(Clone, Copy)]
pub(super) struct Measuring<'m> {
    /// The value field.
    pub(super) value: &'m FieldKey,
    /// The dimension the picks make, once they make one.
    pub(super) laid: Option<&'m Laid>,
    /// The words of a dimension that argues with the others; `None` for a tool that says none.
    pub(super) conflict: Option<qymcad_phrase::Key>,
}

/// What a driving dimension of `laid` worth `value` would stand as against the sketch: a reference when the rank of
/// the rows of the sketch with it laid says the others hold it, arguing when they cannot all hold, else driving -
/// driving too where the check refuses it (the field says that refusal).
fn standing_of(read: &ToolRead<'_>, sheet: Sheet<'_>, laid: &Laid, value: &ValueInput) -> DimStanding {
    dimension_standing(read.doc, &driving_add(sheet, laid, value), read.probe).unwrap_or(DimStanding::Driving)
}

/// The request of a driving dimension of `laid` worth `value`, laid as a reference where the others hold it.
fn driving_add(sheet: Sheet<'_>, laid: &Laid, value: &ValueInput) -> AddDimension {
    AddDimension {
        sketch: sheet.rec().id,
        kind: laid.kind.clone(),
        value: value.clone(),
        mode: DimMode::Driving,
        label: geometry::label(sheet, &laid.kind, laid.place),
        name: None,
        if_held: HeldSize::Reference,
    }
}

/// The derived state of a dimension tool: `number` offered in the field, `says` on the plate.
pub(super) fn offered(value: &FieldKey, number: Option<f64>, says: Vec<Notice>) -> Derived {
    let defaults = number
        .map(|number| FieldSet { field: value.clone(), input: ValueInput::Literal(number) })
        .into_iter()
        .collect();
    Derived { defaults, says, ..Derived::default() }
}

/// What the pick `answer` puts into `slot`, when it puts anything there.
pub(super) fn put_into<'a>(answer: &'a HitAnswer, slot: &SlotKey) -> Option<&'a SlotValue> {
    match answer {
        HitAnswer::Fill(put) | HitAnswer::Toggle(put) if put.slot == *slot => Some(&put.value),
        HitAnswer::Fill(_)
        | HitAnswer::Toggle(_)
        | HitAnswer::Replace(_)
        | HitAnswer::Finish(_)
        | HitAnswer::Refuse(_)
        | HitAnswer::HandOver(_)
        | HitAnswer::Pass => None,
    }
}
