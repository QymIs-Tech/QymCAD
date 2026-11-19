//! Every row of every mouse layout does exactly what it declares, no two rows of a layout answer the same pointer, the
//! sheet leaves the left button to the sketch, and the latches of the two layouts that have them take and let go.

use std::collections::HashSet;
use std::time::Duration;

use qymcad_math::Point3;
use qymcad_settings::{Choice, MouseNav};
use qymcad_view::{
    Began, Button, ButtonSet, Drag, GestureState, GestureZoom, ModSet, Modifier, NavAction, NavRow, NavTable, Over,
    PointerInput, Press, ScreenPoint, ScreenVec, Start, nav_action, nav_table, sheet_action, sheet_rows, zoom_steps,
};

/// A pointer at rest over the canvas, nothing held.
pub(crate) fn rest() -> PointerInput {
    PointerInput {
        held: ButtonSet::NONE,
        pressed: ButtonSet::NONE,
        drag: Drag::None,
        mods: ModSet::NONE,
        at: ScreenPoint { x: 300.0, y: 200.0 },
        moved: ScreenVec::ZERO,
        wheel: 0.0,
        over: Over::Canvas,
        began: Began::OnModel,
        now: Duration::ZERO,
    }
}

/// The pointer that makes `row`: a drag by any button is made with the right one, which no layout keeps for the
/// sketch or the frame.
pub(crate) fn making(row: NavRow) -> PointerInput {
    let moved = ScreenVec { x: 4.0, y: -3.0 };
    let began = match row.start {
        Start::Anywhere | Start::OnModel => Began::OnModel,
        Start::EmptySpace => Began::OnEmpty,
    };
    let base = PointerInput { mods: row.gesture.mods, moved, began, ..rest() };
    match row.gesture.press {
        Press::AnyButton => PointerInput { held: ButtonSet::of(&[Button::Right]), drag: Drag::OnCanvas, ..base },
        Press::Buttons(buttons) => PointerInput { held: buttons, drag: Drag::OnCanvas, ..base },
        Press::NoButton => base,
    }
}

#[test]
fn every_row_of_every_layout_does_exactly_what_it_declares() {
    for layout in MouseNav::ALL {
        let table = nav_table(*layout);
        assert_eq!(table.layout, *layout);
        for row in &table.rows {
            assert_eq!(nav_action(&table, &making(*row)), Some(row.action), "{layout:?}: {row:?}");
        }
    }
}

#[test]
fn every_layout_turns_and_moves_the_view_and_no_two_rows_answer_one_pointer() {
    for layout in MouseNav::ALL {
        let table = nav_table(*layout);
        let actions: HashSet<NavAction> = table.rows.iter().map(|row| row.action).collect();
        assert!(actions.contains(&NavAction::Orbit), "{layout:?} cannot turn the view");
        assert!(actions.contains(&NavAction::Pan), "{layout:?} cannot move the view");
        for (index, row) in table.rows.iter().enumerate() {
            for other in table.rows.iter().skip(index + 1) {
                let same = row.gesture == other.gesture && row.start == other.start;
                assert!(!same, "{layout:?} has two rows of one gesture: {row:?} and {other:?}");
            }
        }
    }
}

#[test]
fn a_pointer_at_rest_or_with_an_extra_button_or_modifier_makes_no_row() {
    for layout in MouseNav::ALL {
        let table = nav_table(*layout);
        assert_eq!(nav_action(&table, &rest()), None, "{layout:?}");
        let every_modifier = ModSet::of(&[Modifier::Shift, Modifier::Ctrl, Modifier::Alt]);
        for row in &table.rows {
            let extra = PointerInput { mods: every_modifier, ..making(*row) };
            assert_eq!(nav_action(&table, &extra), None, "{layout:?}: modifiers are matched exactly");
        }
    }
}

#[test]
fn the_programs_own_layout_turns_from_the_model_frames_from_empty_space_and_takes_a_part_with_shift() {
    let table = nav_table(MouseNav::Qymcad);
    let left = PointerInput { held: ButtonSet::of(&[Button::Left]), drag: Drag::OnCanvas, ..rest() };
    assert_eq!(nav_action(&table, &PointerInput { began: Began::OnModel, ..left }), Some(NavAction::Orbit));
    assert_eq!(nav_action(&table, &PointerInput { began: Began::OnEmpty, ..left }), Some(NavAction::Frame));
    let shifted = PointerInput { mods: ModSet::of(&[Modifier::Shift]), ..left };
    assert_eq!(nav_action(&table, &PointerInput { began: Began::OnModel, ..shifted }), Some(NavAction::TakePart));
    assert_eq!(nav_action(&table, &PointerInput { began: Began::OnEmpty, ..shifted }), Some(NavAction::Pan));
}

#[test]
fn on_a_sheet_the_left_button_alone_is_the_sketchs_own_in_every_layout() {
    for layout in MouseNav::ALL {
        let table = nav_table(*layout);
        for mods in [ModSet::NONE, ModSet::of(&[Modifier::Shift]), ModSet::of(&[Modifier::Ctrl])] {
            let left = PointerInput { held: ButtonSet::of(&[Button::Left]), drag: Drag::OnCanvas, mods, ..rest() };
            assert_eq!(sheet_action(&table, &left), None, "{layout:?} took the sketch's left drag");
        }
        for row in &table.rows {
            if let Some(action) = sheet_action(&table, &making(*row)) {
                assert!(matches!(action, NavAction::Pan | NavAction::Zoom), "{layout:?} turned a flat sheet");
            }
        }
    }
    let ours = nav_table(MouseNav::Qymcad);
    let middle = PointerInput { held: ButtonSet::of(&[Button::Middle]), drag: Drag::OnCanvas, ..rest() };
    assert_eq!(sheet_action(&ours, &middle), Some(NavAction::Pan));
    for button in [Button::Middle, Button::Right] {
        let shifted = PointerInput {
            held: ButtonSet::of(&[button]),
            drag: Drag::OnCanvas,
            mods: ModSet::of(&[Modifier::Shift]),
            ..rest()
        };
        assert_eq!(sheet_action(&ours, &shifted), Some(NavAction::Pan), "Shift and {button:?} do not move the sheet");
    }
}

#[test]
fn every_sheet_row_of_every_layout_moves_the_sheet_as_it_declares_and_no_other_row_does() {
    for layout in MouseNav::ALL {
        let table = nav_table(*layout);
        let rows = sheet_rows(&table);
        for row in &rows {
            assert_eq!(sheet_action(&table, &making(*row)), Some(row.action), "{layout:?}: {row:?} as listed");
        }
        for row in table.rows.iter().filter(|row| !rows.contains(row)) {
            let answered = sheet_action(&table, &making(*row));
            assert!(
                answered.is_none() || rows.iter().any(|listed| Some(listed.action) == answered),
                "{layout:?}: {row:?} moves the sheet and is not listed"
            );
        }
    }
}

#[test]
fn the_wheel_zooms_except_on_the_touchpad_and_the_pen_zooms_sideways_too() {
    let wheel = PointerInput { wheel: 120.0, moved: ScreenVec { x: 10.0, y: -20.0 }, ..rest() };
    for layout in MouseNav::ALL {
        let table = nav_table(*layout);
        let steps = zoom_steps(&table, &wheel, GestureZoom::No).wheel;
        let expected = if *layout == MouseNav::Touchpad { 0.0 } else { 120.0 };
        assert!((steps - expected).abs() < 1e-12, "{layout:?}");
        let moved = zoom_steps(&table, &wheel, GestureZoom::Yes).wheel - steps;
        let expected_move = if *layout == MouseNav::Den { 30.0 } else { 20.0 };
        assert!((moved - expected_move).abs() < 1e-12, "{layout:?}: a movement up zooms nearer");
    }
}

/// A frame of a held press: the buttons, where, when, which went down this frame.
#[derive(Clone, Copy)]
struct Frame {
    held: ButtonSet,
    pressed: ButtonSet,
    at: ScreenPoint,
    millis: u64,
}

/// The navigation of one frame.
fn act(state: &mut GestureState, table: &NavTable, frame: Frame) -> Option<NavAction> {
    let drag = if frame.held.is_empty() { Drag::None } else { Drag::OnCanvas };
    let input = PointerInput {
        held: frame.held,
        pressed: frame.pressed,
        drag,
        at: frame.at,
        now: Duration::from_millis(frame.millis),
        ..rest()
    };
    state.action(table, &input)
}

#[test]
fn the_gesture_layouts_long_press_moves_the_view_and_a_moved_press_turns_it() {
    let table = nav_table(MouseNav::Gesture);
    let left = ButtonSet::of(&[Button::Left]);
    let none = ButtonSet::NONE;
    let at = ScreenPoint { x: 300.0, y: 200.0 };
    let mut held = GestureState::default();
    act(&mut held, &table, Frame { held: left, pressed: left, at, millis: 0 });
    let early = act(&mut held, &table, Frame { held: left, pressed: none, at, millis: 400 });
    assert_eq!(early, Some(NavAction::Orbit), "held 0.4 s is not a hold yet");
    let late = act(&mut held, &table, Frame { held: left, pressed: none, at, millis: 700 });
    assert_eq!(late, Some(NavAction::Pan), "held 0.7 s moves the view");
    assert_eq!(act(&mut held, &table, Frame { held: none, pressed: none, at, millis: 800 }), None);

    let mut moved = GestureState::default();
    act(&mut moved, &table, Frame { held: left, pressed: left, at, millis: 0 });
    let away = ScreenPoint { x: 320.0, y: 200.0 };
    act(&mut moved, &table, Frame { held: left, pressed: none, at: away, millis: 100 });
    let after = act(&mut moved, &table, Frame { held: left, pressed: none, at: away, millis: 900 });
    assert_eq!(after, Some(NavAction::Orbit), "a press led away before the hold stays a turn");
}

#[test]
fn the_cad_layouts_quick_click_under_the_middle_button_latches_the_zoom_until_it_goes_up() {
    let table = nav_table(MouseNav::Cad);
    let middle = ButtonSet::of(&[Button::Middle]);
    let chord = ButtonSet::of(&[Button::Middle, Button::Left]);
    let left = ButtonSet::of(&[Button::Left]);
    let none = ButtonSet::NONE;
    let at = ScreenPoint { x: 300.0, y: 200.0 };
    let mut quick = GestureState::default();
    let first = act(&mut quick, &table, Frame { held: middle, pressed: middle, at, millis: 0 });
    assert_eq!(first, Some(NavAction::Pan));
    act(&mut quick, &table, Frame { held: chord, pressed: left, at, millis: 100 });
    let latched = act(&mut quick, &table, Frame { held: middle, pressed: none, at, millis: 250 });
    assert_eq!(latched, Some(NavAction::Zoom), "a click of 0.15 s latches the zoom");
    let still = act(&mut quick, &table, Frame { held: middle, pressed: none, at, millis: 900 });
    assert_eq!(still, Some(NavAction::Zoom));
    assert_eq!(act(&mut quick, &table, Frame { held: none, pressed: none, at, millis: 1000 }), None);
    let again = act(&mut quick, &table, Frame { held: middle, pressed: middle, at, millis: 1100 });
    assert_eq!(again, Some(NavAction::Pan), "the latch let go with the middle button");

    let mut slow = GestureState::default();
    act(&mut slow, &table, Frame { held: middle, pressed: middle, at, millis: 0 });
    act(&mut slow, &table, Frame { held: chord, pressed: left, at, millis: 100 });
    let chord_held = act(&mut slow, &table, Frame { held: chord, pressed: none, at, millis: 800 });
    assert_eq!(chord_held, Some(NavAction::Orbit), "the chord held long turns the model");
    let after = act(&mut slow, &table, Frame { held: middle, pressed: none, at, millis: 900 });
    assert_eq!(after, Some(NavAction::Pan), "a slow click latches nothing");
}

#[test]
fn the_pivot_and_the_grip_are_taken_once_and_dropped_when_their_gesture_ends() {
    let table = nav_table(MouseNav::Qymcad);
    let turning = PointerInput { held: ButtonSet::of(&[Button::Right]), drag: Drag::OnCanvas, ..rest() };
    let mut state = GestureState::default();
    assert_eq!(state.action(&table, &turning), Some(NavAction::Orbit));
    let first = state.pivot_or(|| Point3 { x: 1.0, y: 2.0, z: 3.0 });
    let again = state.pivot_or(|| Point3 { x: 9.0, y: 9.0, z: 9.0 });
    assert_eq!(first, again, "the pivot was taken anew in the same turn");
    assert_eq!(state.action(&table, &rest()), None);
    assert_eq!(state.pivot, None);
}
