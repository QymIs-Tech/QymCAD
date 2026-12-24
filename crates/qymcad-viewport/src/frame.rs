//! One frame of the 3D area. The one job owned here: the order of a frame - the pointer read, what the press began on,
//! a drag of something taken or the navigation of the layout, the box, the wheel, the clicks, the hover - and the
//! drawing of the frame with what lights, all from one picker, so the hover, the click and the box agree. The fills of
//! regions of a sketch are drawn first, so the lines lie over them.
//!
//! The area changes nothing it is given. The camera of the frame is the view's own with the area's rectangle; a change
//! of the rectangle is answered as a [`CameraChange::Resize`]. The state of a gesture that is the view's (the pivot of
//! a turn, the point a pan grabbed, the latches of a layout, the start of a box) lives in the view's
//! [`GestureState`]; what is the area's alone (where the press began, what a drag took, what a zoom holds, the hover)
//! lives in [`ViewportMemory`].

use egui::{Pos2, Rect, Sense, Ui};
use qymcad_doc::{ContourRec, Id, SketchRec};
use qymcad_math::{AxisLine, Box3};
use qymcad_pick::{
    EmptyPlace, Hit, HitLayout, Hover, PlaceKind, PointerAt, ReachTable, ScreenBox, SketchHit, SketchKind, Snapped,
    WantKind, Wants, space::beyond_context,
};
use qymcad_raster::{FloorLook, FrameInput, Grid, NoLetters, Overlay, OverlayList, OverlayRole, PixelSize};
use qymcad_view::{
    BareClick, Began, CameraChange, FirstFraming, GestureState, MiddleClick, NavAction, NavTable, Over, PointerInput,
    SPACE_MARGIN, SceneExtent, ScreenPoint, ScreenRect, View, nav_table, sheet_action,
};

use crate::canvas::{FrameCanvas, OverlaysDrawn, Painted};
use crate::cube::{CubeAsk, cube_click, cube_in, paint_cube};
use crate::event::{BoxDone, ClickAt, ClickCount, DragAt, DragPhase, MenuAt, ScreenMove, ViewportEvent};
use crate::navigate::{Steer, ZoomHeld, look_at, moved, wheeled};
use crate::paint::{PaintAsk, Which, paint_box, paint_overlays};
use crate::read::{Reading, pointer_input};
use crate::sheet_grid::sheet_grid;
use crate::under::{Under, UnderOnce, laid_over, lays_places};
use crate::view::MovingPicture;
use crate::{MarksView, Picker, ViewportView, hit_overlays, snap_overlays};

/// What the area keeps between frames: where the press in progress began, what a drag took, what a zoom holds and
/// what is under the pointer. The view's own gesture state is not here.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewportMemory {
    press: Option<Press>,
    drag: Option<Taken>,
    zoom: Option<ZoomHeld>,
    hover: Hover,
    /// Where "Select other" stands.
    other: crate::other::Stepped,
}

impl ViewportMemory {
    /// A memory of no gesture.
    #[must_use]
    pub fn new() -> ViewportMemory {
        ViewportMemory::default()
    }

    /// What is under the pointer, as the last frame found it.
    #[must_use]
    pub fn hover(&self) -> &Hover {
        &self.hover
    }
}

/// A press that began on the area.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Press {
    at: ScreenPoint,
    began: Began,
}

/// Something a drag took where the press began.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Taken {
    grabbed: Hit,
    stage: Stage,
    last: ScreenPoint,
}

/// Whether a drag of something taken has begun moving.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// The button is down on it; the pointer has not moved far enough for a drag.
    Pressed,
    /// It moves.
    Moving,
}

/// What the area holds by `&mut` for one frame: the view's gesture state, the canvas it draws through, its memory.
pub struct ViewportHand<'a> {
    /// The gesture of the view state: the pivot, the grip, the latches, the start of a box.
    pub gesture: &'a mut GestureState,
    /// The canvas the frame is drawn through.
    pub canvas: &'a mut dyn FrameCanvas,
    /// The area's memory.
    pub memory: &'a mut ViewportMemory,
}

/// The view shown this frame with the area's rectangle, and the camera it is drawn and picked by.
struct Shown {
    view: View,
    camera: qymcad_view::Camera,
}

/// The view of `given` laid in `area`.
fn shown_in(given: &View, area: ScreenRect) -> Shown {
    match *given {
        View::Space(mut camera) => {
            camera.viewport = area;
            Shown { view: View::Space(camera), camera }
        }
        View::Flat(mut sheet) => {
            sheet.viewport = area;
            Shown { view: View::Flat(sheet), camera: sheet.camera(SceneExtent::Unmeasured) }
        }
    }
}

/// What one frame reads, gathered once: the view given, the picker of the view shown, the radii, the layout's table,
/// the keys and the pointer.
struct Frame<'a> {
    view: &'a ViewportView<'a>,
    shown: &'a Shown,
    picker: Picker<'a>,
    reach: ReachTable,
    table: NavTable,
    keys: egui::Modifiers,
    mods: qymcad_select::Modifiers,
    /// The face "Select other" stepped to under the pointer: the hover and the click take it.
    other: Option<Hit>,
    /// What is under the pointer, asked once.
    under: UnderOnce,
}

impl Frame<'_> {
    /// What the picker finds under `at` by the wish of the tool in hand, and where the cursor snapped there.
    fn under(&self, at: PointerAt) -> Under {
        self.under.of(at, || self.picker.hit(at, self.view.wants, &self.reach))
    }

    /// THE HIT UNDER THE POINTER: the picker's; and in the 3D view with a sketch open, the empty place a tool that
    /// takes places of the sheet clicks is the point of the sheet where the line of sight meets the sketch's plane - a
    /// drawing tool draws in the 3D view on the sketch it stands in.
    fn hit(&self, at: PointerAt) -> Option<Hit> {
        if self.other.is_some() {
            return self.other;
        }
        let hit = self.under(at).hit;
        let Picker::Space(space) = &self.picker else { return hit };
        let empty = hit.as_ref().is_none_or(|found| matches!(found, Hit::Place { place: EmptyPlace::Space { .. } }));
        if !empty || !self.view.wants.takes(WantKind::Place(PlaceKind::Sheet)) {
            return hit;
        }
        let Some(sketch) = self.view.open_sketch.and_then(|open| self.view.scene.sketch(open)) else { return hit };
        let ray = space.camera.ray(at.screen);
        match sketch.meet(AxisLine { origin: ray.origin, direction: ray.dir }) {
            Some(met) => Some(Hit::Place {
                place: EmptyPlace::Sheet { sketch: sketch.sketch, at: sketch.frame.project(met.at) },
            }),
            None => hit,
        }
    }
}

/// ONE FRAME of the 3D area over the space `ui` has left: the events of the pointer, the frame drawn through the canvas
/// with what lights, the box being drawn and the cube. Changes nothing it is given but `hand`.
pub fn viewport_frame(ui: &mut Ui, view: &ViewportView<'_>, hand: ViewportHand<'_>) -> Vec<ViewportEvent> {
    let area_rect = ui.available_rect_before_wrap();
    let response = ui.allocate_rect(area_rect, Sense::click_and_drag());
    let area = qymcad_ui::screen_rect_of(area_rect);
    let mut events = Vec::new();
    if viewport_of(view.view) != area || view.room != Some(view.clear) {
        events.push(ViewportEvent::Camera(CameraChange::Resize(qymcad_view::ViewArea {
            viewport: area,
            clear: view.clear,
        })));
    }
    frame_whole(view, &mut events);
    let shown = shown_in(view.view, area);
    let space = qymcad_pick::space::SpaceScene {
        scene: view.scene,
        camera: &shown.camera,
        layouts: view.layouts,
        sketch: view.open_sketch,
        faces: view.faces,
    };
    let picker = match (&shown.view, view.sheet) {
        (View::Flat(sheet), Some(scene)) => {
            Picker::Sheet { scene: qymcad_pick::SheetScene { sheet, ..scene }, snap: view.snap }
        }
        (View::Flat(_) | View::Space(_), _) => Picker::Space(space),
    };
    // A widget laid over the area (the box of the tool, a plate, a menu) takes the pointer where it stands: a press,
    // the wheel and the hover there are its, not the view's. A panel set over the view takes the pointer on all of
    // itself, the empty room under its rows too: a press, the wheel and the hover reach the view only in the part no
    // panel lies over. Reported behaviour: a drag on the empty room of the tree drew a box of selection in the view
    // under it, the right button there turned the view, and the wheel there zoomed it.
    let in_room =
        ui.ctx().input(|i| i.pointer.latest_pos()).is_some_and(|at| view.clear.contains(qymcad_ui::screen_of(at)));
    let over = if response.contains_pointer() && in_room { Over::Canvas } else { Over::Elsewhere };
    let ctx = ui.ctx().clone();
    let keys = ctx.input(|i| i.modifiers);
    let mut frame = Frame {
        view,
        shown: &shown,
        picker,
        reach: ReachTable { precision: view.settings.pick },
        table: nav_table(view.settings.mouse),
        keys,
        mods: qymcad_ui::selection_modifiers(keys),
        other: None,
        under: UnderOnce::default(),
    };
    let memory = hand.memory;
    press(&frame, &ctx, PressArea { area, over }, memory);
    let mut input = ctx.input(|i| pointer_input(i, Reading { area, over, began: memory.press.map(|p| p.began) }));
    // "Select other": Alt with the wheel steps through the faces under the pointer and zooms nothing
    if memory.other.follow(&input, keys, view.other) == crate::other::Wheel::Stepped {
        input.wheel = 0.0;
    }
    if let Picker::Space(space) = &frame.picker {
        let at = PointerAt { screen: input.at, modifiers: frame.mods };
        frame.other = memory.other.chosen(space, at, view.wants, frame.reach);
    }
    let steer = Steer {
        table: &frame.table,
        input: &input,
        view: &shown.view,
        settings: view.settings,
        picker,
        pressed_at: memory.press.map(|p| p.at),
        part_centre: view.part_centre,
    };
    // A CHORD OF THE LEFT BUTTON WITH ANOTHER is the layout's move of the view: a thing the left press took and has not
    // begun to drag is let go, and the view moves
    let chord = input.held.has(qymcad_view::Button::Left) && input.held.len() > 1;
    if chord && memory.drag.is_some_and(|taken| taken.stage == Stage::Pressed) {
        memory.drag = None;
    }
    let at = PointerAt { screen: input.at, modifiers: frame.mods };
    let drag_snap = memory.drag.and_then(|_| frame.picker.snapped(at, frame.reach));
    let box_drawn = if memory.drag.is_some() {
        let snapped = drag_snap.map(|snapped| snapped.point);
        drag_frame(memory, &input, Led { mods: frame.mods, snapped }, &mut events);
        None
    } else {
        navigate(&frame, &steer, Held { gesture: hand.gesture, memory }, &mut events)
    };
    // the 3D view moved under the hand this frame: a turn, a pan or a zoom of the person's own, by drag or wheel
    let hand_moved =
        matches!(shown.view, View::Space(_)) && events.iter().any(|event| matches!(event, ViewportEvent::Camera(_)));
    let moving = if hand_moved { ViewMoves::ByHand } else { ViewMoves::Still };
    let cube = cube_in(&shown.view, view.clear, view.settings.viewcube);
    clicks(&frame, &steer, &Clicked { response: &response, cube: cube.as_ref() }, &mut events);
    let hover = hover(&frame, &input, memory, &mut events);
    if input.held.is_empty() {
        memory.press = None;
    }
    let snapped = snap_shown(&frame, at, &hover, DragSnap { drag: memory.drag, snapped: drag_snap });
    let draw = Draw {
        view,
        shown: &shown,
        area: area_rect,
        hover,
        cube: cube.as_ref(),
        pointer: input.at,
        over,
        snapped,
        moving,
    };
    if let Some(refused) = draw_frame(ui, &draw, hand.canvas, box_drawn) {
        events.push(ViewportEvent::PictureRefused(refused));
    }
    events
}

/// THE WHOLE SCENE FRAMED where the view of the document waits for it ([`FirstFraming`]): the first frame that shows a
/// model in 3D, and the frame after the person asked, in the 3D view or on a sheet. What was asked of an empty scene by
/// a view framed before is answered too: nothing drawn later moves it.
fn frame_whole(view: &ViewportView<'_>, events: &mut Vec<ViewportEvent>) {
    let fit = qymcad_raster::fit_whole(view.scene);
    let fit = match view.framing {
        FirstFraming::Waiting if matches!(view.view, View::Space(_)) => fit,
        FirstFraming::Asked => {
            Some(fit.unwrap_or(CameraChange::Fit { bounds: Box3::Empty, margin: SPACE_MARGIN, most: None }))
        }
        FirstFraming::Waiting | FirstFraming::Done => None,
    };
    events.extend(fit.map(ViewportEvent::Camera));
}

/// Where a press may begin: the rectangle of the area, and whether the pointer is over it with nothing laid on top.
#[derive(Clone, Copy)]
struct PressArea {
    area: ScreenRect,
    over: Over,
}

/// The press: what it began on, read once on the frame the first button went down on the area, uncovered.
fn press(frame: &Frame<'_>, ctx: &egui::Context, reach: PressArea, memory: &mut ViewportMemory) {
    let pressed_now = ctx.input(|i| i.pointer.any_pressed());
    let origin = ctx.input(|i| i.pointer.press_origin()).map(qymcad_ui::screen_of);
    if !pressed_now || memory.press.is_some() || reach.over == Over::Elsewhere {
        return;
    }
    let Some(at) = origin.filter(|at| reach.area.contains(*at)) else { return };
    let primary_alone = ctx.input(|i| i.pointer.primary_pressed()) && !frame.keys.any();
    let pointer = PointerAt { screen: at, modifiers: frame.mods };
    let under = primary_alone.then(|| grab_at(&frame.picker, pointer, frame.view, frame.reach)).flatten();
    let grab = under
        .filter(|hit| frame.view.grips.take(hit))
        .or_else(|| primary_alone.then(|| trail_begun(frame, pointer)).flatten());
    // a press on a handle takes the keyboard from the field that held it, as the released press did
    // (`grab_handle`): a drag is no click elsewhere, so the field kept it, the value dragged did not show in it and a
    // key typed after the drag went on into it
    if matches!(grab, Some(Hit::Handle { .. })) {
        ctx.memory_mut(egui::Memory::stop_text_input);
    }
    let flat = matches!(frame.shown.view, View::Flat(_));
    // a press on a thing of the sheet the press does not take begins on the model, and its drag moves the sheet
    // ([`sheet_drag`]): no box is drawn from it
    let on_model = match frame.picker {
        Picker::Space(_) => frame.picker.on_model(at) || (flat && grab.is_some()),
        Picker::Sheet { .. } => under.is_some() || grab.is_some(),
    };
    memory.press = Some(Press { at, began: if on_model { Began::OnModel } else { Began::OnEmpty } });
    memory.drag = grab.map(|grabbed| Taken { grabbed, stage: Stage::Pressed, last: at });
}

/// What the navigation holds by `&mut`.
struct Held<'a> {
    gesture: &'a mut GestureState,
    memory: &'a mut ViewportMemory,
}

/// The navigation of the layout this frame, a part taken, the box and the wheel; answers the box being drawn.
fn navigate(
    frame: &Frame<'_>,
    steer: &Steer<'_>,
    held: Held<'_>,
    events: &mut Vec<ViewportEvent>,
) -> Option<ScreenBox> {
    let Held { gesture, memory } = held;
    let input = steer.input;
    let frame_from = gesture.frame_from;
    let action = match frame.shown.view {
        View::Space(_) => gesture.action(&frame.table, input),
        View::Flat(_) => sheet_action(&frame.table, input).or_else(|| sheet_drag(input)),
    };
    if action != Some(NavAction::Frame) {
        gesture.frame_from = None;
    }
    if action != Some(NavAction::Zoom) {
        memory.zoom = None;
    }
    let mut box_drawn = None;
    match action {
        Some(NavAction::Frame) => {
            let from = *gesture.frame_from.get_or_insert(steer.pressed_at.unwrap_or(input.at));
            box_drawn = Some(ScreenBox { from, to: input.at });
        }
        Some(NavAction::TakePart) => {
            if let Some(grabbed) = steer.pressed_at.and_then(|at| frame.picker.body(at, frame.reach)) {
                let from = steer.pressed_at.unwrap_or(input.at);
                memory.drag = Some(Taken { grabbed, stage: Stage::Moving, last: input.at });
                events.push(drag_event(grabbed, DragPhase::Began, ScreenMove { from, to: input.at }, frame.mods));
            }
        }
        Some(action) => {
            if let Some(change) = moved(steer, action, gesture, &mut memory.zoom) {
                events.push(ViewportEvent::Camera(change));
            }
        }
        None => {}
    }
    if let Some(from) = frame_from
        && action != Some(NavAction::Frame)
    {
        let done = ScreenBox { from, to: input.at };
        let hits = frame.picker.in_box(done, frame.view.wants);
        events.push(ViewportEvent::BoxDone(BoxDone { frame: done, rule: done.rule(), hits, modifiers: frame.mods }));
    }
    if action != Some(NavAction::Zoom)
        && input.over == Over::Canvas
        && let Some(change) = wheeled(steer)
    {
        events.push(ViewportEvent::Camera(change));
    }
    box_drawn
}

/// What the clicks of a frame read.
struct Clicked<'a> {
    response: &'a egui::Response,
    cube: Option<&'a qymcad_view::CubeLayout>,
}

/// What a click takes, and what of the program beyond the context it stands on where it takes nothing.
struct ClickHit {
    hit: Option<Hit>,
    beyond: Option<Hit>,
}

/// WHAT A CLICK AT `pointer` TAKES: a handle only clicked under it first (the arrow of the end a share counts from, the
/// first leg of a bevel), else what lies under it - a handle that drags leaves the click to what lies under it, as it
/// lies along an edge (the arrow of a point along it) and a click on the edge there is the edge's; where it takes
/// nothing in the 3D view, what stands beyond the context worked in.
fn click_hit(frame: &Frame<'_>, pointer: PointerAt) -> ClickHit {
    let handle = frame.picker.clicked_handle(pointer.screen, frame.reach).filter(|hit| frame.view.grips.take(hit));
    let hit = handle.or_else(|| frame.hit(pointer));
    let beyond = match (&hit, &frame.picker) {
        (None, Picker::Space(space)) => beyond_context(space, pointer, frame.view.wants, &frame.reach),
        _ => None,
    };
    ClickHit { hit, beyond }
}

/// The clicks: the cube first, then a single or a double click, the middle click and the menu.
fn clicks(frame: &Frame<'_>, steer: &Steer<'_>, clicked: &Clicked<'_>, events: &mut Vec<ViewportEvent>) {
    let response = clicked.response;
    let click_at = response.interact_pointer_pos().map_or(steer.input.at, qymcad_ui::screen_of);
    let pointer = PointerAt { screen: click_at, modifiers: frame.mods };
    // a click on a panel set over the view is the panel's, its empty room too: the view takes clicks only in the part
    // no panel covers. Reported behaviour: with a tool in hand the status line said the click was not taken while the
    // pointer stood on a panel, and with nothing in hand a click on the tree's empty room let the selection go.
    if !frame.view.clear.contains(click_at) {
        return;
    }
    if response.clicked() || response.double_clicked() {
        let turned = clicked.cube.and_then(|c| cube_click(c, click_at));
        if let Some(change) = turned {
            events.push(ViewportEvent::Camera(change));
        } else if bare_click_takes(frame.table.bare_click, frame.mods) {
            let count = if response.double_clicked() { ClickCount::Double } else { ClickCount::Single };
            let ClickHit { hit, beyond } = click_hit(frame, pointer);
            events.push(ViewportEvent::Click(ClickAt { hit, beyond, at: click_at, modifiers: frame.mods, count }));
        }
    }
    if response.middle_clicked()
        && frame.table.middle_click == MiddleClick::LooksAtPoint
        && let Some(change) = look_at(steer, click_at)
    {
        events.push(ViewportEvent::Camera(change));
    }
    if response.secondary_clicked() {
        let hit = frame.hit(pointer);
        events.push(ViewportEvent::ContextMenu(MenuAt { hit, at: click_at }));
    }
}

/// The hover: in the 3D view the handle a press would drag first (the released view lit the handle of a gizmo under
/// the pointer before a drag, while the wish of the tool in hand holds no handles), else the same pick a click takes,
/// while no button is down; nothing lights while the view moves. Said when it changes.
fn hover(
    frame: &Frame<'_>,
    input: &PointerInput,
    memory: &mut ViewportMemory,
    events: &mut Vec<ViewportEvent>,
) -> Hover {
    let hover = if input.over == Over::Canvas && input.held.is_empty() {
        let at = PointerAt { screen: input.at, modifiers: frame.mods };
        let handle = frame.picker.handle(at.screen, frame.reach).filter(|hit| frame.view.grips.take(hit));
        Hover { hit: handle.or_else(|| frame.hit(at)) }
    } else {
        Hover { hit: None }
    };
    if hover != memory.hover {
        memory.hover = hover;
        events.push(ViewportEvent::Hover(hover));
    }
    hover
}

/// What a press at `at` takes for a drag: a handle in the 3D view; over the sketch open seen flat the dimension under
/// it when the wish takes one (its label is dragged); else a point or a curve of the sketch open for editing under it
/// by the wish (the sketch is picked in the 3D view when its sheet is not laid for the pick); on a sheet, the thing of
/// the sketch under it by the wish (a point dragged, a curve moved), never an empty place nor a place the cursor
/// snapped to.
fn grab_at(picker: &Picker<'_>, at: PointerAt, view: &ViewportView<'_>, reach: ReachTable) -> Option<Hit> {
    picker.handle(at.screen, reach).or_else(|| match picker {
        Picker::Space(_) => {
            let dimension = WantKind::Sketch(SketchKind::Dimension);
            let flat = matches!(view.view, View::Flat(_)) && view.wants.takes(dimension);
            let wants = Wants { kinds: vec![dimension], scope: view.wants.scope };
            let label = flat.then(|| picker.thing(at, &wants, reach)).flatten();
            label.or_else(|| {
                let open = view.open_sketch?;
                picker.thing(at, view.wants, reach).filter(|found| {
                    let Hit::Sketch { sketch, hit } = found else { return false };
                    *sketch == open && matches!(hit, SketchHit::Point(_) | SketchHit::Curve { .. })
                })
            })
        }
        Picker::Sheet { .. } => picker.thing(at, view.wants, reach),
    })
}

/// The place of the sheet a press on empty sheet begins a trail at, when the tool in hand follows a trail there
/// ([`WantKind::Trail`]): the drag is the tool's, not the box of a selection.
fn trail_begun(frame: &Frame<'_>, at: PointerAt) -> Option<Hit> {
    if !frame.view.wants.takes(WantKind::Trail) {
        return None;
    }
    frame.hit(at).filter(|hit| matches!(hit, Hit::Place { place: EmptyPlace::Sheet { .. } }))
}

/// The drag of a sheet by the left button alone: begun on empty sheet it draws the box of a selection (the left button
/// is the sketch's own there, so no layout's row draws it); begun on a thing of the sheet the press did not take (a
/// curve not selected, a point a drag does not lead) it moves the sheet, under every layout.
fn sheet_drag(input: &PointerInput) -> Option<NavAction> {
    let left_alone = input.held == qymcad_view::ButtonSet::of(&[qymcad_view::Button::Left]);
    (left_alone && input.drag == qymcad_view::Drag::OnCanvas).then_some(match input.began {
        Began::OnEmpty => NavAction::Frame,
        Began::OnModel => NavAction::Pan,
    })
}

/// The rectangle the view is laid in.
fn viewport_of(view: &View) -> ScreenRect {
    match view {
        View::Space(camera) => camera.viewport,
        View::Flat(sheet) => sheet.viewport,
    }
}

/// Whether a bare click takes what is under it under the layout: under one whose bare left button turns the model,
/// only a click with Ctrl or Shift does.
fn bare_click_takes(rule: BareClick, modifiers: qymcad_select::Modifiers) -> bool {
    match rule {
        BareClick::Takes => true,
        BareClick::NeedsModifier => modifiers != qymcad_select::Modifiers::NONE,
    }
}

/// A drag event.
fn drag_event(grabbed: Hit, phase: DragPhase, moved: ScreenMove, modifiers: qymcad_select::Modifiers) -> ViewportEvent {
    ViewportEvent::Drag(DragAt { grabbed, phase, moved, modifiers, snapped: None })
}

/// What leads a drag of something taken this frame besides the pointer: the keys held, and where the cursor snaps.
#[derive(Clone, Copy)]
struct Led {
    mods: qymcad_select::Modifiers,
    snapped: Option<qymcad_math::Point2>,
}

/// A frame of a drag of something taken: it begins when the pointer has moved far enough, moves while the button is
/// down and ends when it goes up. A press on a handle that never moved far enough ends as a click.
fn drag_frame(memory: &mut ViewportMemory, input: &PointerInput, led: Led, events: &mut Vec<ViewportEvent>) {
    let Led { mods, snapped } = led;
    let drag_event = |grabbed: Hit, phase: DragPhase, moved: ScreenMove, modifiers: qymcad_select::Modifiers| {
        ViewportEvent::Drag(DragAt { grabbed, phase, moved, modifiers, snapped })
    };
    let Some(mut taken) = memory.drag else { return };
    let step = ScreenMove { from: taken.last, to: input.at };
    let dragging = input.drag == qymcad_view::Drag::OnCanvas;
    if input.held.is_empty() {
        if taken.stage == Stage::Moving {
            events.push(drag_event(taken.grabbed, DragPhase::Ended, step, mods));
        }
        memory.drag = None;
        return;
    }
    match taken.stage {
        Stage::Pressed if dragging => {
            events.push(drag_event(taken.grabbed, DragPhase::Began, step, mods));
            taken.stage = Stage::Moving;
        }
        Stage::Moving if input.moved.length() > 0.0 => {
            events.push(drag_event(taken.grabbed, DragPhase::Moved, step, mods));
        }
        Stage::Pressed | Stage::Moving => {}
    }
    // the press point stands as the start until the drag begins: the move under the distance that makes it a drag (6
    // points) is the drag's too - counted from the last frame, a drag of 40 points in steps of 5 moves its handle 35
    if taken.stage == Stage::Moving {
        taken.last = input.at;
    }
    memory.drag = Some(taken);
}

/// What the drawing of a frame reads.
struct Draw<'a> {
    view: &'a ViewportView<'a>,
    shown: &'a Shown,
    area: Rect,
    hover: Hover,
    cube: Option<&'a qymcad_view::CubeLayout>,
    pointer: ScreenPoint,
    over: Over,
    /// Where the cursor snapped on the sheet and to what, while it lights something there.
    snapped: Option<Snapped>,
    /// Whether the person moves the 3D view this frame.
    moving: ViewMoves,
}

/// Whether the person moves the 3D view in a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ViewMoves {
    /// A turn, a pan or a zoom of the hand.
    ByHand,
    /// Nothing of the person's moves it.
    Still,
}

/// Draws the frame: the picture through the canvas, the overlays the picture does not hold, the box, the cube.
fn draw_frame(
    ui: &Ui,
    draw: &Draw<'_>,
    canvas: &mut dyn FrameCanvas,
    box_drawn: Option<ScreenBox>,
) -> Option<qymcad_raster::PictureRefused> {
    let view = draw.view;
    let overlays = frame_list(draw);
    let ppp = f64::from(ui.ctx().pixels_per_point());
    // while the person moves the 3D view the processor draws at half, and a frame more follows at full once it rests
    let half = draw.moving == ViewMoves::ByHand && view.look.moving == MovingPicture::Half;
    if half {
        ui.ctx().request_repaint();
    }
    let share = if half { MOVING_SHARE } else { 1.0 };
    let pixels = PixelSize {
        width: pixels_across(draw.area.width(), ppp * share),
        height: pixels_across(draw.area.height(), ppp * share),
    };
    let input = FrameInput {
        scene: view.scene,
        camera: &draw.shown.camera,
        overlays: &overlays,
        palette: view.look.palette,
        floor: match draw.shown.view {
            View::Space(_) => view.look.floor,
            View::Flat(_) => FloorLook { grid: Grid::Hidden, ..view.look.floor },
        },
        faces: view.look.faces,
        edges: view.look.edges,
        pixels,
        letters: &NoLetters,
    };
    let painter = ui.painter_at(draw.area);
    let PictureLaid { which, refused } = match canvas.paint(&input, ui.ctx()) {
        Painted::Picture { texture, overlays: drawn } => {
            let uv = Rect::from_min_max(Pos2::ZERO, Pos2 { x: 1.0, y: 1.0 });
            painter.image(texture, draw.area, uv, egui::Color32::WHITE);
            let which = match drawn {
                OverlaysDrawn::InPicture => Which::Captions,
                OverlaysDrawn::HiddenInPicture => Which::OnTop,
                OverlaysDrawn::ByWindow => Which::All,
            };
            PictureLaid { which, refused: None }
        }
        Painted::Refused(refused) => {
            let back = qymcad_ui::colour(view.look.palette.colour(qymcad_scheme::Role::ViewportBg));
            painter.rect_filled(draw.area, 0.0, back);
            PictureLaid { which: Which::All, refused: Some(refused) }
        }
    };
    let ask = PaintAsk {
        painter: &painter,
        scene: view.scene,
        camera: &draw.shown.camera,
        palette: view.look.palette,
        words: view.look.words,
        which,
        px_per_point: ppp,
    };
    paint_overlays(&ask, &overlays);
    if let Some(frame) = box_drawn {
        paint_box(&painter, view.look.palette, frame);
    }
    if let Some(cube) = draw.cube {
        let under = (draw.over == Over::Canvas).then_some(draw.pointer);
        let ask = CubeAsk {
            painter: &painter,
            cube,
            size: view.settings.viewcube,
            palette: view.look.palette,
            words: view.look.words,
            pointer: under,
        };
        paint_cube(&ask);
    }
    refused
}

/// The picture of a frame laid in the window.
struct PictureLaid {
    /// What is left to paint over it.
    which: Which,
    /// Why there is none.
    refused: Option<qymcad_raster::PictureRefused>,
}

/// The display list of the frame: what it was given, what lights under the pointer and, of a sheet, its grid.
fn frame_list(draw: &Draw<'_>) -> OverlayList {
    let marks_view = match draw.shown.view {
        View::Space(_) => MarksView::Space,
        View::Flat(_) => MarksView::Sheet,
    };
    let lit = lit_marks(draw, marks_view, draw.view.layouts);
    let mut overlays = under_the_lines(FrameLists { given: draw.view.overlays, lit: &lit });
    if let View::Flat(sheet) = &draw.shown.view {
        let step_mm = draw.view.snap.map_or(1.0, |snap| snap.settings.grid.mm);
        // over the fills of regions, which the card lays before every list it keeps
        let fills = overlays.items.iter().take_while(|overlay| region_of(overlay).is_some()).count();
        overlays.items.insert(fills, sheet_grid(sheet, step_mm));
    }
    overlays
}

/// The two display lists of a frame: the one the frame was given and the one of what lights under the pointer.
#[derive(Clone, Copy)]
struct FrameLists<'a> {
    given: &'a OverlayList,
    lit: &'a OverlayList,
}

/// The display list of a frame: the fills of regions first, so every line lies over them, a region under the pointer
/// left out where the list given already fills it (a profile picked keeps its own look); then the list given and what
/// lights, in their order.
fn under_the_lines(lists: FrameLists<'_>) -> OverlayList {
    let FrameLists { given, lit } = lists;
    let given_fills: Vec<RegionOf> = given.items.iter().filter_map(region_of).collect();
    let mut items: Vec<Overlay> = given.items.iter().filter(|o| region_of(o).is_some()).cloned().collect();
    items.extend(lit.items.iter().filter(|o| region_of(o).is_some_and(|r| !given_fills.contains(&r))).cloned());
    items.extend(given.items.iter().chain(&lit.items).filter(|o| region_of(o).is_none()).cloned());
    OverlayList { items }
}

/// The region a fill of the display list names.
#[derive(Clone, Copy, PartialEq, Eq)]
struct RegionOf {
    sketch: Id<SketchRec>,
    contour: Id<ContourRec>,
}

/// The region `overlay` fills; `None` for any other overlay.
fn region_of(overlay: &Overlay) -> Option<RegionOf> {
    if let Overlay::Region { sketch, contour, .. } = overlay {
        Some(RegionOf { sketch: *sketch, contour: *contour })
    } else {
        None
    }
}

/// The share of the resolution a moving picture of the processor is drawn at: the released half.
const MOVING_SHARE: f64 = 0.5;

/// The pixels across `points` logical points at `ppp` pixels per point, at least one.
fn pixels_across(points: f32, ppp: f64) -> u32 {
    let pixels = (f64::from(points) * ppp).round().max(1.0);
    qymcad_value::grid_cell(pixels, qymcad_value::CellSide::UNIT).and_then(|n| u32::try_from(n).ok()).unwrap_or(1)
}

/// What the frame lights: the mark of the snap of a drag of the points of a sheet; else what the cursor hovers, by the
/// mark of the snap's kind under a tool that lays places of a sheet, or the thing lit.
fn lit_marks(draw: &Draw<'_>, marks_view: MarksView, layouts: &[&dyn HitLayout]) -> OverlayList {
    let view = draw.view;
    // on a sheet a tool that lays places of it shows where the cursor snapped by the mark of the snap's kind
    let snapping = marks_view == MarksView::Sheet && lays_places(view.snap, view.wants);
    // a drag of the points of the open sketch on its sheet marks where they snap, as the released drag drew it every
    // frame (`snap_hint`). Reported behaviour: dragging a circle, the mark of the middle of a line did not light to put
    // its centre back there
    let dragged = match (draw.hover.hit.as_ref(), draw.snapped, view.open_sketch) {
        (None, Some(snapped), Some(sketch)) => Some(snap_overlays(view.scene, sketch, &snapped)),
        (Some(_) | None, _, _) => None,
    };
    dragged.unwrap_or_else(|| {
        draw.hover.hit.as_ref().map_or_else(OverlayList::new, |hit| {
            let marked = match (snapping && !laid_over(hit), draw.snapped, view.open_sketch) {
                (true, Some(snapped), Some(sketch)) => snap_overlays(view.scene, sketch, &snapped),
                (true | false, _, _) => OverlayList::new(),
            };
            if marked.items.is_empty() {
                let sag = qymcad_math::tol::sag_on_screen(draw.shown.camera.scale.px_per_mm);
                let lit = crate::HitLight { role: OverlayRole::Highlight, view: marks_view, sag };
                hit_overlays(view.scene, hit, lit, layouts)
            } else {
                marked
            }
        })
    })
}

/// The snap of a drag of a frame: the drag, and where the points it moves snapped.
#[derive(Clone, Copy)]
struct DragSnap {
    drag: Option<Taken>,
    snapped: Option<Snapped>,
}

/// WHERE THE CURSOR SNAPS AS THE FRAME SHOWS IT: while a drag moves points of a sheet, where they snap; else, under a
/// tool that takes places, where it hovers.
fn snap_shown(frame: &Frame<'_>, at: PointerAt, hover: &Hover, drag: DragSnap) -> Option<Snapped> {
    let points_move = drag.drag.is_some_and(|taken| taken.stage == Stage::Moving);
    drag.snapped.filter(|_| points_move).or_else(|| {
        let _marked = hover.hit.filter(|hit| lays_places(frame.view.snap, frame.view.wants) && !laid_over(hit))?;
        frame.under(at).snapped.or_else(|| frame.picker.snap_at(at, frame.reach))
    })
}
