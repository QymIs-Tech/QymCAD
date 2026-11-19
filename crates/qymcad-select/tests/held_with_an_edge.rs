//! A sketch selected before a Shift click in the 3D view is held together with what the click adds: a sweep takes the
//! profile and the edge of its path picked together before it is taken, a boolean takes the bodies of two edges picked
//! with Shift, and a sketch selected and a face picked with Shift hold both, as Shift in the 3D view adds whatever kind
//! the thing is (decided against the released face alone).

use qymcad_doc::{AnyId, BodyRef, BodySlot, IdAlloc, ItemRef, NameId, Node, SketchRec};
use qymcad_select::{Accepts, Modifiers, NoRows, Picked, PlaceKind, Selection, SelectionChange, SubRef, selection_op};

/// The wish of a sweep: a whole sketch for the profile and an edge for the path.
struct ProfileAndPath;

impl Accepts for ProfileAndPath {
    fn accepts(&self, picked: &Picked) -> bool {
        let sketch = matches!(picked.item, ItemRef::Record(AnyId::Sketch(_))) && picked.sub.is_none();
        let edge = picked.sub.is_some_and(|sub| sub.kind() == qymcad_doc::TopoKind::Edge);
        sketch || edge
    }
}

/// A sketch, a face and an edge of one body, and an edge of a second body.
struct Scene {
    sketch: Picked,
    face: Picked,
    edge: Picked,
    first: BodyRef,
    second: BodyRef,
    other_edge: Picked,
}

fn scene() -> Scene {
    let mut ids = IdAlloc::past(1, None);
    let first = BodyRef { node: ids.fresh::<Node>(), slot: BodySlot::OWN };
    let second = BodyRef { node: ids.fresh::<Node>(), slot: BodySlot::OWN };
    Scene {
        sketch: Picked::whole(ItemRef::Record(AnyId::Sketch(ids.fresh::<SketchRec>()))),
        face: Picked::element(SubRef::face(first, NameId::from_bits(31))),
        edge: Picked::element(SubRef::edge(first, NameId::from_bits(32))),
        first,
        second,
        other_edge: Picked::element(SubRef::edge(second, NameId::from_bits(33))),
    }
}

/// What was selected by a plain click and what a Shift click in the 3D view lands on after it.
#[derive(Clone, Copy)]
struct Clicks {
    was: Picked,
    under: Picked,
}

/// `was` selected by a plain click, then a Shift click on `under` in the 3D view.
fn after_shift_click(clicks: Clicks) -> Selection {
    let Clicks { was, under } = clicks;
    let mut selection = Selection::default();
    selection.apply(SelectionChange::of(selection_op(PlaceKind::Tree, Modifiers::NONE), vec![was]), &NoRows);
    selection.apply(SelectionChange::of(selection_op(PlaceKind::Viewport, Modifiers::SHIFT), vec![under]), &NoRows);
    selection
}

#[test]
fn a_sketch_and_an_edge_picked_with_shift_are_both_held_for_a_sweep_and_two_edges_hold_both_bodies() {
    let s = scene();
    let mut faults = Vec::new();
    let sweep = after_shift_click(Clicks { was: s.sketch, under: s.edge });
    if sweep.items() != [s.sketch, s.edge].as_slice() {
        faults.push(format!("a sketch and then an edge with Shift hold {:?}", sweep.items()));
    }
    let start = sweep.for_tool(&ProfileAndPath);
    if start.taken != vec![s.sketch, s.edge] || !start.left.is_empty() {
        faults.push(format!("a sweep taken after them takes {:?} and leaves {:?}", start.taken, start.left));
    }
    let boolean = after_shift_click(Clicks { was: s.edge, under: s.other_edge });
    let bodies: Vec<ItemRef> = boolean.items().iter().map(|picked| picked.item).collect();
    if bodies != vec![ItemRef::Body(s.first), ItemRef::Body(s.second)] {
        faults.push(format!("an edge of one body and then of another with Shift hold the bodies {bodies:?}"));
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The first case of `a_sketch_is_held_with_an_edge_only.rs::a_sketch_is_held_with_an_edge_only`, answered the way of
/// this program: a sketch selected and a face picked with Shift hold both, as Shift in the 3D view adds whatever kind
/// the thing is (`src/keys.rs` `SELECTION_KEYS`, `src/selection.rs` `SelectionOp::Add`); the released selection dropped
/// the sketch and held the face alone.
#[test]
fn a_sketch_selected_and_a_face_picked_with_shift_hold_both() {
    let s = scene();
    let held = after_shift_click(Clicks { was: s.sketch, under: s.face });
    assert_eq!(
        held.items(),
        [s.sketch, s.face].as_slice(),
        "a sketch and then a face with Shift hold {:?}",
        held.items()
    );
}
