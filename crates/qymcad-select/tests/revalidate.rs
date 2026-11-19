//! The revalidation contract: after a delete, a switch-off, the rollback bar, a split of a body, a split of faces, the
//! delete of a split, a merge and a pattern of components left with fewer copies, every selected thing that no longer
//! exists is dropped with its reason, in the order it was selected, and everything that stands is kept as it was.

mod fixture;

#[path = "revalidate/by_id_not_row.rs"]
mod by_id_not_row;

use fixture::{
    PieceOf, add_box, bar_after, body, delete, edge, face, keep_copies, merge, pattern, piece, split_body, split_faces,
    start, suppress, vertex,
};
use qymcad_doc::{AnyId, BodyRef, BodySlot, IdAlloc, ItemRef, JointRec, NameId, NameTable, ParamRec, SketchPointRec};
use qymcad_kernel_port::{Absorbed, FaceRole};
use qymcad_phrase::{Said, Tone};
use qymcad_select::{DropReason, Dropped, NoRows, Picked, Selection, SelectionChange, SelectionOp, SubRef};

fn selected(items: &[Picked]) -> Selection {
    let mut selection = Selection::default();
    selection.apply(SelectionChange::of(SelectionOp::Replace, items.to_vec()), &NoRows);
    selection
}

fn dropped(item: Picked, why: DropReason) -> Dropped {
    Dropped { item, why }
}

#[test]
fn nothing_is_dropped_while_everything_stands() {
    let mut doc = start();
    let node = add_box(&mut doc);
    let mut names = NameTable::default();
    let wall = face(&mut names, node, FaceRole::Wall);
    let cap = face(&mut names, node, FaceRole::CapEnd);
    let rim = edge(&mut names, [wall, cap]);
    let corner = vertex(&mut names, vec![rim]);
    let items = [
        Picked::whole(ItemRef::Record(AnyId::Node(node))),
        Picked::whole(ItemRef::Body(body(node))),
        Picked::element(SubRef::face(body(node), wall)),
        Picked::element(SubRef::edge(body(node), rim)),
        Picked::element(SubRef::vertex(body(node), corner)),
        Picked::whole(ItemRef::Record(AnyId::Component(doc.part))),
    ];
    let mut selection = selected(&items);
    let said = selection.revalidate(&doc.history.head().doc.view(), &names);
    assert_eq!(said, Vec::new());
    assert_eq!(selection.items(), items.as_slice());
    assert_eq!(selection.anchor(), items.last().copied());
}

#[test]
fn a_deleted_node_drops_its_row_body_and_faces_as_gone_and_keeps_the_rest() {
    let mut doc = start();
    let first = add_box(&mut doc);
    let second = add_box(&mut doc);
    let mut names = NameTable::default();
    let first_wall = face(&mut names, first, FaceRole::Wall);
    let second_wall = face(&mut names, second, FaceRole::Wall);
    let row = Picked::whole(ItemRef::Record(AnyId::Node(first)));
    let first_body = Picked::whole(ItemRef::Body(body(first)));
    let first_face = Picked::element(SubRef::face(body(first), first_wall));
    let second_body = Picked::whole(ItemRef::Body(body(second)));
    let second_face = Picked::element(SubRef::face(body(second), second_wall));
    let mut selection = selected(&[row, first_body, second_body, first_face, second_face]);
    delete(&mut doc, first);
    let said = selection.revalidate(&doc.history.head().doc.view(), &names);
    let gone =
        [dropped(row, DropReason::Gone), dropped(first_body, DropReason::Gone), dropped(first_face, DropReason::Gone)];
    assert_eq!(said, gone.to_vec());
    assert_eq!(selection.items(), [second_body, second_face].as_slice());
}

/// One way of leaving a node unbuilt.
struct Unbuilt {
    why: &'static str,
    leave: fn(&mut fixture::Start, Unbuild),
}

/// The nodes a way of leaving a node unbuilt works on: the one to leave unbuilt and the one above it.
#[derive(Clone, Copy)]
struct Unbuild {
    above: qymcad_doc::Id<qymcad_doc::Node>,
    below: qymcad_doc::Id<qymcad_doc::Node>,
}

#[test]
fn a_node_switched_off_or_below_the_bar_drops_its_picks_as_not_built() {
    let ways = [
        Unbuilt { why: "switched off", leave: |doc, nodes| suppress(doc, nodes.below) },
        Unbuilt { why: "below the rollback bar", leave: |doc, nodes| bar_after(doc, nodes.above) },
    ];
    let mut faults = Vec::new();
    for way in ways {
        let mut doc = start();
        let above = add_box(&mut doc);
        let below = add_box(&mut doc);
        let mut names = NameTable::default();
        let wall = face(&mut names, below, FaceRole::Wall);
        let kept = Picked::whole(ItemRef::Body(body(above)));
        let lost_body = Picked::whole(ItemRef::Body(body(below)));
        let lost_face = Picked::element(SubRef::face(body(below), wall));
        let row = Picked::whole(ItemRef::Record(AnyId::Node(below)));
        let mut selection = selected(&[kept, lost_body, lost_face, row]);
        (way.leave)(&mut doc, Unbuild { above, below });
        let said = selection.revalidate(&doc.history.head().doc.view(), &names);
        let expected = vec![
            dropped(lost_body, DropReason::NotBuilt { node: below }),
            dropped(lost_face, DropReason::NotBuilt { node: below }),
        ];
        if said != expected {
            faults.push(format!("{}: said {said:?}", way.why));
        }
        // the row of an unbuilt node stays selectable in the tree
        if selection.items() != [kept, row].as_slice() {
            faults.push(format!("{}: kept {:?}", way.why, selection.items()));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_split_of_the_body_takes_the_body_and_its_faces_and_keeps_the_pieces() {
    let mut doc = start();
    let node = add_box(&mut doc);
    let mut names = NameTable::default();
    let wall = face(&mut names, node, FaceRole::Wall);
    let whole = Picked::whole(ItemRef::Body(body(node)));
    let its_face = Picked::element(SubRef::face(body(node), wall));
    let split = split_body(&mut doc, body(node));
    let upper = Picked::whole(ItemRef::Body(BodyRef { node: split, slot: BodySlot { index: 1 } }));
    let mut selection = selected(&[whole, its_face, upper]);
    let said = selection.revalidate(&doc.history.head().doc.view(), &names);
    let expected =
        vec![dropped(whole, DropReason::Split { by: split }), dropped(its_face, DropReason::Split { by: split })];
    assert_eq!(said, expected);
    assert_eq!(selection.items(), [upper].as_slice());
}

/// A box with a wall, a cap, the edge between them, the vertex of that edge, and a split of its faces cutting the wall
/// into two pieces.
struct CutWall {
    doc: fixture::Start,
    names: NameTable,
    split: qymcad_doc::Id<qymcad_doc::Node>,
    wall: Picked,
    cap: Picked,
    rim: Picked,
    corner: Picked,
    lower: Picked,
    upper: Picked,
}

fn cut_wall() -> CutWall {
    let mut doc = start();
    let node = add_box(&mut doc);
    let mut names = NameTable::default();
    let wall = face(&mut names, node, FaceRole::Wall);
    let cap = face(&mut names, node, FaceRole::CapEnd);
    let rim = edge(&mut names, [wall, cap]);
    let corner = vertex(&mut names, vec![rim]);
    let split = split_faces(&mut doc, body(node));
    let of = PieceOf { node, role: FaceRole::Wall, cutter: split };
    let lower = piece(&mut names, of, 1);
    let upper = piece(&mut names, of, 2);
    let at = |sub: SubRef| Picked::element(sub);
    CutWall {
        doc,
        names,
        split,
        wall: at(SubRef::face(body(node), wall)),
        cap: at(SubRef::face(body(node), cap)),
        rim: at(SubRef::edge(body(node), rim)),
        corner: at(SubRef::vertex(body(node), corner)),
        lower: at(SubRef::face(body(node), lower)),
        upper: at(SubRef::face(body(node), upper)),
    }
}

#[test]
fn a_split_of_faces_drops_the_whole_face_and_what_is_named_by_it_and_keeps_the_pieces() {
    let cut = cut_wall();
    let mut selection = selected(&[cut.wall, cut.lower, cut.rim, cut.cap, cut.corner, cut.upper]);
    let said = selection.revalidate(&cut.doc.history.head().doc.view(), &cut.names);
    let by = DropReason::Split { by: cut.split };
    assert_eq!(said, vec![dropped(cut.wall, by), dropped(cut.rim, by), dropped(cut.corner, by)]);
    assert_eq!(selection.items(), [cut.lower, cut.cap, cut.upper].as_slice());
}

#[test]
fn deleting_the_split_rejoins_the_pieces_and_brings_the_whole_face_back() {
    let mut cut = cut_wall();
    let mut selection = selected(&[cut.lower, cut.wall, cut.rim, cut.upper]);
    delete(&mut cut.doc, cut.split);
    let said = selection.revalidate(&cut.doc.history.head().doc.view(), &cut.names);
    assert_eq!(said, vec![dropped(cut.lower, DropReason::Rejoined), dropped(cut.upper, DropReason::Rejoined)]);
    assert_eq!(selection.items(), [cut.wall, cut.rim].as_slice());
}

#[test]
fn a_merged_face_and_its_edges_are_dropped_naming_the_face_they_merged_into() {
    let mut doc = start();
    let node = add_box(&mut doc);
    let mut names = NameTable::default();
    let wall = face(&mut names, node, FaceRole::Wall);
    let next = face(&mut names, node, FaceRole::Side);
    let cap = face(&mut names, node, FaceRole::CapEnd);
    let rim = edge(&mut names, [wall, cap]);
    merge(&mut names, Absorbed { loser: wall, winner: next });
    let lost = Picked::element(SubRef::face(body(node), wall));
    let lost_edge = Picked::element(SubRef::edge(body(node), rim));
    let kept = Picked::element(SubRef::face(body(node), next));
    let mut selection = selected(&[lost, kept, lost_edge]);
    let said = selection.revalidate(&doc.history.head().doc.view(), &names);
    let into = DropReason::Merged { into: next };
    assert_eq!(said, vec![dropped(lost, into), dropped(lost_edge, into)]);
    assert_eq!(selection.items(), [kept].as_slice());
}

#[test]
fn a_name_the_table_does_not_hold_or_holds_as_another_kind_is_dropped_as_unnamed() {
    let mut doc = start();
    let node = add_box(&mut doc);
    let mut names = NameTable::default();
    let wall = face(&mut names, node, FaceRole::Wall);
    let unknown = Picked::element(SubRef::face(body(node), NameId::from_bits(0x5eed)));
    let face_as_edge = Picked::element(SubRef::edge(body(node), wall));
    let face_as_vertex = Picked::element(SubRef::vertex(body(node), wall));
    let kept = Picked::element(SubRef::face(body(node), wall));
    let mut selection = selected(&[unknown, kept, face_as_edge, face_as_vertex]);
    let said = selection.revalidate(&doc.history.head().doc.view(), &names);
    let expected = vec![
        dropped(unknown, DropReason::Unnamed),
        dropped(face_as_edge, DropReason::Unnamed),
        dropped(face_as_vertex, DropReason::Unnamed),
    ];
    assert_eq!(said, expected);
    assert_eq!(selection.items(), [kept].as_slice());
}

#[test]
fn a_copy_of_a_pattern_is_selected_as_its_own_body_and_dropped_as_gone_when_the_pattern_holds_it_no_more() {
    let mut doc = start();
    let node = add_box(&mut doc);
    let mut names = NameTable::default();
    let wall = face(&mut names, node, FaceRole::Wall);
    let row = pattern(&mut doc, 2);
    let copy = |place: u32| BodyRef { node: row.node, slot: BodySlot { index: place } };
    let first = Picked::whole(ItemRef::Body(copy(0)));
    let second = Picked::whole(ItemRef::Body(copy(1)));
    // A face picked on a copy is a face of the copy's own body under the name of the part's face.
    let second_face = Picked::element(SubRef::face(copy(1), wall));
    assert_eq!(second_face.item, ItemRef::Body(copy(1)), "the selection holds the copy's body");
    let source = Picked::element(SubRef::face(body(node), wall));
    let mut selection = selected(&[first, second_face, source, second]);
    let said = selection.revalidate(&doc.history.head().doc.view(), &names);
    assert_eq!(said, Vec::new(), "every copy the pattern holds stands");
    keep_copies(&mut doc, &row, 1);
    let said = selection.revalidate(&doc.history.head().doc.view(), &names);
    assert_eq!(said, vec![dropped(second_face, DropReason::Gone), dropped(second, DropReason::Gone)]);
    assert_eq!(selection.items(), [first, source].as_slice());
}

#[test]
fn a_record_of_any_kind_the_document_does_not_hold_is_dropped_as_gone() {
    let doc = start();
    let names = NameTable::default();
    let mut far = IdAlloc::past(1_000_000, None);
    let point = Picked::whole(ItemRef::Record(AnyId::SketchPoint(far.fresh::<SketchPointRec>())));
    let joint = Picked::whole(ItemRef::Record(AnyId::Joint(far.fresh::<JointRec>())));
    let param = Picked::whole(ItemRef::Record(AnyId::Param(far.fresh::<ParamRec>())));
    let part = Picked::whole(ItemRef::Record(AnyId::Component(doc.part)));
    let mut selection = selected(&[point, part, joint, param]);
    let said = selection.revalidate(&doc.history.head().doc.view(), &names);
    let expected =
        vec![dropped(point, DropReason::Gone), dropped(joint, DropReason::Gone), dropped(param, DropReason::Gone)];
    assert_eq!(said, expected);
    assert_eq!(selection.items(), [part].as_slice());
}

#[test]
fn the_anchor_goes_with_its_item_and_stays_with_an_item_that_stands() {
    let mut doc = start();
    let kept_node = add_box(&mut doc);
    let lost_node = add_box(&mut doc);
    let names = NameTable::default();
    let kept = Picked::whole(ItemRef::Body(body(kept_node)));
    let lost = Picked::whole(ItemRef::Body(body(lost_node)));
    let mut losing = selected(&[kept, lost]);
    let mut keeping = selected(&[lost, kept]);
    delete(&mut doc, lost_node);
    let view = doc.history.head().doc.view();
    losing.revalidate(&view, &names);
    keeping.revalidate(&view, &names);
    assert_eq!(losing.anchor(), None);
    assert_eq!(keeping.anchor(), Some(kept));
}

#[test]
fn every_drop_reason_is_said_as_a_warning_with_its_own_words() {
    let mut doc = start();
    let node = add_box(&mut doc);
    let reasons = [
        DropReason::Gone,
        DropReason::NotBuilt { node },
        DropReason::Split { by: node },
        DropReason::Merged { into: NameId::from_bits(1) },
        DropReason::Rejoined,
        DropReason::Unnamed,
    ];
    let mut keys = Vec::new();
    for why in reasons {
        assert_eq!(why.tone(), Tone::Warning, "{why:?}");
        let item = Picked::whole(ItemRef::Record(AnyId::Node(node)));
        assert_eq!(dropped(item, why).phrase(), why.phrase(), "{why:?}");
        let key = why.phrase().key;
        assert!(!keys.contains(&key), "{why:?} shares its words with another reason");
        keys.push(key);
    }
}
