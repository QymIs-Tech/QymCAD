//! The expansion of a pick, over every item x every kind of slot a tool can have (edges or faces, one or a set) x every
//! kind of element clicked, in a part and in an assembly, with and without a tool in hand: an item is offered exactly
//! when it is reckoned from what was clicked and gives what the slot takes; and every item builds its description from
//! what was clicked once it has what it needs.

use qymcad_doc::{
    Axis3, BodyRef, BodySlot, ComponentKind, ExtremeEnd, FeatureCode, Id, IdAlloc, NameId, Node, Picked as TopoPick,
    PlaceHint, RoleFilter, TopoKind, TopoQuery,
};
use qymcad_help::ArticleId;
use qymcad_math::{Point3, Unit3, tol};
use qymcad_phrase::{MessageKey, key};
use qymcad_pick::{PickScope, WantKind, Wants};
use qymcad_select::SubRef;
use qymcad_tool::{
    AfterApply, ArticleRef, BoxLayout, BoxPlace, Code, Ends, ExpandAt, ExpandCount, ExpandFrom, ExpandGives, ExpandOn,
    Expansion, Flow, IconId, IconRef, Need, OpKind, PreviewKind, ProductKind, Remember, Reset, Shown, SlotKey,
    SlotSpec, Takes, TakesBefore, ToolHead, ToolId, ToolSpec, WorkbenchId, expansions,
};

/// What a tool's slot takes in a row of the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SlotTakes {
    kinds: &'static [WantKind],
    takes: Takes,
}

/// The kinds of slot a tool of a part has: a blend's (edges and faces, a set), a shell's (faces, a set), a push's
/// (one face), a datum's (a vertex, one), a body's (a whole body).
const SLOTS: [SlotTakes; 5] = [
    SlotTakes { kinds: &[WantKind::Edge, WantKind::Face], takes: Takes::Many { max: None } },
    SlotTakes { kinds: &[WantKind::Face], takes: Takes::Many { max: None } },
    SlotTakes { kinds: &[WantKind::Face], takes: Takes::One },
    SlotTakes { kinds: &[WantKind::AnyVertex], takes: Takes::One },
    SlotTakes { kinds: &[WantKind::Body], takes: Takes::One },
];

/// A tool whose one slot takes `slot`.
fn spec(slot: SlotTakes) -> ToolSpec {
    ToolSpec {
        id: ToolId {
            bench: WorkbenchId::new("part").expect("a bench"),
            tool: Code::new("expand-check").expect("a code"),
        },
        head: ToolHead {
            name: MessageKey::Builtin(key!("cmd-box")),
            icon: IconRef::Builtin(IconId::PartBox),
            help: ArticleRef::Builtin(ArticleId::new("part/box").expect("an article")),
        },
        flow: Flow::Command,
        modes: Vec::new(),
        switches: Vec::new(),
        presses: Vec::new(),
        slots: vec![SlotSpec {
            key: SlotKey::new("picked").expect("a slot key"),
            ask: MessageKey::Builtin(key!("hint-body-edges")),
            readout: MessageKey::Builtin(key!("cmd-taken-edges")),
            wants: Wants { kinds: slot.kinds.to_vec(), scope: PickScope::AnyVisible },
            rows: Vec::new(),
            takes: slot.takes,
            need: Need::Required,
            before: TakesBefore::FromSelection,
            reset: Reset::Offered,
            shown: Shown::Always,
            picks: Shown::Always,
        }],
        fields: Vec::new(),
        handles: Vec::new(),
        ends: Ends::ApplyCancel,
        after_apply: AfterApply::PutDown,
        product: ProductKind::Operation(OpKind::Feature(FeatureCode::Fillet)),
        reopens: Vec::new(),
        remembers: Remember::Nothing,
        box_place: BoxPlace::ByPicks,
        preview: PreviewKind::OfOperation,
        layout: BoxLayout::default(),
    }
}

/// The node of the checks.
fn node() -> Id<Node> {
    IdAlloc::past(7, None).fresh()
}

/// A body of the checks.
fn body() -> BodyRef {
    BodyRef { node: node(), slot: BodySlot::OWN }
}

/// What the table says a slot of `slot` takes: edges first, then faces; none for a slot of neither.
fn takes_of(slot: SlotTakes) -> Option<ExpandGives> {
    let kind = if slot.kinds.contains(&WantKind::Edge) {
        TopoKind::Edge
    } else if slot.kinds.contains(&WantKind::Face) {
        TopoKind::Face
    } else {
        return None;
    };
    let count = if slot.takes == Takes::One { ExpandCount::One } else { ExpandCount::Many };
    Some(ExpandGives { kind, count })
}

#[test]
fn every_item_is_offered_exactly_when_it_starts_from_the_click_and_gives_what_the_slot_takes() {
    let clicks = [SubRef::face(body(), NameId::from_bits(1)), SubRef::edge(body(), NameId::from_bits(2))];
    let mut failures = Vec::new();
    for slot in SLOTS {
        let spec = spec(slot);
        for on in clicks {
            for worked_in in [ComponentKind::Part, ComponentKind::Assembly] {
                let menu = expansions(&ExpandAt { held: Some(&spec), worked_in, on: Some(on) });
                let offered = menu.as_ref().map(|menu| menu.items.clone()).unwrap_or_default();
                for item in Expansion::ALL {
                    let from = if on.kind() == TopoKind::Face { ExpandFrom::Face } else { ExpandFrom::Edge };
                    let fits = takes_of(slot).is_some_and(|takes| {
                        item.from() == from
                            && item.gives().kind == takes.kind
                            && (takes.count == ExpandCount::Many || item.gives().count == ExpandCount::One)
                    });
                    let wanted = worked_in == ComponentKind::Part && fits;
                    if offered.contains(&item) != wanted {
                        failures.push(format!(
                            "{slot:?} x {:?} x {worked_in:?} x {item:?}: offered {}",
                            on.kind(),
                            !wanted
                        ));
                    }
                }
                if menu.is_some() && offered.is_empty() {
                    failures.push(format!("{slot:?} x {:?}: a menu with no item", on.kind()));
                }
            }
        }
        let none = expansions(&ExpandAt { held: None, worked_in: ComponentKind::Part, on: Some(clicks[0]) });
        if none.is_some() {
            failures.push("a menu with nothing in hand".to_owned());
        }
        let nothing = expansions(&ExpandAt { held: Some(&spec), worked_in: ComponentKind::Part, on: None });
        if nothing.is_some() {
            failures.push("a menu over nothing".to_owned());
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn every_item_builds_its_description_from_what_was_clicked_once_it_has_what_it_needs() {
    let up = Unit3::Z;
    let seen = PlaceHint { at: Point3::ORIGIN, way: Some(up) };
    let picked = TopoPick { name: NameId::from_bits(1), seen: Some(seen) };
    let second = TopoPick { name: NameId::from_bits(3), seen: None };
    let node = node();
    let whole = ExpandOn { picked, second: Some(second), node: Some(node) };
    let bare = ExpandOn { picked: TopoPick { name: picked.name, seen: None }, second: None, node: None };
    let mut failures = Vec::new();
    for item in Expansion::ALL {
        let want = match item {
            Expansion::FaceEdges => TopoQuery::Adjacent { faces: Box::new(TopoQuery::Pick(picked)) },
            Expansion::Parallel => TopoQuery::Oriented { direction: up, within: tol::DESCRIBED_TURN },
            Expansion::Topmost => TopoQuery::Extreme { axis: Axis3::Z, end: ExtremeEnd::Greatest },
            Expansion::Largest => TopoQuery::Largest,
            Expansion::TangentChain => {
                TopoQuery::TangentChain { seed: Box::new(TopoQuery::Pick(picked)), within: tol::DESCRIBED_TURN }
            }
            Expansion::Between => TopoQuery::Between {
                first: Box::new(TopoQuery::Pick(picked)),
                second: Box::new(TopoQuery::Pick(second)),
            },
            Expansion::NodeFaces => TopoQuery::OfNode { node, roles: RoleFilter::Every },
        };
        if item.query(&whole) != Some(want.clone()) {
            failures.push(format!("{item:?}: built {:?}, want {want:?}", item.query(&whole)));
        }
        let needs = matches!(item, Expansion::Parallel | Expansion::Between | Expansion::NodeFaces);
        if item.query(&bare).is_some() == needs {
            failures.push(format!("{item:?}: without what it needs it built {:?}", item.query(&bare)));
        }
        if item.needs_second() != (item == Expansion::Between) {
            failures.push(format!("{item:?}: waits for a second face"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
