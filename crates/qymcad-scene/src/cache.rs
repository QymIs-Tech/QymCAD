//! The cache of the scene: the last scene made and the block of every item shown. Owned by the viewport and passed by
//! `&mut`, never shared through a cell. The one job owned here is "make again only what changed": a scene whose inputs
//! are all the same is the last one, and a block whose body, place and section are the same is the one built before.

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use qymcad_doc::{DocKey, DocRev, ItemRef, NameId};
use qymcad_math::Placement;
use qymcad_mesh::Built;
use qymcad_rebuild::DerivedRev;

use crate::block::{BlockSource, BodyBlock, build_block};
use crate::{Scene, SceneInput, SectionPlane};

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
    pub(crate) stats: SceneStats,
}

/// A block and what it was built from.
#[derive(Debug)]
struct CachedBlock {
    /// The body's mesh it was built from, held so its identity stays a fact while the block lives.
    shape: Arc<Built<NameId>>,
    /// Where the item stood.
    world: Placement,
    /// The section.
    section: Option<SectionPlane>,
    /// The block.
    block: Arc<BodyBlock>,
}

impl SceneCache {
    /// What the last call of [`crate::scene_of`] did.
    #[must_use]
    pub fn stats(&self) -> SceneStats {
        self.stats
    }

    /// The block of `source.item` for this body, place and section: the one built before when all three are the same.
    pub(crate) fn block(&mut self, source: &BlockSource<'_>) -> Arc<BodyBlock> {
        let BlockSource { item, built: shape, lines: _, vertices: _, world, section } = *source;
        if let Some(cached) = self.blocks.get(&item)
            && Arc::ptr_eq(&cached.shape, shape)
            && cached.world == world
            && cached.section == section
        {
            self.stats.reused = self.stats.reused.saturating_add(1);
            return Arc::clone(&cached.block);
        }
        let block = Arc::new(build_block(source));
        self.stats.built = self.stats.built.saturating_add(1);
        self.blocks.insert(item, CachedBlock { shape: Arc::clone(shape), world, section, block: Arc::clone(&block) });
        block
    }

    /// Lets go of the blocks of items no longer shown: a body hidden holds no memory.
    pub(crate) fn keep_only(&mut self, live: &BTreeSet<ItemRef>) {
        self.blocks.retain(|item, _| live.contains(item));
    }
}
