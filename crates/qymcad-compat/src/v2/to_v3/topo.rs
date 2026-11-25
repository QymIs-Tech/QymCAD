//! References to faces, edges and vertices: the old descriptors translated into the names of schema 3, and every pick
//! given the place it was seen at.
//!
//! A name of schema 2 and a name of schema 3 are the same recipe written two ways: the node that made a face, its
//! role, its source and its piece; an edge by its two faces and the faces at its ends; a vertex by its three smallest
//! edges. The ids of nodes and curves are kept by the step, so a name translates by its structure into the hash
//! schema 3 keys it by ([`NameId::of_face`], [`NameId::of_edge`], [`NameId::of_vertex`]). Where the two builds name
//! a recipe differently (the caps of merged regions, the surface of a blend, a positional number of a face no recipe
//! named) the translation is a best reading, and the place the element was picked at - written beside the reference
//! by schema 2 (`edge_refs`, `face_refs`, the fingerprint of a pick) - goes with the pick, so the rebuild finds it
//! again where it stood.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_doc::{
    Axis3, Cardinality, ContourRec, EntityRec, ExtremeEnd, NameId, Node, Picked, PlaceHint, RoleFilter, SketchPointRec,
    TopoQuery, TopoRef, TopoSource,
};
use qymcad_kernel_port::{
    CutOff, EdgeName, EndFaces, EntityKey, FaceName, FacePair, FaceRole, NameSource, NodeKey, ReleasedName,
    ReleasedRecipe, Side, VertexName,
};
use qymcad_math::{Angle, Point3, Unit3, Vec3};

use super::super::old::DocumentFile as OldDocument;
use super::super::old::feature::FeatureKind as OldKind;
use super::super::old::names::{
    Axis, Cardinality as OldCardinality, CutOff as OldCutOff, ElemSnapshot, GeoName, Query, Ref, Role, Side as OldSide,
};
use super::super::old::shape::Xyz;
use super::apart::Apart;
use super::{id, timeline};
use crate::refusal::UpgradeRefusal;

/// The tag of a face descriptor.
const NAMED: u32 = 0x4000_0000;
/// The tag of an edge descriptor.
const EDGE: u32 = 0x6000_0000;
/// The tag of a vertex descriptor.
const VERTEX: u32 = 0x5000_0000;
/// The bits that tell the kinds of descriptor apart.
const TAG: u32 = 0x7000_0000;
/// The longest chain of merges followed: the old table recorded the last winner, so a longer one is a damaged table.
const MERGE_STEPS: usize = 8;

/// The translation of the old table of names, remembered as it is asked.
pub(crate) struct Names {
    /// The descriptor of every name already translated.
    known: BTreeMap<u32, Option<NameId>>,
    /// The descriptors being translated, so a table that names a face after itself ends.
    open: BTreeSet<u32>,
    /// The items of the sketches given fresh ids ([`apart::plan`]): a face made from a moved curve is named after the
    /// curve's new number, the number the rebuild names it by.
    moved: Apart,
    /// How a descriptor that gave way in a merge is read.
    follow: Follow,
}

/// How a descriptor that gave way in a merge is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Follow {
    /// Followed to the last winner: a pick or a reference names what stands now.
    Merges,
    /// Read as kept: the shape the released kernel kept for a node carries the names current for its own body.
    AsKept,
}

/// An item of a sketch as an old node reads it: the node, and the raw id of the curve or point.
#[derive(Clone, Copy)]
struct ItemOf {
    /// The node.
    node: u64,
    /// The raw id of the item.
    raw: u64,
}

/// The kind of element a descriptor names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DescKind {
    /// A face.
    Face,
    /// An edge.
    Edge,
    /// A vertex.
    Vertex,
    /// A positional number the old kernel gave a face no recipe named.
    Positional,
}

/// The kind of element `desc` names.
pub(crate) fn kind_of(desc: u32) -> DescKind {
    match desc & TAG {
        NAMED => DescKind::Face,
        EDGE => DescKind::Edge,
        VERTEX => DescKind::Vertex,
        _ => DescKind::Positional,
    }
}

/// The place in its list a descriptor stands at.
fn index_of(desc: u32) -> usize {
    usize::try_from(desc & !TAG).unwrap_or(usize::MAX)
}

/// A number of the old table that names a source within a recipe, as the index of schema 3.
fn index(raw: u64) -> NameSource {
    NameSource::Index { index: qymcad_value::count32(raw) }
}

impl Names {
    /// An empty translation of the table of `old`.
    pub(crate) fn new(_old: &OldDocument) -> Names {
        Names { known: BTreeMap::new(), open: BTreeSet::new(), moved: Apart::default(), follow: Follow::Merges }
    }

    /// The same table read as kept ([`Follow::AsKept`]): the names of the shapes the released kernel kept.
    pub(crate) fn as_kept(&self) -> Names {
        Names { known: BTreeMap::new(), open: BTreeSet::new(), moved: self.moved.clone(), follow: Follow::AsKept }
    }

    /// What `desc` is read as: the last winner of its merges, or itself.
    fn read(&self, old: &OldDocument, desc: u32) -> u32 {
        match self.follow {
            Follow::Merges => winner(old, desc),
            Follow::AsKept => desc,
        }
    }

    /// The items of the sketches set apart, given before any name is translated.
    pub(crate) fn moved(&mut self, apart: &Apart) {
        self.known.clear();
        self.moved = apart.clone();
    }

    /// The number the item `raw` of a sketch node `node` reads stands at in schema 3: its fresh id when its sketch was
    /// set apart, its own otherwise. Reported behaviour: the thread on the rim of a copied part was not found, the walls
    /// of its extrusion named after curve 371 and the rim after curve 11, the number both copies held.
    fn item<T: 'static>(&self, old: &OldDocument, of: ItemOf) -> u64 {
        let ItemOf { node, raw } = of;
        let Some(kind) = old.timeline.iter().find(|n| n.id == node).map(|n| &n.kind) else { return raw };
        let Ok(item) = id::<T>(raw) else { return raw };
        let holds = |sketch: u64| {
            old.sketches.iter().find(|s| s.id == sketch).is_some_and(|s| {
                let drawn = |e: &u64| s.entities.iter().any(|own| own.id == *e);
                // a contour is the sketch's when its curves are
                let contour = old.contour_ents.get(&raw).is_some_and(|ents| ents.iter().any(drawn));
                s.entities.iter().any(|e| e.id == raw) || s.points.iter().any(|p| p.id == raw) || contour
            })
        };
        timeline::sketches_read(kind)
            .into_iter()
            .filter(|sketch| holds(*sketch))
            .find_map(|sketch| self.moved.moved.get(&sketch))
            .map_or(raw, |map| map.get(item).raw())
    }

    /// The name of schema 3 descriptor `desc` translates to, read as the translation reads (`Names::read`); `None` for a
    /// positional number or a descriptor the table does not hold.
    pub(crate) fn name(&mut self, old: &OldDocument, desc: u32) -> Option<NameId> {
        let desc = self.read(old, desc);
        if let Some(known) = self.known.get(&desc) {
            return *known;
        }
        if !self.open.insert(desc) {
            return None;
        }
        let made = match kind_of(desc) {
            DescKind::Face => self.face(old, desc),
            DescKind::Edge => self.edge(old, desc),
            DescKind::Vertex => self.vertex(old, desc),
            DescKind::Positional => None,
        };
        self.open.remove(&desc);
        self.known.insert(desc, made);
        made
    }

    /// The name of a pick of `desc` that the table may not hold: the translated name, or a name of its own made from
    /// the number when there is none to translate, so the pick still stands and is found by its place.
    pub(crate) fn pick_name(&mut self, old: &OldDocument, desc: u32) -> NameId {
        self.name(old, desc).unwrap_or_else(|| {
            let lost = FaceName::whole(NodeKey::from_bits(0), FaceRole::Placed, NameSource::Index { index: desc });
            NameId::of_face(&lost)
        })
    }

    /// The name of a face descriptor.
    fn face(&mut self, old: &OldDocument, desc: u32) -> Option<NameId> {
        Some(NameId::of_face(&self.face_recipe(old, desc)?))
    }

    /// The recipe of schema 3 a face descriptor translates to, read as the translation reads (`Names::read`); `None` for a
    /// descriptor that names no face or whose recipe names what the document does not keep.
    pub(crate) fn face_name(&mut self, old: &OldDocument, desc: u32) -> Option<FaceName> {
        let desc = self.read(old, desc);
        if kind_of(desc) != DescKind::Face {
            return None;
        }
        self.face_recipe(old, desc)
    }

    /// The recipe of a face descriptor.
    fn face_recipe(&mut self, old: &OldDocument, desc: u32) -> Option<FaceName> {
        let geo = *old.names.list.get(index_of(desc))?;
        self.geo_face(old, &geo)
    }

    /// The name of the cap a positional number of the old kernel stands for among the faces of old body `body`: 1 the
    /// cap the extrusion starts at, 2 the one it ends at, as the released kernel bound the first and the last shape of
    /// a prism (`seeded_sweep`) and carried those numbers through the changes in place after it; `None` for another
    /// number, or a body that is no extrusion of one region seen through changes in place.
    pub(crate) fn positional_cap(&mut self, old: &OldDocument, at: CapAt) -> Option<NameId> {
        let role = match at.desc {
            1 => Role::CapStart,
            2 => Role::CapEnd,
            _ => return None,
        };
        let feature = timeline::extrusion_making(old, at.body)?;
        let geo = GeoName { feature, role, src: 0, split: 0, cut: None };
        Some(NameId::of_face(&self.geo_face(old, &geo)?))
    }

    /// The recipe of the face `geo` of the old table names.
    fn geo_face(&mut self, old: &OldDocument, geo: &GeoName) -> Option<FaceName> {
        let geo = *geo;
        let made = self.recipe(old, &geo)?;
        let cut = match geo.cut {
            Some(cut) => Some(self.cut(old, &cut)?),
            None => None,
        };
        Some(FaceName {
            node: NodeKey::from_bits(geo.feature),
            role: role(geo.role),
            source: made.source,
            piece: made.piece,
            cut,
        })
    }

    /// What the face named by `geo` is made from and which piece of it it is, as schema 3 writes them. The piece is
    /// the old one but where the two builds keep another number there: the end of the edge a corner patch stands at,
    /// the surface of the drill a face of a hole tool is.
    fn recipe(&mut self, old: &OldDocument, geo: &GeoName) -> Option<Made> {
        Some(match geo.role {
            Role::Corner => self.corner(old, geo)?,
            Role::HoleTool => hole_tool(old, geo),
            Role::CapStart
            | Role::CapEnd
            | Role::Wall
            | Role::Revolved
            | Role::Swept
            | Role::Lofted
            | Role::Side
            | Role::Hole
            | Role::Blend
            | Role::ShellWall
            | Role::ThreadGroove
            | Role::ThreadRelief
            | Role::DraftSide
            | Role::Seam
            | Role::Patch
            | Role::CutSection
            | Role::Thickened
            | Role::ThickenWall
            | Role::Instance
            | Role::Placed => Made { source: self.source(old, geo)?, piece: geo.split },
        })
    }

    /// A corner patch of a blend: schema 2 named it after `2 x place + end` of the edge of the lowest place in the
    /// pick meeting at its vertex (an edge no pick holds by its descriptor in place of the place), schema 3 after the
    /// place - or the edge's name - with the end as its piece.
    fn corner(&mut self, old: &OldDocument, geo: &GeoName) -> Option<Made> {
        let piece = u16::try_from(geo.src % 2).unwrap_or(0);
        let place = geo.src / 2;
        let source = match u32::try_from(place).ok().filter(|d| kind_of(*d) == DescKind::Edge) {
            Some(edge) => NameSource::Name { name: self.name(old, edge)? },
            None => index(place),
        };
        Some(Made { source, piece })
    }

    /// What the face named by `geo` is made from, as schema 3 writes it.
    fn source(&mut self, old: &OldDocument, geo: &GeoName) -> Option<NameSource> {
        Some(match geo.role {
            Role::CapStart | Role::CapEnd => match cap_source(old, geo) {
                NameSource::Entity { entity } => {
                    let contour = self.item::<ContourRec>(old, ItemOf { node: geo.feature, raw: entity.bits() });
                    NameSource::Entity { entity: EntityKey::from_bits(contour) }
                }
                other @ (NameSource::Alone
                | NameSource::Name { .. }
                | NameSource::Index { .. }
                | NameSource::Place { .. }) => other,
            },
            Role::Hole => {
                let point = self.item::<SketchPointRec>(old, ItemOf { node: geo.feature, raw: geo.src });
                hole_site(old, HoleSite { node: geo.feature, point })
            }
            Role::Wall | Role::Revolved | Role::Swept | Role::Lofted => NameSource::Entity {
                entity: EntityKey::from_bits(self.item::<EntityRec>(old, ItemOf { node: geo.feature, raw: geo.src })),
            },
            Role::Corner => self.corner(old, geo)?.source,
            Role::HoleTool => hole_tool(old, geo).source,
            Role::Blend => self.blend_source(old, geo)?,
            Role::Instance | Role::ShellWall | Role::Thickened | Role::ThickenWall | Role::DraftSide | Role::Seam => {
                self.named_source(old, geo.src)?
            }
            Role::Placed => NameSource::Place { key: geo.src },
            Role::Patch | Role::CutSection => NameSource::Alone,
            Role::Side | Role::ThreadGroove | Role::ThreadRelief => index(geo.src),
        })
    }

    /// A source that is itself a name: the name it translates to, or the number as an index when it is none.
    fn named_source(&mut self, old: &OldDocument, src: u64) -> Option<NameSource> {
        match u32::try_from(src).ok().filter(|d| kind_of(*d) != DescKind::Positional) {
            Some(desc) => Some(NameSource::Name { name: self.name(old, desc)? }),
            None => Some(index(src)),
        }
    }

    /// The surface of a blend: named in schema 3 after the place of its edge in the pick of its node (from 1), or after
    /// the edge's own name when no pick holds it.
    fn blend_source(&mut self, old: &OldDocument, geo: &GeoName) -> Option<NameSource> {
        let Ok(edge) = u32::try_from(geo.src) else { return Some(index(geo.src)) };
        if kind_of(edge) != DescKind::Edge {
            return Some(index(geo.src));
        }
        let picks = old.timeline.iter().find(|n| n.id == geo.feature).and_then(|n| blend_picks(&n.kind));
        if let Some(place) = picks.and_then(|p| p.iter().position(|d| *d == edge)) {
            let place = qymcad_value::count32(place).saturating_add(1);
            return Some(NameSource::Index { index: place });
        }
        Some(NameSource::Name { name: self.name(old, edge)? })
    }

    /// What cut a piece off its face.
    fn cut(&mut self, old: &OldDocument, cut: &OldCutOff) -> Option<CutOff> {
        let geo = GeoName { feature: cut.feature, role: cut.role, src: cut.src, split: cut.split, cut: None };
        let made = self.recipe(old, &geo)?;
        let side = match cut.side {
            OldSide::Front => Side::Front,
            OldSide::Back => Side::Back,
            OldSide::On => Side::On,
        };
        Some(CutOff {
            node: NodeKey::from_bits(cut.feature),
            role: role(cut.role),
            source: made.source,
            piece: made.piece,
            side,
        })
    }

    /// The name of an edge descriptor: its two faces and the faces at its ends translated.
    fn edge(&mut self, old: &OldDocument, desc: u32) -> Option<NameId> {
        let edge = old.names.edges.get(index_of(desc))?.clone();
        let first = self.name(old, edge.faces.first)?;
        let second = self.name(old, edge.faces.second)?;
        let end = |names: &mut Names, d: u32| if d == 0 { Some(None) } else { names.name(old, d).map(Some) };
        let ends = EndFaces::of([end(self, edge.ends.first)?, end(self, edge.ends.second)?]);
        let name = EdgeName { faces: FacePair::of([first, second]), ends, index: edge.index };
        Some(NameId::of_edge(&name))
    }

    /// The name of schema 3 an edge descriptor translates to, as the record of an edge (what a projected curve keeps).
    pub(crate) fn edge_name(&mut self, old: &OldDocument, desc: u32) -> Option<EdgeName> {
        let desc = self.read(old, desc);
        let edge = old.names.edges.get(index_of(desc)).filter(|_| kind_of(desc) == DescKind::Edge)?.clone();
        let first = self.name(old, edge.faces.first)?;
        let second = self.name(old, edge.faces.second)?;
        let end = |names: &mut Names, d: u32| if d == 0 { Some(None) } else { names.name(old, d).map(Some) };
        let ends = EndFaces::of([end(self, edge.ends.first)?, end(self, edge.ends.second)?]);
        Some(EdgeName { faces: FacePair::of([first, second]), ends, index: edge.index })
    }

    /// The name of a vertex descriptor: its edges translated.
    fn vertex(&mut self, old: &OldDocument, desc: u32) -> Option<NameId> {
        let vertex = old.names.verts.get(index_of(desc))?.clone();
        let mut edges = Vec::new();
        for edge in [vertex.edges.first, vertex.edges.second, vertex.edges.third] {
            if edge != 0 {
                edges.push(self.name(old, edge)?);
            }
        }
        Some(NameId::of_vertex(&VertexName::of(edges)))
    }
}

/// EVERY DESCRIPTOR OF THE OLD TABLE translated - the faces, the edges, the vertices and the names that gave way in a
/// merge - by `names` (for the shapes the released kernel kept, the translation that reads them as kept), each with the
/// recipe its name is the hash of; a descriptor that translates to nothing is not in it.
pub(crate) fn every_name(old: &OldDocument, names: &mut Names) -> BTreeMap<u32, ReleasedName> {
    let faces = (0..qymcad_value::count32(old.names.list.len())).map(|k| NAMED | k);
    let edges = (0..qymcad_value::count32(old.names.edges.len())).map(|k| EDGE | k);
    let vertices = (0..qymcad_value::count32(old.names.verts.len())).map(|k| VERTEX | k);
    let gave_way = old.names.absorbed.keys().copied().collect::<Vec<u32>>();
    let translated = |desc: u32, names: &mut Names| -> Option<ReleasedName> {
        let name = names.name(old, desc)?;
        let recipe = match kind_of(names.read(old, desc)) {
            DescKind::Face => ReleasedRecipe::Face(names.face_name(old, desc)?),
            DescKind::Edge => ReleasedRecipe::Edge(names.edge_name(old, desc)?),
            DescKind::Vertex => ReleasedRecipe::Vertex,
            DescKind::Positional => return None,
        };
        Some(ReleasedName { descriptor: desc, name, recipe })
    };
    faces
        .chain(edges)
        .chain(vertices)
        .chain(gave_way)
        .filter_map(|desc| Some((desc, translated(desc, names)?)))
        .collect()
}

/// THE RECIPE OF EVERY EDGE OF THE OLD TABLE, by `names`: what the edge picks of the document are held by. A pick names
/// an edge by the hash of its recipe; the rebuild translates a name it did not give this time by that recipe (its faces
/// taken where they merged), as the released program read the edge of its own table.
pub(crate) fn every_edge(old: &OldDocument, names: &mut Names) -> Vec<EdgeName> {
    let count = qymcad_value::count32(old.names.edges.len());
    (0..count).filter_map(|k| names.edge_name(old, EDGE | k)).collect()
}

/// THE RECIPE OF EVERY FACE OF THE OLD TABLE, the names that gave way in a merge with them, by `names`: what the faces a
/// schema-2 bundle kept beside its document are shown under until the rebuild names them itself.
pub(crate) fn every_face(old: &OldDocument, names: &mut Names) -> BTreeMap<u32, FaceName> {
    let count = qymcad_value::count32(old.names.list.len());
    let faces = (0..count).map(|k| NAMED | k);
    let gave_way = old.names.absorbed.keys().copied().collect::<Vec<u32>>();
    faces.chain(gave_way).filter_map(|desc| Some((desc, names.face_name(old, desc)?))).collect()
}

/// The descriptor a merge left in place of `desc`, followed to the last winner.
fn winner(old: &OldDocument, desc: u32) -> u32 {
    let mut at = desc;
    for _ in 0..MERGE_STEPS {
        match old.names.absorbed.get(&at) {
            Some(next) if *next != at => at = *next,
            Some(_) | None => break,
        }
    }
    at
}

/// The edges a blend node picked, in the order of its pick; `None` for a node that is no blend of a pick list.
fn blend_picks(kind: &OldKind) -> Option<Vec<u32>> {
    let edges = match kind {
        OldKind::Fillet { edges, .. } | OldKind::Chamfer { edges, .. } => edges,
        OldKind::Sketch { .. }
        | OldKind::Plane { .. }
        | OldKind::DatumPoint { .. }
        | OldKind::DatumAxis { .. }
        | OldKind::Extrude { .. }
        | OldKind::Revolve { .. }
        | OldKind::Sweep { .. }
        | OldKind::Loft { .. }
        | OldKind::Box3 { .. }
        | OldKind::Cylinder { .. }
        | OldKind::Sphere { .. }
        | OldKind::Combine { .. }
        | OldKind::Patch { .. }
        | OldKind::SurfaceReplace { .. }
        | OldKind::Trim { .. }
        | OldKind::Stitch { .. }
        | OldKind::MeshSolid { .. }
        | OldKind::MeshRecognised { .. }
        | OldKind::FaceCopy { .. }
        | OldKind::OffsetSurface { .. }
        | OldKind::Cone { .. }
        | OldKind::Torus { .. }
        | OldKind::Prism { .. }
        | OldKind::Shell { .. }
        | OldKind::Draft { .. }
        | OldKind::LinearArray { .. }
        | OldKind::CircularArray { .. }
        | OldKind::MirrorPart { .. }
        | OldKind::Thicken { .. }
        | OldKind::SplitFace { .. }
        | OldKind::PartInstance { .. }
        | OldKind::ComponentPattern { .. }
        | OldKind::Mirror { .. }
        | OldKind::Hole { .. }
        | OldKind::Thread { .. }
        | OldKind::Auger { .. }
        | OldKind::RemoveFace { .. }
        | OldKind::SplitBody { .. }
        | OldKind::PushFace { .. }
        | OldKind::Move { .. }
        | OldKind::Piece { .. }
        | OldKind::BodyBoolean { .. }
        | OldKind::Import { .. }
        | OldKind::MeshPiece { .. } => return None,
    };
    match &edges.query {
        Query::Id(one) => Some(vec![*one]),
        Query::Ids(many) => Some(many.clone()),
        Query::OfFeature { .. }
        | Query::FromSource { .. }
        | Query::Oriented { .. }
        | Query::Extreme { .. }
        | Query::Largest
        | Query::Adjacent(_)
        | Query::TangentChain { .. }
        | Query::Between(..)
        | Query::Union(..)
        | Query::Minus(..)
        | Query::Filter(..) => None,
    }
}

/// What a face is made from and which piece of it it is.
#[derive(Clone, Copy)]
struct Made {
    /// What it is made from.
    source: NameSource,
    /// The piece.
    piece: u16,
}

/// The surfaces of a drill as schema 3 numbers them in the piece of a `HoleTool` face (the bridge's drill surfaces):
/// the cone at the bottom of a blind hole.
const POINT_CONE: u16 = 1;
/// The wall of a counterbore.
const RECESS_WALL: u16 = 2;
/// The floor of a counterbore.
const RECESS_FLOOR: u16 = 3;
/// The cone of a countersink.
const SINK_CONE: u16 = 4;
/// The kind schema 2 wrote for a countersunk hole.
const COUNTERSINK: u8 = 2;

/// A site of a hole as schema 2 named it: the hole node, and the sketch point the drill stands at (0 on a face).
#[derive(Clone, Copy)]
struct HoleSite {
    /// The hole node.
    node: u64,
    /// The sketch point.
    point: u64,
}

/// What the faces of the drill at `site` are named after in schema 3: the sketch point the drill stands at, or the
/// place of the one site of a hole on a face.
fn hole_site(old: &OldDocument, site: HoleSite) -> NameSource {
    match old.timeline.iter().find(|n| n.id == site.node).map(|n| &n.kind) {
        Some(OldKind::Hole { sketch: 0, .. }) => NameSource::Index { index: 0 },
        Some(_) | None => NameSource::Entity { entity: EntityKey::from_bits(site.point) },
    }
}

/// A face of the drill other than its wall. Schema 2 named it after the kind of its surface alone (`src` 0 a cone, 1 a
/// second cylinder, 2 a plane), the same name at every site, the faces past the first its pieces; schema 3 after the
/// site and the surface. The site is the one a piece number counts to among the walls of the node, in the order the
/// table holds them.
fn hole_tool(old: &OldDocument, geo: &GeoName) -> Made {
    let countersunk = old
        .timeline
        .iter()
        .find(|n| n.id == geo.feature)
        .is_some_and(|n| matches!(n.kind, OldKind::Hole { kind: COUNTERSINK, .. }));
    let piece = match geo.src {
        0 if countersunk => SINK_CONE,
        0 => POINT_CONE,
        1 => RECESS_WALL,
        _ => RECESS_FLOOR,
    };
    let walls: Vec<u64> =
        old.names.list.iter().filter(|n| n.feature == geo.feature && n.role == Role::Hole).map(|n| n.src).collect();
    let site = walls.get(usize::from(geo.split)).or_else(|| walls.first()).copied().unwrap_or(0);
    Made { source: hole_site(old, HoleSite { node: geo.feature, point: site }), piece }
}

/// What a cap is named after in schema 3: the contour of the region it closes, as the kernel names a cap by its region
/// (the contours of the node in the order of their ids). Schema 2 named the caps of a node of one region after no
/// region (0), and the caps of a node of several after the contour the region was drawn from - the contour id itself,
/// or the place of the region from 1 where the node named no contour for it; a build before it named them after the
/// lowest wall of the region (a face descriptor), whose curve the contour holds. Read by its place among the caps of the table instead, 10
/// picks of 2 blends of two samples on the caps of nodes of several regions found no edge.
fn cap_source(old: &OldDocument, geo: &GeoName) -> NameSource {
    let Some(regions) = old.timeline.iter().find(|n| n.id == geo.feature).and_then(|n| timeline::regions(old, &n.kind))
    else {
        return NameSource::Index { index: 0 };
    };
    let wall = u32::try_from(geo.src).ok().filter(|d| kind_of(*d) == DescKind::Face);
    let contour = if geo.src == 0 {
        regions.first()
    } else if regions.contains(&geo.src) {
        Some(&geo.src)
    } else if let Some(wall) = wall {
        let entity = old.names.list.get(index_of(wall)).map(|w| w.src);
        regions.iter().find(|r| entity.is_some_and(|e| old.contour_ents.get(r).is_some_and(|ents| ents.contains(&e))))
    } else {
        usize::try_from(geo.src).ok().and_then(|place| place.checked_sub(1)).and_then(|k| regions.get(k))
    };
    match contour {
        Some(contour) => NameSource::Entity { entity: EntityKey::from_bits(*contour) },
        None => NameSource::Index { index: 0 },
    }
}

/// The role of schema 3 a role of schema 2 is.
fn role(role: Role) -> FaceRole {
    match role {
        Role::CapStart => FaceRole::CapStart,
        Role::CapEnd => FaceRole::CapEnd,
        Role::Wall => FaceRole::Wall,
        Role::Revolved => FaceRole::Revolved,
        Role::Swept => FaceRole::Swept,
        Role::Lofted => FaceRole::Lofted,
        Role::Side => FaceRole::Side,
        Role::Hole => FaceRole::Hole,
        Role::Blend => FaceRole::Blend,
        Role::Corner => FaceRole::Corner,
        Role::ShellWall => FaceRole::ShellWall,
        Role::ThreadGroove => FaceRole::ThreadGroove,
        Role::ThreadRelief => FaceRole::ThreadRelief,
        Role::HoleTool => FaceRole::HoleTool,
        Role::DraftSide => FaceRole::DraftSide,
        Role::Seam => FaceRole::Seam,
        Role::Patch => FaceRole::Patch,
        Role::CutSection => FaceRole::CutSection,
        Role::Thickened => FaceRole::Thickened,
        Role::ThickenWall => FaceRole::ThickenWall,
        Role::Instance => FaceRole::Instance,
        Role::Placed => FaceRole::Placed,
    }
}

/// A point of the file.
pub(crate) fn point3(at: &Xyz) -> Point3 {
    Point3 { x: at.x, y: at.y, z: at.z }
}

/// A direction of the file, when it has one.
pub(crate) fn unit3(dir: &Xyz) -> Option<Unit3> {
    Vec3 { x: dir.x, y: dir.y, z: dir.z }.unit()
}

/// A fingerprint of an element as schema 2 kept it: its centre or middle, and its normal or direction.
#[derive(Clone, Copy)]
pub(crate) struct Print<'x> {
    /// The centre or middle.
    pub(crate) at: &'x Xyz,
    /// The normal or direction.
    pub(crate) way: &'x Xyz,
}

/// The place an element was seen at, from its centre or middle and its normal or direction; a fingerprint left at
/// zero is none.
pub(crate) fn seen(print: Print<'_>) -> Option<PlaceHint> {
    let Print { at, way } = print;
    // the released program wrote a place it did not know as zeros, or as the origin with the normal up: no place at
    // all. A face truly at the origin facing up is lost with them; one facing any other way keeps its place
    let up = way.x.abs() < 1e-12 && way.y.abs() < 1e-12 && (way.z - 1.0).abs() < 1e-12;
    if at.is_zero() && (way.is_zero() || up) {
        return None;
    }
    Some(PlaceHint { at: point3(at), way: unit3(way) })
}

/// Where the pick `desc` of the node `node` stood, as schema 2 wrote it beside the node.
fn snapshot(old: &OldDocument, node: u64, desc: u32) -> Option<PlaceHint> {
    let of = |list: Option<&Vec<ElemSnapshot>>| -> Option<PlaceHint> {
        let shot = list?.iter().find(|s| s.id == desc)?;
        seen(Print { at: &shot.at, way: &shot.dir })
    };
    let place = of(old.edge_refs.get(&node)).or_else(|| of(old.face_refs.get(&node)))?;
    Some(match kind_of(desc) {
        DescKind::Vertex => PlaceHint { at: place.at, way: None },
        DescKind::Face | DescKind::Edge | DescKind::Positional => place,
    })
}

/// A positional number of a face, and the old body whose faces it numbers.
#[derive(Clone, Copy)]
pub(crate) struct CapAt {
    /// The old body.
    pub(crate) body: u64,
    /// The positional number.
    pub(crate) desc: u32,
}

/// What a positional number of a reference picks.
#[derive(Clone, Copy)]
pub(crate) enum Picks {
    /// Whatever it named, found by its place.
    Any,
    /// A face of the old body `body`, its caps by their numbers ([`Names::positional_cap`]).
    FacesOf {
        /// The old body.
        body: u64,
    },
}

/// What turns old references of one node into references of schema 3.
pub(crate) struct RefOf<'n> {
    /// The node the reference belongs to: whose snapshots give the places of its picks.
    pub(crate) node: u64,
    /// The fingerprint of a reference to one element, where its node kept none in the snapshots.
    pub(crate) hint: Option<PlaceHint>,
    /// The names.
    pub(crate) names: &'n mut Names,
    /// What a positional number of the reference picks.
    pub(crate) picks: Picks,
}

impl RefOf<'_> {
    /// A pick of `desc`.
    pub(crate) fn pick(&mut self, old: &OldDocument, desc: u32) -> Picked {
        let cap = match self.picks {
            Picks::FacesOf { body } if kind_of(desc) == DescKind::Positional => {
                self.names.positional_cap(old, CapAt { body, desc })
            }
            Picks::FacesOf { .. } | Picks::Any => None,
        };
        let name = cap.unwrap_or_else(|| self.names.pick_name(old, desc));
        let seen = snapshot(old, self.node, desc).or(self.hint);
        Picked { name, seen }
    }

    /// The reference of schema 3 an old reference is.
    pub(crate) fn topo(&mut self, old: &OldDocument, reference: &Ref) -> Result<TopoRef, UpgradeRefusal> {
        let hint = seen(Print { at: &reference.hint.centroid, way: &reference.hint.normal });
        if self.hint.is_none() {
            self.hint = hint;
        }
        let query = self.query(old, &reference.query)?;
        let expect = match (&query, reference.expect) {
            (TopoQuery::Picks(picks), _) if picks.is_empty() => Cardinality::Any,
            (_, OldCardinality::One) => Cardinality::One,
            (_, OldCardinality::Some) => Cardinality::AtLeastOne,
            (_, OldCardinality::Any) => Cardinality::Any,
        };
        Ok(TopoRef { query, expect })
    }

    /// A reference to one element picked as `desc`.
    pub(crate) fn one(&mut self, old: &OldDocument, desc: u32) -> TopoRef {
        TopoRef::one(self.pick(old, desc))
    }

    /// The query of schema 3 an old query is.
    fn query(&mut self, old: &OldDocument, query: &Query) -> Result<TopoQuery, UpgradeRefusal> {
        let boxed = |me: &mut RefOf<'_>, q: &Query| me.query(old, q).map(Box::new);
        Ok(match query {
            Query::Id(0) => TopoQuery::Picks(Vec::new()),
            Query::Id(desc) => TopoQuery::Pick(self.pick(old, *desc)),
            Query::Ids(descs) => {
                let hint = self.hint.take();
                let picks = descs.iter().map(|d| self.pick(old, *d)).collect();
                self.hint = hint;
                TopoQuery::Picks(picks)
            }
            Query::OfFeature { feature, role: kept } => TopoQuery::OfNode {
                node: id::<Node>(*feature)?,
                roles: kept.map_or(RoleFilter::Every, |r| RoleFilter::Only(role(r))),
            },
            Query::FromSource { src } => TopoQuery::FromSource { source: self.source(old, *src)? },
            Query::Oriented { dir, tol_deg } => {
                TopoQuery::Oriented { direction: unit3(dir).unwrap_or(Unit3::Z), within: Angle::degrees(*tol_deg) }
            }
            Query::Extreme { axis, max } => TopoQuery::Extreme {
                axis: match axis {
                    Axis::X => Axis3::X,
                    Axis::Y => Axis3::Y,
                    Axis::Z => Axis3::Z,
                },
                end: if *max { ExtremeEnd::Greatest } else { ExtremeEnd::Least },
            },
            Query::Largest => TopoQuery::Largest,
            Query::Adjacent(faces) => TopoQuery::Adjacent { faces: boxed(self, faces)? },
            Query::TangentChain { seed, tol_deg } => {
                TopoQuery::TangentChain { seed: boxed(self, seed)?, within: Angle::degrees(*tol_deg) }
            }
            Query::Between(first, second) => {
                TopoQuery::Between { first: boxed(self, first)?, second: boxed(self, second)? }
            }
            Query::Union(first, second) => {
                TopoQuery::Union { first: boxed(self, first)?, second: boxed(self, second)? }
            }
            Query::Minus(from, take) => TopoQuery::Minus { from: boxed(self, from)?, take: boxed(self, take)? },
            Query::Filter(from, keep) => TopoQuery::Filter { from: boxed(self, from)?, keep: boxed(self, keep)? },
        })
    }

    /// What a query of what grew from a source names: a face or an edge by its name, a sketch point, or a curve.
    fn source(&mut self, old: &OldDocument, src: u64) -> Result<TopoSource, UpgradeRefusal> {
        if let Ok(desc) = u32::try_from(src)
            && kind_of(desc) != DescKind::Positional
        {
            return Ok(TopoSource::Name(self.names.pick_name(old, desc)));
        }
        let is_point = old.sketches.iter().any(|s| s.points.iter().any(|p| p.id == src));
        Ok(if is_point {
            TopoSource::Point(id(self.names.item::<SketchPointRec>(old, ItemOf { node: self.node, raw: src }))?)
        } else {
            TopoSource::Entity(id(self.names.item::<EntityRec>(old, ItemOf { node: self.node, raw: src }))?)
        })
    }
}
