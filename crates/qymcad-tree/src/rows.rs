//! Which rows the tree of a context holds, group by group, in the order they are drawn.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_doc::{AnyId, BodyRef, ComponentKind, ComponentRec, DocView, Evaluation, FeatureKind, Id, ItemRef, Node};
use qymcad_phrase::{Phrase, Said};
use qymcad_rebuild::{Derived, MadeBody, NodeOutcome, Sheetness, made_bodies};
use qymcad_select::{Picked, RowOrder};

/// A GROUP OF ROWS under its own heading, in the order the tree lays the groups out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Group {
    /// The bodies a part shows: only in a part, and only when it shows one.
    Bodies,
    /// The sketches of the context.
    Sketches,
    /// The datum planes, points and axes of the context.
    Datums,
    /// The operations that make or change a body, in the order of building.
    Construction,
    /// The components of the context, a pattern of components right under its source.
    Components,
    /// The components around a part worked in with "In context" on, each with the tick of whether the part shows it
    /// around itself ([`qymcad_doc::HiddenInContext`]).
    Context,
}

/// What a row stands for besides its record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shows {
    /// The record itself.
    Record,
    /// A body the part shows, called by its name ([`crate::body_words`]).
    Body {
        /// Which body.
        body: BodyRef,
    },
    /// A component around the part worked in context ([`Group::Context`]): its tick says whether `part` shows it.
    Around {
        /// The part worked in.
        part: Id<ComponentRec>,
    },
}

/// ONE ROW OF THE TREE.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TreeRow {
    /// How deep it stands below its group: 1, or 2 for a copy of a pattern of components under the pattern's row.
    pub depth: u16,
    /// The record it shows: the part for a body.
    pub id: AnyId,
    /// The record as the selection holds it: a sketch's row picks the sketch, a datum's row the datum, a body's row
    /// the body.
    pub picked: Picked,
    /// The group it stands in.
    pub group: Group,
    /// A body, or the record itself.
    pub shows: Shows,
}

impl TreeRow {
    /// HOW WHAT THE ROW SHOWS STANDS in the view: a component around the part worked in context - a row under "In
    /// context" ([`context_rows`]) - is a neighbour, a ghost no gizmo of the part stands on, as the scene draws the
    /// components around a part; every other row shows what is the context's own.
    #[must_use]
    pub fn stands(&self) -> qymcad_scene::Standing {
        match self.shows {
            Shows::Around { .. } => qymcad_scene::Standing::Neighbour,
            Shows::Record | Shows::Body { .. } => qymcad_scene::Standing::Own,
        }
    }
}

/// What a rebuild said of a node, in red or in yellow beside its row.
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    /// It was refused: red, with the reason.
    Failed(Phrase),
    /// It was built, but not wholly as asked: yellow, with the words.
    Warned(Phrase),
}

/// A body a part shows: built, not consumed by a later node, and solid (a sheet is not listed).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartBody {
    /// The body.
    pub body: BodyRef,
    /// Its part.
    pub owner: Id<ComponentRec>,
}

/// WHAT THE TREE READS OF THE DERIVED DATA: the bodies the parts show and what the rebuild said of each node.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// The bodies the parts show.
    pub bodies: Vec<PartBody>,
    /// Every body the nodes made, the consumed ones too: what the names of bodies are counted over.
    pub made: Vec<MadeBody>,
    /// What the rebuild said of a node; a node built as asked is not listed.
    pub marks: BTreeMap<Id<Node>, Mark>,
    /// The nodes whose body did not close: a sheet where a solid was asked (a mesh made a body).
    pub open: BTreeSet<Id<Node>>,
    /// The parts whose bodies stand apart: two or more, and not all of them touching one another (their boxes not
    /// meeting within [`qymcad_math::tol::WELD`]) - a part that holds separate bodies, marked so in the tree.
    pub scattered: BTreeSet<Id<ComponentRec>>,
}

impl Facts {
    /// Whether `body` is a piece: one of the standing bodies of its part, and not the only one, so it can leave the
    /// part and become a part of its own, as the released `may_be_made_a_part` read it.
    #[must_use]
    pub fn is_piece(&self, body: BodyRef) -> bool {
        let Some(part) = self.bodies.iter().find(|standing| standing.body == body).map(|standing| standing.owner)
        else {
            return false;
        };
        self.bodies.iter().filter(|standing| standing.owner == part).count() >= 2
    }

    /// The facts of `derived`: its bodies that stand (not consumed, not a sheet), and its nodes refused or built with
    /// a note.
    #[must_use]
    pub fn of(derived: &Derived) -> Facts {
        let bodies = derived
            .bodies()
            .iter()
            .filter(|(_, body)| body.consumed_by.is_none() && body.sheet != Sheetness::Sheet)
            .map(|(key, body)| PartBody { body: BodyRef::from(*key), owner: body.owner })
            .collect();
        let made = made_bodies(derived);
        let open = derived
            .bodies()
            .iter()
            .filter(|(_, body)| body.sheet == Sheetness::Sheet)
            .map(|(key, _)| key.node)
            .collect();
        let mut marks = BTreeMap::new();
        for (node, state) in derived.nodes() {
            if let Some(mark) = mark_of(state) {
                let _replaced = marks.insert(*node, mark);
            }
        }
        let scattered = scattered_parts(derived);
        Facts { bodies, made, marks, open, scattered }
    }

    /// How many bodies the part `part` shows.
    #[must_use]
    pub fn bodies_of(&self, part: Id<ComponentRec>) -> usize {
        self.bodies.iter().filter(|standing| standing.owner == part).count()
    }
}

/// THE PARTS WHOSE BODIES STAND APART: the standing solid bodies of each part, joined where their boxes meet; a part
/// whose bodies make more than one such group holds bodies apart.
fn scattered_parts(derived: &Derived) -> BTreeSet<Id<ComponentRec>> {
    let mut boxes: BTreeMap<Id<ComponentRec>, Vec<qymcad_math::Box3>> = BTreeMap::new();
    for body in derived.bodies().values() {
        if body.consumed_by.is_none() && body.sheet != Sheetness::Sheet {
            boxes.entry(body.owner).or_default().push(body.built.mesh().bounds());
        }
    }
    boxes
        .into_iter()
        .filter(|(_, bounds)| {
            let mut groups = qymcad_math::Groups::new(bounds.len());
            for (one, a) in bounds.iter().enumerate() {
                for (other, b) in bounds.iter().enumerate().skip(one + 1) {
                    if a.meets(*b, qymcad_math::tol::WELD) {
                        groups.join(qymcad_math::Joined { one, other });
                    }
                }
            }
            (0..bounds.len()).any(|place| groups.group(place) != 0)
        })
        .map(|(part, _)| part)
        .collect()
}

/// The mark of a node by its last rebuild: red with the refusal, yellow with the first note of a node built.
pub(crate) fn mark_of(state: &qymcad_rebuild::NodeDerived) -> Option<Mark> {
    match &state.outcome {
        NodeOutcome::Failed { refusal, .. } => Some(Mark::Failed(refusal.phrase())),
        NodeOutcome::Built => state.notes.first().map(|note| Mark::Warned(note.phrase())),
        NodeOutcome::Unbuilt { .. } | NodeOutcome::Suppressed | NodeOutcome::PastBar => None,
    }
}

/// WHAT THE TREE IS DRAWN FROM: a revision of the document, its numbers, what the rebuild says of it, and the context
/// the person works in.
#[derive(Clone, Copy)]
pub struct TreeInput<'d> {
    /// The document.
    pub doc: DocView<'d>,
    /// Its numbers, as the revision's evaluation worked them out.
    pub numbers: &'d Evaluation,
    /// What the rebuild says of it.
    pub facts: &'d Facts,
    /// The component worked in.
    pub context: Id<ComponentRec>,
    /// Whether the components around it are shown ("In context").
    pub around: qymcad_scene::Neighbours,
}

/// THE ROWS OF THE TREE of the context, top to bottom: in a part its bodies, then (in a part and in an assembly) its
/// sketches, its datums and its operations, each group in the order of building, and the components of the context
/// with a pattern of components right under its source and its copies under it; last, in a part worked in context,
/// the components around it ([`Group::Context`]).
#[must_use]
pub fn rows(input: &TreeInput<'_>) -> Vec<TreeRow> {
    let doc = input.doc;
    let nodes: Vec<&Node> = doc.timeline().in_order().filter(|node| node.part == input.context).collect();
    let mut rows = Vec::new();
    if doc.component(input.context).is_some_and(|record| record.kind == ComponentKind::Part) {
        body_rows(input, &mut rows);
    }
    for group in [Group::Sketches, Group::Datums, Group::Construction] {
        for node in nodes.iter().filter(|node| group_of(node) == Some(group)) {
            rows.push(TreeRow {
                depth: 1,
                id: AnyId::Node(node.id),
                picked: picked_of(node),
                group,
                shows: Shows::Record,
            });
        }
    }
    component_rows(doc, input.context, &mut rows);
    context_rows(input, &mut rows);
    rows
}

/// THE COMPONENTS AROUND A PART WORKED IN CONTEXT: with "In context" on, the components of the assembly the part stands
/// in but the part itself, each a row whose tick says whether the part shows it around itself; none in an assembly or
/// with "In context" off.
fn context_rows(input: &TreeInput<'_>, rows: &mut Vec<TreeRow>) {
    let doc = input.doc;
    let Some(part) = doc.component(input.context).filter(|record| record.kind == ComponentKind::Part) else { return };
    if input.around == qymcad_scene::Neighbours::Hidden {
        return;
    }
    let Some(parent) = part.parent else { return };
    // the children come in the order of the parent, as its own rows list them
    for component in doc.components().children(parent).filter(|component| component.id != input.context) {
        rows.push(TreeRow {
            depth: 1,
            id: AnyId::Component(component.id),
            picked: Picked::whole(ItemRef::Record(AnyId::Component(component.id))),
            group: Group::Context,
            shows: Shows::Around { part: input.context },
        });
    }
}

/// The bodies the part of the context shows, in the order the nodes that made them are built.
fn body_rows(input: &TreeInput<'_>, rows: &mut Vec<TreeRow>) {
    let order = input.doc.timeline().build_order();
    let mut bodies: Vec<BodyRef> =
        input.facts.bodies.iter().filter(|body| body.owner == input.context).map(|body| body.body).collect();
    bodies.sort_by_key(|body| order.of(*body));
    for body in bodies {
        rows.push(TreeRow {
            depth: 1,
            id: AnyId::Component(input.context),
            picked: Picked::whole(ItemRef::Body(body)),
            group: Group::Bodies,
            shows: Shows::Body { body },
        });
    }
}

/// The group a node of the timeline stands in; none for a pattern of components, which stands among the components.
fn group_of(node: &Node) -> Option<Group> {
    if let FeatureKind::Sketch(_) = node.kind {
        return Some(Group::Sketches);
    }
    if let FeatureKind::Plane(_) | FeatureKind::Point(_) | FeatureKind::Axis(_) = node.kind {
        return Some(Group::Datums);
    }
    if let FeatureKind::CompPattern(_) = node.kind {
        return None;
    }
    Some(Group::Construction)
}

/// What the row of a node picks: a sketch's row the sketch, a datum's row the datum, any other the node.
fn picked_of(node: &Node) -> Picked {
    let id = if let FeatureKind::Sketch(sketch) = node.kind {
        AnyId::Sketch(sketch)
    } else if let FeatureKind::Plane(plane) = node.kind {
        AnyId::Plane(plane)
    } else if let FeatureKind::Point(point) = node.kind {
        AnyId::Point(point)
    } else if let FeatureKind::Axis(axis) = node.kind {
        AnyId::Axis(axis)
    } else {
        AnyId::Node(node.id)
    };
    Picked::whole(ItemRef::Record(id))
}

/// A pattern of components of the context: the node that lays it, its source and its copies.
struct PatternRow<'d> {
    node: Id<Node>,
    source: Id<ComponentRec>,
    copies: &'d [Id<ComponentRec>],
}

/// The components of the context: each child, and a pattern of components as one row where its source stands, the
/// source and the copies under it one level deeper - one operation, what it repeats and what it made. A source of two
/// patterns stands under the first; the second holds its copies alone.
fn component_rows(doc: DocView<'_>, context: Id<ComponentRec>, rows: &mut Vec<TreeRow>) {
    let patterns: Vec<PatternRow<'_>> = doc
        .timeline()
        .in_order()
        .filter_map(|node| {
            let FeatureKind::CompPattern(pattern) = node.kind else { return None };
            let record = doc.comp_pattern(pattern).filter(|record| record.parent == context)?;
            Some(PatternRow { node: node.id, source: record.source, copies: record.copies.as_slice() })
        })
        .collect();
    let row = |id: AnyId, depth: u16| TreeRow {
        depth,
        id,
        picked: Picked::whole(ItemRef::Record(id)),
        group: Group::Components,
        shows: Shows::Record,
    };
    let children: Vec<Id<ComponentRec>> = doc.components().children(context).map(|child| child.id).collect();
    for child in &children {
        if patterns.iter().any(|pattern| pattern.copies.contains(child)) {
            continue;
        }
        let seeds: Vec<&PatternRow<'_>> = patterns.iter().filter(|pattern| pattern.source == *child).collect();
        if seeds.is_empty() {
            rows.push(row(AnyId::Component(*child), 1));
        }
        for pattern in &seeds {
            rows.push(row(AnyId::Node(pattern.node), 1));
            if seeds.first().is_some_and(|first| first.node == pattern.node) {
                rows.push(row(AnyId::Component(*child), 2));
            }
            for copy in children.iter().filter(|copy| pattern.copies.contains(copy)) {
                rows.push(row(AnyId::Component(*copy), 2));
            }
        }
    }
}

/// WHERE THE ROLLBACK BAR STANDS among the rows of the operations: the number of them it leaves built above it. Every
/// operation stands above a bar at the end; none above a bar at the start; a bar after a node leaves above it the
/// operations built up to that node in the order of building.
#[must_use]
pub fn built_above_bar(input: &TreeInput<'_>, rows: &[TreeRow]) -> usize {
    let timeline = input.doc.timeline();
    rows.iter()
        .filter(|row| row.group == Group::Construction)
        .filter(
            |row| matches!(row.id, AnyId::Node(node) if timeline.position(node).is_some() && !timeline.past_bar(node)),
        )
        .count()
}

/// THE ORDER OF THE ROWS for a range picked with Shift: what each row picks, top to bottom.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RowsInOrder(Vec<Picked>);

impl RowsInOrder {
    /// The order of `rows`.
    #[must_use]
    pub fn of(rows: &[TreeRow]) -> RowsInOrder {
        RowsInOrder(rows.iter().map(|row| row.picked).collect())
    }
}

impl RowOrder for RowsInOrder {
    fn rows(&self) -> &[Picked] {
        &self.0
    }
}
