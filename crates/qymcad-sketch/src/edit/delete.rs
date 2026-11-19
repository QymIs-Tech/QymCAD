//! The delete of a sketch: what is selected goes at once; with nothing selected, what is clicked goes - a text before a
//! note, a note before a constraint, a constraint before geometry, as the picker finds them under the pointer. The one
//! job owned here: the delete tool, its spec, hooks and contract.

use qymcad_doc::{AnyId, ItemRef, SketchRec};
use qymcad_math::Point2;
use qymcad_notice::Notice;
use qymcad_ops::{DeleteItems, SketchItems, SketchOp};
use qymcad_phrase::key;
use qymcad_pick::SketchKind;
use qymcad_select::Picked;
use qymcad_tool::{
    AfterApply, Aim, Draft, HitAnswer, Pick, PreviewKind, SlotKey, SlotValue, ToolRead, ToolSpec, ToolState, Wanted,
    code, usual,
};

use super::kit::{Built, EditHooks, SlotShape, base_contract, base_spec, built, sketch_draft, slot};
use crate::common::{Counted, EmptySheet, fixture, missed_at, sheet_wants, told};
use crate::names::SketchTool;
use qymcad_tool::kit::KitFault;

/// What is deleted.
const ITEMS: SlotKey = SlotKey::of(code!("items"));

/// The delete.
struct Delete {
    spec: ToolSpec,
}

impl EditHooks for Delete {
    fn spec(&self) -> &ToolSpec {
        &self.spec
    }

    /// Close puts the editing tool down in words, Esc in none.
    fn closed(&self) -> Option<Notice> {
        Some(told(qymcad_phrase::Phrase::new(key!("in-modify-cancelled"))))
    }

    fn hit(&self, state: &ToolState, pick: &Pick, _sketch: &SketchRec) -> HitAnswer {
        usual::fill_by_wants(&self.spec, state, pick)
    }

    /// What the delete took away, in the released words, by the one door every delete of a sketch says them by.
    fn done(&self, state: &ToolState, _sketch: &SketchRec, _read: &ToolRead<'_>) -> Option<Notice> {
        Some(told(qymcad_ops::deleted_said(&items_of(state))))
    }

    fn request(&self, state: &ToolState, sketch: &SketchRec, _read: &ToolRead<'_>) -> Draft {
        let items = items_of(state);
        let empty = items.points.is_empty()
            && items.entities.is_empty()
            && items.constraints.is_empty()
            && items.texts.is_empty()
            && items.notes.is_empty();
        if empty {
            return Draft::Waiting(Wanted::Slot(ITEMS));
        }
        sketch_draft(SketchOp::DeleteItems(DeleteItems { sketch: sketch.id, items }))
    }
}

/// What the slot of the delete holds, sorted by kind.
fn items_of(state: &ToolState) -> SketchItems {
    let mut items = SketchItems::default();
    for value in state.values(&ITEMS) {
        let SlotValue::Item(Picked { item: ItemRef::Record(id), sub: _ }) = value else { continue };
        if let AnyId::SketchPoint(point) = id {
            items.points.push(*point);
        } else if let AnyId::Entity(curve) = id {
            items.entities.push(*curve);
        } else if let AnyId::Constraint(constraint) = id {
            items.constraints.push(*constraint);
        } else if let AnyId::Text(text) = id {
            items.texts.push(*text);
        } else if let AnyId::Note(note) = id {
            items.notes.push(*note);
        }
    }
    items
}

/// The delete: what is selected, or clicked, goes; the tool is put down.
fn delete() -> Result<Built, KitFault> {
    let mut spec = base_spec(SketchTool::Delete)?;
    spec.after_apply = AfterApply::PutDown;
    // it acts on its click, as the released Delete did (`try_modify`): only the pick under the pointer is lit before
    spec.preview = PreviewKind::InputsOnly;
    let kinds = [
        SketchKind::Text,
        SketchKind::Note,
        SketchKind::Dimension,
        SketchKind::Badge,
        SketchKind::Point,
        SketchKind::Curve,
    ];
    spec.slots =
        vec![slot(ITEMS, key!("g-pick-for-op"), sheet_wants(&kinds, EmptySheet::Refused), SlotShape::MANY_SELECTED)];
    // the bottom side of the 40 x 30 rectangle of `rectangle-in-sketch` clicked with the tool waiting, taken away:
    // three sides stay with the four corners; the rectangle is broken, and its centre goes with it, as the released
    // delete took it ("a rectangle losing a side is broken: its diagonals go with the side, its centre with them",
    // `delete_entities`). Taken with nothing selected the tool waits for the pick, as the released Delete did
    // ("g-pick-for-op"); taken with the side selected it acts at once (`TakenBefore`).
    let mut contract = base_contract(&spec, fixture("rectangle-in-sketch")?, key!("sk-delete"));
    contract.picks = vec![Aim::Sheet(Point2 { x: 20.0, y: 0.0 })];
    // a click on empty sheet above the rectangle: (20, 15) is its centre, a point a click there takes and deletes
    contract.wrong = vec![missed_at(Point2 { x: 20.0, y: 45.0 })];
    contract.result = Counted { points: 4, lines: 3, arcs: 0, circles: 0, ..Counted::default() }.outcome();
    Ok(built(Delete { spec }, contract))
}

/// The tool of the module.
pub(super) fn tools() -> Vec<Result<Built, KitFault>> {
    vec![delete()]
}
