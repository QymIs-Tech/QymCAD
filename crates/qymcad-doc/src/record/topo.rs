//! Topological references inside the walk of a record, the keys the kernel names geometry by, and the renaming of
//! names for a copy.
//!
//! A face is named after the node that made it ([`NodeKey`]) and the sketch item it grew from ([`EntityKey`]). Both
//! keys are the plain numbers of the document's ids: ids are unique across every kind of one document, so the number
//! of a point and the number of a curve never meet. The packing lives here, beside its inverse, so the rebuild that
//! names and the copy that renames cannot pack differently.
//!
//! A copy of a part gets new node ids, so its faces get new names. The references of the copied records have to move
//! onto them, or a copy of a threaded part reads the crest of the original and reports it missing. Names depend on
//! each other (an edge is named by its faces, a blend by its edge), so the new names are made in passes until nothing
//! more can be renamed: a name waits until every name it is made from inside the copy has its new name.

use super::{
    BTreeSet, ContourRec, EntityRec, Id, IdMap, NameId, Node, Seen, SketchPointRec, TextRec, TopoMap, Walker,
    each_record, walk_input,
};
use crate::{AnyId, DocView, NameMove};

use qymcad_kernel_port::{CutOff, EdgeName, EndFaces, EntityKey, FaceName, FacePair, NameSource, NewName, NodeKey};

use super::listing::nodes_of_name;
use crate::records::{NameClash, NameTable, Picked, PlaceHint, TopoQuery, TopoRef, TopoSource};

impl Id<Node> {
    /// The key the kernel names the faces of this node after.
    #[must_use]
    pub fn key(self) -> NodeKey {
        NodeKey::from_bits(self.raw())
    }
}

impl Id<EntityRec> {
    /// The key the kernel names the faces grown from this curve after.
    #[must_use]
    pub fn key(self) -> EntityKey {
        EntityKey::from_bits(self.raw())
    }
}

impl Id<SketchPointRec> {
    /// The key the kernel names the faces grown from this point after (the bore of a hole placed at it).
    #[must_use]
    pub fn key(self) -> EntityKey {
        EntityKey::from_bits(self.raw())
    }
}

/// The node a [`NodeKey`] was packed from.
pub(crate) fn node_of_key(key: NodeKey) -> Id<Node> {
    Id::from_raw(key.bits())
}

/// Walks a stored reference to topology: its depth, every id it holds (as inputs), every name and every direction.
/// The walk keeps its own stack, so a deep query read from a file cannot overflow the call stack.
pub(crate) fn topo(w: &mut dyn Walker, reference: &mut TopoRef) {
    let TopoRef { query, expect: _ } = reference;
    w.query(query.depth());
    let mut stack: Vec<&mut TopoQuery> = vec![query];
    while let Some(query) = stack.pop() {
        match query {
            TopoQuery::Pick(picked) => picked_name(w, picked),
            TopoQuery::Picks(many) => {
                for picked in many {
                    picked_name(w, picked);
                }
            }
            TopoQuery::OfNode { node, roles: _ } => walk_input(w, node),
            TopoQuery::FromSource { source } => match source {
                TopoSource::Entity(entity) => walk_input(w, entity),
                TopoSource::Point(point) => walk_input(w, point),
                TopoSource::Name(name) => topo_name(w, name),
            },
            TopoQuery::Oriented { direction: _, within: _ }
            | TopoQuery::Extreme { axis: _, end: _ }
            | TopoQuery::Largest
            | TopoQuery::Whole => {}
            TopoQuery::Adjacent { faces } => stack.push(faces),
            TopoQuery::Leaning { edges, lean: _ } => stack.push(edges),
            TopoQuery::TangentChain { seed, within: _ } => stack.push(seed),
            TopoQuery::Between { first, second } | TopoQuery::Union { first, second } => {
                stack.push(second);
                stack.push(first);
            }
            TopoQuery::Minus { from, take } => {
                stack.push(take);
                stack.push(from);
            }
            TopoQuery::Filter { from, keep } => {
                stack.push(keep);
                stack.push(from);
            }
        }
    }
}

/// Walks one picked element: its name, the place and the direction it was seen with.
fn picked_name(w: &mut dyn Walker, picked: &mut Picked) {
    let Picked { name, seen } = picked;
    topo_name(w, name);
    if let Some(hint) = seen {
        w.seen(*name, *hint);
    }
}

/// The walk that looks for the place one name was seen at.
struct SeenFinder {
    name: NameId,
    found: Option<PlaceHint>,
}

impl Walker for SeenFinder {
    fn id(&mut self, _id: AnyId, _seen: Seen) -> Option<u64> {
        None
    }

    fn seen(&mut self, name: NameId, seen: PlaceHint) {
        if self.found.is_none() && name == self.name {
            self.found = Some(seen);
        }
    }
}

/// WHERE AN ELEMENT WAS SEEN when it was picked, as a reference of the document keeps it: the place a pick of `name`
/// holds, in the frame of its body. A tool reopened on a record finds the place of a pick by it when nothing is built
/// to read the element's place from, so an Enter with nothing changed keeps the place the person picked at. A name is
/// a content hash of what it names, so every pick of one name saw the same element; the first place met is taken.
/// `None` when no reference of the document holds a place for the name.
#[must_use]
pub fn seen_at(view: DocView<'_>, name: NameId) -> Option<PlaceHint> {
    let mut finder = SeenFinder { name, found: None };
    each_record(view, &mut |entry| {
        if finder.found.is_none() {
            entry.read(&mut finder);
        }
    });
    finder.found
}

/// Walks one name, writing back its replacement.
pub(crate) fn topo_name(w: &mut dyn Walker, name: &mut NameId) {
    if let Some(to) = w.name(*name) {
        *name = to;
    }
}

/// Walks the names of an edge name (the faces it runs between and the faces at its ends), rebuilding it so its pair
/// stays in order after a rename.
pub(crate) fn edge_name(w: &mut dyn Walker, edge: &mut EdgeName) {
    let EdgeName { faces, ends, index } = *edge;
    let mut low = faces.low();
    let mut high = faces.high();
    topo_name(w, &mut low);
    topo_name(w, &mut high);
    let mut first = ends.first();
    let mut second = ends.second();
    if let Some(name) = first.as_mut() {
        topo_name(w, name);
    }
    if let Some(name) = second.as_mut() {
        topo_name(w, name);
    }
    *edge = EdgeName { faces: FacePair::of([low, high]), ends: EndFaces::of([first, second]), index };
}

/// The names a copy carries: the names made by the copied nodes and the names the copied records read, as the
/// source table holds them.
pub(crate) fn carried_names(
    table: &NameTable,
    nodes: &BTreeSet<Id<Node>>,
    read: &BTreeSet<NameId>,
) -> Result<NameTable, NameClash> {
    let mut out = NameTable::default();
    let made = |id: NameId| nodes_of_name(table, id).iter().any(|n| nodes.contains(n));
    for id in table.face_ids().chain(table.edge_ids()).chain(table.vertex_ids()) {
        if made(id) || read.contains(&id) {
            copy_name(table, id, &mut out)?;
        }
    }
    Ok(out)
}

/// Files the name `id` of `table` in `out`.
fn copy_name(table: &NameTable, id: NameId, out: &mut NameTable) -> Result<(), NameClash> {
    if let Some(name) = table.face_name(id) {
        out.intern(&NewName::Face { id, name: *name })?;
    } else if let Some(name) = table.edge_name(id) {
        out.intern(&NewName::Edge { id, name: *name })?;
    } else if let Some(name) = table.vertex_name(id) {
        out.intern(&NewName::Vertex { id, name: name.clone() })?;
    }
    Ok(())
}

/// What renaming the carried names for a copy gives: the map from old to new names, and the carried names in the
/// copy's form. A name made outside the copy is not in the map: the copied records read it as it is.
pub(crate) struct Renamed {
    /// Old name -> new name.
    pub(crate) map: TopoMap,
    /// The carried names as the copy's own rebuild gives them: a name its copied nodes make made again with them, the
    /// rest as they were.
    pub(crate) names: NameTable,
}

/// Renames the carried names for a copy whose ids were taken through `ids`: a name made by a copied node is made
/// again with the copy's node, from the copy's sources. A name made outside the copy stays as it is.
///
/// Absorptions are not carried: the copy is rebuilt, and its landing reports the merges of the copy's own faces.
///
/// # Errors
///
/// [`NameClash`] when two names made again hash alike.
pub(crate) fn rename_carried(carried: &NameTable, ids: &IdMap) -> Result<Renamed, NameClash> {
    let mut map = TopoMap::default();
    let mut names = NameTable::default();
    let mut done: BTreeSet<NameId> = BTreeSet::new();
    loop {
        let mut progress = false;
        for id in carried.face_ids().chain(carried.edge_ids()).chain(carried.vertex_ids()) {
            if done.contains(&id) {
                continue;
            }
            let Some(made) = rename_one(carried, ids, &Progress { map: &map, done: &done }, id) else {
                continue;
            };
            let new_id = names.intern(&made)?;
            if new_id != id {
                map.insert(NameMove { from: id, to: new_id });
            }
            done.insert(id);
            progress = true;
        }
        if !progress {
            break;
        }
    }
    for id in carried.face_ids().chain(carried.edge_ids()).chain(carried.vertex_ids()) {
        if !done.contains(&id) {
            copy_name(carried, id, &mut names)?;
        }
    }
    Ok(Renamed { map, names })
}

/// The names renamed so far.
struct Progress<'a> {
    map: &'a TopoMap,
    done: &'a BTreeSet<NameId>,
}

impl Progress<'_> {
    /// The new form of a name another name is made from: its new name once renamed; itself when it is not one of the
    /// carried names (nothing to wait for); `None` while it waits for its own rename.
    fn of(&self, carried: &NameTable, name: NameId) -> Option<NameId> {
        if self.done.contains(&name) || carried.kind(name).is_none() { Some(self.map.get(name)) } else { None }
    }
}

/// The name `id` made again for the copy, or `None` while a name it is made from waits for its own rename.
fn rename_one(carried: &NameTable, ids: &IdMap, progress: &Progress<'_>, id: NameId) -> Option<NewName> {
    if let Some(face) = carried.face_name(id) {
        let name = rename_face(carried, ids, progress, face)?;
        return Some(NewName::Face { id: NameId::of_face(&name), name });
    }
    if let Some(edge) = carried.edge_name(id) {
        let low = progress.of(carried, edge.faces.low())?;
        let high = progress.of(carried, edge.faces.high())?;
        let first = match edge.ends.first() {
            Some(end) => Some(progress.of(carried, end)?),
            None => None,
        };
        let second = match edge.ends.second() {
            Some(end) => Some(progress.of(carried, end)?),
            None => None,
        };
        let name =
            EdgeName { faces: FacePair::of([low, high]), ends: EndFaces::of([first, second]), index: edge.index };
        return Some(NewName::Edge { id: NameId::of_edge(&name), name });
    }
    let vertex = carried.vertex_name(id)?;
    let mut edges = Vec::new();
    for edge in vertex.edges() {
        edges.push(progress.of(carried, *edge)?);
    }
    let name = vertex.on(edges);
    Some(NewName::Vertex { id: NameId::of_vertex(&name), name })
}

/// A face name made again for the copy.
fn rename_face(carried: &NameTable, ids: &IdMap, progress: &Progress<'_>, face: &FaceName) -> Option<FaceName> {
    let FaceName { node, role, source, piece, cut } = *face;
    let cut = match cut {
        Some(CutOff { node: cut_node, role: cut_role, source: cut_source, piece: cut_piece, side }) => Some(CutOff {
            node: new_node(ids, cut_node),
            role: cut_role,
            source: rename_source(carried, ids, progress, cut_source)?,
            piece: cut_piece,
            side,
        }),
        None => None,
    };
    let source = rename_source(carried, ids, progress, source)?;
    Some(FaceName { node: new_node(ids, node), role, source, piece, cut })
}

/// The node key of a copied node, or the key itself for a node outside the copy.
fn new_node(ids: &IdMap, key: NodeKey) -> NodeKey {
    ids.get(node_of_key(key)).key()
}

/// The number a face's source item moves to: a curve, a point, a contour or a text of a sketch are keyed alike, and the
/// map keeps a move by kind, so each kind is asked; a number of a document of schema 3 is held by one record (one of
/// schema 2 is set apart on the way up), so one kind answers.
fn source_moved(ids: &IdMap, raw: u64) -> u64 {
    let kinds = [
        ids.get(Id::<EntityRec>::from_raw(raw)).raw(),
        ids.get(Id::<SketchPointRec>::from_raw(raw)).raw(),
        ids.get(Id::<ContourRec>::from_raw(raw)).raw(),
        ids.get(Id::<TextRec>::from_raw(raw)).raw(),
    ];
    kinds.into_iter().find(|moved| *moved != raw).unwrap_or(raw)
}

/// The source of a face name made again for the copy.
fn rename_source(carried: &NameTable, ids: &IdMap, progress: &Progress<'_>, source: NameSource) -> Option<NameSource> {
    Some(match source {
        NameSource::Alone => NameSource::Alone,
        NameSource::Entity { entity } => {
            NameSource::Entity { entity: EntityKey::from_bits(source_moved(ids, entity.bits())) }
        }
        NameSource::Name { name } => NameSource::Name { name: progress.of(carried, name)? },
        NameSource::Index { index } => NameSource::Index { index },
        NameSource::Place { key } => NameSource::Place { key },
    })
}
