//! What the faces an operation makes are named after, as the operation hands it to the kernel: the node, the read-only
//! name table, and the sources the rule of the operation needs (the sketch entities of profile edges, the picks of a
//! blend, the naming of a mirror image). The one job owned here is "carry the recipe of the names"; the rules that
//! turn it into [`crate::FaceName`]s live in the implementation, and an operation never hands names, only roles.

use crate::{EntityKey, NameBook, NameId, NodeKey};

/// The recipe of the names of one operation.
#[derive(Clone, Debug, PartialEq)]
pub struct RoleRecipe {
    /// The node the faces are named after.
    pub node: NodeKey,
    /// The document's names, read-only.
    pub book: NameBook,
    /// What the rule of the operation names faces from.
    pub sources: RoleSources,
}

/// What the rule of an operation names faces from, beyond the node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoleSources {
    /// The node alone: primitives, holes (each site carries its own name, [`crate::HoleSite::name`]), helices, shells,
    /// thickenings, drafts, patches, splits, pattern instances, copies, imports.
    NodeOnly,
    /// A profile operation. A wire edge's [`qymcad_curve2::wire::EdgeRole::Named`] `face` is the place of its source
    /// in `sides`, from 0; a positional edge has none. The caps of each region are named after the contour picked or
    /// the face of a body taken, `regions` in the order of [`crate::Profiles::regions`].
    Profile {
        /// The sources of the side faces.
        sides: Vec<SideSource>,
        /// What each region is drawn from.
        regions: Vec<ProfileFrom>,
    },
    /// A blend of edges picked by hand: each surface is named by the place of its edge in the pick, so an edit above
    /// that renames the edge does not rename the surface.
    Blend {
        /// The picks.
        picked: Vec<PickedEdge>,
    },
    /// A mirror: what its image is called.
    Image {
        /// The naming of the image.
        names: ImageNames,
    },
}

/// Where a side face of a profile operation comes from: the sketch entity or the edge of a body its edge was cut from,
/// and, an entity cut by its neighbours giving several pieces, which piece.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SideSource {
    /// What the edge sweeping the side face was cut from.
    pub from: ProfileFrom,
    /// The number of the piece among the pieces starting at the same crossing; 0 for a whole entity.
    pub piece: u16,
    /// The entity crossing it at the start of the piece; `None` for the piece holding the start of the entity.
    pub cut_by: Option<EntityKey>,
}

/// What a side face or a cap of a profile operation is named after: a record of the sketch (the entity an edge was
/// cut from, the contour a region is drawn from), or the name of an element of a body (an edge of the outline of a
/// face taken as a profile, the face itself), so a wall or a cap of such a face keeps its name whatever profile is
/// taken before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ProfileFrom {
    /// An entity or a contour of the sketch.
    Sketch(EntityKey),
    /// An edge or a face of a body, by its name.
    Body(NameId),
}

impl ProfileFrom {
    /// The number the walls of a profile a merge joins are ordered by: the key's or the name's bits.
    #[must_use]
    pub fn bits(self) -> u64 {
        match self {
            ProfileFrom::Sketch(entity) => entity.bits(),
            ProfileFrom::Body(name) => name.bits(),
        }
    }
}

/// How a pick found its edge this time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PickedBy {
    /// By the name it holds.
    Name,
    /// Through a translation: a merge record, the structure of the name, the place.
    Translation,
}

/// An edge as a node picked it: the live edge, its place in the pick (from 1), and how the pick found it. Two picks
/// finding one edge (two edges merged by an edit above) name its surface after the pick that holds it by its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PickedEdge {
    /// The edge of the body now.
    pub live: NameId,
    /// Its place in the pick, from 1.
    pub place: u16,
    /// How it was found.
    pub by: PickedBy,
}

/// What the image of a mirror is called.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImageNames {
    /// The names of the faces it reflects: a mirrored part is a body of its own, nothing to tell it from.
    Source,
    /// Instance names of the node: an image kept beside the original must not share its names.
    Instance,
}
