//! THE SCENE OF A FRAME, made by the scene crate's one door ([`scene_of`]) from what the program holds: the revision
//! shown and its derived data, the context, what is being edited, the section a tool asked for, the palette. The
//! picture of the 3D view a check reads is drawn from the same scene by the raster's one door ([`picture_of_view`]).

use std::any::Any;
use std::collections::HashSet;
use std::sync::Arc;

use qymcad_doc::{AnyId, Id, ItemRef, Node, SketchRec};
use qymcad_kernel_port::Stop;
use qymcad_math::Fnv128;
use qymcad_ops::{Derive, DeriveAsk, DerivedAnswer, DerivedFacts, Keeps, OpRequest};
use qymcad_phrase::Phrase;
use qymcad_raster::{
    EdgeLook, FaceLook, FloorLook, FrameInput, NoLetters, Overlay, OverlayList, Picture, PictureRefused, PixelSize,
    picture_of_view,
};
use qymcad_scene::{
    BasePlaneRule, DocCurves, Editing, ItemLook, LookAsk, Neighbours, ReadyBlock, Scene, SceneCache, SceneInput,
    SegmentBudget, ShowRules, UsedSketches, blocks_ahead, scene_of,
};
use qymcad_settings::{SettingValue, Switched};
use qymcad_threads::ThreadBudget;
use qymcad_tool::{HIDE_SKETCH_SETTING, IN_CONTEXT_SWITCH, Lit, OpenFreedom, PathSwitchRef, SwitchKey};
use qymcad_view::{Camera, SceneExtent, View};
use qymcad_viewport::{Argue, BasePlanes, MarksAsk, MarksView, PointsJudged, picked_overlays};

use qymcad_pick::Hover;
use qymcad_tool::{ViewLayout, ViewOver};

use crate::panels::{FrameMarks, KeptMarks, MarksOf};
use crate::program::World;

/// THE SELECTION AS THE VIEW LIGHTS IT: a node of the timeline picked in the tree stands for the faces it made on every
/// body shown, read by the node each face name records. Reported behaviour: a feature selected in the tree lit nothing
/// in the view.
pub(crate) fn lit_selection(read: qymcad_session::SessionView<'_>, scene: &Scene) -> Vec<qymcad_select::Picked> {
    let mut lit = read.selection().items().to_vec();
    for picked in read.selection().items() {
        let ItemRef::Record(AnyId::Node(node)) = picked.item else { continue };
        lit.extend(node_faces(read, scene, node));
    }
    lit
}

/// The faces `node` made on every body shown, each as a pick of the face: read by the node each face name records.
fn node_faces(read: qymcad_session::SessionView<'_>, scene: &Scene, node: Id<Node>) -> Vec<qymcad_select::Picked> {
    let names = read.derived().names();
    let mut faces = Vec::new();
    for item in scene.items() {
        // what a workbench lays was made by no node
        let Some(body) = item.body() else { continue };
        let made =
            item.built().faces().iter().filter(|face| names.face_name(face.name).is_some_and(|n| n.node == node.key()));
        faces.extend(made.map(|face| qymcad_select::Picked::element(qymcad_select::SubRef::face(body, face.name))));
    }
    faces
}

/// Which of the selection is lit: beside what the tool in hand lights, the picks asked for.
#[derive(Clone, Copy)]
pub(crate) struct LitAsk<'a> {
    /// The tool in hand.
    pub(crate) tool: Option<&'a qymcad_tool::ToolView<'a>>,
    /// Whether a pick is asked for.
    pub(crate) takes: &'a dyn Fn(&qymcad_select::Picked) -> bool,
}

/// THE OVERLAYS OF THE SELECTION BESIDE THE TOOL IN HAND: what the tool holds it lights itself
/// ([`qymcad_viewport::held_picks`]), so each pick is lit once - a face selected and held, lit twice, tinted darker
/// than one only selected. A node the tool holds (the feature a pattern repeats) lights nothing by itself, so its faces
/// are lit here, as the faces of a node selected are. Reported behaviour: the feature a pattern took stood lit in the
/// tree and not in the view.
pub(crate) fn selection_lit_beside(
    read: qymcad_session::SessionView<'_>,
    scene: &Scene,
    ask: LitAsk<'_>,
) -> OverlayList {
    let LitAsk { tool, takes } = ask;
    let held: Vec<_> = tool.map(qymcad_viewport::held_picks).unwrap_or_default();
    let of_tool: HashSet<_> = held.iter().copied().collect();
    let mut lit: Vec<_> = lit_selection(read, scene).into_iter().filter(|p| !of_tool.contains(p) && takes(p)).collect();
    let mut seen: HashSet<_> = lit.iter().copied().collect();
    for picked in &held {
        let (ItemRef::Record(AnyId::Node(node)), None) = (picked.item, picked.sub) else { continue };
        for face in node_faces(read, scene, node) {
            // a face lit already - selected, or of a node selected and held - is lit once
            if !of_tool.contains(&face) && takes(&face) && seen.insert(face) {
                lit.push(face);
            }
        }
    }
    let sag = qymcad_math::tol::sag_on_screen(read.view().view.px_per_mm());
    let mut overlays = picked_overlays(scene, &lit, sag);
    // the middle of a line a tool holds is lit by the tool, as the line is
    let places = read.selection().places().filter(|placed| !of_tool.contains(&placed.picked) && takes(&placed.picked));
    overlays.items.extend(qymcad_viewport::middle_marks(scene, places).items);
    overlays
}

/// What the workbenches lay over the view now for `program`: what its tool in hand drafts, the item of a list under the
/// pointer ([`laid_over`]).
pub(crate) fn laid_over_by(program: &crate::program::Program, hover: &Hover) -> Vec<Arc<dyn ViewLayout>> {
    let held = crate::program::tool::held_records(&program.hand.tools);
    let asked =
        LaidAsk { hover, drafted: program.hand.tools.drafted(), listed: program.hand.listed.shown(), held: &held };
    laid_over(&program.world, &asked, LaidOn::AsShown)
}

/// WHAT LIES OVER THE MARKS OF THE SCENE: the marks of the tool in hand, the open borders of the meshes, and what the
/// workbenches lay over the view.
pub(crate) struct OverScene<'a> {
    /// The marks of the tool in hand.
    pub(crate) tool: Vec<Overlay>,
    /// The open borders.
    pub(crate) borders: Vec<Overlay>,
    /// The layouts of the workbenches.
    pub(crate) laid: &'a [Arc<dyn ViewLayout>],
}

impl OverScene<'_> {
    /// LAYS IT OVER `marks`, for the window and for a picture of the view: the fills of the tool in hand, the lists the
    /// layouts keep from frame to frame ([`qymcad_raster::DrawLayout::kept`]), the rest of the tool, and one mark for
    /// each layout, drawn where the picker hits it. The kept lists lie over the fills, so the face picked for a cut
    /// hides no path of another over it, and before the first mark the window paints itself, so the card draws them
    /// from its buffers: laid by the processor, the path over a relief of 1.1 million triangles takes 1.7 s a frame.
    pub(crate) fn lay(self, marks: &mut OverlayList) {
        let OverScene { tool: mut fills, borders, laid } = self;
        // a stable sort: the fills first, each kind in the order the tool laid it
        fills.sort_by_key(|mark| !mark.is_fill());
        let rest = fills.split_off(fills.partition_point(Overlay::is_fill));
        marks.items.extend(fills);
        marks.items.extend(laid.iter().flat_map(|layout| layout.kept()).map(Overlay::Kept));
        marks.items.extend(borders);
        marks.items.extend(rest);
        marks.items.extend(laid.iter().map(|layout| {
            let layout: Arc<dyn qymcad_raster::DrawLayout> = layout.clone();
            Overlay::Layout { layout }
        }));
    }
}

/// What the layouts of the workbenches are asked with: what the pointer was over, what the tool in hand would apply
/// now, what the item of a list under the pointer stands for, what the tool holds.
pub(crate) struct LaidAsk<'a> {
    /// What the pointer was over.
    pub(crate) hover: &'a Hover,
    /// What the tool in hand would apply now.
    pub(crate) drafted: Option<&'a OpRequest>,
    /// The record the item of a list under the pointer stands for.
    pub(crate) listed: Option<AnyId>,
    /// What the tool in hand holds.
    pub(crate) held: &'a crate::program::tool::Holding,
}

/// What the layouts are laid on: the view as the window shows it, or a camera of its own - a picture of the 3D view
/// drawn at a size of its own, where a mark of the screen stands as it stands in that picture.
#[derive(Clone, Copy)]
pub(crate) enum LaidOn<'a> {
    /// The view of the window: the open sketch's sheet, or the 3D view's camera.
    AsShown,
    /// The 3D view seen by `camera`; nothing is laid over a flat sheet.
    Camera(&'a Camera),
}

/// WHAT THE WORKBENCHES LAY OVER THE VIEW NOW (the badges of the constraints and the dimensions of the open sketch),
/// asked with `asked`, laid on what `on` says: the one value the view draws and the picker hits, read the same by a
/// check and laid into a picture of the view.
pub(crate) fn laid_over(world: &World, asked: &LaidAsk<'_>, on: LaidOn<'_>) -> Vec<Arc<dyn ViewLayout>> {
    let read = world.session.read();
    let shown = &read.view().view;
    let sheet = match on {
        LaidOn::AsShown => match shown {
            View::Flat(sheet) => Some(sheet),
            View::Space(_) => None,
        },
        LaidOn::Camera(_) => None,
    };
    let space = match shown {
        View::Space(camera) => match on {
            LaidOn::AsShown => Some(camera),
            LaidOn::Camera(own) => Some(own),
        },
        View::Flat(_) => None,
    };
    let trials = read.trials();
    let carried = read.carried_sketch();
    let over = ViewOver {
        sheet,
        space,
        hover: asked.hover,
        probe: &trials,
        drafted: asked.drafted,
        listed: asked.listed,
        carried: carried.as_ref(),
    };
    world.with_bench(asked.held, |view| world.registry.layouts(view, &over))
}

/// What the tool in hand asks of the scene: when the base planes stand, the sketches it works on, and the node it
/// edits.
#[derive(Clone, Debug, Default)]
pub(crate) struct HeldAsk {
    /// When the base planes stand.
    pub(crate) planes: BasePlaneRule,
    /// The sketches the tool works on ([`qymcad_tool::ToolState::sketches_held`]): shown while it is in hand.
    pub(crate) sketches: Vec<Id<SketchRec>>,
    /// What the tool holds of the document: the records of its slots and the record it reopened.
    pub(crate) records: crate::program::tool::Holding,
    /// The node of the timeline the tool edits, reopened on it: the bodies it consumes are drawn and picked, its
    /// outputs
    /// and what is built on them hidden.
    pub(crate) node: Option<Id<Node>>,
    /// How a face is taken: through the near faces, the bodies are drawn see-through so the back wall is seen.
    pub(crate) faces: qymcad_pick::space::FacesSeen,
    /// The bodies the tool draws carried past where they stand: the body its gizmo drags.
    pub(crate) carried: Vec<qymcad_scene::Carried>,
    /// The whole bodies and components selected and held by the tool, painted hot ([`qymcad_viewport::painted_whole`]),
    /// and the sketches and datums selected whole, shown ([`qymcad_viewport::shown_selected`]); none for a picture of
    /// the model alone (a part saved into the library).
    pub(crate) whole: Vec<ItemLook>,
}

/// WHAT THE TOOL IN HAND ASKS OF THE SCENE: the base planes beside the bodies while it takes a plane, so a base plane
/// clear of a body is clicked, as the released program offered them while a sketch plane was chosen; the sketches it
/// works on shown, a sketch an operation was made of among them; the sketches and datums selected whole shown too.
pub(crate) fn held_ask(program: &crate::program::Program) -> HeldAsk {
    let asked = program.hand.tools.wants().is_some_and(|wants| wants.kinds.contains(&qymcad_pick::WantKind::Plane));
    let planes = if asked { BasePlaneRule::Asked } else { BasePlaneRule::InEmptyView };
    let read = program.world.session.read();
    let sketches = program.hand.tools.held().map(|held| held.state.sketches_held(read.doc())).unwrap_or_default();
    let records = crate::program::tool::held_records(&program.hand.tools);
    let node = program
        .hand
        .tools
        .held()
        .and_then(|held| if let qymcad_tool::Editing::Node(node) = held.state.editing { Some(node) } else { None });
    let carried = program.hand.tools.held().map(|held| held.derived.carried.clone()).unwrap_or_default();
    // a whole body and a component selected or held by the tool, painted hot by the scene
    let mut whole = qymcad_viewport::painted_whole(read.selection().items());
    whole.extend(program.hand.tools.held().map(|held| qymcad_viewport::held_painted(&held)).unwrap_or_default());
    // a sketch or a datum selected whole is shown while it is, hidden by its tick or not
    whole.extend(qymcad_viewport::shown_selected(read.selection().items()));
    HeldAsk { planes, sketches, records, node, faces: qymcad_pick::space::FacesSeen::Front, carried, whole }
}

/// THE SCENE SHOWN NOW, the looks the tool in hand asks for laid on it and those the workbenches ask where the person
/// stands (the bodies of a clash), each workbench through its own door; the base planes beside the bodies and the
/// sketches in hand and the bodies a node edited is built from as `hand` says ([`held_ask`]).
pub(crate) fn scene_now(world: &World, hand: &HeldAsk, cache: &mut SceneCache) -> Arc<Scene> {
    scene_cut(world, hand, cache, world.section)
}

/// The scene of the view as [`scene_now`] makes it, cut by `section` instead of the view's: the picture of a part
/// saved into the library is drawn whole, whatever the view cuts away.
pub(crate) fn scene_cut(
    world: &World,
    hand: &HeldAsk,
    cache: &mut SceneCache,
    section: Option<qymcad_scene::SectionPlane>,
) -> Arc<Scene> {
    under(world, hand, section, |input| {
        take_laid(world, input, cache);
        scene_of(input, cache)
    })
}

/// THE SCENE THE WINDOW DRAWS NOW: as [`scene_now`] makes it, but the heavy blocks of bodies shown for the first time
/// are laid by a job, and until they are the bodies are left out of the scene, drawn and picked alike. A document not
/// framed yet has nothing on the screen, and the bodies of the one before it are forgotten.
pub(crate) fn scene_drawn(world: &World, hand: &HeldAsk, cache: &mut SceneCache) -> Arc<Scene> {
    if world.session.read().view().framing == qymcad_view::FirstFraming::Waiting {
        cache.forget_bodies();
    }
    under(world, hand, world.section, |input| {
        take_laid(world, input, cache);
        let ahead = blocks_ahead(input, cache);
        let waits = ahead.filter(|ahead| lay_ahead(&world.session.read().facts(), ahead, cache) == Laying::Waits);
        cache.leave_out(waits.as_ref());
        scene_of(input, cache)
    })
}

/// The name the blocks laid ahead are kept under, till those of another scene are asked.
const BLOCKS_AHEAD: &str = "scene-blocks";

/// What became of blocks asked of a job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Laying {
    /// They are being laid.
    Waits,
    /// The scene has them, or lays them itself.
    Settled,
}

/// The blocks to be laid by a job.
struct BlocksLaid {
    ahead: qymcad_scene::BlocksAhead,
    threads: Option<ThreadBudget>,
}

impl Derive for BlocksLaid {
    fn derive(&self, stop: &dyn Stop) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        // a job nobody waits for ends with no block, and no scene asks for it
        let laid = self.ahead.laid(self.threads.as_ref(), &|| stop.asked()).unwrap_or_default();
        Ok(Arc::new(laid))
    }
}

/// The blocks of `ahead` asked of a job, and taken into `cache` once it laid them.
fn lay_ahead(facts: &dyn DerivedFacts, ahead: &qymcad_scene::BlocksAhead, cache: &mut SceneCache) -> Laying {
    let mut hash = Fnv128::new();
    hash.bytes(BLOCKS_AHEAD.as_bytes());
    hash.bytes(&ahead.digest().to_le_bytes());
    let make =
        || -> Arc<dyn Derive> { Arc::new(BlocksLaid { ahead: ahead.clone(), threads: facts.threads().cloned() }) };
    match facts.derived(&DeriveAsk { key: hash.value(), make: &make, keeps: Keeps::Last(BLOCKS_AHEAD) }) {
        DerivedAnswer::Waiting => return Laying::Waits,
        DerivedAnswer::Ready(value) => {
            if let Ok(blocks) = value.downcast::<Vec<ReadyBlock>>() {
                blocks.iter().for_each(|ready| cache.take(ready));
            }
        }
        DerivedAnswer::Refused(_) | DerivedAnswer::Unfinished => {}
    }
    Laying::Settled
}

/// The blocks of what the add-ons lay, made by a job, taken where no section cuts the view.
fn take_laid(world: &World, input: &SceneInput<'_>, cache: &mut SceneCache) {
    if input.section.is_none() {
        world.laid.ready.iter().for_each(|ready| cache.take(ready));
    }
}

/// `read_input` over what the scene of the view is made from, cut by `section`.
fn under<R>(
    world: &World,
    hand: &HeldAsk,
    section: Option<qymcad_scene::SectionPlane>,
    read_input: impl FnOnce(&SceneInput<'_>) -> R,
) -> R {
    let mut all: Vec<ItemLook> = world.with_bench(&hand.records, |view| world.registry.looks(view));
    all.extend(
        hand.sketches
            .iter()
            .map(|sketch| ItemLook { item: ItemRef::Record(AnyId::Sketch(*sketch)), ask: LookAsk::InHand }),
    );
    // the bodies see-through while a face is taken through the near ones, as the setting of the Part asks, and while
    // a sketch is open, as the released sketch laid the bodies flat behind the drawing at a quarter of their colour
    if hand.faces == qymcad_pick::space::FacesSeen::Through || world.sketch().is_some() {
        let bodies = world.session.read().derived().bodies().keys().map(|key| qymcad_doc::BodyRef::from(*key));
        all.extend(bodies.map(|body| ItemLook { item: ItemRef::Body(body), ask: LookAsk::Ghost }));
    }
    all.extend(hand.whole.iter().copied());
    let looks = all.as_slice();
    let carried: Vec<qymcad_scene::Carried> = hand.carried.iter().chain(&world.laid.carried).copied().collect();
    let outlines = world.with_bench(&hand.records, |view| world.registry.outlines(view));
    let read = world.session.read();
    let curves = DocCurves::new(read.derived());
    // a node reopened shows what it is built from: the bodies it consumes drawn and picked, its outputs and what is
    // built on them hidden, bodies of other nodes as at the end of the timeline - the released program showed the
    // source of a feature edited so (`edit_hidden_bodies`); an open sketch shows the sketch
    let edited = hand.node.map_or(Editing::Nothing, Editing::Feature);
    let editing = world.sketch().map_or(edited, Editing::Sketch);
    let input = SceneInput {
        doc: read.state(),
        derived: read.derived(),
        context: read.context(),
        editing,
        section,
        tool_looks: looks,
        show: ShowRules {
            neighbours: neighbours(world),
            base_planes: hand.planes,
            used_sketches: used_sketches(world),
            sketch_bodies: sketch_bodies(world),
            sketches: outlines.sketches,
            datums: outlines.datums,
            cad: outlines.cad,
        },
        hand: read.hand_shown(),
        palette: &world.looks.palette,
        curves: &curves,
        carried: &carried,
        laid: &world.laid.bodies,
        plate: world.laid.stand.map(|stand| stand.plate),
    };
    read_input(&input)
}

/// Whether a sketch an operation is made of is hidden while the person has not ticked it: as the setting "Hide the
/// sketch after the first operation" of whichever workbench declares it stands; shown while none declares it.
pub(crate) fn used_sketches(world: &World) -> UsedSketches {
    match world.tool_settings.declared(HIDE_SKETCH_SETTING) {
        Some(SettingValue::Switch(Switched::On)) => UsedSketches::Hidden,
        Some(_) | None => UsedSketches::Shown,
    }
}

/// Whether the parts beside the component worked in are shown: as ghosts while the switch "In context" of the
/// workbench worked in is on, not at all while it is off or the workbench declares no such switch.
pub(crate) fn neighbours(world: &World) -> Neighbours {
    match switch_lit(world, IN_CONTEXT_SWITCH) {
        Some(Lit::On) => Neighbours::Ghosted,
        Some(Lit::Off) | None => Neighbours::Hidden,
    }
}

/// Whether the bodies stand behind a sketch open: off only while the switch "Show bodies" of the sketch is off.
fn sketch_bodies(world: &World) -> qymcad_scene::SketchBodies {
    match switch_lit(world, qymcad_tool::SKETCH_BODIES_SWITCH) {
        Some(Lit::Off) => qymcad_scene::SketchBodies::Hidden,
        Some(Lit::On) | None => qymcad_scene::SketchBodies::Shown,
    }
}

/// How the switch `code` of the path bar of the workbench worked in stands; `None` while it declares no such switch.
fn switch_lit(world: &World, code: &str) -> Option<Lit> {
    let bench = world.active_bench()?;
    let key = SwitchKey::new(code).ok()?;
    world.path_switches().lit(&PathSwitchRef { bench, key })
}

/// The marks the scene asks for in the view shown: the datums and the sketches. The base planes are drawn only as the
/// thing under the pointer of a tool that takes a plane (lit by the hover) and as a plane picked; at rest the view
/// shows none, as the released program showed none.
pub(crate) fn marks_of<'a>(view: &View, sketch: Option<Id<SketchRec>>, open: Option<&'a OpenFreedom>) -> MarksAsk<'a> {
    let sag = qymcad_math::tol::sag_on_screen(view.px_per_mm());
    let view = match view {
        View::Space(_) => MarksView::Space,
        View::Flat(_) => MarksView::Sheet,
    };
    let points = open.map(|open| PointsJudged {
        sketch: open.sketch,
        free: &open.freedom.free_points,
        free_radii: &open.freedom.free_radii,
        arguing: &open.arguing,
        argue: if open.freedom.conflicts > 0 { Argue::Yes } else { Argue::No },
        shown: open.shown,
    });
    MarksAsk { base_planes: BasePlanes::Hidden, view, points, open: sketch, carried: None, sag }
}

/// THE FREEDOM OF THE SKETCH OPEN, as the workbench worked in keeps it ([`qymcad_tool::Workbench::open_freedom`]): the
/// points a motion still moves are drawn yellow, the held ones green, every one red while the constraints argue. None
/// with no sketch open, or no solve answered. The window does not solve the sketch itself: the workbench reads it
/// once per revision.
pub(crate) fn open_freedom(world: &World) -> Option<OpenFreedom> {
    // the freedom open is the workbench's, whatever a tool holds
    world.with_bench(&crate::program::tool::Holding::default(), |view| {
        world.registry.open_freedom(&world.registry.active(view)?, view)
    })
}

/// The camera a view is drawn by: the 3D view's own, or the one square on the sheet of a sketch.
pub(crate) fn camera_of(view: &View, scene: &Scene) -> Camera {
    match view {
        View::Space(camera) => *camera,
        View::Flat(sheet) => sheet.camera(extent_of(scene)),
    }
}

/// How far the scene reaches, for the depth of a camera.
pub(crate) fn extent_of(scene: &Scene) -> SceneExtent {
    qymcad_raster::whole_scene(scene).map_or(SceneExtent::Unmeasured, qymcad_view::scene_extent)
}

/// What a picture of the view is taken of: the world, what the hand holds as the scene asks it, and the tool in hand.
pub(crate) struct Pictured<'a> {
    /// The world.
    pub(crate) world: &'a World,
    /// What the hand holds, as the scene asks it.
    pub(crate) hand: &'a HeldAsk,
    /// The tool in hand.
    pub(crate) tool: Option<&'a qymcad_tool::ToolView<'a>>,
}

/// A PICTURE OF THE 3D VIEW as the program shows it, `size` pixels, drawn by the processor's raster: the scene, the
/// marks of the view and of the selection, the tool in hand - its preview, its picks, its handles - as the window lays
/// it, what the workbenches lay over the view (the setups of a machining, the glyphs of the joints) laid for the
/// picture's camera, the faces as the settings shade them.
///
/// # Errors
/// The raster's refusal: a size past its limit, a scene it cannot draw.
pub(crate) fn picture(
    pictured: &Pictured<'_>,
    cache: &mut SceneCache,
    renderer: &mut dyn qymcad_raster::Renderer,
    size: PixelSize,
) -> Result<Picture, PictureRefused> {
    let Pictured { world, hand, tool } = *pictured;
    let scene = scene_now(world, hand, cache);
    let read = world.session.read();
    let view = &read.view().view;
    let mut camera = camera_of(view, &scene);
    camera.viewport = qymcad_view::ScreenRect::at(
        qymcad_view::ScreenPoint { x: 0.0, y: 0.0 },
        qymcad_view::ScreenVec { x: f64::from(size.width), y: f64::from(size.height) },
    );
    let open = open_freedom(world);
    let ask = MarksOf { read, scene: &scene, open: world.sketch(), tool };
    let FrameMarks { mut overlays, held: lit } = KeptMarks::default().of(ask, open);
    // what the workbenches lay over the 3D view, laid for the camera of the picture, as the window lays it for its own
    let hover = Hover { hit: None };
    let asked = LaidAsk { hover: &hover, drafted: None, listed: None, held: &hand.records };
    let laid_over = laid_over(world, &asked, LaidOn::Camera(&camera));
    // the tool in hand as the window lays it: its handles laid for the camera of the picture
    let tool = tool.map(|tool| {
        let handles = Arc::new(qymcad_viewport::ToolHandles::lay(tool, &camera, world.store.settings().viewport.gizmo));
        qymcad_viewport::tool_overlays(tool, &handles, lit).items
    });
    OverScene { tool: tool.unwrap_or_default(), borders: Vec::new(), laid: &laid_over }.lay(&mut overlays);
    let viewport = &world.store.settings().viewport;
    let input = FrameInput {
        scene: &scene,
        camera: &camera,
        overlays: &overlays,
        palette: &world.looks.palette,
        floor: FloorLook::VIEW,
        faces: FaceLook { shading: viewport.shading, ghost: viewport.ghost },
        edges: match viewport.edges {
            qymcad_settings::ModelEdges::Drawn => EdgeLook::On { picked: &[], budget: SegmentBudget::FRAME },
            qymcad_settings::ModelEdges::Hidden => EdgeLook::Off,
        },
        pixels: size,
        letters: &NoLetters,
    };
    picture_of_view(renderer, &input, size)
}
