//! THE 3D VIEW: the scene of the frame drawn by the renderer of the run through the viewport crate's one frame
//! ([`viewport_frame`]), with the marks of the view, of the selection and of the tool in hand; the handles of the tool
//! laid once ([`ToolHandles`]) and handed both to the pick and to the box of the tool, which stands clear of them; the
//! plate of the tool's words in the corner. What the area answers is routed here: a camera change to the session, a
//! click or a drag to the tool in hand - else to the selection, or to the tool the workbench takes for a press on a
//! body - and a menu of the commands placed on what is under the pointer.

use super::kept_marks::{FrameMarks, KeptMarks, MarksOf};
use super::laid_sheet::{KeptSheet, laid_sheet};
use std::sync::Arc;

use qymcad_doc::{AnyId, Id, ItemRef, SketchRec};
use qymcad_math::Point3;
use qymcad_pick::{EmptyPlace, Hit, HitLayout, PickScope, PlaceKind as PickPlace, SketchKind, WantKind, Wants};
use qymcad_raster::{EdgeLook, FaceLook, FloorLook, LaidMark, LayAsk, MarksAsked, lay_overlays};
use qymcad_scene::{AxisGuides, BoundsOf, LeftOut, Scene, SceneCache, SegmentBudget, scene_bounds};
use qymcad_select::{Picked, PlaceKind, SelectionChange, SelectionOp, selection_op};
use qymcad_shell::{Panel, PanelView};
use qymcad_threads::ThreadBudget;
use qymcad_tool::{
    Flow, Gesture, GrabBy, GrabReach, HandleKey, Origin, Pick, PointerPlace, ReopenTarget, SheetPlace, SlotValue,
    ToolEvent, ToolRequest, ToolView,
};
use qymcad_ui::{
    BoxLook, BoxPlacing, Completion, Drivers, HandleOnScreen, PlateLook, SlotSpot, Spot, draw_box, draw_plate,
};
use qymcad_view::{Camera, ScreenPoint, View};
use qymcad_viewport::{
    ClickAt, ClickCount, DragAt, DragPhase, Grips, MenuAt, MovingPicture, OverlaysDrawn, PictureCanvas, TOOL_HANDLES,
    ToolHandles, ViewLook, ViewportEvent, ViewportHand, ViewportMemory, ViewportView, picked_overlays, point_under,
    tool_overlays, viewport_frame,
};

mod tool_box;

use tool_box::{FrameSpotsOf, ShownTool};

use crate::ask::{Ask, ToolAsk};
use crate::program::Program;
use crate::scene::{OverScene, camera_of, open_freedom, scene_drawn};
use crate::start::{Canvas, CardCanvas};

mod canvas;
mod menu;
use canvas::ViewCanvas;
use menu::{canvas_menu, look_of};

use crate::panels::menu::{MenuAge, MenuStays};

/// The geometry of a scene goes to the card so many bytes a frame: turning 95 MB of vertices into the bytes of the card
/// took 170-260 ms on one thread of a loaded machine, so 8 MB take about 20 ms, and a scene of 500 MB comes whole in 60
/// frames, the window answering in every one of them.
const SENT_A_FRAME: qymcad_gpu::Pace = qymcad_gpu::Pace::PerFrame { bytes: 8 << 20 };

/// THE PANEL OF THE 3D VIEW and what it keeps between frames.
pub(crate) struct ViewPanel {
    canvas: ViewCanvas,
    /// The threads the processor draws on, should the card be lost.
    threads: ThreadBudget,
    cache: SceneCache,
    gesture: qymcad_view::GestureState,
    memory: ViewportMemory,
    frame: qymcad_ui::ToolFrameState,
    menu: Option<MenuAt>,
    refused: bool,
    open_borders: super::open_borders::OpenBorders,
    /// The sheet of the open sketch laid for its pick by the frame before.
    sheet: KeptSheet,
    /// The marks of the scene, the selection and the tool kept from the frame that laid them.
    marks: KeptMarks,
}

/// A click as the path of nothing in hand reads it: what it landed on, the click, the pick made of it, the change of
/// the selection it asks and that change as an ask.
struct EmptyHand<'c> {
    hit: Hit,
    click: &'c ClickAt,
    pick: &'c Pick,
    change: &'c SelectionChange,
    select: Ask,
}

impl ViewPanel {
    /// The view drawn by `canvas`; the processor's raster runs on `threads`.
    pub(crate) fn new(canvas: Canvas, threads: ThreadBudget) -> ViewPanel {
        let cache = SceneCache::on(threads.clone());
        let own = threads.clone();
        let canvas = match canvas {
            Canvas::Card(card) => {
                let CardCanvas { renderer, way } = *card;
                let card = PictureCanvas::new(renderer.on(threads).paced(SENT_A_FRAME), OverlaysDrawn::HiddenInPicture);
                ViewCanvas::Card(Box::new(card.shown_by(way)))
            }
            Canvas::Processor => ViewCanvas::processor(threads),
        };
        ViewPanel {
            canvas,
            threads: own,
            cache,
            gesture: qymcad_view::GestureState::default(),
            memory: ViewportMemory::new(),
            frame: qymcad_ui::ToolFrameState::new(egui::Id::new("tool-frame")),
            menu: None,
            refused: false,
            open_borders: super::open_borders::OpenBorders::default(),
            sheet: KeptSheet::default(),
            marks: KeptMarks::default(),
        }
    }
}

impl Panel<Ask> for ViewPanel {
    fn fill(&mut self, ui: &mut egui::Ui, view: &dyn PanelView) -> Vec<Ask> {
        let Some(program) = Program::of(view) else { return Vec::new() };
        let world = &program.world;
        let card_lost = self.card_heard(world);
        let faces = faces_seen(program, ui.ctx());
        let hand = crate::scene::HeldAsk { faces, ..crate::scene::held_ask(program) };
        let scene = scene_drawn(world, &hand, &mut self.cache);
        let read = world.session.read();
        let shown = &read.view().view;
        let camera = pointer_remembered(ui, shown, &scene, camera_of(shown, &scene));
        let held = program.hand.tools.held();
        let settings = &world.store.settings().viewport;
        let handles = held.as_ref().map(|tool| Arc::new(ToolHandles::lay(tool, &camera, settings.gizmo)));
        let ask = MarksOf { read, scene: &scene, open: world.sketch(), tool: held.as_ref() };
        let FrameMarks { mut overlays, tool: lit } = self.marks.of(ask, open_freedom(world));
        let open = self.open_borders.of(&scene, read.derived()).iter().cloned();
        let tool = held.as_ref().zip(handles.as_ref()).map(|(tool, laid)| tool_overlays(tool, laid, lit).items);
        // what the workbenches lay over the view (the badges of the constraints of the open sketch): drawn and hit
        let laid_over = crate::scene::laid_over_by(program, self.memory.hover());
        let over = OverScene { tool: tool.unwrap_or_default(), borders: open.collect(), laid: &laid_over };
        over.lay(&mut overlays);
        let layouts: Vec<&dyn HitLayout> = handles
            .iter()
            .map(|laid| -> &dyn HitLayout { laid.as_ref() })
            .chain(laid_over.iter().map(|laid| -> &dyn HitLayout { laid.as_ref() }))
            .collect();
        let wants = program.hand.tools.wants().unwrap_or_else(|| rest_wants(program));
        // the points the tool in hand moves are no targets of the snap: a point dragged does not snap to itself
        let moving = program.hand.tools.held().map(|tool| tool.derived.moving.clone()).unwrap_or_default();
        let snap = super::sheet_snap::sheet_snap(program, &moving);
        let laid_sheet = laid_sheet(world, shown, &scene, body_edges(&wants), &mut self.sheet);
        let sheet_scene = laid_sheet.as_ref().map(|laid| qymcad_pick::SheetScene {
            sketch: &laid.sketch,
            sheet: &laid.sheet,
            layouts: &layouts,
        });
        let takes = super::press::press_test(world, held.as_ref());
        let input = ViewportView {
            faces,
            other: program.hand.other.last,
            view: shown,
            scene: &scene,
            sheet: sheet_scene,
            open_sketch: world.sketch(),
            snap: Some(&snap),
            layouts: &layouts,
            wants: &wants,
            grips: takes.as_ref().map_or(Grips::Wanted, |test| Grips::Only(test)),
            overlays: &overlays,
            settings,
            part_centre: box_spot_now(program, &self.frame, ui.ctx()),
            clear: qymcad_ui::screen_rect_of(qymcad_shell::clear_view_of(ui).unwrap_or_else(|| ui.max_rect())),
            room: read.view().clear,
            // the view is framed on the document whole, not on what of it is laid so far
            framing: match self.cache.leaves_out() {
                LeftOut::Bodies => qymcad_view::FirstFraming::Done,
                LeftOut::Nothing => read.view().framing,
            },
            look: look_of(world, settings, &self.canvas),
        };
        let canvas = self.canvas.frame();
        // the box of the tool stands in the part of the view no panel covers, as the released box stood clear of the
        // bars (`tool_frame/place.rs`); laid in the whole view it went under the tree or the properties
        let area = qymcad_shell::clear_view_of(ui).unwrap_or_else(|| ui.max_rect());
        let events =
            viewport_frame(ui, &input, ViewportHand { gesture: &mut self.gesture, canvas, memory: &mut self.memory });
        // the sign of the work in the background over the view, before the box of the tool laid over it
        let mut asks = crate::panels::work::over_view(ui, program, area);
        asks.extend(card_lost);
        let mut age = MenuAge::Standing;
        let boxed = ShownTool { held: held.as_ref(), handles: handles.as_deref() };
        let spots = FrameSpotsOf { area, camera: &camera, scene: &scene, layouts: &layouts };
        asks.extend(boxed.frame(ui, program, spots, &mut self.frame));
        let pointer = ui.input(|input| input.pointer.hover_pos()).map(qymcad_ui::screen_of);
        let reading = Reading { program, scene: &scene, view: shown, camera: &camera, handles: handles.as_deref() };
        for event in events {
            match event {
                ViewportEvent::PictureRefused(refused) => asks.extend(self.not_drawn(&refused, world, ui.ctx())),
                ViewportEvent::ContextMenu(at) => {
                    asks.extend(reading.menu_select(&at));
                    self.menu = Some(at);
                    age = MenuAge::OpenedNow;
                }
                other @ (ViewportEvent::Camera(_)
                | ViewportEvent::Hover(_)
                | ViewportEvent::Click(_)
                | ViewportEvent::Drag(_)
                | ViewportEvent::BoxDone(_)) => asks.extend(reading.route(other, pointer)),
            }
        }
        asks.extend(pointed_ask(self.memory.hover(), program.hand.pointed));
        if let Some(at) = self.menu {
            let answer = canvas_menu(ui, program, &at, age);
            asks.extend(answer.asks);
            if answer.menu == MenuStays::Closes {
                self.menu = None;
            }
        }
        asks
    }
}

/// While a command is in hand in the 3D view, the place its box stands by: a zoom holds it still, the fields at the
/// geometry staying by the typing hand (`ZoomWhileEditing::PartCentre`, released `cmd_spot`); with nothing in hand, or
/// a sketch open, a zoom goes as the settings say, as released.
fn box_spot_now(program: &Program, frame: &qymcad_ui::ToolFrameState, ctx: &egui::Context) -> Option<ScreenPoint> {
    let commanded = program.hand.tools.held().is_some() && program.world.sketch().is_none();
    if !commanded {
        return None;
    }
    frame.box_spot(ctx.cumulative_frame_nr()).map(qymcad_ui::screen_of)
}

/// The record of the glyph under the pointer, for the list that shows its row: told when it changes from `told`.
fn pointed_ask(hover: &qymcad_pick::Hover, told: Option<AnyId>) -> Option<Ask> {
    let glyph = match hover.hit {
        Some(Hit::Glyph { layout: _, element: _, record }) => Some(record),
        Some(_) | None => None,
    };
    (glyph != told).then_some(Ask::Pointed(glyph))
}

/// HOW A FACE IS TAKEN in this frame: through the near faces while a tool waits for a face and the workbench's setting
/// asks it (the key of seeing through held, where the setting waits for it), else the nearest face seen.
pub(crate) fn faces_seen(program: &Program, ctx: &egui::Context) -> qymcad_pick::space::FacesSeen {
    let waits = program.hand.tools.wants().is_some_and(|wants| wants.takes(WantKind::Face));
    if !waits {
        return qymcad_pick::space::FacesSeen::Front;
    }
    let key = crate::program::keys::held(ctx, program, crate::program::keys::GeneralAction::SeeThrough);
    let world = &program.world;
    let held = crate::program::tool::held_records(&program.hand.tools);
    world.with_bench(&held, |view| world.registry.faces_seen(view, key))
}

/// What a click takes with nothing in hand: the plane of a drawing waiting for one, the face of a work plane waiting
/// for one, else the arrow's things.
fn rest_wants(program: &Program) -> Wants {
    if super::seat::waits(program) {
        super::seat::wants()
    } else if super::plane_face::waiting(program).is_some() {
        super::plane_face::wants()
    } else {
        arrow(program.world.sketch())
    }
}

/// What a nothing-in-hand click takes: anything the person can see and pick - the things of a sketch only while a
/// sketch is open, the faces, edges, corners and bodies only while none is. In the view of the bodies a corner or an
/// edge under the pointer is taken, else the face (`pick_face_3d`), never a point of a sketch drawn over the bodies.
/// Reported behaviour: the side of a cylinder clicked selected the point of its sketch's circle standing under the
/// pointer, and the thread taken after took nothing.
fn arrow(open: Option<Id<SketchRec>>) -> Wants {
    let mut kinds = vec![WantKind::DatumPlane, WantKind::Axis, WantKind::DatumPoint, WantKind::Glyph];
    // a closed contour of a sketch, drawn over the face it lies on, is a region a click takes in the view of the
    // bodies, as a profile is in a pro-CAD - never a point or a curve of the sketch, which stay the sketch's own while
    // it is open. Reported behaviour: two contours of two sketches and a face could not be selected before an
    // extrusion; a click on a contour on the top of a block took the block. A face, an edge, a corner or a body is no
    // thing of the sketch open: it is neither lit nor taken until the person projects it (the projection takes it with
    // its own wants). Reported behaviour: with a dimension of a sketch open for editing, the pointer lit the edges of
    // the part behind the sketch.
    if open.is_none() {
        kinds.extend([
            WantKind::Face,
            WantKind::Edge,
            WantKind::Corner,
            WantKind::Body,
            WantKind::Contour,
            WantKind::Laid,
        ]);
    }
    if open.is_some() {
        kinds.extend([
            WantKind::Sketch(SketchKind::Point),
            WantKind::Sketch(SketchKind::Curve),
            // a line clicked at its middle is selected as the line, remembered as clicked there
            WantKind::Sketch(SketchKind::Midpoint),
            WantKind::Sketch(SketchKind::Text),
            WantKind::Sketch(SketchKind::Note),
            WantKind::Sketch(SketchKind::Dimension),
            // the badge of a constraint: a click picks the constraint, Delete removes it
            WantKind::Sketch(SketchKind::Badge),
            // the tangent handle of a spline picked: a drag of it turns the tangent of its node
            WantKind::Sketch(SketchKind::Handle),
            // an axis of the sheet where nothing else is near, picked as a line for a constraint or a dimension taken
            // after
            WantKind::Sketch(SketchKind::Axis),
        ]);
    }
    Wants { kinds, scope: PickScope::AnyVisible }
}

/// WHETHER THE EDGES OF THE BODIES STAND ON THE SHEET: only for what wants an edge with the sketch open - a tool in
/// hand that takes one (the projection); the arrow takes no thing of a body while a sketch is open ([`arrow`]), so with
/// nothing in hand, or any other tool, they are neither picked nor snapped to until the person projects them. Reported
/// behaviour: with "In context" or the bodies shown, the edges of the bodies were picked and snapped to in a sketch.
fn body_edges(wants: &Wants) -> qymcad_viewport::BodyEdges {
    if wants.takes(WantKind::Edge) { qymcad_viewport::BodyEdges::Offered } else { qymcad_viewport::BodyEdges::Withheld }
}

/// What the routing of an event of the area reads.
struct Reading<'a> {
    program: &'a Program,
    scene: &'a Scene,
    view: &'a View,
    camera: &'a Camera,
    handles: Option<&'a ToolHandles>,
}

impl Reading<'_> {
    /// Where the thing a press landed on stands in the scene: a neighbour drawn as a ghost around the context, or of
    /// the context itself (what is no item of the scene - a place, a handle - stands in it).
    fn stands(&self, hit: &Hit) -> qymcad_scene::Standing {
        hit.picked()
            .and_then(|picked| self.scene.item(picked.item))
            .map_or(qymcad_scene::Standing::Own, qymcad_scene::SceneItem::standing)
    }

    /// THE REQUESTS OF AN EVENT of the area.
    fn route(&self, event: ViewportEvent, pointer: Option<ScreenPoint>) -> Vec<Ask> {
        let in_hand = self.program.hand.tools.held().is_some();
        match event {
            ViewportEvent::Camera(change) => vec![Ask::View(change)],
            ViewportEvent::Hover(hover) => {
                let (Some(hit), Some(at)) = (hover.hit, pointer) else { return Vec::new() };
                if !in_hand {
                    return Vec::new();
                }
                let pick = self.pick(hit, at, qymcad_select::Modifiers::NONE, Gesture::Rest);
                vec![Ask::Tool(ToolAsk::Event(ToolEvent::Hover(pick)))]
            }
            ViewportEvent::Click(click) => self.click(&click),
            ViewportEvent::Drag(drag) => self.drag(&drag),
            ViewportEvent::BoxDone(done) => {
                // A TOOL IN HAND WAITING FOR THINGS (a constraint, an edit) is given what the box took as by its
                // clicks, one pick each, each added to what the tool holds as a click with Shift adds; the ends of the
                // curves boxed go with their curves. Reported behaviour: a box over the curves for a mirror laid a
                // mirror of every two of them, the second of each pair taken for the axis.
                let added = qymcad_select::Modifiers { shift: qymcad_select::Shift::Held, ..done.modifiers };
                let waits = self
                    .program
                    .hand
                    .tools
                    .wants()
                    .is_some_and(|wants| !wants.takes(WantKind::Place(PickPlace::Sheet)));
                if in_hand && waits {
                    return super::sheet_snap::boxed_for_tool(&done.hits, &self.program.world)
                        .iter()
                        .map(|hit| self.pick(*hit, done.frame.to, added, Gesture::Click))
                        .map(|pick| Ask::Tool(ToolAsk::Event(ToolEvent::Pick(pick))))
                        .collect();
                }
                let op = selection_op(PlaceKind::Viewport, done.modifiers);
                let items = done.hits.iter().filter_map(Hit::picked).collect();
                vec![Ask::Select(SelectionChange::of(op, items))]
            }
            ViewportEvent::ContextMenu(_) | ViewportEvent::PictureRefused(_) => Vec::new(),
        }
    }

    /// A CLICK: to the tool in hand; with nothing in hand a double click reopens what made the thing clicked, a click
    /// on a body takes the tool the workbench gives a press on it, any other click selects.
    fn click(&self, click: &ClickAt) -> Vec<Ask> {
        let in_hand = self.program.hand.tools.held().is_some();
        if !in_hand && super::seat::waits(self.program) {
            return super::seat::clicked(self.program, click.hit);
        }
        if !in_hand && let Some(plane) = super::plane_face::waiting(self.program) {
            return super::plane_face::clicked(self.program, plane, click.hit);
        }
        // a click on nothing with the gizmo a click took, nothing typed in it, is a click on nothing with nothing in
        // hand
        let grabbed_idle = self
            .program
            .hand
            .tools
            .held()
            .is_some_and(|tool| tool.state.origin.taken_by_click() && !tool.state.has_input());
        let in_hand = in_hand && !(click.hit.is_none() && grabbed_idle);
        let put_down = (click.hit.is_none() && grabbed_idle).then(|| {
            Ask::Tool(ToolAsk::Request { request: ToolRequest::PutDown, origin: Origin::Grab(GrabBy::Click) })
        });
        let Some(hit) = click.hit else {
            // A click on nothing with a key that adds (Shift) keeps what is selected: the released sketch cleared its
            // selection on the empty sheet only for a plain click (`sketch_select_click`), and its view of a part added
            // only what stood under the pointer (`pick_face_3d`).
            let adds = selection_op(self.place_kind(), click.modifiers) != SelectionOp::Replace;
            return if in_hand {
                let missed = click.beyond.map_or(ToolEvent::Missed, ToolEvent::MissedBeside);
                vec![Ask::Tool(ToolAsk::Event(missed))]
            } else if adds {
                put_down.into_iter().collect()
            } else {
                put_down.into_iter().chain([Ask::Select(SelectionChange::of(SelectionOp::Clear, Vec::new()))]).collect()
            };
        };
        // a handle of the tool clicked, not dragged: the number it drives asked alone
        if let Hit::Handle { layout, element } = hit
            && layout == TOOL_HANDLES
            && let Some(clicked) = self.handles.and_then(|handles| handles.clicked(element))
        {
            return vec![Ask::Tool(ToolAsk::Event(ToolEvent::HandleClicked(clicked)))];
        }
        let gesture = Gesture::Click;
        let pick = self.pick(hit, click.at, click.modifiers, gesture);
        let op = selection_op(self.place_kind(), click.modifiers);
        let items = hit.picked_on(self.guides()).map(|picked| self.at_level(picked)).into_iter().collect();
        let places = hit.picked_at().into_iter().collect();
        let change = SelectionChange { op, items, places };
        let select = Ask::Select(change.clone());
        // A click adding to the selection with a tool in hand that a click on a body took (the gizmo) is a click of the
        // selection, as every click with nothing in hand was in the released program: the gizmo is put down and the
        // thing added. Reported behaviour: a second face picked with Shift moved the gizmo instead of adding the face.
        let grabbed = self.program.hand.tools.held().is_some_and(|tool| tool.state.origin.taken_by_click());
        if grabbed && op != SelectionOp::Replace {
            return vec![
                Ask::Tool(ToolAsk::Request { request: ToolRequest::PutDown, origin: Origin::Grab(GrabBy::Click) }),
                select,
            ];
        }
        // ANY OTHER CLICK WITH THE GIZMO A CLICK TOOK IS A CLICK OF NOTHING IN HAND while nothing is typed or dragged
        // in it: the gizmo is put down and the click goes on as with nothing in hand - it selects what it lands on and
        // stands the gizmo there again, two clicks on a body take the whole body. A move typed or dragged and not yet
        // entered stays the tool's, so no click throws it away. Reported behaviour: faces of a part clicked one after
        // another, the second went to the gizmo of the first and nothing more was selected.
        if grabbed && !self.program.hand.tools.held().is_some_and(|tool| tool.state.has_input()) {
            let put_down =
                Ask::Tool(ToolAsk::Request { request: ToolRequest::PutDown, origin: Origin::Grab(GrabBy::Click) });
            let empty = EmptyHand { hit, click, pick: &pick, change: &change, select };
            return core::iter::once(put_down).chain(self.empty_hand(empty)).collect();
        }
        // A DOUBLE CLICK ON A COPY OF A PATTERN REOPENS THE PATTERN with a tool in hand too, as the released sketch
        // took it; only a drawing tool keeps the double click, which ends its chain. Reported behaviour: a double click
        // on a pattern did nothing while the mirror stood in hand.
        let drawing = self.program.hand.tools.held().is_some_and(|tool| matches!(tool.spec.flow, Flow::Drawing(_)));
        if in_hand
            && !drawing
            && click.count == ClickCount::Double
            && let Some(target) = reopen_target(&hit)
        {
            return vec![Ask::Tool(ToolAsk::Request {
                request: ToolRequest::Reopen(target),
                origin: Origin::DoubleClick,
            })];
        }
        if in_hand {
            let event = match click.count {
                ClickCount::Single => ToolEvent::Pick(pick),
                ClickCount::Double => ToolEvent::DoubleClick(pick),
            };
            return vec![Ask::Tool(ToolAsk::Event(event))];
        }
        self.empty_hand(EmptyHand { hit, click, pick: &pick, change: &change, select })
    }

    /// A CLICK WITH NOTHING IN HAND: a double click on a body takes the whole body, on a thing a node made reopens
    /// it; any other click selects what it lands on and, plain, takes the tool the workbench gives a click on a body.
    fn empty_hand(&self, empty: EmptyHand<'_>) -> Vec<Ask> {
        let EmptyHand { hit, click, pick, change, select } = empty;
        let op = change.op;
        // A DOUBLE CLICK ON A BODY WITH NOTHING IN HAND TAKES THE WHOLE BODY: one click is the face, edge or corner,
        // two are the body it belongs to, as in the released program (`whole_body_on_double_click`); a node is
        // reopened from its row of the tree, a joint from its glyph or its row.
        if click.count == ClickCount::Double
            && let Some(picked) = hit.picked()
            && let ItemRef::Body(body) = picked.item
        {
            let whole = Picked::whole(ItemRef::Body(body));
            return vec![Ask::Select(SelectionChange::of(SelectionOp::Replace, vec![whole]))];
        }
        if click.count == ClickCount::Double
            && let Some(target) = reopen_target(&hit)
        {
            return vec![Ask::Tool(ToolAsk::Request {
                request: ToolRequest::Reopen(target),
                origin: Origin::DoubleClick,
            })];
        }
        // A CLICK WITH NOTHING IN HAND SELECTS what it lands on, as in the released program, so a command taken after
        // takes it; a plain click on a body also takes the tool the workbench gives a click on it (the gizmo there),
        // the released program's gizmo shown on the thing selected. A click adding to the selection takes no tool.
        // Reported behaviour: a face clicked before Hole took the gizmo and left nothing selected for the hole.
        let world = &self.program.world;
        // what the click selected, said as the workbench says it (a text, a note, a constraint, a line at its middle)
        let said = world
            .active_bench()
            // a click with nothing in hand: no record is held
            .and_then(|bench| {
                let nothing = crate::program::tool::Holding::default();
                world.with_bench(&nothing, |view| world.registry.picked_said(&bench, &hit, change, view))
            })
            .map(Ask::Say);
        if op == SelectionOp::Replace
            && let Some(bench) = world.active_bench()
            && let Some(take) = world.registry.grab(&bench, GrabBy::Click, pick, self.stands(&hit))
        {
            let take =
                Ask::Tool(ToolAsk::Request { request: ToolRequest::Take(take), origin: Origin::Grab(GrabBy::Click) });
            return [Some(select), said, Some(take)].into_iter().flatten().collect();
        }
        [Some(select), said].into_iter().flatten().collect()
    }

    /// A DRAG: a handle of the tool moves its field; any other drag goes to the tool in hand as its gesture; with
    /// nothing in hand a drag on a body takes the tool the workbench gives a drag of it.
    fn drag(&self, drag: &DragAt) -> Vec<Ask> {
        let in_hand = self.program.hand.tools.held().is_some();
        if let (Hit::Handle { layout, element }, Some(handles)) = (drag.grabbed, self.handles)
            && layout == TOOL_HANDLES
        {
            let event = match drag.phase {
                DragPhase::Began | DragPhase::Moved => {
                    handles.moved(element, drag.moved, drag.modifiers).map(ToolEvent::HandleMoved)
                }
                DragPhase::Ended => handles.handle(element).cloned().map(ToolEvent::HandleReleased),
            };
            return event.map(|event| Ask::Tool(ToolAsk::Event(event))).into_iter().collect();
        }
        // A DRAWING TOOL IN HAND TAKES NO DRAG of the geometry it draws on: picking up a point or a curve is the work
        // of the arrow. Reported behaviour: with Line in hand a drag from a point moved it.
        let draws = self.program.hand.tools.held().is_some_and(|tool| matches!(tool.spec.flow, Flow::Drawing(_)));
        if draws && matches!(drag.grabbed, Hit::Sketch { .. }) {
            return Vec::new();
        }
        let gesture = match drag.phase {
            DragPhase::Began => Gesture::DragBegin,
            DragPhase::Moved => Gesture::DragStep,
            DragPhase::Ended => Gesture::DragEnd,
        };
        // the drag begins where the button went down: the pointer had to go some 6 px from there before the press was
        // a drag, and a text led from where it was decided went that much short of the pointer (released: the frame
        // that decided the drag moved the text by all of its own motion)
        let at = if gesture == Gesture::DragBegin { drag.moved.from } else { drag.moved.to };
        let mut pick = self.pick(drag.grabbed, at, drag.modifiers, gesture);
        if gesture != Gesture::DragBegin
            && let Some(led) = led_place(drag.grabbed, self.view, drag.moved.to)
        {
            pick.at = PointerPlace::Space(led);
        }
        // a drag that moves points of the sheet is led to where the cursor snaps
        if let (PointerPlace::Sheet(place), Some(snapped)) = (pick.at, drag.snapped) {
            pick.at = PointerPlace::Sheet(SheetPlace { at: snapped, ..place });
        }
        if in_hand {
            let event = match drag.phase {
                DragPhase::Began => ToolEvent::DragBegin(pick),
                DragPhase::Moved => ToolEvent::DragStep(pick),
                DragPhase::Ended => ToolEvent::DragEnd(pick),
            };
            return vec![Ask::Tool(ToolAsk::Event(event))];
        }
        let world = &self.program.world;
        match (drag.phase, world.active_bench()) {
            (DragPhase::Began, Some(bench)) => world
                .registry
                .grab(&bench, GrabBy::Drag, &pick, self.stands(&drag.grabbed))
                .map(|take| {
                    Ask::Tool(ToolAsk::Request { request: ToolRequest::Take(take), origin: Origin::Grab(GrabBy::Drag) })
                })
                .into_iter()
                .collect(),
            (DragPhase::Began | DragPhase::Moved | DragPhase::Ended, _) => Vec::new(),
        }
    }

    /// A RIGHT CLICK in an open sketch, with nothing in hand, on a thing not selected selects it alone before the menu
    /// opens, so the menu acts on what was clicked (released: `sel_sk.items = vec![h]` before `sketch_context_menu`).
    fn menu_select(&self, at: &MenuAt) -> Vec<Ask> {
        let in_hand = self.program.hand.tools.held().is_some();
        let Some(hit) = at.hit.filter(|_| !in_hand && self.program.world.sketch().is_some()) else { return Vec::new() };
        let Some(picked) = hit.picked_on(self.guides()) else { return Vec::new() };
        if self.program.world.session.read().selection().contains(&picked) {
            return Vec::new();
        }
        let places = hit.picked_at().into_iter().collect();
        vec![Ask::Select(SelectionChange { op: SelectionOp::Replace, items: vec![picked], places })]
    }

    /// What a click selects in the component worked in: in an assembly a body, or a face, an edge or a corner of it,
    /// is the component standing directly in the assembly that holds the component the body stands for - its part, or
    /// the copy a pattern of components laid it for ([`qymcad_ops::owner_at_level`]); anything else as picked.
    fn at_level(&self, picked: Picked) -> Picked {
        let read = self.program.world.session.read();
        let ItemRef::Body(body) = picked.item else { return picked };
        let Some(owner) = read.derived().body_owner(read.doc(), body) else { return picked };
        match qymcad_ops::owner_at_level(read.doc(), read.context(), owner) {
            Some(component) => Picked::whole(ItemRef::Record(AnyId::Component(component))),
            None => picked,
        }
    }

    /// The guides of the frame of the open sketch, an axis of its sheet is selected as.
    fn guides(&self) -> Option<AxisGuides> {
        let world = &self.program.world;
        let read = world.session.read();
        world.sketch().and_then(|sketch| read.doc().sketch(sketch).map(AxisGuides::of))
    }

    /// The kind of place a click selects in: the sheet while a sketch is open, where Shift on a thing selected lets it
    /// go, else the 3D view, where Shift only adds.
    fn place_kind(&self) -> PlaceKind {
        if self.program.world.sketch().is_some() { PlaceKind::Sheet } else { PlaceKind::Viewport }
    }

    /// THE PICK the tool is told: what was hit, the place under the pointer, the keys held, the gesture, and how near
    /// two places are one at this zoom.
    fn pick(&self, on: Hit, at: ScreenPoint, modifiers: qymcad_select::Modifiers, gesture: Gesture) -> Pick {
        // On the flat sheet of the open sketch the pointer stands on the sheet whatever it is over: a tool reads where
        // on the sheet a line was clicked (the side of a corner, the place of a dimension's label), not a point in
        // space under it - and not where the snap put the hit: a place of the sheet a snap moved (along an axis, to a
        // node of the grid) is the hit's, and the pointer is the pointer. Measured: with "no ties" on, a
        // line ended near the Y axis at (1.81, 20.26) was drawn to the node (0, 20) of the axis.
        let on_sheet = match (self.view, self.program.world.sketch()) {
            (View::Flat(sheet), Some(sketch)) => Some(SheetPlace { sketch, at: sheet.unproject(at) }),
            (View::Flat(_) | View::Space(_), _) => None,
        };
        let place = match on_sheet {
            Some(here) => PointerPlace::Sheet(here),
            None => match on {
                Hit::Face { at, .. }
                | Hit::Edge { at, .. }
                | Hit::Corner { at, .. }
                | Hit::Plane { at, .. }
                | Hit::DatumPoint { at, .. }
                | Hit::Place { place: EmptyPlace::Space { at } } => PointerPlace::Space(at),
                Hit::Place { place: EmptyPlace::Sheet { sketch, at } } => {
                    PointerPlace::Sheet(SheetPlace { sketch, at })
                }
                Hit::Body { .. }
                | Hit::Axis { .. }
                | Hit::Sketch { .. }
                | Hit::Contour { .. }
                | Hit::Glyph { .. }
                | Hit::Handle { .. }
                | Hit::Row { .. } => PointerPlace::Space(point_under(self.scene, self.camera, at)),
            },
        };
        let scale = self.view.px_per_mm();
        let grab = if scale > 0.0 { GrabReach::at_zoom(1.0 / scale) } else { GrabReach::least() };
        Pick { on, at: place, modifiers, gesture, grab, corner: corner_beside_plane(self, &on, at) }
    }
}

/// THE VERTEX OF A BODY a pointer over a plane of the 3D view stands by, else the point of an edge nearest it: the one
/// picker asked for corners and edges alone, a corner first, in the scope of the tool in hand, so a corner of a part a
/// tool cannot take is not offered. Over a plane only - a face, an edge or a corner under the pointer is the hit
/// itself - and in the 3D view only; `None` elsewhere.
fn corner_beside_plane(reading: &Reading<'_>, on: &Hit, at: ScreenPoint) -> Option<Point3> {
    let (Hit::Plane { .. }, View::Space(_)) = (on, reading.view) else { return None };
    let scope = reading.program.hand.tools.wants().map_or(PickScope::InContext, |wants| wants.scope);
    let scene = qymcad_pick::space::SpaceScene {
        scene: reading.scene,
        camera: reading.camera,
        layouts: &[],
        sketch: None,
        // a face taken as the main hit of the frame takes it: through the near ones where the bodies are see-through
        faces: reading
            .program
            .hand
            .ctx
            .as_ref()
            .map_or(qymcad_pick::space::FacesSeen::Front, |ctx| faces_seen(reading.program, ctx)),
    };
    let wants = Wants { kinds: vec![WantKind::Corner, WantKind::Edge], scope };
    let reach = qymcad_pick::ReachTable { precision: reading.program.world.store.settings().viewport.pick };
    let pointer = qymcad_pick::PointerAt { screen: at, modifiers: qymcad_select::Modifiers::NONE };
    match qymcad_pick::space::pick_space(&scene, pointer, &wants, &reach)? {
        Hit::Corner { at, .. } | Hit::Edge { at, .. } => Some(at),
        Hit::Body { .. }
        | Hit::Face { .. }
        | Hit::Plane { .. }
        | Hit::Axis { .. }
        | Hit::DatumPoint { .. }
        | Hit::Sketch { .. }
        | Hit::Contour { .. }
        | Hit::Glyph { .. }
        | Hit::Handle { .. }
        | Hit::Row { .. }
        | Hit::Place { .. } => None,
    }
}

/// WHERE A DRAG IN SPACE LEADS the point it grabbed: the pointer at the depth of that point, on the plane through it
/// square to the eye, so the point follows the hand the way the hand moved on screen. The hit of the press names the
/// point grabbed for the whole drag; read for every step, it would hold the point where the press was and the thing
/// dragged would stand. `None` on a sheet or for a hit with no point in space.
fn led_place(grabbed: Hit, view: &View, to: ScreenPoint) -> Option<Point3> {
    let View::Space(camera) = view else { return None };
    let grip = match grabbed {
        Hit::Face { at, .. }
        | Hit::Edge { at, .. }
        | Hit::Corner { at, .. }
        | Hit::Plane { at, .. }
        | Hit::DatumPoint { at, .. }
        | Hit::Place { place: EmptyPlace::Space { at } } => at,
        Hit::Place { place: EmptyPlace::Sheet { .. } }
        | Hit::Body { .. }
        | Hit::Axis { .. }
        | Hit::Sketch { .. }
        | Hit::Contour { .. }
        | Hit::Glyph { .. }
        | Hit::Handle { .. }
        | Hit::Row { .. } => return None,
    };
    Some(camera.on_ray_at_depth(to, camera.project(grip).depth))
}

/// What a double click on a thing reopens: the node that made it, a record of a sketch, a joint, a mate.
fn reopen_target(hit: &Hit) -> Option<ReopenTarget> {
    let picked = hit.picked()?;
    match picked.item {
        ItemRef::Body(_) | ItemRef::Laid(_) => None,
        ItemRef::Record(id) => {
            if let AnyId::Node(node) = id {
                Some(ReopenTarget::Node(node))
            } else if let AnyId::Joint(joint) = id {
                Some(ReopenTarget::Joint(joint))
            } else if let AnyId::Mate(mate) = id {
                Some(ReopenTarget::Mate(mate))
            } else {
                Some(ReopenTarget::SketchItem(id))
            }
        }
    }
}

/// The id the point of the 3D view under the pointer is kept under, from the frame of the view to the line of messages.
fn pointer_id() -> egui::Id {
    egui::Id::new("qymcad-pointer-in-space")
}

/// THE POINT OF THE 3D VIEW UNDER THE POINTER kept for the frame ([`qymcad_viewport::point_under`]: on what the pointer
/// stands over, else at the depth of the nearest body), for the readout of the place; none off the view or on a sheet.
/// The camera of the frame it is read by, handed on.
fn pointer_remembered(ui: &egui::Ui, shown: &View, scene: &Scene, camera: Camera) -> Camera {
    let over = ui.ctx().pointer_hover_pos().filter(|at| ui.max_rect().contains(*at));
    let point = if let View::Space(_) = shown
        && let Some(at) = over
    {
        Some(point_under(scene, &camera, qymcad_ui::screen_of(at)))
    } else {
        None
    };
    // the line of messages is drawn before the view: a point changed is read on the next frame, asked for now
    if ui.ctx().data(|data| data.get_temp::<Point3>(pointer_id())) != point {
        ui.ctx().request_repaint();
    }
    ui.ctx().data_mut(|data| {
        if let Some(point) = point {
            data.insert_temp(pointer_id(), point);
        } else {
            let _gone = data.remove_temp::<Point3>(pointer_id());
        }
    });
    camera
}

/// The point of the 3D view under the pointer, as the frame of the view kept it; none off the view.
pub(crate) fn pointer_in_space(ctx: &egui::Context) -> Option<Point3> {
    ctx.data(|data| data.get_temp::<Point3>(pointer_id()))
}
