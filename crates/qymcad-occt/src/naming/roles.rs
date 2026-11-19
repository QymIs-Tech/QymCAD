//! The role labels of an operation named by its [`qymcad_kernel_port::RoleRecipe`]: what each role's places mean is
//! tabulated in `cpp/ffi.hpp`, and the source a face is named after is what the person gave the node (the sketch entity
//! of a wall, the contour of a cap, the place of a pick of a blend, the point a hole stands at), never the name of an
//! element above, which changes when its own neighbours do.

use std::collections::BTreeMap;

use qymcad_kernel_port::{
    CutOff, FaceName, FaceRole, NameId, NameSource, NodeKey, PickedEdge, ProfileFrom, RoleSources, Side, SiteName,
};

use super::pieces::Split;
use super::{Book, FaceNames};
use crate::bridge::{Label, RoleFrom, RoleLabel};

/// What the roles of one operation are named after: [`qymcad_kernel_port::RoleRecipe`] with what the operation itself
/// adds to it (the names of the hole sites, the edges of a blend in the order of the ask).
#[derive(Clone, Copy)]
pub(crate) struct Recipe<'a> {
    /// The node the faces are named after.
    pub(crate) node: NodeKey,
    /// The sources of the rule.
    pub(crate) sources: &'a RoleSources,
    /// The names of the hole sites, by site.
    pub(crate) sites: &'a [SiteName],
    /// The edges of a blend in the order the bridge was asked them: edge `k` is the source of `Blend` / `Corner`
    /// `index = k`.
    pub(crate) edges: &'a [NameId],
}

/// A place of a recipe as a piece number; past `u16` it stays at the last.
fn small(place: u32) -> u16 {
    u16::try_from(place).unwrap_or(u16::MAX)
}

/// The pick an edge was found by: the one holding it by its name before one translated onto it, then the lower
/// place. Two edges an edit above merged into one, picked twice, name their surface after the pick that did not move.
fn pick_of(picked: &[PickedEdge], edge: NameId) -> Option<PickedEdge> {
    picked.iter().filter(|p| p.live == edge).min_by_key(|p| (p.by, p.place)).copied()
}

impl Recipe<'_> {
    /// What the surface of a blend of `edge` is named after: its place in the pick, so an edit above that renames the
    /// edge does not rename the surface; an edge no pick holds (every edge of a body) after its own name.
    fn blend_source(&self, edge: NameId) -> NameSource {
        match self.sources {
            RoleSources::Blend { picked } => match pick_of(picked, edge) {
                Some(pick) => NameSource::Index { index: u32::from(pick.place) },
                None => NameSource::Name { name: edge },
            },
            RoleSources::NodeOnly | RoleSources::Profile { .. } | RoleSources::Image { .. } => {
                NameSource::Name { name: edge }
            }
        }
    }

    /// What a side face of a profile operation swept by the edge at `place` of the sides is named after, and what
    /// cut the piece of its entity off. A side source cut by a neighbour at its start says so in `cut`, as the entity
    /// that crosses it, so two pieces of one entity starting at different crossings stay two names.
    fn side_of(&self, role: RoleLabel) -> FaceName {
        let sides = match self.sources {
            RoleSources::Profile { sides, .. } => sides.as_slice(),
            RoleSources::NodeOnly | RoleSources::Blend { .. } | RoleSources::Image { .. } => &[],
        };
        let found = match role.from {
            RoleFrom::Recipe => usize::try_from(role.index).ok().and_then(|i| sides.get(i)),
            RoleFrom::WirePlace | RoleFrom::Name { .. } => None,
        };
        match found {
            Some(side) => FaceName {
                node: self.node,
                role: role.role,
                source: match side.from {
                    ProfileFrom::Sketch(entity) => NameSource::Entity { entity },
                    ProfileFrom::Body(name) => NameSource::Name { name },
                },
                piece: side.piece,
                cut: side.cut_by.map(|entity| CutOff {
                    node: self.node,
                    role: role.role,
                    source: NameSource::Entity { entity },
                    piece: 0,
                    side: Side::On,
                }),
            },
            None => FaceName {
                node: self.node,
                role: role.role,
                source: NameSource::Index { index: role.index },
                piece: small(role.piece),
                cut: None,
            },
        }
    }

    /// What a cap of region `region` is named after: the contour the person picked for it, or the face of a body taken.
    fn cap_source(&self, region: u32) -> NameSource {
        let regions = match self.sources {
            RoleSources::Profile { regions, .. } => regions.as_slice(),
            RoleSources::NodeOnly | RoleSources::Blend { .. } | RoleSources::Image { .. } => &[],
        };
        match usize::try_from(region).ok().and_then(|r| regions.get(r)) {
            Some(ProfileFrom::Sketch(entity)) => NameSource::Entity { entity: *entity },
            Some(ProfileFrom::Body(name)) => NameSource::Name { name: *name },
            None => NameSource::Index { index: region },
        }
    }

    /// What the faces of the drill at site `site` are named after: the sketch point it stands at, or its place.
    fn site_source(&self, site: u32) -> NameSource {
        match usize::try_from(site).ok().and_then(|s| self.sites.get(s)) {
            Some(SiteName::AtPoint { point }) => NameSource::Entity { entity: *point },
            Some(SiteName::OnFace) | None => NameSource::Index { index: site },
        }
    }

    /// The name of a face carrying the role label `role`.
    pub(crate) fn face_name(&self, role: RoleLabel) -> FaceName {
        let whole =
            |source: NameSource, piece: u16| FaceName { node: self.node, role: role.role, source, piece, cut: None };
        let named_or_index = match role.from {
            RoleFrom::Name { name } => NameSource::Name { name },
            RoleFrom::Recipe | RoleFrom::WirePlace => NameSource::Index { index: role.index },
        };
        match role.role {
            FaceRole::Wall | FaceRole::Revolved | FaceRole::Swept | FaceRole::Lofted => self.side_of(role),
            FaceRole::CapStart | FaceRole::CapEnd => whole(self.cap_source(role.index), 0),
            FaceRole::Hole => whole(self.site_source(role.index), 0),
            FaceRole::HoleTool => whole(self.site_source(role.index), small(role.piece)),
            FaceRole::Blend => match role.from {
                RoleFrom::Name { name } => whole(self.blend_source(name), 0),
                RoleFrom::Recipe | RoleFrom::WirePlace => {
                    let edge = usize::try_from(role.index).ok().and_then(|k| self.edges.get(k));
                    whole(edge.map_or(named_or_index, |e| self.blend_source(*e)), 0)
                }
            },
            FaceRole::Corner => {
                let edge = usize::try_from(role.index).ok().and_then(|k| self.edges.get(k));
                whole(edge.map_or(named_or_index, |e| self.blend_source(*e)), small(role.piece))
            }
            FaceRole::Instance => whole(named_or_index, small(role.index)),
            FaceRole::ShellWall
            | FaceRole::Thickened
            | FaceRole::ThickenWall
            | FaceRole::DraftSide
            | FaceRole::Seam
            | FaceRole::Placed => whole(named_or_index, small(role.piece)),
            FaceRole::Patch | FaceRole::CutSection => whole(NameSource::Alone, small(role.index)),
            FaceRole::Side => whole(NameSource::Index { index: role.index }, 0),
            FaceRole::ThreadGroove | FaceRole::ThreadRelief => {
                whole(NameSource::Index { index: role.index }, small(role.piece))
            }
        }
    }

    /// The name of a face carrying `label`, wherever it stands: its own, or its role's; none for a positional face.
    pub(crate) fn label_name(&self, label: Label, book: &mut Book<'_>) -> Option<NameId> {
        match label {
            Label::Named { name } => Some(name),
            Label::Role(role) => Some(book.face_id(self.face_name(role))),
            Label::Positional { .. } => None,
        }
    }
}

/// Every live face carrying a role label named by `recipe`.
pub(super) fn name_roles(recipe: &Recipe<'_>, faces: &mut FaceNames, book: &mut Book<'_>) {
    let roles: Vec<Label> = faces.live.iter().copied().filter(|f| matches!(f, Label::Role(_))).collect();
    for face in roles {
        if let Some(name) = recipe.label_name(face, book) {
            faces.give(face, name);
        }
    }
}

/// Faces that came to wear one name - several faces under one role label, the sections a split leaves - kept as one
/// face of the name and the others as its pieces, named by the rule of the pieces: one name is one face.
pub(super) fn duplicates(faces: &mut FaceNames) -> Vec<Split> {
    let mut by_name: BTreeMap<NameId, Vec<Label>> = BTreeMap::new();
    for face in &faces.live {
        if let Some(name) = faces.name(*face) {
            by_name.entry(name).or_default().push(*face);
        }
    }
    let mut out = Vec::new();
    for (origin, wearing) in by_name {
        for piece in wearing.into_iter().skip(1) {
            faces.now.remove(&piece);
            out.push(Split { piece, origin });
        }
    }
    out
}
