//! The usual filling of the slots of a tool, as every workbench's hooks call it: a pick goes into the slot that wants
//! it, a click on what a slot holds lets it go, a pick no slot takes is refused in words; what was selected before the
//! command is sorted into the slots the take starts with; Esc steps back one pick, a command's Esc lets every pick go,
//! and an Esc with nothing left puts the tool down. Driven on the doors of `usual` over a spec laid out as data, the
//! way a workbench declares its tools.

use qymcad_doc::{BodyRef, BodySlot, FeatureCode, IdAlloc, ItemRef, NameId};
use qymcad_help::ArticleId;
use qymcad_math::Point3;
use qymcad_phrase::{MessageKey, key};
use qymcad_pick::{EmptyPlace, Hit, PickScope, WantKind, Wants};
use qymcad_select::{Modifiers, Picked, SubRef, ToolStart as Handed};
use qymcad_tool::{
    AfterApply, ArticleRef, Back, BoxLayout, BoxPlace, Code, Ends, Flow, Gesture, GrabReach, HitAnswer, IconId,
    IconRef, Need, OpKind, Origin, Pick, PointerPlace, PreviewKind, ProductKind, Remember, Reset, Shown, SlotFill,
    SlotKey, SlotPut, SlotSpec, SlotValue, Takes, TakesBefore, ToolHead, ToolId, ToolSpec, ToolStart, ToolState,
    WorkbenchId, usual,
};

/// One slot of a tool of the checks.
#[derive(Clone, Copy)]
struct SlotOf {
    code: &'static str,
    kinds: &'static [WantKind],
    takes: Takes,
    before: TakesBefore,
}

/// The first body of a boolean: one body, taken from the selection.
const TARGET: SlotOf =
    SlotOf { code: "target", kinds: &[WantKind::Body], takes: Takes::One, before: TakesBefore::FromSelection };

/// The bodies a boolean takes away: any number, taken from the selection.
const TOOLS: SlotOf = SlotOf {
    code: "tools",
    kinds: &[WantKind::Body],
    takes: Takes::Many { max: None },
    before: TakesBefore::FromSelection,
};

/// The faces of a shell: any number.
const FACES: SlotOf = SlotOf {
    code: "faces",
    kinds: &[WantKind::Face],
    takes: Takes::Many { max: None },
    before: TakesBefore::FromSelection,
};

/// The two faces of a "between" choice: exactly two.
const PAIR: SlotOf = SlotOf {
    code: "pair",
    kinds: &[WantKind::Face],
    takes: Takes::Exactly { count: 2 },
    before: TakesBefore::FromSelection,
};

/// A slot that waits for picks made with the tool in hand and takes nothing of the selection.
const LATER: SlotOf = SlotOf { code: "later", kinds: &[WantKind::Body], takes: Takes::One, before: TakesBefore::Never };

fn key_of(slot: SlotOf) -> SlotKey {
    SlotKey::new(slot.code).expect("a slot key")
}

fn slot_spec(slot: SlotOf) -> SlotSpec {
    SlotSpec {
        key: key_of(slot),
        ask: MessageKey::Builtin(key!("hint-body-edges")),
        readout: MessageKey::Builtin(key!("cmd-taken-edges")),
        wants: Wants { kinds: slot.kinds.to_vec(), scope: PickScope::AnyVisible },
        rows: Vec::new(),
        takes: slot.takes,
        need: Need::Required,
        before: slot.before,
        reset: Reset::Offered,
        shown: Shown::Always,
        picks: Shown::Always,
    }
}

/// A tool whose slots are `slots`, in that order.
fn spec(slots: &[SlotOf]) -> ToolSpec {
    ToolSpec {
        id: ToolId {
            bench: WorkbenchId::new("part").expect("a bench"),
            tool: Code::new("slots-check").expect("a code"),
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
        slots: slots.iter().copied().map(slot_spec).collect(),
        fields: Vec::new(),
        handles: Vec::new(),
        ends: Ends::ApplyCancel,
        after_apply: AfterApply::PutDown,
        product: ProductKind::Operation(OpKind::Feature(FeatureCode::Shell)),
        reopens: Vec::new(),
        remembers: Remember::Nothing,
        box_place: BoxPlace::ByPicks,
        preview: PreviewKind::OfOperation,
        layout: BoxLayout::default(),
    }
}

/// The body of the `n`-th node of the checks.
fn body(n: u64) -> BodyRef {
    BodyRef { node: IdAlloc::past(n, None).fresh(), slot: BodySlot::OWN }
}

/// The face `name` of `body`.
fn face(body: BodyRef, name: u64) -> SubRef {
    SubRef::face(body, NameId::from_bits(name))
}

/// A click with the tool in hand on `on`, at the origin of the world.
fn click(on: Hit) -> Pick {
    Pick {
        on,
        at: PointerPlace::Space(Point3::ORIGIN),
        modifiers: Modifiers::NONE,
        gesture: Gesture::Click,
        grab: GrabReach::least(),
        corner: None,
    }
}

fn face_hit(body: BodyRef, name: u64) -> Hit {
    Hit::Face { item: ItemRef::Body(body), face: face(body, name), at: Point3::ORIGIN }
}

fn whole(body: BodyRef) -> SlotValue {
    SlotValue::Item(Picked::whole(ItemRef::Body(body)))
}

fn face_value(body: BodyRef, name: u64) -> SlotValue {
    SlotValue::Item(Picked { item: ItemRef::Body(body), sub: Some(face(body, name)) })
}

/// `state` with `slot` holding `values`.
fn holding(mut state: ToolState, slot: SlotOf, values: Vec<SlotValue>) -> ToolState {
    state.slots.insert(key_of(slot), SlotFill::of(values));
    state
}

/// One case of the filling by a pick: the tool, what it holds, the click and the answer wanted.
struct FillCase {
    what: &'static str,
    slots: &'static [SlotOf],
    state: ToolState,
    pick: Pick,
    wanted: HitAnswer,
}

#[test]
fn a_pick_goes_into_the_slot_that_wants_it_and_a_pick_no_slot_takes_is_refused_in_words() {
    let first = body(7);
    let second = body(8);
    let put = |slot: SlotOf, value| SlotPut { slot: key_of(slot), value };
    let cases = vec![
        FillCase {
            what: "a face for a set of faces is added to it",
            slots: &[FACES],
            state: ToolState::empty(),
            pick: click(face_hit(first, 1)),
            wanted: HitAnswer::Toggle(put(FACES, face_value(first, 1))),
        },
        FillCase {
            what: "a face for a slot of bodies is taken as its body",
            slots: &[TARGET],
            state: ToolState::empty(),
            pick: click(face_hit(first, 1)),
            wanted: HitAnswer::Fill(put(TARGET, whole(first))),
        },
        FillCase {
            what: "the first body goes to A, the next to B once A is full",
            slots: &[TARGET, TOOLS],
            state: holding(ToolState::empty(), TARGET, vec![whole(first)]),
            pick: click(Hit::Body { item: ItemRef::Body(second) }),
            wanted: HitAnswer::Toggle(put(TOOLS, whole(second))),
        },
        FillCase {
            what: "a body for a full slot of one replaces what it holds",
            slots: &[TARGET],
            state: holding(ToolState::empty(), TARGET, vec![whole(first)]),
            pick: click(Hit::Body { item: ItemRef::Body(second) }),
            wanted: HitAnswer::Fill(put(TARGET, whole(second))),
        },
        FillCase {
            what: "a third face for a pair already full is handled, not dropped",
            slots: &[PAIR],
            state: holding(ToolState::empty(), PAIR, vec![face_value(first, 1), face_value(first, 2)]),
            pick: click(face_hit(first, 3)),
            wanted: HitAnswer::Fill(put(PAIR, face_value(first, 3))),
        },
        FillCase {
            what: "a click on empty space for a tool of faces is refused in words",
            slots: &[FACES],
            state: ToolState::empty(),
            pick: click(Hit::Place { place: EmptyPlace::Space { at: Point3::ORIGIN } }),
            wanted: HitAnswer::Refuse(usual::pick_not_taken()),
        },
    ];
    let mut faults = Vec::new();
    for case in cases {
        let got = usual::fill_by_wants(&spec(case.slots), &case.state, &case.pick);
        if got != case.wanted {
            faults.push(format!("{}: got {got:?}, wanted {:?}", case.what, case.wanted));
        }
    }
    assert!(faults.is_empty(), "{} of the picks were placed otherwise:\n{}", faults.len(), faults.join("\n"));
}

#[test]
fn a_click_on_what_a_slot_holds_lets_it_go_and_a_click_on_something_new_is_left_to_the_usual_rule() {
    let first = body(7);
    let spec = spec(&[FACES]);
    let state = holding(ToolState::empty(), FACES, vec![face_value(first, 1)]);
    let again = usual::let_go_again(&spec, &state, &click(face_hit(first, 1)), &key_of(FACES));
    assert_eq!(
        again,
        Some(HitAnswer::Toggle(SlotPut { slot: key_of(FACES), value: face_value(first, 1) })),
        "a second click on the face held lets it go"
    );
    let other = usual::let_go_again(&spec, &state, &click(face_hit(first, 2)), &key_of(FACES));
    assert_eq!(other, None, "a click on another face is not a letting go");
    let empty = usual::let_go_again(&spec, &ToolState::empty(), &click(face_hit(first, 1)), &key_of(FACES));
    assert_eq!(empty, None, "an empty slot has nothing to let go");
}

/// One row of the room of a slot: how it takes, how many it holds, whether one more fits.
struct RoomCase {
    takes: Takes,
    held: usize,
    room: bool,
}

#[test]
fn a_slot_has_room_until_it_holds_what_it_takes() {
    let rows = [
        RoomCase { takes: Takes::One, held: 0, room: true },
        RoomCase { takes: Takes::One, held: 1, room: false },
        RoomCase { takes: Takes::Many { max: None }, held: 0, room: true },
        RoomCase { takes: Takes::Many { max: None }, held: 100, room: true },
        RoomCase { takes: Takes::Many { max: Some(2) }, held: 1, room: true },
        RoomCase { takes: Takes::Many { max: Some(2) }, held: 2, room: false },
        RoomCase { takes: Takes::Exactly { count: 3 }, held: 2, room: true },
        RoomCase { takes: Takes::Exactly { count: 3 }, held: 3, room: false },
    ];
    let mut faults = Vec::new();
    for row in rows {
        let slot = slot_spec(SlotOf { takes: row.takes, ..FACES });
        let got = usual::has_room(&slot, row.held);
        if got != row.room {
            faults.push(format!("{:?} holding {}: room {got}, wanted {}", row.takes, row.held, row.room));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn what_was_selected_before_the_command_lands_in_its_slots_in_the_order_selected() {
    let bodies = [body(7), body(8), body(9)];
    let handed = Handed {
        taken: bodies.iter().map(|b| Picked::whole(ItemRef::Body(*b))).collect(),
        left: Vec::new(),
        places: Vec::new(),
    };
    // a boolean: A takes the first body, B the rest, in the order they were selected
    let boolean = spec(&[TARGET, TOOLS]);
    let sorted = usual::sort_into_slots(&boolean, &handed);
    let values = |slot: SlotOf| sorted.picks.get(&key_of(slot)).map(|fill| fill.values().to_vec()).unwrap_or_default();
    assert_eq!(values(TARGET), vec![whole(bodies[0])], "A holds the first body selected");
    assert_eq!(values(TOOLS), vec![whole(bodies[1]), whole(bodies[2])], "B holds the others, in order");
    assert!(sorted.left.is_empty(), "nothing is left over: {:?}", sorted.left);
    let start =
        ToolStart { picks: sorted.picks.clone(), left: sorted.left.clone(), ..ToolStart::nothing(Origin::Button) };
    let state = usual::start_from_selection(&boolean, &start);
    assert_eq!(state.values(&key_of(TARGET)), values(TARGET).as_slice(), "the take starts with A filled");
    assert_eq!(state.values(&key_of(TOOLS)), values(TOOLS).as_slice(), "the take starts with B filled");
    assert_eq!(state.origin, Origin::Button, "the take keeps where it was taken");
    // a slot that waits for picks made with the tool in hand takes nothing of the selection: it is left, and said
    let waiting = usual::sort_into_slots(&spec(&[LATER]), &handed);
    assert!(waiting.picks.is_empty(), "a slot that waits took the selection: {:?}", waiting.picks);
    assert_eq!(waiting.left.len(), 3, "the selection no slot takes is left, never dropped");
    // a single slot of one: the first body lands, the rest is left
    let single = usual::sort_into_slots(&spec(&[TARGET]), &handed);
    assert_eq!(single.picks.get(&key_of(TARGET)).map(|fill| fill.values().len()), Some(1), "one body in a slot of one");
    assert_eq!(single.left.len(), 2, "what finds no room is left");
}

#[test]
fn the_first_esc_lets_every_pick_go_and_the_next_puts_the_tool_down() {
    let first = body(7);
    let second = body(8);
    let boolean = spec(&[TARGET, TOOLS]);
    let both = holding(holding(ToolState::empty(), TARGET, vec![whole(first)]), TOOLS, vec![whole(second)]);
    // one Esc lets every pick go at once, the next puts the tool down
    let Back::Replace(after) = usual::release_every_pick(&boolean, &both) else {
        panic!("the first Esc does not let the picks go: {:?}", usual::release_every_pick(&boolean, &both));
    };
    assert!(after.slots.is_empty(), "a pick is still held after the first Esc: {:?}", after.slots);
    assert_eq!(usual::release_every_pick(&boolean, &after), Back::Nothing, "the second Esc puts the tool down");
    assert_eq!(usual::release_every_pick(&boolean, &ToolState::empty()), Back::Nothing, "with nothing held, put down");
}
