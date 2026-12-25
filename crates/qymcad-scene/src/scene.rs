//! THE SCENE: what is shown, as one value every reader takes (the renderers, the pick, the fit of the view, the
//! framing of a selection, the thumbnail, the checks). Made by [`scene_of`] alone, from the one visibility rule
//! ([`crate::shown`]) and the one door of world placements ([`world_by`] over the solved assembly); nothing here
//! composes a placement or finds an owner by a parent.
//!
//! Reported behaviour: the copies of a component pattern stood at the origin of the assembly because their owner was
//! taken from a parent field, and the outline of a sketch on a moved part stood where the part had been. Bodies (the
//! copies of a pattern are bodies the rebuild made for them), sketches and datums are placed here by the same door.

use std::collections::BTreeSet;
use std::sync::Arc;

use qymcad_doc::{AnyId, BasePlane, BodyRef, ComponentRec, ElementOf, Id, ItemRef, NameId, SketchRec, world_by};
use qymcad_kernel_port::{FaceKinds, SurfaceKind};
use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Box3, Frame3, Length, Placement, Span3, tol};
use qymcad_mesh::{Built, Bvh, span_of};
use qymcad_rebuild::{DatumPlace, Sheetness};
use qymcad_scheme::Role;

use crate::block::{BlockSource, BlockTriangle, BodyBlock};
use crate::cache::{FacesSource, HEAVY_MESH, ShownBody};
use crate::datum::{DATUM_PLANE_HALF, DatumShape, DrawnSquare, SceneBasePlane, plane_half, shape_of};
use crate::free::{SceneFreeContour, free_contours_of};
use crate::laid::Pickable;
use crate::look::{BodyOf, FaceColours, FileColours, asked, clash_tint, covers_body, lifted, look_of};
use crate::resting::{HiddenKeeps, KeptItems, RestingBlock, keeps};
use crate::shown::{DrawnMesh, Rules};
use crate::sketch::{SceneSketch, SketchPointRole, sketches_of};
use crate::vertex::SceneVertex;
use crate::{
    Answer, BlocksAhead, BodiesSeen, EdgeKey, Editing, LeftOut, Look, Paint, Pass, SceneCache, SceneEdge, SceneInput,
    SceneKey, SceneStats, SectionPlane, Shown, Standing,
};

/// What is shown. The bodies are held by [`Arc`]: a clone copies no mesh.
#[derive(Clone, Debug)]
pub struct Scene {
    pub(crate) key: SceneKey,
    pub(crate) items: Vec<SceneItem>,
    /// The plate what a workbench lays stands on, which the fit of the view leaves out beside anything else
    /// ([`crate::PlateFramed::Alone`]).
    pub(crate) plate: Option<ItemRef>,
    pub(crate) sketches: Vec<SceneSketch>,
    pub(crate) free_contours: Vec<SceneFreeContour>,
    pub(crate) datums: Vec<SceneDatum>,
    pub(crate) base_planes: Vec<SceneBasePlane>,
    pub(crate) section: Option<SectionPlane>,
    pub(crate) cap: Look,
    pub(crate) tree: Bvh,
    /// The plane of the sketch open, in the world: only the edges lying on it are drawn while it is open.
    pub(crate) sheet: Option<Frame3>,
    /// The bodies drawn in place of the outputs of a feature reopened.
    pub(crate) drawn_for: Vec<DrawnFor>,
    /// The bodies hidden by where the person works, kept to come back as they were.
    pub(crate) resting: Vec<RestingBlock>,
}

/// A body hidden while the feature that makes it is reopened, and the body drawn in its place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DrawnFor {
    pub(crate) hidden: ItemRef,
    pub(crate) shown: ItemRef,
}

/// One item with a mesh: a body. The copy of a component pattern is a body of its own, which the rebuild makes of the
/// body of the part it repeats, owned by the copy and placed where the copy stands.
#[derive(Clone, Debug)]
pub struct SceneItem {
    pub(crate) item: ItemRef,
    pub(crate) body: Option<BodyRef>,
    pub(crate) elements: Option<ElementOf>,
    pub(crate) pickable: Pickable,
    pub(crate) owner: Id<ComponentRec>,
    pub(crate) above: Vec<Id<ComponentRec>>,
    pub(crate) world: Placement,
    pub(crate) standing: Standing,
    pub(crate) look: Look,
    pub(crate) sheet: Sheetness,
    pub(crate) built: Arc<Built<NameId>>,
    pub(crate) kinds: FaceKinds,
    pub(crate) colours: Arc<FaceColours>,
    /// The block, in the frame of the body: where it stands is [`SceneItem::world`].
    pub(crate) block: Arc<BodyBlock>,
    /// The world box of what the section leaves of it: the box of the block carried by `world`.
    pub(crate) kept: Option<Span3>,
    /// The world box of the whole of it, the section aside.
    pub(crate) whole: Option<Span3>,
}

/// The box of `local` carried by `world` ([`Box3::placed`]): as tight as `local` for a body moved along, a little
/// wider for one turned - the box the pick, the cull and the view framed read; laid exactly, it would place every
/// vertex of a body on every frame it moves.
pub(crate) fn placed_span(local: Option<Span3>, world: Placement) -> Option<Span3> {
    match Box3::Spanned(local?).placed(world) {
        Box3::Spanned(span) => Some(span),
        Box3::Empty => None,
    }
}

impl SceneItem {
    /// The item: [`ItemRef::Body`] of the body shown, a copy of a pattern among them.
    #[must_use]
    pub fn item(&self) -> ItemRef {
        self.item
    }

    /// The body of the CAD whose mesh is drawn; `None` for what a workbench lays ([`crate::LaidBody`]).
    #[must_use]
    pub fn body(&self) -> Option<BodyRef> {
        self.body
    }

    /// WHAT ITS FACES, EDGES AND VERTICES BELONG TO when they are picked one by one: the body of the CAD drawn, or the
    /// copy a workbench lays ([`crate::LaidLook::offers_elements`]); `None` for what is picked whole only (a stock, a
    /// clamp).
    #[must_use]
    pub fn element_of(&self) -> Option<ElementOf> {
        self.elements
    }

    /// Whether the pick takes it: every body of the CAD and every laid thing but the table and a body held against a
    /// copy ([`crate::LaidLook::pickable`]).
    #[must_use]
    pub fn pickable(&self) -> Pickable {
        self.pickable
    }

    /// The part it stands in: the body's part, the copy for a copy of a pattern.
    #[must_use]
    pub fn owner(&self) -> Id<ComponentRec> {
        self.owner
    }

    /// Where it stands in the world, as the document's one door of world placements gives it.
    #[must_use]
    pub fn world(&self) -> Placement {
        self.world
    }

    /// How it stands in the context.
    #[must_use]
    pub fn standing(&self) -> Standing {
        self.standing
    }

    /// How it looks.
    #[must_use]
    pub fn look(&self) -> Look {
        self.look
    }

    /// A solid, a sheet or a bare mesh.
    #[must_use]
    pub fn sheet(&self) -> Sheetness {
        self.sheet
    }

    /// The body's mesh, faces and edges in its own frame.
    #[must_use]
    pub fn built(&self) -> &Arc<Built<NameId>> {
        &self.built
    }

    /// The colours a file gave its faces or triangles.
    #[must_use]
    pub fn colours(&self) -> &FaceColours {
        &self.colours
    }

    /// The kind of surface of the face `face`, as the kernel read it: a tool that takes the axis of a face is offered
    /// one only on a round face. `None` for a face the kernel was not asked about (a body of a bare mesh).
    #[must_use]
    pub fn surface(&self, face: NameId) -> Option<SurfaceKind> {
        self.kinds.surface(face)
    }

    /// Its vertices in the world, as the section leaves them, each under the name the kernel gives it.
    pub fn vertices(&self) -> impl Iterator<Item = SceneVertex> + '_ {
        self.block.vertices.iter().map(|v| SceneVertex { at: self.world.point(v.at), ..*v })
    }

    /// Its triangles in the world, as the section leaves them: what is drawn and what is picked.
    pub fn triangles(&self) -> impl Iterator<Item = BlockTriangle> + '_ {
        self.block.triangles.iter().map(|t| BlockTriangle { corners: t.corners.moved(self.world), ..*t })
    }

    /// Its triangles in the frame of its body, as the section leaves them: what is drawn, carried by
    /// [`SceneItem::world`].
    #[must_use]
    pub fn own_triangles(&self) -> &[BlockTriangle] {
        &self.block.triangles
    }

    /// Its edges in the world, cut by the section.
    pub fn edges(&self) -> impl Iterator<Item = SceneEdge> + '_ {
        self.block.edges.iter().map(|edge| edge.on(self.item, self.world))
    }

    /// The world box of what the section leaves of it.
    #[must_use]
    pub fn bounds(&self) -> Option<Span3> {
        self.kept
    }

    /// The world box of the whole of it, the section aside.
    #[must_use]
    pub fn full_bounds(&self) -> Option<Span3> {
        self.whole
    }

    /// The block.
    pub(crate) fn block(&self) -> &BodyBlock {
        &self.block
    }

    /// Whether the vertices laid for this item stand for `other`: one mesh whole - the hierarchy of its triangles is
    /// one for all the blocks of a mesh no section cuts - in one look of its faces.
    pub(crate) fn same_contents(&self, other: &SceneItem) -> bool {
        let (own, theirs) = (self.colours.shared_slots(), other.colours.shared_slots());
        Arc::ptr_eq(&self.block.tree, &other.block.tree)
            && self.sheet == other.sheet
            && (Arc::ptr_eq(own, theirs) || **own == **theirs)
    }

    /// The shared block, for the graphics blocks to key on.
    pub(crate) fn shared_block(&self) -> &Arc<BodyBlock> {
        &self.block
    }

    /// Whether a looked-at or selected item names this one: itself, its body, its node, or a component it stands in.
    #[must_use]
    pub fn named_by(&self, item: ItemRef) -> bool {
        covers_body(item, BodyOf { item: self.item, body: self.body, above: &self.above })
    }
}

/// What the edges of a scene are laid from ([`Scene::edge_source`]): two are the same when they hold the very blocks
/// with edges in the same order under the same items, the same sheet, and the same places of the bodies under a sheet.
#[derive(Clone, Debug)]
pub struct EdgeSource {
    /// Whose each block is: where a run of edges stands is looked for by its item, and a twin shares the block.
    items: Vec<ItemRef>,
    blocks: Vec<Arc<BodyBlock>>,
    sheet: Option<Frame3>,
    worlds: Vec<Placement>,
}

impl PartialEq for EdgeSource {
    fn eq(&self, other: &EdgeSource) -> bool {
        self.items == other.items
            && self.blocks.len() == other.blocks.len()
            && self.blocks.iter().zip(&other.blocks).all(|(mine, theirs)| Arc::ptr_eq(mine, theirs))
            && self.sheet == other.sheet
            && self.worlds == other.worlds
    }
}

/// One datum shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneDatum {
    /// The datum.
    pub item: ItemRef,
    /// The component it belongs to.
    pub owner: Id<ComponentRec>,
    /// Where it stands in the world.
    pub place: DatumPlace,
    /// What it is drawn as, at the one size every plane and axis of the scene is drawn at.
    pub shape: DatumShape,
    /// How it looks.
    pub look: Look,
}

impl Scene {
    /// The key it was made under.
    #[must_use]
    pub fn key(&self) -> SceneKey {
        self.key
    }

    /// The items with a mesh, in a stable order: bodies by their key.
    #[must_use]
    pub fn items(&self) -> &[SceneItem] {
        &self.items
    }

    /// The item `item`, when it is shown.
    #[must_use]
    pub fn item(&self, item: ItemRef) -> Option<&SceneItem> {
        self.items.iter().find(|i| i.item == item)
    }

    /// THE ITEM DRAWN FOR `item`: the item itself when it is shown, else the body drawn in its place while the feature
    /// that makes it is reopened - a body a tool holds by the output of the feature it edits (the gizmo's step) lights
    /// the body seen.
    #[must_use]
    pub fn item_drawn_for(&self, item: ItemRef) -> Option<&SceneItem> {
        self.item(item).or_else(|| self.drawn_for.iter().find(|d| d.hidden == item).and_then(|d| self.item(d.shown)))
    }

    /// The sketches shown.
    #[must_use]
    pub fn sketches(&self) -> &[SceneSketch] {
        &self.sketches
    }

    /// The sketch `sketch`, when it is shown: its plane in the world, where an overlay given on its sheet is laid. The
    /// sketch open for editing is always shown, even with its eye shut or the outlines switched off.
    #[must_use]
    pub fn sketch(&self, sketch: Id<SketchRec>) -> Option<&SceneSketch> {
        self.sketches.iter().find(|s| s.sketch == sketch)
    }

    /// The free contours shown, on the XY plane of the world.
    #[must_use]
    pub fn free_contours(&self) -> &[SceneFreeContour] {
        &self.free_contours
    }

    /// The datums shown.
    #[must_use]
    pub fn datums(&self) -> &[SceneDatum] {
        &self.datums
    }

    /// The three base planes of the component worked in, where it stands in the world.
    #[must_use]
    pub fn base_planes(&self) -> &[SceneBasePlane] {
        &self.base_planes
    }

    /// The section the scene is cut by.
    #[must_use]
    pub fn section(&self) -> Option<SectionPlane> {
        self.section
    }

    /// How the caps of the section look.
    #[must_use]
    pub fn cap_look(&self) -> Look {
        self.cap
    }

    /// WHAT THE EDGES OF THE SCENE ARE LAID FROM ([`crate::edge_budget`]): the blocks shown that have edges, in
    /// their order, and the sheet of a sketch open, with where their bodies stand while a sketch is open (only the
    /// edges lying on its sheet are drawn). The same, the edges drawn are the same in the frames of their bodies,
    /// wherever the bodies now stand. A block of no edges is left out: the tiles of a stock have none, and each frame
    /// of a simulation cuts some of them.
    #[must_use]
    pub fn edge_source(&self) -> EdgeSource {
        let edged = || self.items.iter().filter(|item| !item.block.edges.is_empty());
        let worlds = match self.sheet {
            Some(_) => edged().map(SceneItem::world).collect(),
            None => Vec::new(),
        };
        let blocks = edged().map(|item| Arc::clone(&item.block)).collect();
        EdgeSource { items: edged().map(SceneItem::item).collect(), blocks, sheet: self.sheet, worlds }
    }

    /// Every edge of every item in the world, in the order of the items.
    pub fn edges(&self) -> impl Iterator<Item = SceneEdge> + '_ {
        self.items.iter().flat_map(SceneItem::edges)
    }

    /// The edge `key`, when shown: looked for among the edges of its own item, not of every item, as the lights of a
    /// tool ask it for every edge it holds at every frame.
    #[must_use]
    pub fn edge(&self, key: EdgeKey) -> Option<SceneEdge> {
        let item = self.item(key.item)?;
        did(WorkKind::EdgeSought, 1);
        let at = item.block.edge_at.get(&key.name)?;
        item.block.edges.get(*at).map(|edge| edge.on(key.item, item.world))
    }
}

/// THE SCENE of `input`: the last one when every input is the same, otherwise made again, every block of an item
/// whose body, place and section are the same taken from `cache`. While heavy bodies are left out of it for a job
/// ([`SceneCache::leave_out`]) the last scene that shows bodies stands.
#[must_use]
pub fn scene_of(input: &SceneInput<'_>, cache: &mut SceneCache) -> Arc<Scene> {
    let key = cache.key_of(input);
    if let Some(last) = cache.last.as_ref().filter(|last| last.key == key) {
        let last = Arc::clone(last);
        cache.stats = SceneStats { answer: Answer::Cached, built: 0, reused: 0 };
        return last;
    }
    if let Some(standing) = cache.standing().cloned() {
        cache.stats = SceneStats { answer: Answer::Cached, built: 0, reused: 0 };
        return standing;
    }
    cache.stats = SceneStats { answer: Answer::Made, built: 0, reused: 0 };
    let rules = Rules::of(input);
    let told = bodies_told(&rules, input);
    let mut items = items_shown(&rules, input, told.shown, cache);
    let plate = input.plate.and_then(|plate| crate::laid::plate_body(plate, &mut cache.plate));
    let plate = plate.and_then(|plate| crate::laid::laid_item(&rules, &plate, cache)).map(|made| {
        let item = made.item();
        items.push(made);
        item
    });
    let plate = plate.filter(|_| input.plate.is_some_and(|plate| plate.framed == crate::PlateFramed::Alone));
    let live: BTreeSet<ItemRef> = items.iter().map(SceneItem::item).collect();
    let resting = cache.keep_only(&KeptItems { shown: &live, resting: &told.resting }, input);
    let boxes: Vec<Span3> = items.iter().filter_map(SceneItem::bounds).collect();
    let tree = Bvh::build(&boxes);
    let whole: Vec<Span3> = items.iter().filter_map(SceneItem::full_bounds).collect();
    let half = plane_half(whole.into_iter().reduce(Span3::union));
    let sketches = sketches_of(&rules);
    let free_contours = free_contours_of(&rules);
    let datums = datums_of(&rules);
    let planes_stand = base_planes_stand(input, &items, cache.leaves_out());
    let base_planes = if planes_stand { base_planes_of(&rules, half) } else { Vec::new() };
    let cap = Look { tint: input.palette.colour(Role::CutLine), paint: Paint::Plain, pass: Pass::Solid };
    let sheet = match input.editing {
        Editing::Sketch(open) => sketches.iter().find(|shown| shown.sketch == open).map(|shown| shown.frame),
        Editing::Nothing | Editing::Feature(_) => None,
    };
    let scene = Arc::new(Scene {
        key,
        items,
        plate,
        sketches,
        free_contours,
        datums,
        base_planes,
        section: input.section,
        cap,
        tree,
        sheet,
        drawn_for: rules.drawn_for(),
        resting,
    });
    cache.last = Some(Arc::clone(&scene));
    scene
}

/// THE BLOCKS OF THE SCENE OF `input` A JOB IS TO LAY before the bodies are shown: those of the bodies whose mesh
/// `cache` holds no block of, where they are heavy together; `None` where the frame lays them itself. A file of
/// hundreds of bodies brought in, or opened, held the window for as long as their hierarchies were grown. A view cut by
/// a section lays blocks of that cut alone, another at every step of its plane, in the frame.
#[must_use]
pub fn blocks_ahead(input: &SceneInput<'_>, cache: &SceneCache) -> Option<BlocksAhead> {
    let stands = |last: &Arc<Scene>| last.key == SceneKey::of(input);
    if input.section.is_some() || cache.last.as_ref().is_some_and(stands) {
        return None;
    }
    // told before the rule is asked of any body: a drag makes the scene anew at every step
    let bare = input
        .derived
        .bodies()
        .iter()
        .filter(|(key, body)| cache.lacks(ItemRef::Body(BodyRef::from(**key)), &body.built));
    if bare.map(|(_, body)| body.built.mesh().triangles().len()).sum::<usize>() < HEAVY_MESH {
        return None;
    }
    let rules = Rules::of(input);
    let shown = bodies_told(&rules, input).shown.into_iter();
    let bodies = shown.filter_map(|ShownItem { item, .. }| {
        let drawn = rules.drawn_mesh(item)?;
        Some(ShownBody { source: block_source(&rules, item, &drawn), body: drawn.derived })
    });
    cache.ahead_of(bodies.collect())
}

/// What the rule tells of the bodies of the document.
struct BodiesTold {
    /// Those shown, each as it stands.
    shown: Vec<ShownItem>,
    /// Those at rest ([`crate::resting`]).
    resting: BTreeSet<ItemRef>,
}

/// The bodies of the document the rule shows, and those it lets rest.
fn bodies_told(rules: &Rules<'_>, input: &SceneInput<'_>) -> BodiesTold {
    let mut told = BodiesTold { shown: Vec::new(), resting: BTreeSet::new() };
    for item in input.derived.bodies().keys().map(|key| ItemRef::Body(BodyRef::from(*key))) {
        match rules.item(item) {
            Shown::Yes(standing) => told.shown.push(ShownItem { item, standing }),
            Shown::No(because) => {
                if keeps(&because) == HiddenKeeps::Rests {
                    told.resting.insert(item);
                }
            }
        }
    }
    told
}

/// The bodies `shown` and what the add-ons laid beside them, each on its block of `cache`, but those it leaves out.
fn items_shown(
    rules: &Rules<'_>,
    input: &SceneInput<'_>,
    mut shown: Vec<ShownItem>,
    cache: &mut SceneCache,
) -> Vec<SceneItem> {
    let mut items: Vec<SceneItem> = Vec::new();
    shown.retain(|one| !cache.waits(one.item));
    let bodies = shown.iter().filter_map(|one| Some(block_source(rules, one.item, &rules.drawn_mesh(one.item)?)));
    // what an add-on lays is laid side by side with them: the hierarchy of a heavy copy is grown on every thread
    cache.prepare(bodies.chain(input.laid.iter().map(|laid| crate::laid::source_of(rules, laid))).collect());
    for ShownItem { item, standing } in shown {
        if let Some(made) = scene_item(rules, item, standing, cache) {
            items.push(made);
        }
    }
    for laid in input.laid {
        if let Some(made) = crate::laid::laid_item(rules, laid, cache) {
            items.push(made);
        }
    }
    items
}

/// Whether the base planes stand in the scene of `items`, with bodies left out of it or not. At rest only in an empty
/// view, where they are what a first sketch is laid on; beside a body they hide it behind three squares and the faces
/// of the body take a sketch instead - unless the tool in hand takes a plane, when they stand beside the body to be
/// clicked clear of it. A sketch open is drawn on its own sheet, where the square of its plane is no drawing: the sheet
/// shows its axes and its grid instead. The CAD aside for an add-on worked in takes its base planes with it.
fn base_planes_stand(input: &SceneInput<'_>, items: &[SceneItem], left: LeftOut) -> bool {
    let open_sketch = matches!(input.editing, Editing::Sketch(_));
    let asked = input.show.base_planes == crate::BasePlaneRule::Asked;
    let empty = items.is_empty() && left == LeftOut::Nothing;
    (empty || asked) && !open_sketch && input.show.cad == crate::CadBodies::Shown
}

/// THE SCENE OF ONE COMPONENT of `scene`: the bodies of `component` and of everything inside it, as they stand in the
/// world and as `scene` cut them, with no sketch, datum or base plane: what the picture of a part saved into the
/// library shows, as the released thumbnail drew the body in its own frame (made from a scene with no section).
#[must_use]
pub fn part_scene(scene: &Scene, component: Id<ComponentRec>) -> Scene {
    let items: Vec<SceneItem> =
        scene.items.iter().filter(|item| item.owner == component || item.above.contains(&component)).cloned().collect();
    let boxes: Vec<Span3> = items.iter().filter_map(SceneItem::bounds).collect();
    let tree = Bvh::build(&boxes);
    Scene {
        key: scene.key,
        items,
        plate: None,
        sketches: Vec::new(),
        free_contours: Vec::new(),
        datums: Vec::new(),
        base_planes: Vec::new(),
        section: None,
        cap: scene.cap,
        tree,
        sheet: None,
        drawn_for: Vec::new(),
        resting: Vec::new(),
    }
}

/// An item shown and how it stands.
struct ShownItem {
    item: ItemRef,
    standing: Standing,
}

/// What the block of `item`, drawing `drawn`, is built from.
fn block_source<'a>(rules: &Rules<'a>, item: ItemRef, drawn: &DrawnMesh<'a>) -> BlockSource<'a> {
    let body = drawn.derived;
    BlockSource {
        item,
        built: &body.built,
        lines: &body.lines,
        vertices: &body.vertices,
        world: drawn.world,
        section: rules.input.section,
    }
}

/// One item with a mesh, its block taken from the cache or built; `None` when it has no world placement or the
/// section leaves nothing of it.
fn scene_item(rules: &Rules<'_>, item: ItemRef, standing: Standing, cache: &mut SceneCache) -> Option<SceneItem> {
    let input = rules.input;
    let drawn = rules.drawn_mesh(item)?;
    let owner = drawn.derived.owner;
    let block = cache.block(&block_source(rules, item, &drawn));
    // A body the section leaves nothing of is cut away: the rule of `shown`, read off the block.
    block.kept?;
    let above = rules.view.components().ancestry(owner);
    let colours = rules.view.colours();
    let tint = colours.of_part(owner, rules.view.components());
    let body = Some(BodyRef::from(drawn.body));
    let mut wanted = asked(input.tool_looks, &|asked| covers_body(asked, BodyOf { item, body, above: &above }));
    if input.show.bodies == BodiesSeen::Through {
        wanted.pass = Pass::Ghost;
    }
    let clash = clash_tint(standing, &wanted, input.palette);
    let look = look_of(clash.unwrap_or_else(|| lifted(tint, input.palette)), standing, &wanted);
    let given = FileColours { faces: &drawn.derived.face_colours, triangles: colours.triangles.get(&owner) };
    let faces = match clash {
        Some(_) => FaceColours::default(),
        None => cache.face_colours(&FacesSource {
            item,
            built: &drawn.derived.built,
            faces: &drawn.derived.face_colours,
            given: &given,
            palette: input.palette,
        }),
    };
    Some(SceneItem {
        item,
        body,
        elements: body.map(ElementOf::Body),
        pickable: Pickable::Taken,
        owner,
        above,
        world: drawn.world,
        standing,
        look,
        sheet: drawn.derived.sheet,
        built: Arc::clone(&drawn.derived.built),
        kinds: drawn.derived.kinds.clone(),
        colours: Arc::new(faces),
        kept: placed_span(block.kept, drawn.world),
        whole: placed_span(block.whole, drawn.world),
        block,
    })
}

/// The datums shown, each placed in the world, every plane drawn as a square of [`DATUM_PLANE_HALF`].
fn datums_of(rules: &Rules<'_>) -> Vec<SceneDatum> {
    let input = rules.input;
    let view = rules.view;
    let mut out = Vec::new();
    for (id, place) in input.derived.datums() {
        let item = ItemRef::Record(*id);
        let Shown::Yes(standing) = rules.item(item) else { continue };
        let Ok(world) = world_by(&view, item, input.derived.assembly()) else { continue };
        let Some(owner) = rules.holder(*id).and_then(|n| view.node(n)).map(|n| n.part) else { continue };
        let role = match place {
            DatumPlace::Plane(_) => Role::PlaneFace,
            DatumPlace::Axis(_) => Role::DatumAxis,
            DatumPlace::Point(_) => Role::DatumPoint,
        };
        let wanted = asked(input.tool_looks, &|asked| asked == item);
        let look = look_of(input.palette.colour(role), standing, &wanted);
        let place = placed_datum(*place, world);
        out.push(SceneDatum { item, owner, place, shape: shape_of(place, DATUM_PLANE_HALF), look });
    }
    out
}

/// The three base planes of the component worked in, where it stands in the world, each drawn as a square of half
/// side `half`; none when the component has no world placement.
fn base_planes_of(rules: &Rules<'_>, half: Length) -> Vec<SceneBasePlane> {
    let input = rules.input;
    let owner = rules.context;
    let Ok(world) = qymcad_doc::component_world(&rules.view, owner, input.derived.assembly()) else {
        return Vec::new();
    };
    let look = look_of(input.palette.colour(Role::PlaneFace), Standing::Own, &asked(&[], &|_| false));
    BasePlane::ALL
        .into_iter()
        .map(|plane| SceneBasePlane {
            plane,
            owner,
            square: DrawnSquare { frame: plane.frame().moved(world), half },
            look,
        })
        .collect()
}

/// A datum's place, from the frame of its part into the world.
fn placed_datum(place: DatumPlace, world: Placement) -> DatumPlace {
    match place {
        DatumPlace::Plane(stands) => DatumPlace::Plane(stands.moved(world)),
        DatumPlace::Axis(axis) => DatumPlace::Axis(axis.moved(world)),
        DatumPlace::Point(point) => DatumPlace::Point(world.point(point)),
    }
}

/// Which items a box is asked of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundsOf<'a> {
    /// Everything shown but the datums: how far the scene reaches.
    All,
    /// What the fit of the view frames: everything shown but the datums and the plate what is laid stands on, which
    /// may be many times its size (a part of 40 mm on a table of 1650); the plate when it stands alone or is what
    /// is looked at ([`crate::PlateFramed`]).
    Framed,
    /// What these name (an item, its body or node, a component and everything in it, a sketch, a datum): what
    /// framing a selection frames.
    Selected(&'a [ItemRef]),
}

/// The bodies `which` bounds.
fn bounded_items<'a>(scene: &'a Scene, which: BoundsOf<'a>) -> impl Iterator<Item = &'a SceneItem> {
    let plate_alone = scene.items.iter().all(|item| Some(item.item) == scene.plate);
    scene.items.iter().filter(move |item| match which {
        BoundsOf::All => true,
        BoundsOf::Framed => plate_alone || Some(item.item) != scene.plate,
        BoundsOf::Selected(refs) => refs.iter().any(|named| item.named_by(*named)),
    })
}

/// The box of what is drawn in `sketch`; `None` for one that holds nothing drawn.
fn drawn_span(sketch: &SceneSketch) -> Option<Span3> {
    let texts = sketch.texts.iter().flat_map(|t| [t.bounds.min, t.bounds.max]);
    // The origin stands at the plane's foot whatever is drawn; framing a sketch frames what was drawn.
    let points = sketch.points.iter().filter(|p| p.role == SketchPointRole::Drawn).map(|p| p.at);
    let mut drawn = span_of(texts.chain(points).map(|p| sketch.lift(p)));
    for shown in &sketch.curves {
        // a curve that cannot leave the box so far does not move it: a drawing of 3 236 curves was laid whole twice a
        // frame for the few at its rim
        let Some(corners) = shown.curve.held_in().corners() else { continue };
        let reach = span_of(corners.into_iter().map(|p| sketch.lift(p)));
        if drawn.zip(reach).is_some_and(|(drawn, reach)| drawn.holds(reach)) {
            continue;
        }
        did(WorkKind::CurveBounded, 1);
        let laid = span_of(shown.curve.polyline(tol::SAG_MAX).into_iter().map(|p| sketch.lift(p)));
        drawn = drawn.zip(laid).map(|(drawn, laid)| drawn.union(laid)).or(drawn).or(laid);
    }
    drawn
}

/// THE BOX OF WHAT IS SHOWN, or of the shown part of a selection; `None` when it holds nothing.
#[must_use]
pub fn scene_bounds(scene: &Scene, which: BoundsOf<'_>) -> Option<Span3> {
    let named = |item: ItemRef| match which {
        BoundsOf::All | BoundsOf::Framed => true,
        BoundsOf::Selected(refs) => refs.contains(&item),
    };
    let mut all: Option<Span3> = None;
    let mut grow = |span: Option<Span3>| {
        all = match (all, span) {
            (Some(a), Some(b)) => Some(a.union(b)),
            (Some(a), None) | (None, Some(a)) => Some(a),
            (None, None) => None,
        };
    };
    for item in bounded_items(scene, which) {
        grow(item.bounds());
    }
    for sketch in scene.sketches.iter().filter(|s| named(ItemRef::Record(AnyId::Sketch(s.sketch)))) {
        grow(sketch.drawn.of(|| drawn_span(sketch)));
    }
    // A datum frames only when it is what is selected: the origin of a part and its planes stand at a point whatever is
    // built, and an empty part framed on them opened the view at a point blown up to fill it (0.55 of the view's side
    // per millimetre); the whole model is framed on its bodies and drawn sketches, as the released program framed it.
    let datums_frame = matches!(which, BoundsOf::Selected(_));
    for datum in scene.datums.iter().filter(|d| datums_frame && named(d.item)) {
        let at = match datum.place {
            DatumPlace::Plane(plane) => plane.frame.origin,
            DatumPlace::Axis(axis) => axis.origin,
            DatumPlace::Point(point) => point,
        };
        grow(Some(Span3 { min: at, max: at }));
    }
    all
}
