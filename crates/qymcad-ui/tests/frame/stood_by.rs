//! What a box and a field of a tool stand by, by a table over every place of a box and both anchors of a field.

use qymcad_ui::stood_by;

use super::*;

/// The other slot of the checks: nothing of the tool stands by it unless a row says so.
fn other() -> SlotKey {
    SlotKey::new("other").expect("a key")
}

/// A SLOT IS ASKED FOR ITS PLACE ONLY WHERE SOMETHING MAY STAND BY IT: a box by a slot stands by that slot alone, one by
/// the picks or by a handle by any slot, one in the corner or on the sheet by none; a field anchored at a slot stands by
/// it wherever the box is; a tool with no field has no box.
#[test]
fn a_slot_is_stood_by_only_where_the_box_or_a_field_of_the_tool_may_stand_there() {
    /// The place of a box, whether it has fields and where the first stands, and whether each slot is stood by.
    struct Row {
        place: BoxPlace,
        anchor: Option<FieldAnchor>,
        picked: Stands,
        other: Stands,
    }
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Stands {
        By,
        Not,
    }
    let row = |place: BoxPlace, anchor: Option<FieldAnchor>, [picked, other]: [Stands; 2]| Row {
        place,
        anchor,
        picked,
        other,
    };
    let boxed = || Some(FieldAnchor::InBox);
    let rows = [
        row(BoxPlace::BySlot(at()), boxed(), [Stands::By, Stands::Not]),
        row(BoxPlace::ByPicks, boxed(), [Stands::By, Stands::By]),
        row(BoxPlace::ByHandle(arrow()), boxed(), [Stands::By, Stands::By]),
        row(BoxPlace::ViewCorner, boxed(), [Stands::Not, Stands::Not]),
        row(BoxPlace::OnSheet, boxed(), [Stands::Not, Stands::Not]),
        row(BoxPlace::ViewCorner, Some(FieldAnchor::AtSlot(other())), [Stands::Not, Stands::By]),
        row(BoxPlace::OnSheet, Some(FieldAnchor::AtSlot(at())), [Stands::By, Stands::Not]),
        row(BoxPlace::ViewCorner, Some(FieldAnchor::AtHandle(arrow())), [Stands::Not, Stands::Not]),
        row(BoxPlace::ByPicks, None, [Stands::Not, Stands::Not]),
        row(BoxPlace::ByHandle(arrow()), None, [Stands::Not, Stands::Not]),
    ];
    let mut wrong = Vec::new();
    for Row { place, anchor, picked, other: second } in rows {
        let mut spec = spec();
        spec.box_place = place;
        match &anchor {
            Some(anchor) => spec.fields[0].anchor = anchor.clone(),
            None => spec.fields.clear(),
        }
        for (slot, wanted) in [(at(), picked), (other(), second)] {
            let got = if stood_by(&spec, &slot) { Stands::By } else { Stands::Not };
            if got != wanted {
                wrong.push(format!("{:?}, {anchor:?}: {slot:?} is {got:?}, not {wanted:?}", spec.box_place));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
