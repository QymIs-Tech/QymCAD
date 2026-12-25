//! The cache of the scene: the last scene made and the block of every item shown. Owned by the viewport and passed by
//! `&mut`, never shared through a cell. The one job owned here is "make again only what changed": a scene whose inputs
//! are all the same is the last one, and a block whose body, place and section are the same is the one built before.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use qymcad_doc::{BodyRef, DocKey, DocRev, ItemRef, NameId, TriangleColours};
use qymcad_kernel_port::{BodyVertex, EdgeLine};
use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Placement, Rgb};
use qymcad_mesh::{Built, Bvh, Mesh, MeshIdentity};
use qymcad_rebuild::{BodyDerived, DerivedRev};

use qymcad_scheme::Palette;
use qymcad_settings::FaceShading;
use qymcad_threads::{ThreadBudget, map_on};

use crate::block::{BlockSource, BodyBlock, ShapeKey, build_block, tree_of};
use crate::gpu::{CardLook, CardParts};
use crate::look::{FaceColours, FileColours, face_colours};
use crate::resting::{KeptItems, RestingBlock};
use crate::{LaidBody, Scene, SceneInput, SectionPlane};

/// What a scene is made from, as four numbers: the revision of the document, the revision of the derived data, a
/// digest of the state of the view (context, editing, section, looks asked, switches, items hidden by hand) and the
/// palette's fingerprint. Two scenes with one key are the same scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SceneKey {
    /// The revision of the document.
    pub doc: DocRev,
    /// The key of the document's authored content: the revisions of a document opened and of a new one started after
    /// it are numbered alike from one, and so are the passes of their rebuilds, so the number alone took the scene of
    /// the file for the new document - its bodies stayed drawn and took the clicks.
    pub content: DocKey,
    /// The revision of the derived data.
    pub derived: DerivedRev,
    /// The digest of the state of the view.
    pub view: ViewDigest,
    /// The palette's fingerprint.
    pub palette: u64,
}

/// A digest of the state of the view a scene is made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ViewDigest {
    /// The digest.
    pub bits: u64,
}

impl SceneKey {
    /// The key of the scene `input` makes.
    #[must_use]
    pub fn of(input: &SceneInput<'_>) -> SceneKey {
        let mut hasher = DefaultHasher::new();
        input.context.components().hash(&mut hasher);
        input.editing.hash(&mut hasher);
        match input.section {
            Some(section) => {
                1_u8.hash(&mut hasher);
                hash_section(section, &mut hasher);
            }
            None => 0_u8.hash(&mut hasher),
        }
        input.tool_looks.hash(&mut hasher);
        input.show.hash(&mut hasher);
        input.hand.hash(&mut hasher);
        for carried in input.carried {
            carried.item.hash(&mut hasher);
            for value in carried.by.rows().values {
                value.to_bits().hash(&mut hasher);
            }
        }
        for laid in input.laid {
            laid.hash_into(&mut hasher);
        }
        if let Some(plate) = input.plate {
            plate.hash_into(&mut hasher);
        }
        SceneKey {
            doc: input.doc.rev,
            content: input.doc.key,
            derived: input.derived.rev(),
            view: ViewDigest { bits: hasher.finish() },
            palette: input.palette.fingerprint(),
        }
    }
}

/// The bits of a section plane into a hasher.
fn hash_section(section: SectionPlane, hasher: &mut DefaultHasher) {
    let origin = section.plane.origin;
    let normal = section.plane.normal.get();
    for value in [origin.x, origin.y, origin.z, normal.x, normal.y, normal.z] {
        value.to_bits().hash(hasher);
    }
}

/// What the last call of [`crate::scene_of`] did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SceneStats {
    /// Whether the scene was made or taken whole from the cache.
    pub answer: Answer,
    /// Blocks built.
    pub built: u32,
    /// Blocks taken ready-made.
    pub reused: u32,
}

/// Whether a scene was made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Answer {
    /// Nothing asked yet.
    #[default]
    None,
    /// Every input was the same: the last scene was given again.
    Cached,
    /// The scene was made.
    Made,
}

/// The cache of the scene. Every field is private; [`crate::scene_of`] is the only writer.
#[derive(Debug, Default)]
pub struct SceneCache {
    pub(crate) last: Option<Arc<Scene>>,
    blocks: BTreeMap<ItemRef, CachedBlock>,
    /// The colours of the faces of each item, by what they were laid from.
    faces: BTreeMap<ItemRef, CachedFaces>,
    pub(crate) stats: SceneStats,
    /// The plate laid beside what a workbench lays, drawn once for a box ([`crate::LaidPlate`]).
    pub(crate) plate: Option<crate::laid::PlateMemo>,
    /// The threads the blocks missing from a scene are built on; `None` builds them on the calling thread.
    threads: Option<ThreadBudget>,
    /// The items whose blocks [`SceneCache::prepare`] built for the scene being made, not taken by it yet.
    fresh: BTreeSet<ItemRef>,
    /// The items the scene leaves out: their blocks are being laid by a job ([`SceneCache::leave_out`]).
    left_out: BTreeSet<ItemRef>,
    /// Which document of the run it was last asked to show ([`SceneCache::of_document`]).
    document: u64,
    /// The hierarchies of the meshes shown whole, one a mesh however many bodies share it ([`Mesh::shares`]).
    trees: HashMap<MeshIdentity, KeptTree>,
}

/// The colours of the faces of an item and what they were laid from: the body's mesh, the colours the rebuild
/// carried onto its faces and the palette that lifted them.
#[derive(Debug)]
struct CachedFaces {
    built: Arc<Built<NameId>>,
    given: Arc<BTreeMap<NameId, Rgb>>,
    /// The colours of its triangles, as the document holds them: the lists compared, none of them walked for a table.
    triangles: Option<TriangleColours>,
    palette: u64,
    colours: FaceColours,
}

/// What the colours of the faces of an item are laid from.
pub(crate) struct FacesSource<'a> {
    /// The item.
    pub(crate) item: ItemRef,
    /// The body's mesh.
    pub(crate) built: &'a Arc<Built<NameId>>,
    /// The colours of named faces, as the rebuild carried them onto the body.
    pub(crate) faces: &'a Arc<BTreeMap<NameId, Rgb>>,
    /// Everything the file gave.
    pub(crate) given: &'a FileColours<'a>,
    /// The palette.
    pub(crate) palette: &'a Palette,
}

/// The section of `source` read in the frame of its body.
fn section_in_body(source: &BlockSource<'_>) -> Option<SectionPlane> {
    source.section.map(|cut| SectionPlane { plane: cut.plane.moved(source.world.inverse()) })
}

/// The block of `source` in the frame of its body, over the hierarchy `tree` of its mesh where it is known.
fn build_in_body(source: &BlockSource<'_>, tree: Option<Arc<Bvh>>) -> BodyBlock {
    build_block(&BlockSource { world: Placement::IDENTITY, section: section_in_body(source), ..*source }, tree)
}

/// A mesh of so many triangles has its hierarchy grown on every thread, before those of the lighter ones are grown one
/// a thread: beside them it would hold the frame for as long as it takes one thread.
pub(crate) const HEAVY_MESH: usize = 100_000;

/// THE BLOCK OF A LAID BODY MADE BEFORE THE FRAME THAT SHOWS IT, with nothing cut away: by a job, so the frame takes it
/// ([`SceneCache::take`]) instead of laying a million triangles.
#[derive(Clone, Debug)]
pub struct ReadyBlock {
    item: ItemRef,
    shape: Arc<Built<NameId>>,
    block: Arc<BodyBlock>,
}

/// A body shown whose block is to be laid by a job.
#[derive(Clone, Debug)]
struct AheadOf {
    item: ItemRef,
    built: Arc<Built<NameId>>,
    lines: Arc<Vec<EdgeLine>>,
    vertices: Arc<Vec<BodyVertex>>,
}

/// THE BLOCKS OF THE BODIES OF A DOCUMENT TO BE LAID BY A JOB, one a shape ([`crate::blocks_ahead`]).
#[derive(Clone, Debug)]
pub struct BlocksAhead {
    bodies: Vec<AheadOf>,
    /// Every item that waits for them, those of one shape with another among them.
    waiting: BTreeSet<ItemRef>,
}

impl BlocksAhead {
    /// What tells them apart: the meshes they lay, named by their addresses while something holds them - as this does,
    /// and the blocks made of it.
    #[must_use]
    pub fn digest(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        for body in &self.bodies {
            body.item.hash(&mut hasher);
            std::ptr::hash(Arc::as_ptr(&body.built), &mut hasher);
        }
        hasher.finish()
    }

    /// The blocks laid now with what the card takes of each, as `way` says; `None` once `stopped` says nobody waits for
    /// them.
    #[must_use]
    pub fn laid(&self, way: &AheadWay, stopped: &(dyn Fn() -> bool + Sync)) -> Option<Vec<ReadyBlock>> {
        let threads = way.threads.as_ref();
        let lay = |body: &AheadOf| {
            if stopped() {
                return None;
            }
            let mesh = body.built.mesh();
            let source = BlockSource {
                item: body.item,
                built: &body.built,
                lines: &body.lines,
                vertices: &body.vertices,
                world: Placement::IDENTITY,
                section: None,
            };
            let own = threads.filter(|_| mesh.triangles().len() >= HEAVY_MESH);
            let mut block = build_in_body(&source, Some(Arc::new(tree_of(mesh, own))));
            if stopped() {
                return None;
            }
            block.card = Some(CardParts::of(mesh, &block.triangles, CardLook { shading: way.shading, threads: own }));
            Some(ReadyBlock { item: body.item, shape: Arc::clone(&body.built), block: Arc::new(block) })
        };
        map_on(threads, &self.bodies, 1, lay).into_iter().collect()
    }
}

/// How blocks are laid by a job ([`BlocksAhead::laid`]).
#[derive(Clone, Debug)]
pub struct AheadWay {
    /// How the view shades the faces: what the card takes is laid for it.
    pub shading: FaceShading,
    /// The threads they are laid on, where there are any.
    pub threads: Option<ThreadBudget>,
}

/// How long the block of a laid body holds the frame that lays it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaidWeight {
    /// Laid within a frame.
    Light,
    /// Of so many triangles that its block is made ahead of the frame.
    Heavy,
}

impl LaidBody {
    /// How heavy its block is.
    #[must_use]
    pub fn weight(&self) -> LaidWeight {
        if self.built.mesh().triangles().len() < HEAVY_MESH { LaidWeight::Light } else { LaidWeight::Heavy }
    }

    /// Its block made now, for a cache to take: the hierarchy grown on `threads` where there are any.
    #[must_use]
    pub fn block_ahead(&self, threads: Option<&ThreadBudget>) -> ReadyBlock {
        let source = self.whole();
        let tree = Arc::new(tree_of(self.built.mesh(), threads));
        let block = Arc::new(build_in_body(&source, Some(tree)));
        ReadyBlock { item: source.item, shape: Arc::clone(&self.built), block }
    }
}

/// Whether a scene leaves out bodies whose blocks are being laid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeftOut {
    /// Every body shown is in it.
    Nothing,
    /// Bodies are.
    Bodies,
}

/// A body of the document shown, and what its block is laid from.
pub(crate) struct ShownBody<'a> {
    pub(crate) source: BlockSource<'a>,
    pub(crate) body: &'a BodyDerived,
}

/// The hierarchy of the triangles of a mesh, whole, with the mesh held: its identity stays a fact while it is kept.
#[derive(Debug)]
struct KeptTree {
    mesh: Mesh,
    tree: Arc<Bvh>,
}

/// The first source of each shape and cut, found by the shape.
#[derive(Default)]
struct Firsts<'a> {
    /// The sources, no two of one shape and cut.
    sources: Vec<BlockSource<'a>>,
    /// The places among them of the sources of a shape, one a cut.
    of_shape: HashMap<ShapeKey, Vec<usize>>,
}

impl<'a> Firsts<'a> {
    /// The place of the source of the shape and the cut of `source`, which is taken in where there is none.
    fn place_of(&mut self, source: &BlockSource<'a>) -> usize {
        let cut = section_in_body(source);
        let same = self.of_shape.entry(source.shape()).or_default();
        let alike = |at: &usize| self.sources.get(*at).is_some_and(|first| section_in_body(first) == cut);
        if let Some(at) = same.iter().copied().find(alike) {
            return at;
        }
        self.sources.push(*source);
        same.push(self.sources.len() - 1);
        self.sources.len() - 1
    }
}

/// Whether `scene` shows a body of the document.
fn shows_bodies(scene: &Scene) -> bool {
    scene.items().iter().any(|item| item.body().is_some())
}

/// A block and what it was built from.
#[derive(Debug)]
struct CachedBlock {
    /// The body's mesh it was built from, held so its identity stays a fact while the block lives.
    shape: Arc<Built<NameId>>,
    /// The section, in the frame of the body.
    section: Option<SectionPlane>,
    /// The block.
    block: Arc<BodyBlock>,
}

impl SceneCache {
    /// An empty cache building the blocks missing from a scene on `threads`, side by side.
    #[must_use]
    pub fn on(threads: ThreadBudget) -> SceneCache {
        SceneCache { threads: Some(threads), ..SceneCache::default() }
    }

    /// THE BLOCK `ready` TAKEN as the one of its item, unless the item has the block of that mesh already.
    pub fn take(&mut self, ready: &ReadyBlock) {
        let stands = |cached: &CachedBlock| Arc::ptr_eq(&cached.shape, &ready.shape) && cached.section.is_none();
        if self.blocks.get(&ready.item).is_some_and(stands) {
            return;
        }
        let mesh = ready.shape.mesh();
        let tree = || KeptTree { mesh: mesh.clone(), tree: Arc::clone(&ready.block.tree) };
        let _held = self.trees.entry(mesh.identity()).or_insert_with(tree);
        let (shape, block) = (Arc::clone(&ready.shape), Arc::clone(&ready.block));
        self.blocks.insert(ready.item, CachedBlock { shape, section: None, block });
    }

    /// THE ITEMS OF `ahead` LEFT OUT OF THE SCENE until their blocks are taken; none are where it is `None`. While they
    /// are, the last scene that shows a body of the document stands whole ([`crate::scene_of`]): a body a feature
    /// changed stays in view as it was, and what is picked is what is drawn. With no such scene an item left out is
    /// neither drawn nor picked.
    pub fn leave_out(&mut self, ahead: Option<&BlocksAhead>) {
        self.left_out = ahead.map(|ahead| ahead.waiting.clone()).unwrap_or_default();
    }

    /// Whether bodies of the document are left out of the scene.
    #[must_use]
    pub fn leaves_out(&self) -> LeftOut {
        if self.left_out.is_empty() { LeftOut::Nothing } else { LeftOut::Bodies }
    }

    /// The document shown is the `number`-th of the run: WHERE ANOTHER ONE WAS, ITS BODIES ARE FORGOTTEN, nothing of it
    /// stays on the screen, the scene that held them neither.
    pub fn of_document(&mut self, number: u64) {
        if core::mem::replace(&mut self.document, number) == number {
            return;
        }
        self.blocks.retain(|item, _| !matches!(item, ItemRef::Body(_)));
        self.last = self.last.take().filter(|last| !shows_bodies(last));
    }

    /// The last scene, standing while bodies are left out of the next: one that shows a body of the document.
    pub(crate) fn standing(&self) -> Option<&Arc<Scene>> {
        self.last.as_ref().filter(|last| !self.left_out.is_empty() && shows_bodies(last))
    }

    /// Whether the block of `item` laid of `built` is not here.
    pub(crate) fn lacks(&self, item: ItemRef, built: &Arc<Built<NameId>>) -> bool {
        !self.blocks.get(&item).is_some_and(|cached| Arc::ptr_eq(&cached.shape, built))
    }

    /// Whether `item` is left out.
    pub(crate) fn waits(&self, item: ItemRef) -> bool {
        self.left_out.contains(&item)
    }

    /// The key of the scene of `input` made from this cache: that of the input, and of what is left out of it.
    pub(crate) fn key_of(&self, input: &SceneInput<'_>) -> SceneKey {
        let key = SceneKey::of(input);
        if self.left_out.is_empty() {
            return key;
        }
        let mut hasher = DefaultHasher::new();
        key.view.bits.hash(&mut hasher);
        self.left_out.hash(&mut hasher);
        SceneKey { view: ViewDigest { bits: hasher.finish() }, ..key }
    }

    /// THE BLOCKS OF `bodies` TO BE LAID BY A JOB: of those with no block of their mesh here, one a shape, where they
    /// come to [`HEAVY_MESH`] triangles together; `None` where the frame lays them itself. A body edited, one that
    /// comes in the place of another - a feature laid on it, or taken back by an undo - and one shown again all wait
    /// for the job alike, the last scene standing meanwhile ([`SceneCache::standing`]).
    pub(crate) fn ahead_of(&self, bodies: Vec<ShownBody<'_>>) -> Option<BlocksAhead> {
        let mut ahead = BlocksAhead { bodies: Vec::new(), waiting: BTreeSet::new() };
        let mut shapes: HashSet<ShapeKey> = HashSet::new();
        // a shape some item stands on already is taken from it
        let held: HashSet<*const Built<NameId>> = self.blocks.values().map(|one| Arc::as_ptr(&one.shape)).collect();
        for ShownBody { source, body } in bodies {
            if !self.lacks(source.item, source.built) || held.contains(&Arc::as_ptr(source.built)) {
                continue;
            }
            ahead.waiting.insert(source.item);
            if shapes.insert(source.shape()) {
                let (built, lines) = (Arc::clone(&body.built), Arc::clone(&body.lines));
                ahead.bodies.push(AheadOf { item: source.item, built, lines, vertices: Arc::clone(&body.vertices) });
            }
        }
        let triangles: usize = ahead.bodies.iter().map(|body| body.built.mesh().triangles().len()).sum();
        (triangles >= HEAVY_MESH).then_some(ahead)
    }

    /// The block cached for `source` standing as the scene reads it, or `None`: what it was built from has changed.
    fn held(&self, source: &BlockSource<'_>) -> Option<&Arc<BodyBlock>> {
        let cut = section_in_body(source);
        self.blocks
            .get(&source.item)
            .filter(|cached| Arc::ptr_eq(&cached.shape, source.built) && cached.section == cut)
            .map(|cached| &cached.block)
    }

    /// THE BLOCKS OF `sources` THE CACHE DOES NOT HOLD, so the scene takes them ready-made: each shape laid once,
    /// however many items stand of it - the items of one shape and one cut take one block, the one a held item has
    /// already where there is one - and the shapes side by side on the threads there are. A file of hundreds of bodies
    /// landed builds the block of each shape, and one after another they held the window for 6 s.
    pub(crate) fn prepare(&mut self, sources: Vec<BlockSource<'_>>) {
        self.fresh.clear();
        let mut standing = Vec::new();
        let mut missing = Vec::new();
        for source in sources {
            if self.held(&source).is_some() { &mut standing } else { &mut missing }.push(source);
        }
        if missing.is_empty() {
            return;
        }
        let mut firsts = Firsts::default();
        for source in &standing {
            let _at = firsts.place_of(source);
        }
        let held = firsts.sources.len();
        let places: Vec<usize> = missing.iter().map(|source| firsts.place_of(source)).collect();
        let mut blocks: Vec<Arc<BodyBlock>> =
            firsts.sources.iter().take(held).filter_map(|source| self.held(source).cloned()).collect();
        let built = self.laid(&firsts.sources.split_off(held));
        self.stats.built = self.stats.built.saturating_add(qymcad_value::count32(built.len()));
        blocks.extend(built);
        let mut counted = BTreeSet::new();
        for (source, at) in missing.iter().zip(places) {
            let Some(block) = blocks.get(at) else { continue };
            self.keep(source, block);
            // the first item to take a block just built counts it built, the others reused
            if at >= held && counted.insert(at) {
                self.fresh.insert(source.item);
            }
        }
    }

    /// The blocks of `sources`, no two of one shape and cut, in their order.
    fn laid(&mut self, sources: &[BlockSource<'_>]) -> Vec<Arc<BodyBlock>> {
        let threads = self.threads.clone();
        if let Some(threads) = &threads {
            self.grow_trees(sources, threads);
        }
        map_on(threads.as_ref(), sources, 1, |source| Arc::new(build_in_body(source, self.tree(source))))
    }

    /// THE HIERARCHIES OF THE MESHES OF `missing` the cache does not hold: one a mesh, a heavy one on every thread, the
    /// light ones side by side.
    fn grow_trees(&mut self, missing: &[BlockSource<'_>], threads: &ThreadBudget) {
        let mut heavy: Vec<Mesh> = Vec::new();
        let mut light: Vec<Mesh> = Vec::new();
        let mut met: HashSet<MeshIdentity> = HashSet::new();
        for source in missing.iter().filter(|source| source.section.is_none()) {
            let mesh = source.built.mesh();
            if self.tree(source).is_none() && met.insert(mesh.identity()) {
                let lot = if mesh.triangles().len() >= HEAVY_MESH { &mut heavy } else { &mut light };
                lot.push(mesh.clone());
            }
        }
        for mesh in heavy {
            let tree = Arc::new(tree_of(&mesh, Some(threads)));
            let _none = self.trees.insert(mesh.identity(), KeptTree { mesh, tree });
        }
        let grown = map_on(Some(threads), &light, 1, |mesh| Arc::new(tree_of(mesh, None)));
        self.trees.extend(light.into_iter().zip(grown).map(|(mesh, tree)| (mesh.identity(), KeptTree { mesh, tree })));
    }

    /// The hierarchy of the mesh of `source` held, where no section cuts it.
    fn tree(&self, source: &BlockSource<'_>) -> Option<Arc<Bvh>> {
        did(WorkKind::BodySought, 1);
        let kept = if source.section.is_none() { self.trees.get(&source.built.mesh().identity()) } else { None };
        kept.filter(|kept| kept.mesh.shares(source.built.mesh())).map(|kept| Arc::clone(&kept.tree))
    }

    /// `block` kept as the one of `source`.
    fn keep(&mut self, source: &BlockSource<'_>, block: &Arc<BodyBlock>) {
        let cached =
            CachedBlock { shape: Arc::clone(source.built), section: section_in_body(source), block: Arc::clone(block) };
        self.blocks.insert(source.item, cached);
    }

    /// What the last call of [`crate::scene_of`] did.
    #[must_use]
    pub fn stats(&self) -> SceneStats {
        self.stats
    }

    /// THE BLOCK of `source.item` for this body and section, in the frame of the body: the one built before when the
    /// mesh and the section, read in the frame of the body, are the same. Where the body stands is no part of it: a
    /// body moved, or a whole assembly dragged, is placed by its matrix and builds no block. Measured on the sample
    /// frame (137 bodies) dragged whole: built in the world, its blocks placed 1 083 306 triangles over a drag.
    pub(crate) fn block(&mut self, source: &BlockSource<'_>) -> Arc<BodyBlock> {
        if let Some(block) = self.held(source).cloned() {
            if !self.fresh.remove(&source.item) {
                self.stats.reused = self.stats.reused.saturating_add(1);
            }
            return block;
        }
        let tree = self.tree(source);
        let block = Arc::new(build_in_body(source, tree));
        self.stats.built = self.stats.built.saturating_add(1);
        self.keep(source, &block);
        block
    }

    /// THE COLOURS OF THE FACES of `source.item`: the table laid before while the mesh, the colours of its faces and of
    /// its triangles and the palette are the same, else laid now. Reported behaviour: a part of a board of hundreds of
    /// coloured parts dragged laid the table of every part, a slot a triangle, at every step.
    pub(crate) fn face_colours(&mut self, source: &FacesSource<'_>) -> FaceColours {
        let palette = source.palette.fingerprint();
        if let Some(cached) = self.faces.get(&source.item)
            && Arc::ptr_eq(&cached.built, source.built)
            && Arc::ptr_eq(&cached.given, source.faces)
            && cached.triangles.as_ref() == source.given.triangles
            && cached.palette == palette
        {
            return cached.colours.clone();
        }
        let colours = face_colours(source.built, source.given, source.palette);
        let kept = CachedFaces {
            built: Arc::clone(source.built),
            given: Arc::clone(source.faces),
            triangles: source.given.triangles.cloned(),
            palette,
            colours: colours.clone(),
        };
        self.faces.insert(source.item, kept);
        colours
    }

    /// Lets go of the blocks and the colours of the items not `kept`: a body hidden for good holds no memory, and
    /// neither does one at rest whose body `input` holds another of by now. Answers those at rest that are kept.
    pub(crate) fn keep_only(&mut self, kept: &KeptItems<'_>, input: &SceneInput<'_>) -> Vec<RestingBlock> {
        let bodies = input.derived.bodies();
        let mut resting = Vec::new();
        for (key, body) in bodies {
            let item = ItemRef::Body(BodyRef::from(*key));
            if !kept.resting.contains(&item) {
                continue;
            }
            match self.blocks.get(&item).filter(|cached| Arc::ptr_eq(&cached.shape, &body.built)) {
                Some(cached) => resting.push(RestingBlock { item, block: Arc::clone(&cached.block) }),
                None => {
                    self.blocks.remove(&item);
                }
            }
        }
        self.blocks.retain(|item, _| kept.has(item));
        // held by this list alone, no block stands on it any more
        self.trees.retain(|_, kept| Arc::strong_count(&kept.tree) > 1);
        self.faces.retain(|item, _| kept.has(item));
        resting
    }
}
