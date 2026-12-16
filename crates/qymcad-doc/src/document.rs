//! The document: what the person authored, and the one read view of it.
//!
//! Every field of [`Document`] is private. Outside this crate a document is reached only through a [`DocView`], which
//! hands out `&` references, so a panel, a tool, a pick, the rebuild or a file writer holding a view cannot write. The
//! only `&mut Document` of the program is the draft inside an [`crate::Edit`], which only [`crate::History`] opens.
//!
//! The stores are [`Store`]s shared between revisions through `Arc`; the other parts that may grow large (the
//! timeline order, the colours, the names of values) are behind `Arc` too, so a clone
//! of a document for an undo step costs a handful of reference counts, and an edit copies only what it touches.
//!
//! Nothing derived lives here: meshes, solved placements, evaluated values, rebuild errors, the active component and
//! the selection belong to their owners, so an undo step, the dirty key and a saved file hold only what the person made.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use qymcad_value::Ident;

use crate::records::{
    AxisRec, Colours, CompPatternRec, ComponentKind, ComponentRec, ConnectorRec, ExternalRefRec, FreeContourRec,
    JointRec, MateRec, Node, ParamRec, PartBar, PlaneRec, PointRec, RelationRec, RollbackBar, SketchRec, SourceRec,
};
use crate::{AnyId, BodyMarks, Id, Refusal, Sections, Store, StructureRefusal, ValueKey};

mod around;
mod build_order;
mod nested;
mod view;

pub use around::{Around, AroundHow};
pub use build_order::{BodyPlace, BuildOrder};
pub use nested::NestedComponent;
pub use view::*;

/// The units the document is written in: a property of the drawing, not of any one operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Units {
    /// Millimetres.
    Millimetre,
    /// Inches.
    Inch,
}

/// The settings that belong to the document (they travel with the file): the units. How finely bodies are drawn is a
/// drawing setting of the program, not of the document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DocSettings {
    /// The units.
    pub units: Units,
}

impl DocSettings {
    /// The settings of a new document: millimetres.
    pub const FACTORY: DocSettings = DocSettings { units: Units::Millimetre };
}

/// When a document was started: seconds since the Unix epoch, UTC. Set by the operation that makes the document,
/// never by a save: when a document was started is a fact, not a property of the latest write.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CreatedAt {
    /// Seconds since 1970-01-01T00:00:00Z.
    pub unix_seconds: i64,
}

/// The properties of a document the person writes. Free text on purpose: one person's version is `1.2`, another's
/// `rev. B`, and an imposed format would only be worked around in the comment. Which build wrote a file is not here:
/// it is a stamp of the file, passed to the writer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DocMeta {
    /// The title.
    pub title: String,
    /// The author.
    pub author: String,
    /// The person's own version mark.
    pub version: String,
    /// A comment.
    pub comment: String,
    /// When the document was started; `None` for a document made before the program recorded it.
    pub created: Option<CreatedAt>,
}

/// The names given to values other than parameters (a parameter is named by its own record): a dimension called `w`,
/// an extrusion distance called `depth`. One name names one value; formulas read values by these names. They are kept
/// in the order they were given, as the released table of parameters listed them: a rename keeps its place, a name
/// taken off leaves the others where they stood.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Names {
    given: Vec<NameGiven>,
}

/// One name given to a value, as the document and its file keep it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NameGiven {
    /// The name.
    pub name: Ident,
    /// The value it names.
    pub key: ValueKey,
}

/// One entry of [`Names`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NamedValue<'a> {
    /// The name.
    pub name: &'a Ident,
    /// The value it names.
    pub key: &'a ValueKey,
}

impl Names {
    /// The value a name names.
    #[must_use]
    pub fn key_of(&self, name: &Ident) -> Option<&ValueKey> {
        self.given.iter().find(|given| given.name == *name).map(|given| &given.key)
    }

    /// The name of a value, if it has one.
    #[must_use]
    pub fn name_of(&self, key: &ValueKey) -> Option<&Ident> {
        self.given.iter().find(|given| given.key == *key).map(|given| &given.name)
    }

    /// Every name, in the order the names were given.
    pub fn all(&self) -> impl Iterator<Item = NamedValue<'_>> {
        self.given.iter().map(|given| NamedValue { name: &given.name, key: &given.key })
    }

    /// The names as a file keeps them, in the order they were given.
    #[must_use]
    pub fn given(&self) -> &[NameGiven] {
        &self.given
    }

    /// The number of names.
    #[must_use]
    pub fn len(&self) -> usize {
        self.given.len()
    }

    /// Whether no value is named.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.given.is_empty()
    }

    /// Gives `name` to `key`, after the names given before it; a name already given names `key` in its old place.
    /// Answers the value the name named before. Only the value doors and the file reader call it: the doors check the
    /// name against parameters and other names first.
    pub(crate) fn give(&mut self, name: Ident, key: ValueKey) -> Option<ValueKey> {
        if let Some(given) = self.given.iter_mut().find(|given| given.name == name) {
            return Some(std::mem::replace(&mut given.key, key));
        }
        self.given.push(NameGiven { name, key });
        None
    }

    /// Renames the name `from` to `to` in its place; answers the value it names, `None` when no value holds `from`.
    pub(crate) fn rename(&mut self, from: &Ident, to: Ident) -> Option<ValueKey> {
        let given = self.given.iter_mut().find(|given| given.name == *from)?;
        given.name = to;
        Some(given.key.clone())
    }

    /// Takes a name away; answers the value it named. The delete of a record that holds a named value takes the name
    /// off in the same edit (reached through [`crate::Edit::names`]), so no name is left naming a value that is gone;
    /// a formula reading it turns faulty, visible in [`crate::Evaluation::faults`].
    pub fn take(&mut self, name: &Ident) -> Option<ValueKey> {
        let at = self.given.iter().position(|given| given.name == *name)?;
        Some(self.given.remove(at).key)
    }
}

/// The timeline: the nodes, their order and the rollback bar of every part. The order is a list of ids beside the
/// store, so a reorder moves ids and never copies a node. A part with no bar kept has its bar at the end; a bar is kept
/// only for a part that holds nodes, and a bar after a node names a node of its part.
#[derive(Clone, Debug)]
pub struct Timeline {
    pub(crate) order: Arc<Vec<Id<Node>>>,
    pub(crate) nodes: Store<Node>,
    pub(crate) bars: BTreeMap<Id<ComponentRec>, RollbackBar>,
}

impl Timeline {
    /// A timeline from its parts. The order lists every node of the store once; the audit checks it.
    pub(crate) fn new(
        order: Vec<Id<Node>>,
        nodes: Store<Node>,
        bars: BTreeMap<Id<ComponentRec>, RollbackBar>,
    ) -> Timeline {
        Timeline { order: Arc::new(order), nodes, bars }
    }

    /// The node ids in building order.
    #[must_use]
    pub fn order(&self) -> &[Id<Node>] {
        &self.order
    }

    /// The nodes by id.
    #[must_use]
    pub fn nodes(&self) -> &Store<Node> {
        &self.nodes
    }

    /// One node.
    #[must_use]
    pub fn node(&self, id: Id<Node>) -> Option<&Node> {
        self.nodes.get(id)
    }

    /// The nodes in building order.
    pub fn in_order(&self) -> impl Iterator<Item = &Node> {
        self.order.iter().filter_map(|id| self.nodes.get(*id))
    }

    /// Whether `part` holds a node that makes a body: what a pattern, a mirror or a tool of a body has to copy or work.
    #[must_use]
    pub fn builds_body(&self, part: Id<ComponentRec>) -> bool {
        self.in_order().any(|node| node.part == part && node.kind.code().makes_body())
    }

    /// The node that makes `part` a clone of another part ([`crate::FeatureKind::Instance`]), when it is one.
    #[must_use]
    pub fn instance_of(&self, part: Id<ComponentRec>) -> Option<&Node> {
        self.in_order().find(|node| node.part == part && matches!(node.kind, crate::FeatureKind::Instance(_)))
    }

    /// THE ORDER OF BUILDING of the bodies the nodes make ([`BuildOrder`]): what a list of bodies is sorted by, the
    /// tree's rows, the name a body carries on, the earliest body a node consumed.
    #[must_use]
    pub fn build_order(&self) -> BuildOrder {
        BuildOrder::of_nodes(&self.order)
    }

    /// Where a node stands in the order, from 0.
    #[must_use]
    pub fn position(&self, id: Id<Node>) -> Option<usize> {
        self.order.iter().position(|n| *n == id)
    }

    /// Where the rollback bar of `part` stands: at the end for a part rolled back nowhere.
    #[must_use]
    pub fn bar(&self, part: Id<ComponentRec>) -> RollbackBar {
        self.bars.get(&part).copied().unwrap_or(RollbackBar::AtEnd)
    }

    /// The bars of the parts rolled back: every bar that does not stand at the end.
    pub fn bars(&self) -> impl Iterator<Item = PartBar> + '_ {
        self.bars.iter().map(|(part, bar)| PartBar { part: *part, bar: *bar })
    }

    /// Whether the node `node` stands out of the history - a sketch or a datum ([`crate::FeatureCode::out_of_history`]):
    /// no step an order refuses, never standing under the bar; `false` for a node the timeline does not hold.
    #[must_use]
    pub fn out_of_history(&self, node: Id<Node>) -> bool {
        self.node(node).is_some_and(|held| held.kind.code().out_of_history())
    }

    /// Where the bar of `part` stands in the order, from 0: where a node of the part put in at the bar lands, and the
    /// first place past it - before the first node of the part with the bar at its start (the end for a part of no
    /// node).
    #[must_use]
    pub fn bar_position(&self, part: Id<ComponentRec>) -> usize {
        bar_place(&self.order, &self.nodes, PartBar { part, bar: self.bar(part) })
    }

    /// Whether the node `id` stands past the rollback bar of its part: below it in the order; `false` for a node the
    /// timeline does not hold. The bars of other parts do not touch it.
    #[must_use]
    pub fn past_bar(&self, id: Id<Node>) -> bool {
        let Some(node) = self.node(id) else { return false };
        match self.bar(node.part) {
            RollbackBar::AtStart => true,
            RollbackBar::After(held) => {
                self.position(held).is_some_and(|bar| self.position(id).is_some_and(|at| at > bar))
            }
            RollbackBar::AtEnd => false,
        }
    }

    /// WHETHER THE ROLLBACK BAR PUTS THE NODE `id` ASIDE: it stands past the bar and stands in the history - a sketch
    /// and a datum past the bar stand ([`crate::FeatureCode::out_of_history`]). THE door of "not built for the bar" for
    /// the tree, the scene and the selection.
    #[must_use]
    pub fn put_aside(&self, id: Id<Node>) -> bool {
        self.past_bar(id) && self.node(id).is_some_and(|node| !node.kind.code().out_of_history())
    }

    /// THE NODES THE ROLLBACK BARS PUT ASIDE, read as `bars` says, in one walk of the order: each node of the history
    /// standing past the bar of its part ([`Timeline::put_aside`], one node at a time) - with the bars as set, at the
    /// end (none), or as one bar right after a node over every part (what a node put in after it reads). A sketch and a
    /// datum are never put aside ([`crate::FeatureCode::out_of_history`]).
    #[must_use]
    pub fn put_aside_by(&self, bars: BarsAt) -> std::collections::BTreeSet<Id<Node>> {
        let mut past_parts: std::collections::BTreeSet<Id<ComponentRec>> = match bars {
            BarsAt::AsSet => self.bars().filter(|bar| bar.bar == RollbackBar::AtStart).map(|bar| bar.part).collect(),
            BarsAt::AtEnd | BarsAt::After(_) => std::collections::BTreeSet::new(),
        };
        let mut past_every = false;
        let mut aside = std::collections::BTreeSet::new();
        for node in self.in_order() {
            if (past_every || past_parts.contains(&node.part)) && !node.kind.code().out_of_history() {
                aside.insert(node.id);
            }
            match bars {
                BarsAt::AsSet if self.bar(node.part) == RollbackBar::After(node.id) => {
                    past_parts.insert(node.part);
                }
                BarsAt::After(held) if held == node.id => past_every = true,
                BarsAt::AsSet | BarsAt::After(_) | BarsAt::AtEnd => {}
            }
        }
        aside
    }

    /// The number of nodes.
    #[must_use]
    pub fn len(&self) -> usize {
        self.order.len()
    }

    /// Whether the timeline has no node.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }
}

/// WHERE THE BAR `bar` STANDS IN `order`, from 0: right below the node it stands after, before the first node of its
/// part with the bar at the start (the end for a part of no node), the end with the bar at the end. The one rule of the
/// place of a bar, for the timeline and for a move worked out on a copy of its order.
pub(crate) fn bar_place(order: &[Id<Node>], nodes: &Store<Node>, bar: PartBar) -> usize {
    match bar.bar {
        RollbackBar::AtStart => {
            order.iter().position(|id| nodes.get(*id).is_some_and(|node| node.part == bar.part)).unwrap_or(order.len())
        }
        RollbackBar::After(held) => order.iter().position(|id| *id == held).map_or(order.len(), |p| p + 1),
        RollbackBar::AtEnd => order.len(),
    }
}

/// THE BAR `bar` STOOD AMONG THE OPERATIONS: a bar asked after a node the bar puts nothing aside of - a sketch, a
/// datum ([`crate::FeatureCode::out_of_history`]) - stands after the nearest node of its part at or above it the bar
/// does put aside, at the start of the part when none is; any other bar stays. A sketch and a datum are no step of the
/// history: the bar never stands on one, so a sketch moved never carries it. `node` reads a node of `order` by its id.
/// The one rule, for every write of a bar and for a file read.
pub(crate) fn among_operations<'n>(
    order: &[Id<Node>],
    node: impl Fn(Id<Node>) -> Option<&'n Node>,
    bar: PartBar,
) -> RollbackBar {
    let RollbackBar::After(named) = bar.bar else { return bar.bar };
    let Some(at) = order.iter().position(|id| *id == named) else { return bar.bar };
    let operation =
        |id: &Id<Node>| node(*id).is_some_and(|held| held.part == bar.part && !held.kind.code().out_of_history());
    order.iter().take(at + 1).rev().copied().find(operation).map_or(RollbackBar::AtStart, RollbackBar::After)
}

/// The components and the root among them. The tree is kept acyclic by [`crate::ComponentEdit`], the only writer.
#[derive(Clone, Debug)]
pub struct ComponentTree {
    pub(crate) store: Store<ComponentRec>,
    pub(crate) root: Id<ComponentRec>,
}

impl ComponentTree {
    /// A tree from its parts. The root is in the store; the audit checks it.
    pub(crate) fn new(store: Store<ComponentRec>, root: Id<ComponentRec>) -> ComponentTree {
        ComponentTree { store, root }
    }

    /// The root assembly.
    #[must_use]
    pub fn root(&self) -> Id<ComponentRec> {
        self.root
    }

    /// Every component by id.
    #[must_use]
    pub fn store(&self) -> &Store<ComponentRec> {
        &self.store
    }

    /// One component.
    #[must_use]
    pub fn get(&self, id: Id<ComponentRec>) -> Option<&ComponentRec> {
        self.store.get(id)
    }

    /// The components standing directly in `parent`, in their order among siblings ([`ComponentRec::order`]), id
    /// order among siblings with one number.
    pub fn children(&self, parent: Id<ComponentRec>) -> impl Iterator<Item = &ComponentRec> {
        let mut children: Vec<&ComponentRec> = self.store.iter().filter(|c| c.parent == Some(parent)).collect();
        children.sort_by_key(|child| nested::SiblingPlace::of(child));
        children.into_iter()
    }

    /// Whether the inner component of `nest` is the outer one or stands inside it, at any depth.
    #[must_use]
    pub fn within(&self, nest: Nest) -> bool {
        self.ancestry(nest.inner).contains(&nest.outer)
    }

    /// How many assemblies `item` stands in, up to the root: 0 for the root. Components removed deepest first and
    /// placed parents first are sorted by it.
    #[must_use]
    pub fn depth(&self, item: Id<ComponentRec>) -> usize {
        self.ancestry(item).len().saturating_sub(1)
    }

    /// `item` and the assemblies it stands in, up to the root, nearest first. The walk is bounded by the number of
    /// components, so a damaged tree read from a file cannot make it loop.
    #[must_use]
    pub fn ancestry(&self, item: Id<ComponentRec>) -> Vec<Id<ComponentRec>> {
        let mut chain = Vec::new();
        let mut at = Some(item);
        while let Some(id) = at {
            if chain.len() > self.store.len() {
                break;
            }
            chain.push(id);
            at = self.store.get(id).and_then(|c| c.parent);
        }
        chain
    }
}

/// A component and a component it may stand in ([`ComponentTree::within`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Nest {
    /// The component asked about.
    pub inner: Id<ComponentRec>,
    /// The component it may stand in.
    pub outer: Id<ComponentRec>,
}

/// What a person authored. Fields private: read through [`DocView`], written through [`crate::Edit`].
#[derive(Clone, Debug)]
pub struct Document {
    meta: DocMeta,
    settings: DocSettings,
    params: Store<ParamRec>,
    names: Arc<Names>,
    sketches: Store<SketchRec>,
    timeline: Timeline,
    planes: Store<PlaneRec>,
    points: Store<PointRec>,
    axes: Store<AxisRec>,
    components: ComponentTree,
    connectors: Store<ConnectorRec>,
    joints: Store<JointRec>,
    mates: Store<MateRec>,
    relations: Store<RelationRec>,
    comp_patterns: Store<CompPatternRec>,
    external_refs: Store<ExternalRefRec>,
    sources: Store<SourceRec>,
    free_contours: Store<FreeContourRec>,
    colours: Arc<Colours>,
    body_marks: Arc<BodyMarks>,
    sections: Arc<Sections>,
}

/// The owned parts of a document, for the file reader and the constructor: the one place a [`Document`] is built from
/// pieces.
pub(crate) struct DocParts {
    pub(crate) meta: DocMeta,
    pub(crate) settings: DocSettings,
    pub(crate) params: Store<ParamRec>,
    pub(crate) names: Names,
    pub(crate) sketches: Store<SketchRec>,
    pub(crate) timeline: Timeline,
    pub(crate) planes: Store<PlaneRec>,
    pub(crate) points: Store<PointRec>,
    pub(crate) axes: Store<AxisRec>,
    pub(crate) components: ComponentTree,
    pub(crate) connectors: Store<ConnectorRec>,
    pub(crate) joints: Store<JointRec>,
    pub(crate) mates: Store<MateRec>,
    pub(crate) relations: Store<RelationRec>,
    pub(crate) comp_patterns: Store<CompPatternRec>,
    pub(crate) external_refs: Store<ExternalRefRec>,
    pub(crate) sources: Store<SourceRec>,
    pub(crate) free_contours: Store<FreeContourRec>,
    pub(crate) colours: Colours,
    pub(crate) body_marks: BodyMarks,
    pub(crate) sections: Sections,
}

/// Every field of a document by `&`, for the key: destructured there field by field, so a field added to
/// [`Document`] does not compile until the key has decided it.
pub(crate) struct DocFields<'a> {
    pub(crate) meta: &'a DocMeta,
    pub(crate) settings: &'a DocSettings,
    pub(crate) params: &'a Store<ParamRec>,
    pub(crate) names: &'a Arc<Names>,
    pub(crate) sketches: &'a Store<SketchRec>,
    pub(crate) timeline: &'a Timeline,
    pub(crate) planes: &'a Store<PlaneRec>,
    pub(crate) points: &'a Store<PointRec>,
    pub(crate) axes: &'a Store<AxisRec>,
    pub(crate) components: &'a ComponentTree,
    pub(crate) connectors: &'a Store<ConnectorRec>,
    pub(crate) joints: &'a Store<JointRec>,
    pub(crate) mates: &'a Store<MateRec>,
    pub(crate) relations: &'a Store<RelationRec>,
    pub(crate) comp_patterns: &'a Store<CompPatternRec>,
    pub(crate) external_refs: &'a Store<ExternalRefRec>,
    pub(crate) sources: &'a Store<SourceRec>,
    pub(crate) free_contours: &'a Store<FreeContourRec>,
    pub(crate) colours: &'a Arc<Colours>,
    pub(crate) body_marks: &'a Arc<BodyMarks>,
    pub(crate) sections: &'a Arc<Sections>,
}

/// Every field of a draft by `&mut`, split so an edit hands out one store while it marks another as touched.
pub(crate) struct DocFieldsMut<'a> {
    pub(crate) meta: &'a mut DocMeta,
    pub(crate) settings: &'a mut DocSettings,
    pub(crate) params: &'a mut Store<ParamRec>,
    pub(crate) names: &'a mut Arc<Names>,
    pub(crate) sketches: &'a mut Store<SketchRec>,
    pub(crate) timeline: &'a mut Timeline,
    pub(crate) planes: &'a mut Store<PlaneRec>,
    pub(crate) points: &'a mut Store<PointRec>,
    pub(crate) axes: &'a mut Store<AxisRec>,
    pub(crate) components: &'a mut ComponentTree,
    pub(crate) connectors: &'a mut Store<ConnectorRec>,
    pub(crate) joints: &'a mut Store<JointRec>,
    pub(crate) mates: &'a mut Store<MateRec>,
    pub(crate) relations: &'a mut Store<RelationRec>,
    pub(crate) comp_patterns: &'a mut Store<CompPatternRec>,
    pub(crate) external_refs: &'a mut Store<ExternalRefRec>,
    pub(crate) sources: &'a mut Store<SourceRec>,
    pub(crate) free_contours: &'a mut Store<FreeContourRec>,
    pub(crate) colours: &'a mut Arc<Colours>,
    pub(crate) body_marks: &'a mut Arc<BodyMarks>,
    pub(crate) sections: &'a mut Arc<Sections>,
}

impl Document {
    /// An empty document: the root assembly and nothing else, in millimetres at normal quality.
    ///
    /// # Errors
    ///
    /// [`StructureRefusal::Root`] when `root` has a parent, [`StructureRefusal::PartTarget`] when it is a part: the root
    /// of a document is the one component without a parent, and it is an assembly.
    pub fn new(root: ComponentRec) -> Result<Document, Refusal> {
        if root.parent.is_some() {
            return Err(Refusal::structure(StructureRefusal::Root, AnyId::Component(root.id)));
        }
        if root.kind == ComponentKind::Part {
            return Err(Refusal::structure(StructureRefusal::PartTarget, AnyId::Component(root.id)));
        }
        let root_id = root.id;
        let mut store = Store::default();
        store.map_mut().insert(root_id, root);
        Ok(Document::from_parts(DocParts {
            meta: DocMeta::default(),
            settings: DocSettings::FACTORY,
            params: Store::default(),
            names: Names::default(),
            sketches: Store::default(),
            timeline: Timeline::new(Vec::new(), Store::default(), BTreeMap::new()),
            planes: Store::default(),
            points: Store::default(),
            axes: Store::default(),
            components: ComponentTree::new(store, root_id),
            connectors: Store::default(),
            joints: Store::default(),
            mates: Store::default(),
            relations: Store::default(),
            comp_patterns: Store::default(),
            external_refs: Store::default(),
            sources: Store::default(),
            free_contours: Store::default(),
            colours: Colours::default(),
            body_marks: BodyMarks::default(),
            sections: Sections::default(),
        }))
    }

    /// A document from its parts: the constructor of the file reader. The reader runs [`Document::audit`] on the
    /// result before it hands it out.
    pub(crate) fn from_parts(parts: DocParts) -> Document {
        let DocParts {
            meta,
            settings,
            params,
            names,
            sketches,
            timeline,
            planes,
            points,
            axes,
            components,
            connectors,
            joints,
            mates,
            relations,
            comp_patterns,
            external_refs,
            sources,
            free_contours,
            colours,
            body_marks,
            sections,
        } = parts;
        Document {
            meta,
            settings,
            params,
            names: Arc::new(names),
            sketches,
            timeline,
            planes,
            points,
            axes,
            components,
            connectors,
            joints,
            mates,
            relations,
            comp_patterns,
            external_refs,
            sources,
            free_contours,
            colours: Arc::new(colours),
            body_marks: Arc::new(body_marks),
            sections: Arc::new(sections),
        }
    }

    /// The read view of this document.
    #[must_use]
    pub fn view(&self) -> DocView<'_> {
        DocView { doc: self }
    }

    /// Every field by `&`, destructured exhaustively so a new field shows up here first.
    pub(crate) fn fields(&self) -> DocFields<'_> {
        let Document {
            meta,
            settings,
            params,
            names,
            sketches,
            timeline,
            planes,
            points,
            axes,
            components,
            connectors,
            joints,
            mates,
            relations,
            comp_patterns,
            external_refs,
            sources,
            free_contours,
            colours,
            body_marks,
            sections,
        } = self;
        DocFields {
            meta,
            settings,
            params,
            names,
            sketches,
            timeline,
            planes,
            points,
            axes,
            components,
            connectors,
            joints,
            mates,
            relations,
            comp_patterns,
            external_refs,
            sources,
            free_contours,
            colours,
            body_marks,
            sections,
        }
    }

    /// Every field by `&mut`, for the edit that owns this document as its draft.
    pub(crate) fn fields_mut(&mut self) -> DocFieldsMut<'_> {
        let Document {
            meta,
            settings,
            params,
            names,
            sketches,
            timeline,
            planes,
            points,
            axes,
            components,
            connectors,
            joints,
            mates,
            relations,
            comp_patterns,
            external_refs,
            sources,
            free_contours,
            colours,
            body_marks,
            sections,
        } = self;
        DocFieldsMut {
            meta,
            settings,
            params,
            names,
            sketches,
            timeline,
            planes,
            points,
            axes,
            components,
            connectors,
            joints,
            mates,
            relations,
            comp_patterns,
            external_refs,
            sources,
            free_contours,
            colours,
            body_marks,
            sections,
        }
    }

    /// The greatest id of any record of the document, nested sketch records included: the allocator of a loaded
    /// document starts past it.
    pub(crate) fn greatest_id(&self) -> Option<u64> {
        let tops = [
            top(&self.params),
            top(&self.sketches),
            top(&self.timeline.nodes),
            top(&self.planes),
            top(&self.points),
            top(&self.axes),
            top(&self.components.store),
            top(&self.connectors),
            top(&self.joints),
            top(&self.mates),
            top(&self.relations),
            top(&self.comp_patterns),
            top(&self.external_refs),
            top(&self.sources),
            top(&self.free_contours),
        ];
        let in_sketches = self.sketches.iter().filter_map(|s| {
            [
                top(&s.points),
                top(&s.entities),
                top(&s.constraints),
                top(&s.figures),
                top(&s.patterns),
                top(&s.texts),
                top(&s.notes),
                top(&s.projections),
                top(&s.offsets),
                top(&s.contours),
            ]
            .into_iter()
            .flatten()
            .max()
        });
        tops.into_iter().flatten().chain(in_sketches).max()
    }
}

/// How the rollback bars are read for the nodes they put aside ([`Timeline::put_aside_by`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarsAt {
    /// As the document sets them: the bar of each part over its own nodes.
    AsSet,
    /// Every bar at the end: every node walked as built.
    AtEnd,
    /// One bar right below this node over every part: what a node put in after it reads.
    After(Id<Node>),
}

/// The greatest id of a store (ids are ordered, so it is the last).
fn top<T>(store: &Store<T>) -> Option<u64> {
    store.last_id().map(Id::raw)
}
