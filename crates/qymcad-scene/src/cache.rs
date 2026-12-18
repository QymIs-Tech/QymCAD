//! The cache of the scene: the last scene made and the block of every item shown. Owned by the viewport and passed by
//! `&mut`, never shared through a cell. The one job owned here is "make again only what changed": a scene whose inputs
//! are all the same is the last one, and a block whose body, place and section are the same is the one built before.

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use qymcad_doc::{DocKey, DocRev, ItemRef, NameId};
use qymcad_math::{Placement, Rgb};
use qymcad_mesh::Built;
use qymcad_rebuild::DerivedRev;

use qymcad_scheme::Palette;

use crate::block::{BlockSource, BodyBlock, build_block};
use crate::look::{FaceColours, FileColours, face_colours};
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
}

/// The colours of the faces of an item and what they were laid from: the body's mesh, the colours the rebuild
/// carried onto its faces and the palette that lifted them.
#[derive(Debug)]
struct CachedFaces {
    built: Arc<Built<NameId>>,
    given: Arc<BTreeMap<NameId, Rgb>>,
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
        let BlockSource { item, built: shape, lines: _, vertices: _, world, section } = *source;
        let section = section.map(|cut| SectionPlane { plane: cut.plane.moved(world.inverse()) });
        if let Some(cached) = self.blocks.get(&item)
            && Arc::ptr_eq(&cached.shape, shape)
            && cached.section == section
        {
            self.stats.reused = self.stats.reused.saturating_add(1);
            return Arc::clone(&cached.block);
        }
        let block = Arc::new(build_block(&BlockSource { world: Placement::IDENTITY, section, ..*source }));
        self.stats.built = self.stats.built.saturating_add(1);
        self.blocks.insert(item, CachedBlock { shape: Arc::clone(shape), section, block: Arc::clone(&block) });
        block
    }

    /// THE COLOURS OF THE FACES of `source.item`: the table laid before while the mesh, the colours of its faces and
    /// the palette are the same, else laid now. A mesh coloured by its triangles (a mesh brought from a file) is laid
    /// every time: its colours are held by value in the document. Reported behaviour: a part of a board of hundreds of
    /// coloured parts dragged laid the table of every part, a slot a triangle, at every step.
    pub(crate) fn face_colours(&mut self, source: &FacesSource<'_>) -> FaceColours {
        let palette = source.palette.fingerprint();
        if source.given.triangles.is_none()
            && let Some(cached) = self.faces.get(&source.item)
            && Arc::ptr_eq(&cached.built, source.built)
            && Arc::ptr_eq(&cached.given, source.faces)
            && cached.palette == palette
        {
            return cached.colours.clone();
        }
        let colours = face_colours(source.built, source.given, source.palette);
        if source.given.triangles.is_none() {
            let kept = CachedFaces {
                built: Arc::clone(source.built),
                given: Arc::clone(source.faces),
                palette,
                colours: colours.clone(),
            };
            self.faces.insert(source.item, kept);
        }
        colours
    }

    /// Lets go of the blocks and the colours of items no longer shown: a body hidden holds no memory.
    pub(crate) fn keep_only(&mut self, live: &BTreeSet<ItemRef>) {
        self.blocks.retain(|item, _| live.contains(item));
        self.faces.retain(|item, _| live.contains(item));
    }
}
