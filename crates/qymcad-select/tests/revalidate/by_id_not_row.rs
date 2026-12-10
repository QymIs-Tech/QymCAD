//! The selection follows the node, not its row number: after a node is deleted from the middle of the timeline the
//! others stay selected as themselves, after a reorder nothing is dropped and the order of picking stays, and a range
//! taken in the tree afterwards is cut from the rows as they now stand.

use crate::fixture;

use fixture::{add_box, delete, start};
use qymcad_doc::{AnyId, Id, ItemRef, NameTable, Node, NodePlace};
use qymcad_select::{
    DropReason, Dropped, Modifiers, Picked, PlaceKind, RowOrder, Selection, SelectionChange, selection_op,
};

/// The rows of the timeline in the tree, top to bottom.
struct TimelineRows {
    rows: Vec<Picked>,
}

impl RowOrder for TimelineRows {
    fn rows(&self) -> &[Picked] {
        &self.rows
    }
}

fn rows_of(doc: &fixture::Start) -> TimelineRows {
    let head = doc.history.head();
    let view = head.doc.view();
    let rows = view.timeline().in_order().map(|node| row(node.id)).collect();
    TimelineRows { rows }
}

fn row(node: Id<Node>) -> Picked {
    Picked::whole(ItemRef::Record(AnyId::Node(node)))
}

/// A click on the tree row of `node` with `keys` held.
fn click(selection: &mut Selection, rows: &TimelineRows, node: Id<Node>, keys: Modifiers) {
    selection.apply(SelectionChange::of(selection_op(PlaceKind::Tree, keys), vec![row(node)]), rows);
}

#[test]
fn a_node_deleted_from_the_middle_leaves_the_others_selected_as_themselves() {
    let mut doc = start();
    let first = add_box(&mut doc);
    let middle = add_box(&mut doc);
    let last = add_box(&mut doc);
    let rows = rows_of(&doc);
    let mut selection = Selection::default();
    click(&mut selection, &rows, first, Modifiers::NONE);
    click(&mut selection, &rows, middle, Modifiers::COMMAND);
    click(&mut selection, &rows, last, Modifiers::COMMAND);
    delete(&mut doc, middle);
    let said = selection.revalidate(&doc.history.head().doc.view(), &NameTable::default());
    assert_eq!(said, vec![Dropped { item: row(middle), why: DropReason::Gone }]);
    assert_eq!(selection.items(), [row(first), row(last)].as_slice());
    assert_eq!(selection.anchor(), Some(row(last)));
}

#[test]
fn a_reorder_keeps_the_selection_and_a_range_after_it_follows_the_new_rows() {
    let mut doc = start();
    let first = add_box(&mut doc);
    let second = add_box(&mut doc);
    let third = add_box(&mut doc);
    let before = rows_of(&doc);
    let mut selection = Selection::default();
    click(&mut selection, &before, third, Modifiers::NONE);
    click(&mut selection, &before, first, Modifiers::COMMAND);
    // the third node dragged to the top of the timeline: rows third, first, second
    fixture::run(&mut doc.history, "reorder", &mut |edit| edit.timeline().reorder(third, NodePlace::AtStart, &[]));
    let said = selection.revalidate(&doc.history.head().doc.view(), &NameTable::default());
    assert_eq!(said, Vec::new());
    assert_eq!(selection.items(), [row(third), row(first)].as_slice());
    let after = rows_of(&doc);
    assert_eq!(after.rows, vec![row(third), row(first), row(second)]);
    // the anchor is the first node (the last toggled); Shift on the third runs up to it over the new rows only
    click(&mut selection, &after, third, Modifiers::SHIFT);
    assert_eq!(selection.items(), [row(third), row(first)].as_slice());
    click(&mut selection, &after, second, Modifiers::SHIFT);
    assert_eq!(selection.items(), [row(first), row(second)].as_slice());
}
