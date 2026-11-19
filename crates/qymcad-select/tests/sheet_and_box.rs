//! Clicks and boxes on the sheet of a sketch and in the 3D view, as the selection sees them: a plain click takes one
//! thing, a click aside gives it back, Shift adds, Esc empties; a box gives its things to the selection once each, a
//! box with Shift keeps what was picked and never lets a boxed thing go.
//!
//! What a box holds (wholly inside from left to right, touching from right to left) is the picker's answer and is not
//! asked here; here the things a box answered are given to the one door the way the window gives them: a click on
//! the sheet reads the row of `PlaceKind::Sheet`, a finished box reads the row of `PlaceKind::Viewport`.

use qymcad_doc::{AnyId, ComponentRec, EntityRec, IdAlloc, ItemRef, SketchPointRec};
use qymcad_select::{Modifiers, NoRows, Picked, PlaceKind, Selection, SelectionChange, SelectionOp, selection_op};

/// The things of a sketch of a 5 x 5 square and a tall 5 x 20 shape beside it, and two parts of an assembly.
struct Things {
    /// The four sides of the square, bottom, right, top, left.
    sides: [Picked; 4],
    /// The four corners of the square.
    corners: [Picked; 4],
    /// The centre point of the square.
    centre: Picked,
    /// The bottom side of the tall shape.
    tall_bottom: Picked,
    /// A corner of the tall shape.
    tall_corner: Picked,
    /// Two parts standing apart.
    parts: [Picked; 2],
}

fn things() -> Things {
    let mut ids = IdAlloc::past(1, None);
    let mut line = || Picked::whole(ItemRef::Record(AnyId::Entity(ids.fresh::<EntityRec>())));
    let sides = [line(), line(), line(), line()];
    let tall_bottom = line();
    let mut point = || Picked::whole(ItemRef::Record(AnyId::SketchPoint(ids.fresh::<SketchPointRec>())));
    let corners = [point(), point(), point(), point()];
    let centre = point();
    let tall_corner = point();
    let mut part = || Picked::whole(ItemRef::Record(AnyId::Component(ids.fresh::<ComponentRec>())));
    let parts = [part(), part()];
    Things { sides, corners, centre, tall_bottom, tall_corner, parts }
}

/// One action of a hand on the sheet.
#[derive(Clone, Copy)]
enum Step {
    /// A click on a thing with keys held.
    Click { picked: Picked, keys: Modifiers },
    /// A plain click on the empty sheet beside the shapes: a change with no items.
    Aside,
    /// Esc with nothing being drawn and no tool in hand.
    Esc,
}

/// A run of steps on the sheet and the selection it leaves.
struct SheetRun {
    why: &'static str,
    steps: Vec<Step>,
    items: Vec<Picked>,
    anchor: Option<Picked>,
}

fn on_sheet(selection: &mut Selection, step: Step) {
    let change = match step {
        Step::Click { picked, keys } => SelectionChange::of(selection_op(PlaceKind::Sheet, keys), vec![picked]),
        Step::Aside => SelectionChange::of(selection_op(PlaceKind::Sheet, Modifiers::NONE), Vec::new()),
        Step::Esc => SelectionChange::of(SelectionOp::Clear, Vec::new()),
    };
    selection.apply(change, &NoRows);
}

#[test]
fn a_click_on_the_sheet_takes_one_thing_shift_adds_and_a_click_aside_or_esc_gives_back() {
    let t = things();
    let [bottom, right, top, _left] = t.sides;
    let [corner, ..] = t.corners;
    let click = |picked: Picked| Step::Click { picked, keys: Modifiers::NONE };
    let shift = |picked: Picked| Step::Click { picked, keys: Modifiers::SHIFT };
    let runs = [
        SheetRun { why: "nothing is picked before a click", steps: vec![], items: vec![], anchor: None },
        SheetRun {
            why: "a click on a line takes one thing",
            steps: vec![click(bottom)],
            items: vec![bottom],
            anchor: Some(bottom),
        },
        SheetRun {
            why: "a click on the empty sheet gives back what was picked",
            steps: vec![click(bottom), Step::Aside],
            items: vec![],
            anchor: None,
        },
        SheetRun {
            why: "two lines clicked with Shift are two picked",
            steps: vec![click(bottom), shift(t.tall_bottom)],
            items: vec![bottom, t.tall_bottom],
            anchor: Some(t.tall_bottom),
        },
        SheetRun {
            why: "a third line with Shift makes three picked",
            steps: vec![click(bottom), shift(t.tall_bottom), shift(top)],
            items: vec![bottom, t.tall_bottom, top],
            anchor: Some(top),
        },
        SheetRun {
            why: "Esc gives back what is picked",
            steps: vec![click(bottom), shift(right), Step::Esc],
            items: vec![],
            anchor: None,
        },
        SheetRun {
            why: "a plain click on a line after Shift clicks leaves that line alone",
            steps: vec![shift(bottom), shift(right), click(top)],
            items: vec![top],
            anchor: Some(top),
        },
        SheetRun {
            why: "a plain click on a point after Shift clicks on lines leaves that point alone",
            steps: vec![shift(bottom), shift(right), click(corner)],
            items: vec![corner],
            anchor: Some(corner),
        },
        SheetRun {
            why: "a Shift click on a point keeps the lines picked",
            steps: vec![shift(bottom), shift(right), shift(corner)],
            items: vec![bottom, right, corner],
            anchor: Some(corner),
        },
        SheetRun {
            why: "a plain click on a line picked among others leaves it alone, not lets it go",
            steps: vec![click(bottom), shift(right), click(right)],
            items: vec![right],
            anchor: Some(right),
        },
    ];
    let mut faults = Vec::new();
    for run in runs {
        let mut selection = Selection::default();
        for step in run.steps {
            on_sheet(&mut selection, step);
        }
        if selection.items() != run.items.as_slice() || selection.anchor() != run.anchor {
            faults.push(format!("{}: items {:?}, anchor {:?}", run.why, selection.items(), selection.anchor()));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A finished box given to the selection over what was picked before it.
struct BoxCase {
    why: &'static str,
    before: Vec<Picked>,
    keys: Modifiers,
    boxed: Vec<Picked>,
    items: Vec<Picked>,
}

#[test]
fn a_box_gives_its_things_once_each_and_a_box_with_shift_keeps_what_was_picked() {
    let t = things();
    let square: Vec<Picked> = t.sides.iter().chain(t.corners.iter()).copied().chain([t.centre]).collect();
    let crossing: Vec<Picked> = square.iter().copied().chain([t.tall_bottom, t.tall_corner]).collect();
    // a corner is met by the box through both of its lines: the picker may name it twice
    let twice: Vec<Picked> = square.iter().copied().chain(t.corners).collect();
    let cases = [
        BoxCase {
            why: "a box wholly about the square takes its 9 things",
            before: vec![t.tall_bottom],
            keys: Modifiers::NONE,
            boxed: square.clone(),
            items: square.clone(),
        },
        BoxCase {
            why: "a crossing box takes what it touches as well: 11 things",
            before: vec![],
            keys: Modifiers::NONE,
            boxed: crossing.clone(),
            items: crossing.clone(),
        },
        BoxCase {
            why: "a thing the box met twice is selected once",
            before: vec![],
            keys: Modifiers::NONE,
            boxed: twice,
            items: square.clone(),
        },
        BoxCase {
            why: "a box with Shift adds what it holds to what was picked",
            before: vec![t.tall_bottom],
            keys: Modifiers::SHIFT,
            boxed: square.clone(),
            items: [t.tall_bottom].into_iter().chain(square.iter().copied()).collect(),
        },
        BoxCase {
            why: "a box with Shift over a thing already picked keeps it",
            before: vec![t.sides[0], t.tall_bottom],
            keys: Modifiers::SHIFT,
            boxed: square.clone(),
            items: [t.sides[0], t.tall_bottom].into_iter().chain(square.iter().skip(1).copied()).collect(),
        },
        BoxCase {
            why: "a frame round two parts takes them both",
            before: vec![],
            keys: Modifiers::NONE,
            boxed: t.parts.to_vec(),
            items: t.parts.to_vec(),
        },
        BoxCase {
            why: "a box round nothing without keys empties the selection",
            before: vec![t.parts[0]],
            keys: Modifiers::NONE,
            boxed: vec![],
            items: vec![],
        },
        BoxCase {
            why: "a box round nothing with Shift keeps the selection",
            before: vec![t.parts[0]],
            keys: Modifiers::SHIFT,
            boxed: vec![],
            items: vec![t.parts[0]],
        },
    ];
    let mut faults = Vec::new();
    for case in cases {
        let mut selection = Selection::default();
        selection.apply(SelectionChange::of(SelectionOp::Replace, case.before), &NoRows);
        let op = selection_op(PlaceKind::Viewport, case.keys);
        selection.apply(SelectionChange::of(op, case.boxed), &NoRows);
        if selection.items() != case.items.as_slice() {
            faults.push(format!("{}: {} items {:?}", case.why, selection.items().len(), selection.items()));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
