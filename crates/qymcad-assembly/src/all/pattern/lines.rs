//! THE LINES A PATTERN OF COMPONENTS READS: the axis a circular one turns about and the line each row of a linear one
//! runs along - the slot a line is picked in, the line its values give, and the values a reopened line fills its slot
//! with. The one job owned here: the picked lines of the pattern tool.

use qymcad_doc::{CompPatternAxis, CompPatternLayout};
use qymcad_phrase::key;
use qymcad_pick::{AxisRef, WantKind};
use qymcad_tool::{
    ChoiceKey, Condition, Editing, ModeIs, Need, RowKind, Shown, SlotKey, SlotValue, ToolRead, Wanted, usual,
};

use super::super::kit::{SlotDraft, slot};
use super::Direction;

/// A slot a line is picked in: its key, what it asks for and when it is shown.
pub(super) struct LineSlot {
    pub(super) key: SlotKey,
    pub(super) ask: qymcad_phrase::Key,
    pub(super) shown: Condition,
}

/// THE SLOT OF A LINE of the pattern - the axis a circular one turns about, the line a row of a linear one runs along:
/// a datum axis, an edge, two vertices, a line of a sketch.
pub(super) fn line_slot(line: LineSlot) -> qymcad_tool::SlotSpec {
    slot(SlotDraft {
        key: line.key,
        ask: line.ask,
        kinds: vec![
            WantKind::Axis,
            WantKind::Edge,
            WantKind::AnyVertex,
            WantKind::Sketch(qymcad_pick::SketchKind::Curve),
        ],
        rows: vec![RowKind::Axis],
        takes: qymcad_tool::Takes::Many { max: Some(2) },
        need: Need::Optional,
        shown: Shown::When(line.shown),
    })
}

/// The slot of the line a direction runs along, shown while the direction is and its axis is "Edge", asking in the
/// words of the linear pattern of bodies.
pub(super) fn row_slot(direction: &Direction, shown: &Condition) -> qymcad_tool::SlotSpec {
    let edge = Condition::Mode(ModeIs {
        group: direction.axis.clone(),
        choice: ChoiceKey::of(qymcad_tool::kit::AXIS_ALONG_EDGE),
    });
    line_slot(LineSlot {
        key: direction.line.clone(),
        ask: key!("part-array-pick-edge"),
        shown: Condition::All(vec![shown.clone(), edge]),
    })
}

/// The values a picked line is reopened as, in its slot: a datum axis, an edge or two vertices of a body, a line of a
/// sketch while its sketch still draws it; none for a fixed line, which is a choice of the list, not a pick.
pub(super) fn line_values(line: &CompPatternAxis, doc: qymcad_doc::DocView<'_>) -> Vec<SlotValue> {
    match line {
        CompPatternAxis::Datum(axis) => vec![SlotValue::Axis(AxisRef::Datum(*axis))],
        CompPatternAxis::Body(on) => usual::axis_values(on),
        CompPatternAxis::Line(line) => usual::line_value(doc, *line),
        CompPatternAxis::Fixed { .. } => Vec::new(),
    }
}

/// The axis the values picked for it give ([`usual::picked_axis`]): a datum axis, a line of a sketch, an edge, a round
/// face or two vertices of a body; one vertex waits for the second.
pub(super) fn picked_axis(
    inputs: usual::Inputs<'_>,
    slot: &SlotKey,
    read: &ToolRead<'_>,
) -> Result<Option<CompPatternAxis>, Wanted> {
    Ok(match usual::picked_axis(inputs.items(slot), read) {
        usual::PickedAxis::Datum(axis) => Some(CompPatternAxis::Datum(axis)),
        usual::PickedAxis::Line(line) => Some(CompPatternAxis::Line(line)),
        usual::PickedAxis::Body(on) => Some(CompPatternAxis::Body(Box::new(on))),
        usual::PickedAxis::Waits => return Err(Wanted::Slot(slot.clone())),
        usual::PickedAxis::Nothing => None,
    })
}

/// The axis of the circular pattern the tool edits.
pub(super) fn kept_axis(inputs: usual::Inputs<'_>, read: &ToolRead<'_>) -> Option<CompPatternAxis> {
    let Editing::CompPattern(pattern) = inputs.editing() else { return None };
    match &read.doc.comp_pattern(pattern)?.layout {
        CompPatternLayout::Circular { axis, .. } => Some(axis.clone()),
        CompPatternLayout::Linear(_) => None,
    }
}
