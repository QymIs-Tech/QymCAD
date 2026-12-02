//! Every gesture of every mouse layout does what the released program listed for that layout, read from the released
//! list and not from the table it checks: a turn turns, a move moves, a zoom scales, the frame and the part are taken
//! where the program takes them, the sheet of a sketch leaves the left button to the sketch, a window held by its
//! title bar moves no view, and each movement of the view does its own and nothing else.

use std::collections::BTreeSet;

use std::time::Duration;

use qymcad_math::{Angle, Point3};
use qymcad_settings::MouseNav::{
    Blender, Cad, Den, Gesture, Maya, Opencascade, Openinventor, Openscad, Qymcad, Revit, Tinkercad, Touchpad,
};
use qymcad_settings::{Choice, MouseNav, ViewportSettings};
use qymcad_view::NavAction::{Frame, Orbit, Pan, TakePart, Tilt, Zoom};
use qymcad_view::{
    Applied, BareClick, Began, Button, ButtonSet, CameraChange, Drag, GestureState, GestureZoom, MiddleClick, Modifier,
    NavAction, OrbitCentre, PointerInput, Press, Projection, ScreenPoint, ScreenVec, StandardView, TURN_TIME, View,
    ViewState, ZoomHold, ZoomSteps, nav_action, nav_table, sheet_action, zoom_steps,
};

use crate::kit::{Hold, drag, finish_turn};
use crate::moves::{camera_of, projections, sheet, space};

const L: Button = Button::Left;
const R: Button = Button::Right;
const M: Button = Button::Middle;
const SHIFT: Modifier = Modifier::Shift;
const CTRL: Modifier = Modifier::Ctrl;
const ALT: Modifier = Modifier::Alt;

/// One gesture as the released program listed it for a layout (`MouseNav::rotates`, `pans`, `zooms`, `tilts`,
/// `frames`, `take_a_part`), and what it does.
struct Listed {
    layout: MouseNav,
    hold: Hold,
    action: NavAction,
}

/// A gesture of `layout` holding `buttons` and `mods`, begun on the model.
const fn listed(layout: MouseNav, buttons: &'static [Button], mods: &'static [Modifier], action: NavAction) -> Listed {
    Listed { layout, hold: Hold { buttons, mods, began: Began::OnModel }, action }
}

impl Listed {
    /// The same gesture begun on empty space.
    const fn begun_on_empty(self) -> Listed {
        Listed { hold: Hold { began: Began::OnEmpty, ..self.hold }, ..self }
    }
}

/// THE RELEASED LIST. A drag of any button under the program's own layout is tried with each of the three; a frame
/// the released program let begin on the model is tried there and on empty space.
const LISTED: &[Listed] = &[
    listed(Qymcad, &[L], &[], Orbit),
    listed(Qymcad, &[M], &[], Orbit),
    listed(Qymcad, &[R], &[], Orbit),
    listed(Qymcad, &[L], &[SHIFT], Pan).begun_on_empty(),
    listed(Qymcad, &[M], &[SHIFT], Pan),
    listed(Qymcad, &[R], &[SHIFT], Pan),
    listed(Qymcad, &[L], &[SHIFT], TakePart),
    listed(Qymcad, &[L], &[], Frame).begun_on_empty(),
    listed(Cad, &[M, L], &[], Orbit),
    listed(Cad, &[M, R], &[], Orbit),
    listed(Cad, &[R], &[SHIFT], Orbit),
    listed(Cad, &[M], &[], Pan),
    listed(Cad, &[R], &[CTRL], Pan),
    listed(Cad, &[R], &[CTRL, SHIFT], Zoom),
    listed(Cad, &[L], &[], Frame),
    listed(Cad, &[L], &[], Frame).begun_on_empty(),
    listed(Blender, &[M], &[], Orbit),
    listed(Blender, &[M], &[SHIFT], Pan),
    listed(Blender, &[L, R], &[], Pan),
    listed(Blender, &[M], &[CTRL], Zoom),
    listed(Blender, &[R], &[CTRL, SHIFT], Zoom),
    listed(Blender, &[L], &[], Frame),
    listed(Gesture, &[L], &[], Orbit),
    listed(Gesture, &[R], &[], Pan),
    listed(Gesture, &[L, R], &[], Tilt),
    listed(Gesture, &[L], &[SHIFT], Frame),
    listed(Maya, &[L], &[ALT], Orbit),
    listed(Maya, &[M], &[ALT], Pan),
    listed(Maya, &[R], &[ALT], Zoom),
    listed(Maya, &[L], &[SHIFT], Frame),
    listed(Opencascade, &[R], &[CTRL], Orbit),
    listed(Opencascade, &[M], &[], Pan),
    listed(Opencascade, &[M], &[CTRL], Pan),
    listed(Opencascade, &[L], &[CTRL], Zoom),
    listed(Opencascade, &[L], &[], Frame),
    listed(Openinventor, &[L], &[], Orbit),
    listed(Openinventor, &[L], &[], Orbit).begun_on_empty(),
    listed(Openinventor, &[M], &[], Pan),
    listed(Openinventor, &[L], &[CTRL, SHIFT], Pan),
    listed(Openinventor, &[], &[CTRL, SHIFT], Pan),
    listed(Openinventor, &[L, M], &[], Zoom),
    listed(Openinventor, &[M], &[CTRL], Zoom),
    listed(Openinventor, &[R], &[CTRL, SHIFT], Zoom),
    listed(Openscad, &[L], &[], Orbit),
    listed(Openscad, &[L], &[], Orbit).begun_on_empty(),
    listed(Openscad, &[R], &[], Pan),
    listed(Openscad, &[M], &[], Zoom),
    listed(Openscad, &[R], &[SHIFT], Zoom),
    listed(Openscad, &[M], &[SHIFT], Zoom),
    listed(Revit, &[M], &[SHIFT], Orbit),
    listed(Revit, &[M], &[], Pan),
    listed(Revit, &[L, R], &[], Pan),
    listed(Revit, &[M], &[CTRL], Zoom),
    listed(Revit, &[R], &[CTRL, SHIFT], Zoom),
    listed(Revit, &[L], &[], Frame),
    listed(Tinkercad, &[R], &[], Orbit),
    listed(Tinkercad, &[M], &[], Pan),
    listed(Tinkercad, &[L], &[], Frame),
    listed(Touchpad, &[], &[ALT], Orbit),
    listed(Touchpad, &[], &[SHIFT], Pan),
    listed(Touchpad, &[], &[CTRL, SHIFT], Zoom),
    listed(Touchpad, &[L], &[], Frame),
    listed(Den, &[L], &[], Orbit),
    listed(Den, &[M], &[], Pan),
    listed(Den, &[M, L], &[], Zoom),
    listed(Den, &[L], &[SHIFT], Frame),
];

#[test]
fn every_gesture_the_released_program_listed_does_its_action_in_the_3d_view() {
    let mut faults = Vec::new();
    for gesture in LISTED {
        let got = nav_action(&nav_table(gesture.layout), &drag(gesture.hold));
        if got != Some(gesture.action) {
            let wanted = gesture.action;
            faults.push(format!("{:?} {:?}: wanted {wanted:?}, got {got:?}", gesture.layout, gesture.hold));
        }
    }
    for layout in MouseNav::ALL {
        let listed = LISTED.iter().filter(|gesture| gesture.layout == *layout).count();
        if listed == 0 {
            faults.push(format!("{layout:?}: a layout the released list does not hold"));
        }
    }
    let count = faults.len();
    assert!(faults.is_empty(), "{count} gestures do not do what the released program did:\n{}", faults.join("\n"));
}

/// What a gesture must do to the sheet of a sketch, by the released rule: the moves and zooms of the layout move and
/// scale it unless they hold the left button alone, which draws and grabs there; a turn holding no left button leaves
/// it standing; the turn of the program's own layout (any button) is not asked, its middle button moves the sheet.
fn on_the_sheet(gesture: &Listed) -> OnSheet {
    let left_alone = ButtonSet::of(gesture.hold.buttons) == ButtonSet::of(&[L]);
    let asked = |wanted: Option<NavAction>, asked: bool| if asked { OnSheet::Does(wanted) } else { OnSheet::NotAsked };
    match gesture.action {
        Pan | Zoom => OnSheet::Does((!left_alone).then_some(gesture.action)),
        Orbit | Tilt => asked(None, gesture.layout != Qymcad && !gesture.hold.buttons.contains(&L)),
        Frame | TakePart => asked(None, left_alone),
    }
}

/// Whether a gesture is asked of the sheet, and what it must do there: an action, or nothing.
enum OnSheet {
    /// The released rule does not ask it of the sheet.
    NotAsked,
    /// It must do this on the sheet.
    Does(Option<NavAction>),
}

#[test]
fn on_the_sheet_of_a_sketch_every_layout_moves_and_scales_with_its_own_gestures_and_leaves_the_left_button_alone() {
    let mut faults = Vec::new();
    for gesture in LISTED {
        let OnSheet::Does(wanted) = on_the_sheet(gesture) else { continue };
        let got = sheet_action(&nav_table(gesture.layout), &drag(gesture.hold));
        if got != wanted {
            let layout = gesture.layout;
            faults.push(format!("{layout:?} {:?}: on the sheet wanted {wanted:?}, got {got:?}", gesture.hold));
        }
    }
    let middle = drag(Hold { buttons: &[M], mods: &[], began: Began::OnEmpty });
    if sheet_action(&nav_table(Qymcad), &middle) != Some(Pan) {
        faults.push("the program's own layout: the middle button does not move the sheet".to_owned());
    }
    let count = faults.len();
    let all = faults.join("\n");
    assert!(faults.is_empty(), "{count} gestures do not move the sheet as the released program did:\n{all}");
}

#[test]
fn the_factory_layout_is_ours_and_a_bare_left_drag_on_the_model_turns_only_where_the_released_layout_turned() {
    assert_eq!(ViewportSettings::default().mouse, Qymcad, "the factory layout is the program's own");
    let turns = [Qymcad, Gesture, Openscad, Openinventor, Den];
    let left = drag(Hold { buttons: &[L], mods: &[], began: Began::OnModel });
    let mut faults = Vec::new();
    for layout in MouseNav::ALL {
        let turned = nav_action(&nav_table(*layout), &left) == Some(Orbit);
        if turned != turns.contains(layout) {
            faults.push(format!("{layout:?}: a bare left drag on the model turned the view: {turned}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn only_the_gesture_layout_tilts_and_only_the_programs_own_layout_takes_a_part() {
    let chord = drag(Hold { buttons: &[L, R], mods: &[], began: Began::OnModel });
    let mut faults = Vec::new();
    for layout in MouseNav::ALL {
        let table = nav_table(*layout);
        let tilted = nav_action(&table, &chord) == Some(Tilt);
        if tilted != (*layout == Gesture) {
            faults.push(format!("{layout:?}: the left and right buttons together tilt: {tilted}"));
        }
        let takes = table.rows.iter().any(|row| row.action == TakePart);
        if takes != (*layout == Qymcad) {
            faults.push(format!("{layout:?}: a row takes a part: {takes}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_window_held_by_its_title_bar_moves_no_view_under_any_layout() {
    let mut faults = Vec::new();
    for layout in MouseNav::ALL {
        let table = nav_table(*layout);
        for row in &table.rows {
            if matches!(row.gesture.press, Press::NoButton) {
                continue;
            }
            let window = PointerInput { drag: Drag::None, ..crate::nav::making(*row) };
            if let Some(action) = nav_action(&table, &window) {
                faults.push(format!("{layout:?} {row:?}: a drag begun off the canvas made {action:?}"));
            }
        }
    }
    // the gesture layout holds a latch on the left button: held still over a window for a second it stays a window's
    let table = nav_table(Gesture);
    let mut state = GestureState::default();
    let left = ButtonSet::of(&[L]);
    for millis in [0_u64, 300, 700, 1000] {
        let pressed = if millis == 0 { left } else { ButtonSet::NONE };
        let input = PointerInput {
            held: left,
            pressed,
            drag: Drag::None,
            moved: ScreenVec { x: 20.0, y: 0.0 },
            now: Duration::from_millis(millis),
            ..crate::nav::rest()
        };
        if let Some(action) = state.action(&table, &input) {
            faults.push(format!("the gesture layout, a window held {millis} ms: {action:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn the_middle_click_and_the_bare_click_are_as_the_released_layouts_have_them() {
    let looks = [Cad, Blender, Revit, Openinventor, Maya, Gesture];
    let mut faults = Vec::new();
    for layout in MouseNav::ALL {
        let table = nav_table(*layout);
        let wanted = if looks.contains(layout) { MiddleClick::LooksAtPoint } else { MiddleClick::Nothing };
        if table.middle_click != wanted {
            faults.push(format!("{layout:?}: the middle click {:?}", table.middle_click));
        }
        let takes = if *layout == Openinventor { BareClick::NeedsModifier } else { BareClick::Takes };
        if table.bare_click != takes {
            faults.push(format!("{layout:?}: the bare click {:?}", table.bare_click));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// A movement of the pen's zoom gesture and whether it brings the view nearer.
struct PenMove {
    why: &'static str,
    by: ScreenVec,
    nearer: Nearer,
}

/// Whether a zoom brings the view nearer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Nearer {
    Yes,
    No,
}

const PEN_MOVES: [PenMove; 4] = [
    PenMove { why: "right", by: ScreenVec { x: 60.0, y: 0.0 }, nearer: Nearer::Yes },
    PenMove { why: "up", by: ScreenVec { x: 0.0, y: -60.0 }, nearer: Nearer::Yes },
    PenMove { why: "left", by: ScreenVec { x: -60.0, y: 0.0 }, nearer: Nearer::No },
    PenMove { why: "down", by: ScreenVec { x: 0.0, y: 60.0 }, nearer: Nearer::No },
];

#[test]
fn the_pens_layout_zooms_right_and_up_in_and_left_and_down_out_in_space_and_on_the_sheet() {
    let table = nav_table(Den);
    let mut faults = Vec::new();
    for movement in &PEN_MOVES {
        let hold = Hold { buttons: &[M, L], mods: &[], began: Began::OnModel };
        let input = PointerInput { moved: movement.by, ..drag(hold) };
        if nav_action(&table, &input) != Some(Zoom) || sheet_action(&table, &input) != Some(Zoom) {
            faults.push(format!("{}: the middle and left buttons together do not zoom", movement.why));
        }
        let steps = zoom_steps(&table, &input, GestureZoom::Yes);
        let anchor = ScreenPoint { x: 300.0, y: 200.0 };
        let change = CameraChange::Zoom { steps, holding: ZoomHold::Anchor(anchor) };
        let mut in_space = space(Projection::Ortho);
        let mut flat = ViewState::new(View::Flat(sheet()));
        let was_space = camera_of(&in_space).scale.px_per_mm;
        in_space.apply(change);
        flat.apply(change);
        let now_space = camera_of(&in_space).scale.px_per_mm;
        let View::Flat(zoomed) = flat.view else { panic!("the sheet is shown") };
        let nearer = |grown: f64| if grown > 1.0 { Nearer::Yes } else { Nearer::No };
        let flat_nearer = nearer(zoomed.scale.px_per_mm / sheet().scale.px_per_mm);
        if nearer(now_space / was_space) != movement.nearer || flat_nearer != movement.nearer {
            let flat_now = zoomed.scale.px_per_mm;
            let why = movement.why;
            faults.push(format!("{why}: the 3D view went {was_space} -> {now_space}, the sheet to {flat_now}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

/// The shape three seen corners make: the angle at the first between the other two, and how much longer the first
/// side is than the second. A move and a zoom leave both alone; a turn changes them.
#[derive(Clone, Copy, Debug)]
struct Shape {
    angle: f64,
    ratio: f64,
}

/// The corners of the block the released checks watched: the origin, the one 40 along X, the one 30 along Y.
const CORNERS: [Point3; 3] =
    [Point3 { x: 0.0, y: 0.0, z: 0.0 }, Point3 { x: 40.0, y: 0.0, z: 0.0 }, Point3 { x: 0.0, y: 30.0, z: 0.0 }];

fn seen(state: &ViewState) -> [ScreenPoint; 3] {
    let camera = camera_of(state);
    CORNERS.map(|p| camera.project(p).screen)
}

fn shape(corners: [ScreenPoint; 3]) -> Shape {
    let along = corners[1].since(corners[0]);
    let across = corners[2].since(corners[0]);
    let cross = along.x * across.y - along.y * across.x;
    let dot = along.x * across.x + along.y * across.y;
    Shape { angle: cross.atan2(dot), ratio: along.length() / across.length() }
}

/// A movement of the view by one of the three actions, and what it must leave alone.
#[derive(Clone, Copy, Debug)]
enum Movement {
    Turn,
    Move,
    Scale,
}

/// The change the action asks for, from the point under `from` to 72 points right of it (120 points up for a zoom,
/// one notch of a wheel).
fn change_of(movement: Movement, state: &ViewState, from: ScreenPoint) -> CameraChange {
    let camera = camera_of(state);
    match movement {
        Movement::Turn => CameraChange::Orbit { by: ScreenVec { x: 72.0, y: 0.0 }, about: OrbitCentre::ViewCentre },
        Movement::Move => CameraChange::Pan {
            grabbed: camera.on_ray_at_depth(from, camera.project(CORNERS[0]).depth),
            to: from.moved(ScreenVec { x: 72.0, y: 0.0 }),
        },
        Movement::Scale => CameraChange::Zoom { steps: ZoomSteps { wheel: 120.0 }, holding: ZoomHold::Anchor(from) },
    }
}

/// What a movement did to the view, as the eye reads it off three corners and the camera.
#[derive(Debug)]
struct Done {
    /// What the eye saw of the movement.
    seen: BTreeSet<Saw>,
    first_shift: ScreenVec,
    middle_off: f64,
    landed_off: f64,
}

/// One thing the eye reads off three corners and the camera after a movement.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Saw {
    /// The view turned.
    Turned,
    /// The scale changed.
    Scaled,
    /// The three corners changed their shape.
    Reshaped,
    /// The three corners went together.
    Together,
    /// The corners spread apart.
    Grew,
}

fn done_by(movement: Movement, projection: Projection) -> Done {
    let mut state = space(projection);
    let before = camera_of(&state);
    let stood = seen(&state);
    let change = change_of(movement, &state, stood[0]);
    assert_eq!(state.apply(change), Applied::Changed, "{projection:?} {movement:?}: the view did not change");
    let after = camera_of(&state);
    let now = seen(&state);
    let was = shape(stood);
    let is = shape(now);
    let shifts: Vec<ScreenVec> = (0..CORNERS.len()).map(|k| now[k].since(stood[k])).collect();
    let first_shift = shifts[0];
    let landed_off = match change {
        CameraChange::Pan { grabbed, to } => after.project(grabbed).screen.distance(to),
        CameraChange::Orbit { .. }
        | CameraChange::Tilt { .. }
        | CameraChange::PanSheet { .. }
        | CameraChange::TurnSheet { .. }
        | CameraChange::Zoom { .. }
        | CameraChange::Fit { .. }
        | CameraChange::TurnTo { .. }
        | CameraChange::Face { .. }
        | CameraChange::LookAt { .. }
        | CameraChange::Resize(_)
        | CameraChange::Lens { .. } => 0.0,
    };
    let saw = [
        (after.orbit != before.orbit).then_some(Saw::Turned),
        ((after.scale.px_per_mm - before.scale.px_per_mm).abs() > 1e-12).then_some(Saw::Scaled),
        ((is.angle - was.angle).abs() > 0.05 || (is.ratio / was.ratio - 1.0).abs() > 0.05).then_some(Saw::Reshaped),
        shifts
            .iter()
            .all(|shift| (shift.x - first_shift.x).hypot(shift.y - first_shift.y) < 1.0)
            .then_some(Saw::Together),
        (now[1].distance(now[0]) > stood[1].distance(stood[0]) * 1.1).then_some(Saw::Grew),
    ];
    Done {
        seen: saw.into_iter().flatten().collect(),
        first_shift,
        middle_off: after.project(before.target).screen.distance(after.viewport.centre()),
        landed_off,
    }
}

/// Whether the movement did its own and nothing else. In a parallel view the corners of a move go all the same way
/// and a zoom keeps their shape; in perspective nearer and farther corners part on a move and the eye's distance
/// follows the scale, so there the grabbed point lands under the pointer and the zoom grows the model.
fn did_its_own(movement: Movement, projection: Projection, done: &Done) -> bool {
    let parallel = projection == Projection::Ortho;
    match movement {
        Movement::Turn => {
            done.seen.contains(&Saw::Turned)
                && done.seen.contains(&Saw::Reshaped)
                && !done.seen.contains(&Saw::Scaled)
                && done.middle_off < 1e-6
        }
        Movement::Move => {
            // a move in perspective carries the centre to the depth of the point grabbed, and the scale, a number of
            // the centre, follows that depth while the picture keeps its size: what is read is that nothing grew
            let moved = done.first_shift.length() > 20.0 && done.landed_off < 1e-6;
            let kept_size = if parallel { !done.seen.contains(&Saw::Scaled) } else { !done.seen.contains(&Saw::Grew) };
            !done.seen.contains(&Saw::Turned) && kept_size && moved && (done.seen.contains(&Saw::Together) || !parallel)
        }
        Movement::Scale => {
            !done.seen.contains(&Saw::Turned)
                && done.seen.contains(&Saw::Grew)
                && (!done.seen.contains(&Saw::Reshaped) || !parallel)
        }
    }
}

#[test]
fn each_movement_of_the_view_does_its_own_and_nothing_else() {
    let mut faults = Vec::new();
    for projection in projections() {
        for movement in [Movement::Turn, Movement::Move, Movement::Scale] {
            let done = done_by(movement, projection);
            if !did_its_own(movement, projection, &done) {
                faults.push(format!("{projection:?} {movement:?}: {done:?}"));
            }
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn a_tilt_turns_the_picture_about_the_line_of_sight_and_a_standard_view_takes_it_away() {
    let mut state = space(Projection::Ortho);
    let before = camera_of(&state).orbit;
    state.apply(CameraChange::Tilt { by: Angle::radians(0.5), about: OrbitCentre::ViewCentre });
    let tilted = camera_of(&state).orbit;
    assert!((tilted.roll.to_radians() - 0.5).abs() < 1e-12, "the tilt is {:?}", tilted.roll);
    assert_eq!(tilted.yaw, before.yaw, "a tilt turned the view about Z");
    assert_eq!(tilted.pitch, before.pitch, "a tilt lifted the view");
    state.apply(CameraChange::TurnTo { view: StandardView::Front, over: TURN_TIME });
    finish_turn(&mut state);
    assert!(camera_of(&state).orbit.roll.to_radians().abs() < 1e-12, "a standard view left the tilt");
}
