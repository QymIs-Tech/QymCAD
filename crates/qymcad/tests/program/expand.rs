//! The expansion of a pick, driven as a person drives it through real frames: a box built, a tool taken from its button,
//! a right click on the top face of the box. The menu of the view offers exactly the items the tool takes - the blend
//! of edges the ones that give edges, the shell the ones that give faces - and an item chosen fills the tool's slot
//! with what it finds; with nothing in hand the menu offers none.

use qymcad::harness::{Harness, SeenNode};
use qymcad_math::Point3;
use qymcad_phrase::Phrase;
use qymcad_scene::{BoundsOf, scene_bounds};
use qymcad_tool::Expansion;

use crate::hand::{click_at, empty_home, frame, frames, middle, press_key, start_on};

/// A tool of the check: its button, and what its slot takes.
struct Taken {
    /// The words of its button.
    button: &'static str,
    /// What its slot takes.
    takes: Kind,
}

/// What a tool's slot takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Edges,
    Faces,
}

const TOOLS: [Taken; 2] =
    [Taken { button: "Fillet", takes: Kind::Edges }, Taken { button: "Shell", takes: Kind::Faces }];

/// The button whose words are `words`.
fn button(harness: &Harness, words: &str) -> Option<SeenNode> {
    harness.seen().nodes.iter().find(|node| node.role == "Button" && node.label.as_deref() == Some(words)).cloned()
}

/// Press the button `words` and let the program settle.
fn press_button(harness: &mut Harness, words: &str) {
    let node = button(harness, words).unwrap_or_else(|| panic!("the button \"{words}\" is on screen"));
    click_at(harness, middle(&node));
    let _settled = harness.settle(400);
    frames(harness, 2);
}

/// Which face of what is shown a click aims at.
#[derive(Clone, Copy)]
enum Side {
    Top,
    Front,
}

/// The middle of the face `side` of what is shown, on screen.
fn face_middle(harness: &mut Harness, side: Side) -> egui::Pos2 {
    let view = harness.view().expect("the view");
    let span = scene_bounds(&view.scene, BoundsOf::All).expect("the box is shown");
    let middle = Point3 {
        x: f64::midpoint(span.min.x, span.max.x),
        y: f64::midpoint(span.min.y, span.max.y),
        z: f64::midpoint(span.min.z, span.max.z),
    };
    let at = match side {
        Side::Top => Point3 { z: span.max.z, ..middle },
        Side::Front => Point3 { y: span.min.y, ..middle },
    };
    qymcad_ui::pos_of(view.camera.project(at).screen)
}

/// A right click at `at` through real frames.
fn right_click(harness: &mut Harness, at: egui::Pos2) {
    frame(harness, vec![egui::Event::PointerMoved(at)]);
    let press = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    frame(harness, vec![press(true)]);
    frame(harness, vec![press(false)]);
    frames(harness, 2);
}

/// The words of every item of the expansion on screen.
fn offered(harness: &Harness) -> Vec<Expansion> {
    Expansion::ALL
        .into_iter()
        .filter(|item| {
            let words = harness.say(&Phrase::new(item.words()));
            harness.seen().nodes.iter().any(|node| node.label.as_deref() == Some(words.as_str()))
        })
        .collect()
}

/// The items a tool of `kind` is offered on a face clicked, by the table of the tool crate.
fn wanted(kind: Kind) -> Vec<Expansion> {
    let gives = if kind == Kind::Edges { qymcad_doc::TopoKind::Edge } else { qymcad_doc::TopoKind::Face };
    Expansion::ALL
        .into_iter()
        .filter(|item| item.from() == qymcad_tool::ExpandFrom::Face && item.gives().kind == gives)
        .collect()
}

/// The number of values the first slot of the tool in hand holds.
fn held_count(harness: &Harness) -> usize {
    harness
        .held(|tool| {
            tool.spec
                .slots
                .first()
                .and_then(|slot| tool.state.slots.get(&slot.key))
                .map_or(0, |fill| fill.values().len())
        })
        .unwrap_or(0)
}

#[test]
fn the_menu_of_the_view_offers_what_the_tool_in_hand_takes_and_an_item_fills_its_slot() {
    let home = empty_home();
    let mut harness = Harness::start(start_on(&home)).expect("the program starts");
    let _settled = harness.settle(120);
    press_button(&mut harness, "Box");
    press_key(&mut harness, egui::Key::Enter, 1);
    let _built = harness.settle(400);
    frames(&mut harness, 3);
    press_key(&mut harness, egui::Key::Escape, 1);
    let at = face_middle(&mut harness, Side::Top);

    right_click(&mut harness, at);
    let insert = harness.say(&Phrase::new(qymcad_phrase::key!("win-insert")));
    assert!(button(&harness, &insert).is_some(), "the right click opened the menu of the view, and it stays open");
    assert!(offered(&harness).is_empty(), "with nothing in hand the menu of the view offers no expansion");
    press_key(&mut harness, egui::Key::Escape, 1);
    frames(&mut harness, 2);

    let mut failures = Vec::new();
    for tool in TOOLS {
        press_button(&mut harness, tool.button);
        right_click(&mut harness, at);
        let got = offered(&harness);
        let want = wanted(tool.takes);
        if got != want {
            failures.push(format!("{}: offered {got:?}, want {want:?}", tool.button));
        }
        let first = want.first().copied().expect("an item for the tool");
        let words = harness.say(&Phrase::new(first.words()));
        if let Some(item) =
            harness.seen().nodes.iter().find(|node| node.label.as_deref() == Some(words.as_str())).cloned()
        {
            click_at(&mut harness, middle(&item));
            frames(&mut harness, 3);
            let count = held_count(&harness);
            // The top face of a box has four edges; of its faces only the top looks up.
            let expected = if first == Expansion::FaceEdges { 4 } else { 1 };
            if count != expected {
                failures.push(format!("{}: {first:?} filled the slot with {count}, want {expected}", tool.button));
            }
        }
        press_key(&mut harness, egui::Key::Escape, 3);
        frames(&mut harness, 2);
    }
    harness.quit();
    assert!(failures.is_empty(), "{failures:#?}");
}

/// THE SEAM OF TWO FACES TAKEN FROM THE MENU KEEPS ITS DESCRIPTION: the fillet in hand, the top face of a box right
/// clicked, "the edges between two faces" chosen and the front face clicked, the slot holds the edge between them and
/// the description it was found by (`TopoQuery::Between`), which the fillet records - so its set follows the part, not
/// a snapshot of today's names. Reported behaviour: the slot held the names alone, and an edit above lost the seam.
#[test]
fn the_seam_of_two_faces_taken_from_the_menu_keeps_its_description_in_the_slot() {
    let home = empty_home();
    let mut harness = Harness::start(start_on(&home)).expect("the program starts");
    let _settled = harness.settle(120);
    press_button(&mut harness, "Box");
    press_key(&mut harness, egui::Key::Enter, 1);
    let _built = harness.settle(400);
    frames(&mut harness, 3);
    press_key(&mut harness, egui::Key::Escape, 1);
    press_button(&mut harness, "Fillet");
    let top = face_middle(&mut harness, Side::Top);
    right_click(&mut harness, top);
    let words = harness.say(&Phrase::new(Expansion::Between.words()));
    let item = harness
        .seen()
        .nodes
        .iter()
        .find(|node| node.label.as_deref() == Some(words.as_str()))
        .cloned()
        .expect("the menu offers the edges between two faces");
    click_at(&mut harness, middle(&item));
    frames(&mut harness, 2);
    let front = face_middle(&mut harness, Side::Front);
    click_at(&mut harness, front);
    let _settled = harness.settle(400);
    frames(&mut harness, 3);
    let count = held_count(&harness);
    let described = harness
        .held(|tool| {
            tool.spec
                .slots
                .first()
                .and_then(|slot| tool.state.slots.get(&slot.key))
                .is_some_and(|fill| matches!(fill.query(), Some(qymcad_doc::TopoQuery::Between { .. })))
        })
        .unwrap_or(false);
    assert_eq!(count, 1, "the seam held");
    assert!(described, "the seam held with the description it was found by");
}
