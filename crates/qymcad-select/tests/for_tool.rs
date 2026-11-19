//! The hand-over contract: a tool taken with a selection gets what its wish accepts, in the order it was selected;
//! the rest is left and said with its count; a tool that takes everything leaves nothing to say.

use qymcad_doc::{AnyId, BodyRef, BodySlot, IdAlloc, ItemRef, NameId, Node, SketchRec, TopoKind};
use qymcad_phrase::{Arg, MessageKey, key};
use qymcad_select::{Accepts, NoRows, Picked, Selection, SelectionChange, SelectionOp, SubRef};

/// A wish for elements of one kind, as a fillet wants edges and a shell wants faces.
struct Elements {
    kind: TopoKind,
}

impl Accepts for Elements {
    fn accepts(&self, picked: &Picked) -> bool {
        picked.sub.is_some_and(|sub| sub.kind() == self.kind)
    }
}

/// A wish for whole bodies, as a boolean wants its two bodies.
struct WholeBodies;

impl Accepts for WholeBodies {
    fn accepts(&self, picked: &Picked) -> bool {
        matches!(picked.item, ItemRef::Body(_)) && picked.sub.is_none()
    }
}

/// A selection of a body, a face, a sketch, an edge, a second face and a second body, in that order.
struct Mixed {
    body: Picked,
    face: Picked,
    sketch: Picked,
    edge: Picked,
    other_face: Picked,
    other_body: Picked,
}

fn mixed() -> Mixed {
    let mut ids = IdAlloc::past(1, None);
    let first = BodyRef { node: ids.fresh::<Node>(), slot: BodySlot::OWN };
    let second = BodyRef { node: ids.fresh::<Node>(), slot: BodySlot::OWN };
    Mixed {
        body: Picked::whole(ItemRef::Body(first)),
        face: Picked::element(SubRef::face(first, NameId::from_bits(11))),
        sketch: Picked::whole(ItemRef::Record(AnyId::Sketch(ids.fresh::<SketchRec>()))),
        edge: Picked::element(SubRef::edge(first, NameId::from_bits(12))),
        other_face: Picked::element(SubRef::face(second, NameId::from_bits(13))),
        other_body: Picked::whole(ItemRef::Body(second)),
    }
}

fn selected(m: &Mixed) -> Selection {
    let items = vec![m.body, m.face, m.sketch, m.edge, m.other_face, m.other_body];
    let mut selection = Selection::default();
    selection.apply(SelectionChange::of(SelectionOp::Replace, items), &NoRows);
    selection
}

/// One wish and the split it must give.
struct Case {
    why: &'static str,
    wants: Box<dyn Accepts>,
    taken: Vec<Picked>,
    left: Vec<Picked>,
}

#[test]
fn a_tool_takes_what_its_wish_accepts_in_order_and_leaves_the_rest() {
    let m = mixed();
    let selection = selected(&m);
    let cases = [
        Case {
            why: "faces",
            wants: Box::new(Elements { kind: TopoKind::Face }),
            taken: vec![m.face, m.other_face],
            left: vec![m.body, m.sketch, m.edge, m.other_body],
        },
        Case {
            why: "edges",
            wants: Box::new(Elements { kind: TopoKind::Edge }),
            taken: vec![m.edge],
            left: vec![m.body, m.face, m.sketch, m.other_face, m.other_body],
        },
        Case {
            why: "vertices",
            wants: Box::new(Elements { kind: TopoKind::Vertex }),
            taken: vec![],
            left: vec![m.body, m.face, m.sketch, m.edge, m.other_face, m.other_body],
        },
        Case {
            why: "whole bodies",
            wants: Box::new(WholeBodies),
            taken: vec![m.body, m.other_body],
            left: vec![m.face, m.sketch, m.edge, m.other_face],
        },
    ];
    let mut faults = Vec::new();
    for case in cases {
        let start = selection.for_tool(case.wants.as_ref());
        if start.taken != case.taken || start.left != case.left {
            faults.push(format!("{}: taken {:?}, left {:?}", case.why, start.taken, start.left));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
    // the hand-over reads the selection, it does not spend it
    assert_eq!(selection.items().len(), 6);
}

#[test]
fn what_a_tool_leaves_is_said_with_its_count_and_nothing_is_said_when_it_takes_all() {
    let m = mixed();
    let selection = selected(&m);
    let start = selection.for_tool(&WholeBodies);
    let said = start.left_said().expect("four things are left");
    assert_eq!(said.key, MessageKey::Builtin(key!("select-left-by-tool")));
    assert!(said.args.iter().any(|arg| arg.name == "count" && arg.value == Arg::Count(4)), "{said:?}");

    let mut bodies = Selection::default();
    bodies.apply(SelectionChange::of(SelectionOp::Replace, vec![m.body, m.other_body]), &NoRows);
    assert_eq!(bodies.for_tool(&WholeBodies).left_said(), None);
    assert_eq!(Selection::default().for_tool(&WholeBodies).left_said(), None);
}
