//! A subtree of components copied: within one document (a copy of a part), out of it (a part saved to the library)
//! and into another (a library part inserted). One engine for all three, built on [`Record::remap`] and
//! [`Record::rename_topology`], so a copy cannot leave a reference pointing at the original that a list of fields
//! forgot.
//!
//! A copy is taken in two steps. [`clone_subtree`] reads the subtree out of a document as a [`Graft`]: the
//! components, their nodes in timeline order, the sketches, datums and patterns those nodes hold, the connectors,
//! joints, mates, relations and external references that stand wholly inside, the embedded files the copied records
//! read, the colours of the copied parts, and the topological names the copied records stand on, read from the table
//! of names the rebuild derived for the document. A record whose structure reaches outside the subtree (a joint to a
//! part left behind) is not carried. The names its formulas read go with it into another document ([`values`]).
//! [`graft()`] then puts the graft into an assembly inside an edit, with a fresh id
//! for every carried record and the content hash of every name the copied nodes make taken again with the copy's
//! node keys, so the copy's references stand on the names its own rebuild will give.

mod values;

use super::{
    AnyId, AxisRec, BTreeSet, CompPatternRec, ComponentRec, ConnectorRec, ExternalRefRec, Id, IdMap, JointRec, MateRec,
    NameId, Node, PlaneRec, PointRec, Record, RefRole, RefSet, RelationRec, SketchRec, SourceRec, Store, TopoMap,
    held_by,
};
use crate::IdMove;

use qymcad_math::Placement;
use qymcad_phrase::{Phrase, key};

use super::topo::{carried_names, rename_carried};
use crate::records::{Colours, ComponentKind, ConnectorLife, FaceColour, Grounding, NameTable, Visibility};
use crate::{
    AutoName, DocState, DocView, Document, Edit, Evaluation, History, Name, NameKind, NodePlace, OpName, Refusal,
    RefusalPlace, Settle, SpecSource, StructureRefusal, UndoCap, ValueKey,
};
use qymcad_value::ValueSpec;

/// A subtree of components read out of a document, ready to be put into an assembly by [`graft()`]. Self-contained:
/// it can be put into the document it came from or into another.
#[derive(Clone, Debug, PartialEq)]
pub struct Graft {
    root: Id<ComponentRec>,
    components: Vec<ComponentRec>,
    nodes: Vec<Node>,
    sketches: Vec<SketchRec>,
    planes: Vec<PlaneRec>,
    points: Vec<PointRec>,
    axes: Vec<AxisRec>,
    comp_patterns: Vec<CompPatternRec>,
    connectors: Vec<ConnectorRec>,
    joints: Vec<JointRec>,
    mates: Vec<MateRec>,
    relations: Vec<RelationRec>,
    external_refs: Vec<ExternalRefRec>,
    sources: Vec<SourceRec>,
    colours: Colours,
    names: NameTable,
    values: values::CarriedValues,
}

impl Graft {
    /// The top component of the subtree, by its id in the document it was read from.
    #[must_use]
    pub fn root(&self) -> Id<ComponentRec> {
        self.root
    }

    /// The name of the top component, as the document it was read from gave it.
    #[must_use]
    pub fn root_name(&self) -> Option<&Name> {
        self.components.iter().find(|component| component.id == self.root).map(|component| &component.name)
    }
}

/// Where a graft is put, which decides what its references to records outside it mean.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Origin {
    /// Into the document it was read from: a reference outside the subtree (a sketch on a face of another part) keeps
    /// pointing at the same record, as the original's does.
    ThisDocument,
    /// Into another document: a reference outside the subtree points at nothing there, and its reader is red with
    /// the named cause. It is given an id no record of the target holds, so it cannot land on an unrelated record
    /// that happens to have the same number.
    OtherDocument,
}

/// Reads the subtree of `root` out of the document as a [`Graft`]. `names` is the table of topological names the
/// rebuild derived for the document: the copy carries the names its records stand on from there. `evaluation` is the
/// numbers of the document's values: what a formula of the copy reads of a value left outside goes with it.
///
/// # Errors
///
/// [`StructureRefusal::Gone`] when `root` does not exist, [`StructureRefusal::Root`] when it is the root of the
/// document (the root is not copied; its children are), and the refusal of the name table when two carried names
/// clash.
pub fn clone_subtree(
    view: &DocView<'_>,
    root: Id<ComponentRec>,
    names: &NameTable,
    evaluation: &Evaluation,
) -> Result<Graft, Refusal> {
    let top = view.components().get(root).ok_or_else(|| Refusal::gone(AnyId::Component(root)))?;
    if top.parent.is_none() {
        return Err(Refusal::structure(StructureRefusal::Root, AnyId::Component(root)));
    }
    let tree: Vec<_> = view.components().nested(root).into_iter().map(|one| one.component.id).collect();
    let mut graft = candidates(*view, &tree, root);
    prune(&mut graft);
    carry_sources(*view, &mut graft);
    carry_colours(*view, &mut graft);
    graft.values = values::carried_values(values::ReadFrom { view: *view, evaluation }, &graft);
    let nodes: BTreeSet<Id<Node>> = graft.nodes.iter().map(|n| n.id).collect();
    let read = names_read(&graft);
    graft.names = carried_names(names, &nodes, &read).map_err(|clash| Refusal::told(&clash, RefusalPlace::Whole))?;
    Ok(graft)
}

/// Every record that may be carried: the components, their nodes and what the nodes hold, the connectors they own,
/// and every joint, mate, relation and external reference (pruned to the ones standing wholly inside).
fn candidates(view: DocView<'_>, tree: &[Id<ComponentRec>], root: Id<ComponentRec>) -> Graft {
    let inside: BTreeSet<Id<ComponentRec>> = tree.iter().copied().collect();
    let components = tree.iter().filter_map(|c| view.components().get(*c)).cloned().collect();
    let nodes: Vec<Node> = view.timeline().in_order().filter(|n| inside.contains(&n.part)).cloned().collect();
    let held: BTreeSet<AnyId> = nodes.iter().filter_map(|n| held_by(&n.kind)).collect();
    Graft {
        root,
        components,
        nodes,
        sketches: view.sketches().iter().filter(|r| held.contains(&AnyId::Sketch(r.id))).cloned().collect(),
        planes: view.planes().iter().filter(|r| held.contains(&AnyId::Plane(r.id))).cloned().collect(),
        points: view.points().iter().filter(|r| held.contains(&AnyId::Point(r.id))).cloned().collect(),
        axes: view.axes().iter().filter(|r| held.contains(&AnyId::Axis(r.id))).cloned().collect(),
        comp_patterns: view
            .comp_patterns()
            .iter()
            .filter(|r| held.contains(&AnyId::CompPattern(r.id)))
            .cloned()
            .collect(),
        connectors: view.connectors().iter().filter(|c| inside.contains(&c.owner)).cloned().collect(),
        joints: view.joints().iter().cloned().collect(),
        mates: view.mates().iter().cloned().collect(),
        relations: view.relations().iter().cloned().collect(),
        external_refs: view.external_refs().iter().cloned().collect(),
        sources: Vec::new(),
        colours: Colours::default(),
        names: NameTable::default(),
        values: values::CarriedValues::default(),
    }
}

/// The ids of the records a graft carries, the items inside its sketches included.
fn carried_ids(graft: &Graft) -> BTreeSet<AnyId> {
    let mut ids = BTreeSet::new();
    each_carried(graft, &mut |id, _| {
        ids.insert(id);
    });
    ids
}

/// Hands every record a graft carries to `f`, by its id and its references; the items inside its sketches included.
fn each_carried(graft: &Graft, f: &mut dyn FnMut(AnyId, &RefSet)) {
    fn hand<T: Record>(records: &[T], f: &mut dyn FnMut(AnyId, &RefSet)) {
        for record in records {
            let mut refs = RefSet::new();
            record.refs(&mut refs);
            f(T::any(record.id()), &refs);
        }
    }
    fn hand_store<T: Record>(store: &Store<T>, f: &mut dyn FnMut(AnyId, &RefSet)) {
        for record in store.iter() {
            let mut refs = RefSet::new();
            record.refs(&mut refs);
            f(T::any(record.id()), &refs);
        }
    }
    hand(&graft.components, f);
    hand(&graft.nodes, f);
    hand(&graft.sketches, f);
    for sketch in &graft.sketches {
        let SketchRec {
            id: _,
            name: _,
            plane: _,
            frame: _,
            source: _,
            points,
            entities,
            constraints,
            figures,
            patterns,
            texts,
            notes,
            projections,
            offsets,
            contours,
            remembered: _,
        } = sketch;
        hand_store(points, f);
        hand_store(entities, f);
        hand_store(constraints, f);
        hand_store(figures, f);
        hand_store(patterns, f);
        hand_store(texts, f);
        hand_store(notes, f);
        hand_store(projections, f);
        hand_store(offsets, f);
        hand_store(contours, f);
    }
    hand(&graft.planes, f);
    hand(&graft.points, f);
    hand(&graft.axes, f);
    hand(&graft.comp_patterns, f);
    hand(&graft.connectors, f);
    hand(&graft.joints, f);
    hand(&graft.mates, f);
    hand(&graft.relations, f);
    hand(&graft.external_refs, f);
    hand(&graft.sources, f);
}

/// Drops, until nothing more drops, every record whose structure reaches a record the graft does not carry. The
/// root's parent is the one structural reference allowed outside: it is replaced by the assembly the graft is put
/// into.
fn prune(graft: &mut Graft) {
    loop {
        let kept = carried_ids(graft);
        let root = graft.root;
        let whole = |record: AnyId, refs: &RefSet| {
            refs.refs()
                .iter()
                .all(|r| r.role == RefRole::Input || kept.contains(&r.id) || record == AnyId::Component(root))
        };
        let before = kept.len();
        retain(&mut graft.nodes, &whole);
        retain(&mut graft.comp_patterns, &whole);
        retain(&mut graft.connectors, &whole);
        retain(&mut graft.joints, &whole);
        retain(&mut graft.mates, &whole);
        retain(&mut graft.relations, &whole);
        retain(&mut graft.external_refs, &whole);
        // A connector made for one joint or one width mate goes with it: carried without it, it would stand for
        // nothing. A part copied away from a joint to a part left behind carried the joint's connector alone, and the
        // copy was refused as a document its audit refuses.
        let used = standing_on(graft);
        graft.connectors.retain(|c| c.life != ConnectorLife::OfJoint || used.contains(&AnyId::Connector(c.id)));
        let held: BTreeSet<AnyId> = graft.nodes.iter().filter_map(|n| held_by(&n.kind)).collect();
        graft.sketches.retain(|s| held.contains(&AnyId::Sketch(s.id)));
        graft.planes.retain(|p| held.contains(&AnyId::Plane(p.id)));
        graft.points.retain(|p| held.contains(&AnyId::Point(p.id)));
        graft.axes.retain(|a| held.contains(&AnyId::Axis(a.id)));
        graft.comp_patterns.retain(|c| held.contains(&AnyId::CompPattern(c.id)));
        if carried_ids(graft).len() == before {
            break;
        }
    }
}

/// The records the carried joints and mates stand on.
fn standing_on(graft: &Graft) -> BTreeSet<AnyId> {
    let mut used = BTreeSet::new();
    let mut add = |refs: &RefSet| used.extend(refs.refs().iter().map(|r| r.id));
    for joint in &graft.joints {
        let mut refs = RefSet::new();
        joint.refs(&mut refs);
        add(&refs);
    }
    for mate in &graft.mates {
        let mut refs = RefSet::new();
        mate.refs(&mut refs);
        add(&refs);
    }
    used
}

/// Keeps the records `whole` admits.
fn retain<T: Record>(records: &mut Vec<T>, whole: &dyn Fn(AnyId, &RefSet) -> bool) {
    records.retain(|record| {
        let mut refs = RefSet::new();
        record.refs(&mut refs);
        whole(T::any(record.id()), &refs)
    });
}

/// Carries the embedded files the carried records read.
fn carry_sources(view: DocView<'_>, graft: &mut Graft) {
    let mut read = BTreeSet::new();
    each_carried(graft, &mut |_, refs| {
        for id in refs.ids() {
            if let AnyId::Source(source) = id {
                read.insert(source);
            }
        }
    });
    graft.sources = read.into_iter().filter_map(|s| view.sources().get(s)).cloned().collect();
}

/// Carries the colours of the carried components.
fn carry_colours(view: DocView<'_>, graft: &mut Graft) {
    let colours = view.colours();
    for component in &graft.components {
        let id = component.id;
        if let Some(rgb) = colours.parts.get(&id) {
            graft.colours.parts.insert(id, *rgb);
        }
        if let Some(faces) = colours.faces.get(&id) {
            graft.colours.faces.insert(id, faces.clone());
        }
        if let Some(triangles) = colours.triangles.get(&id) {
            graft.colours.triangles.insert(id, triangles.clone());
        }
    }
}

/// Every topological name the carried records and colours read.
fn names_read(graft: &Graft) -> BTreeSet<NameId> {
    let mut read = BTreeSet::new();
    each_carried(graft, &mut |_, refs| read.extend(refs.names().iter().copied()));
    for faces in graft.colours.faces.values() {
        read.extend(faces.iter().map(|f| f.face));
    }
    read
}

/// Puts a graft into the assembly `into` inside an edit: every carried record gets a fresh id, every name the copied
/// nodes make is hashed again with the copy's node keys, the references of the copied records move onto both, and the
/// top component's parent becomes `into`. Returns the id of the copied top component and the carried names in the
/// copy's form ([`Grafted`]): the rebuild of the copied nodes gives them, under the same hashes.
///
/// Into another document the names its formulas read are put in too, a name taken there numbered.
///
/// The nodes go in at the rollback bar, in their order. The bodies are not copied: the rebuild builds them from the
/// copied nodes.
///
/// # Errors
///
/// [`StructureRefusal::Gone`] when `into` does not exist, [`StructureRefusal::PartTarget`] when it is a part (a part
/// holds no components).
pub fn graft(
    edit: &mut Edit<'_>,
    mut piece: Graft,
    into: Id<ComponentRec>,
    origin: Origin,
) -> Result<Grafted, Refusal> {
    let target = edit.view().components().get(into).map(|c| c.kind);
    match target {
        None => return Err(Refusal::gone(AnyId::Component(into))),
        Some(ComponentKind::Part) => {
            return Err(Refusal::structure(StructureRefusal::PartTarget, AnyId::Component(into)));
        }
        Some(ComponentKind::Assembly) => {}
    }
    let map = fresh_ids(edit, &piece, origin);
    let renamed = rename_carried(&piece.names, &map).map_err(|clash| Refusal::told(&clash, RefusalPlace::Whole))?;
    let root = map.get(piece.root);
    each_carried_mut(&mut piece, &mut |r| r.apply(&map, &renamed.map));
    piece.colours = colours_moved(core::mem::take(&mut piece.colours), &map);
    for component in &mut piece.components {
        if component.id == root {
            component.parent = Some(into);
        }
    }
    if origin == Origin::OtherDocument {
        values::rename_taken(edit.view().as_view(), &mut piece);
        values::put_values(edit, core::mem::take(&mut piece.values), &map)?;
    }
    put(edit, piece, &renamed.map)?;
    Ok(Grafted { root, names: renamed.names, moved: map })
}

/// A graft put into a document.
#[derive(Clone, Debug)]
pub struct Grafted {
    /// The copied top component.
    pub root: Id<ComponentRec>,
    /// The topological names the copied records read, as the copy's own rebuild gives them.
    pub names: NameTable,
    /// The id each record copied took: what a record of the source stands for in the copy. A record left out of the
    /// copy keeps its own id here, so an answer is checked to belong to the copy.
    pub moved: IdMap,
}

/// A subtree saved as a document of its own: the document, and the topological names its records read, as its own
/// rebuild gives them - what a library part keeps, so the copy put in elsewhere reads its faces by name.
#[derive(Clone, Debug)]
pub struct Subproject {
    /// The document.
    pub doc: Document,
    /// The names.
    pub names: NameTable,
}

/// A carried record to move onto its new ids and names.
trait Moved {
    /// Takes the record's ids through `ids` and its names through `names`.
    fn apply(&mut self, ids: &IdMap, names: &TopoMap);
}

impl<T: Record> Moved for T {
    fn apply(&mut self, ids: &IdMap, names: &TopoMap) {
        self.remap(ids);
        self.rename_topology(names);
    }
}

/// Hands every top-level record of a graft to `f` to be changed. The items inside a sketch move with their sketch.
fn each_carried_mut(graft: &mut Graft, f: &mut dyn FnMut(&mut dyn Moved)) {
    fn hand<T: Record>(records: &mut [T], f: &mut dyn FnMut(&mut dyn Moved)) {
        for record in records {
            f(record);
        }
    }
    hand(&mut graft.components, f);
    hand(&mut graft.nodes, f);
    hand(&mut graft.sketches, f);
    hand(&mut graft.planes, f);
    hand(&mut graft.points, f);
    hand(&mut graft.axes, f);
    hand(&mut graft.comp_patterns, f);
    hand(&mut graft.connectors, f);
    hand(&mut graft.joints, f);
    hand(&mut graft.mates, f);
    hand(&mut graft.relations, f);
    hand(&mut graft.external_refs, f);
    hand(&mut graft.sources, f);
}

/// A fresh id for every record the graft carries; for a graft from another document, also for every id its records
/// refer to outside it, so such a reference points at nothing rather than at an unrelated record.
fn fresh_ids(edit: &mut Edit<'_>, graft: &Graft, origin: Origin) -> IdMap {
    let carried = carried_ids(graft);
    let mut map = IdMap::default();
    for id in &carried {
        fresh(edit, &mut map, *id);
    }
    if origin == Origin::OtherDocument {
        let mut outside = BTreeSet::new();
        each_carried(graft, &mut |_, refs| {
            outside.extend(refs.ids().filter(|id| !carried.contains(id)));
        });
        for id in outside {
            fresh(edit, &mut map, id);
        }
    }
    map
}

/// Maps `id` to a fresh id of its kind.
fn fresh(edit: &mut Edit<'_>, map: &mut IdMap, id: AnyId) {
    match id {
        AnyId::Param(i) => map.insert(IdMove { from: i, to: edit.new_id() }),
        AnyId::Sketch(i) => map.insert(IdMove { from: i, to: edit.new_id() }),
        AnyId::SketchPoint(i) => map.insert(IdMove { from: i, to: edit.new_id() }),
        AnyId::Entity(i) => map.insert(IdMove { from: i, to: edit.new_id() }),
        AnyId::Constraint(i) => map.insert(IdMove { from: i, to: edit.new_id() }),
        AnyId::Figure(i) => map.insert(IdMove { from: i, to: edit.new_id() }),
        AnyId::Pattern(i) => map.insert(IdMove { from: i, to: edit.new_id() }),
        AnyId::Text(i) => map.insert(IdMove { from: i, to: edit.new_id() }),
        AnyId::Note(i) => map.insert(IdMove { from: i, to: edit.new_id() }),
        AnyId::Projection(i) => map.insert(IdMove { from: i, to: edit.new_id() }),
        AnyId::Offset(i) => map.insert(IdMove { from: i, to: edit.new_id() }),
        AnyId::Contour(i) => map.insert(IdMove { from: i, to: edit.new_id() }),
        AnyId::Node(i) => map.insert(IdMove { from: i, to: edit.new_id() }),
        AnyId::Plane(i) => map.insert(IdMove { from: i, to: edit.new_id() }),
        AnyId::Point(i) => map.insert(IdMove { from: i, to: edit.new_id() }),
        AnyId::Axis(i) => map.insert(IdMove { from: i, to: edit.new_id() }),
        AnyId::Component(i) => map.insert(IdMove { from: i, to: edit.new_id() }),
        AnyId::Connector(i) => map.insert(IdMove { from: i, to: edit.new_id() }),
        AnyId::Joint(i) => map.insert(IdMove { from: i, to: edit.new_id() }),
        AnyId::Mate(i) => map.insert(IdMove { from: i, to: edit.new_id() }),
        AnyId::Relation(i) => map.insert(IdMove { from: i, to: edit.new_id() }),
        AnyId::CompPattern(i) => map.insert(IdMove { from: i, to: edit.new_id() }),
        AnyId::ExternalRef(i) => map.insert(IdMove { from: i, to: edit.new_id() }),
        AnyId::Source(i) => map.insert(IdMove { from: i, to: edit.new_id() }),
        AnyId::FreeContour(i) => map.insert(IdMove { from: i, to: edit.new_id() }),
    }
}

/// Writes the moved records of a graft into the edit: the files, the components parents first, the sketches, datums
/// and patterns the nodes hold, the nodes in their order at the bar, then what stands between components.
fn put(edit: &mut Edit<'_>, graft: Graft, names: &TopoMap) -> Result<(), Refusal> {
    let Graft {
        root: _,
        components,
        nodes,
        sketches,
        planes,
        points,
        axes,
        comp_patterns,
        connectors,
        joints,
        mates,
        relations,
        external_refs,
        sources,
        colours,
        names: _,
        values: _,
    } = graft;
    insert_all(edit.sources(), sources)?;
    for record in components {
        edit.components().insert(record)?;
    }
    insert_all(edit.sketches(), sketches)?;
    insert_all(edit.planes(), planes)?;
    insert_all(edit.points(), points)?;
    insert_all(edit.axes(), axes)?;
    insert_all(edit.comp_patterns(), comp_patterns)?;
    for record in nodes {
        edit.timeline().insert(record, NodePlace::AtBar)?;
    }
    insert_all(edit.connectors(), connectors)?;
    insert_all(edit.joints(), joints)?;
    insert_all(edit.mates(), mates)?;
    insert_all(edit.relations(), relations)?;
    insert_all(edit.external_refs(), external_refs)?;
    put_colours(edit, colours, names);
    Ok(())
}

/// Every record of `records` inserted into `store`, in order; the first id already taken refuses the graft.
fn insert_all<T: crate::edit::Stored>(
    mut store: crate::edit::StoreEdit<'_, T>,
    records: impl IntoIterator<Item = T>,
) -> Result<(), Refusal> {
    for record in records {
        store.insert(record)?;
    }
    Ok(())
}

/// The colours of the carried components keyed by the ids `map` gives them. Reported behaviour: a part saved as a
/// subproject kept its colour under the id it had in the document it came from, and the subproject was refused as
/// naming a component it does not hold.
fn colours_moved(colours: Colours, map: &IdMap) -> Colours {
    let Colours { parts, faces, triangles } = colours;
    Colours {
        parts: parts.into_iter().map(|(id, rgb)| (map.get(id), rgb)).collect(),
        faces: faces.into_iter().map(|(id, list)| (map.get(id), list)).collect(),
        triangles: triangles.into_iter().map(|(id, painted)| (map.get(id), painted)).collect(),
    }
}

/// Writes the colours of a graft, already keyed by the copied components, with the face names moved onto the copy's.
fn put_colours(edit: &mut Edit<'_>, colours: Colours, names: &TopoMap) {
    let Colours { parts, faces, triangles } = colours;
    let into = edit.colours();
    into.parts.extend(parts);
    for (component, list) in faces {
        let moved = list.into_iter().map(|f| FaceColour { face: names.get(f.face), colour: f.colour }).collect();
        into.faces.insert(component, moved);
    }
    into.triangles.extend(triangles);
}

/// The settle of the run that builds a subproject: nothing to settle. The copied records were settled in the document
/// they were read from, and a copy changes no value, count or sketch; the commit evaluates the values as it does for
/// every run, against the specs the caller declares.
struct AsCopied<'s> {
    specs: &'s dyn SpecSource,
}

impl SpecSource for AsCopied<'_> {
    fn spec(&self, view: DocView<'_>, key: &ValueKey) -> ValueSpec {
        self.specs.spec(view, key)
    }
}

impl Settle for AsCopied<'_> {
    fn settle(&self, _edit: &mut Edit<'_>) -> Result<(), Refusal> {
        Ok(())
    }
}

/// The subtree of `component` as a document of its own: its root assembly holds a copy of the subtree. What a part
/// saved to the library is. References that lead outside the subtree point at nothing in the new document, and their
/// readers are red there with the named cause. `names` is the table of topological names the rebuild derived for the
/// document read from, `specs` what the new document's values are judged by. The new document is built by one run of
/// its own history, so it passes the same commit (and, in a debug build, the same audit) as any edit. It comes with
/// the names its records read in its own form ([`Subproject`]).
///
/// # Errors
///
/// The refusals of [`clone_subtree`] and [`graft()`].
pub fn subproject_of(
    state: &DocState,
    component: Id<ComponentRec>,
    names: &NameTable,
    specs: &dyn SpecSource,
) -> Result<Subproject, Refusal> {
    let piece = clone_subtree(&state.view(), component, names, &state.evaluation)?;
    let root_id = Id::from_raw(1);
    let root = ComponentRec {
        id: root_id,
        name: Name::Auto(AutoName { kind: NameKind::Assembly, ordinal: 1 }),
        kind: ComponentKind::Assembly,
        parent: None,
        order: 0,
        placement: Placement::IDENTITY,
        visibility: Visibility::Shown,
        grounding: Grounding::Grounded,
        context_hidden: crate::HiddenInContext::default(),
    };
    let settle = AsCopied { specs };
    let mut history = History::new(Document::new(root)?, UndoCap::FACTORY, specs);
    let mut waiting = Some(piece);
    let mut carried = NameTable::default();
    let name = OpName::new(Phrase::new(key!("op-save-subtree")));
    history.run(name, &settle, &mut |edit| match waiting.take() {
        Some(piece) => graft(edit, piece, root_id, Origin::OtherDocument).map(|grafted| carried = grafted.names),
        None => Err(Refusal::gone(AnyId::Component(component))),
    })?;
    Ok(Subproject { doc: Document::clone(&history.head().doc), names: carried })
}
