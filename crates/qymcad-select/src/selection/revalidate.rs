//! The check after a change of topology: what of the selection still exists, and why each thing that does not was
//! dropped.
//!
//! A selection is held by ids and topological names, so a rebuild that renumbers faces does not move it; what it
//! cannot survive is the thing itself going away. The check reads only the document and the table of names, both
//! of which the session holds after every operation, and drops by recorded facts, never by a guess from geometry:
//!
//! - the record of the item, or the node that makes the body, is gone from the document; the body of a copy of a
//!   component pattern (a body of the pattern's node, its slot the copy's place) is gone when the pattern holds no
//!   copy in that place any more;
//! - that node is switched off or stands below the rollback bar, so its body is not built;
//! - a split that is built took the body, or cut the face into pieces;
//! - the face gave way in a merge the kernel recorded;
//! - the piece is whole again, because the cut that made it is gone;
//! - the table does not hold the name, or holds it as another kind of element.
//!
//! An edge stands while both of its faces stand, a vertex while all of its edges do: their names are made of those.

use std::collections::BTreeMap;

use qymcad_doc::{BodyRef, DocView, FeatureKind, Id, ItemRef, NameId, NameTable, Node, NodeState, TopoKind, TopoName};
use qymcad_kernel_port::NodeKey;
use qymcad_phrase::{Phrase, Said, Tone, key};

use super::Selection;
use crate::{Picked, SubRef};

/// A thing taken out of the selection, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dropped {
    /// What was selected.
    pub item: Picked,
    /// Why it was dropped.
    pub why: DropReason,
}

/// Why a selected thing no longer exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropReason {
    /// Its record, or the node that makes its body or its face, is no longer in the document.
    Gone,
    /// The node that makes it is switched off or stands below the rollback bar.
    NotBuilt {
        /// The node.
        node: Id<Node>,
    },
    /// A split took it: the body went into pieces, or the face was cut into pieces.
    Split {
        /// The node that splits.
        by: Id<Node>,
    },
    /// The face (of an edge or a vertex: one of the faces it is named by) merged into a neighbour, as the kernel
    /// recorded.
    Merged {
        /// The name of the face it merged into.
        into: NameId,
    },
    /// It was a piece of a cut face, and the cut is gone, so the face is whole again.
    Rejoined,
    /// The table of names does not hold its name, or holds it as another kind of element.
    Unnamed,
}

impl Said for DropReason {
    fn phrase(&self) -> Phrase {
        match self {
            DropReason::Gone => Phrase::new(key!("select-dropped-gone")),
            DropReason::NotBuilt { .. } => Phrase::new(key!("select-dropped-not-built")),
            DropReason::Split { .. } => Phrase::new(key!("select-dropped-split")),
            DropReason::Merged { .. } => Phrase::new(key!("select-dropped-merged")),
            DropReason::Rejoined => Phrase::new(key!("select-dropped-rejoined")),
            DropReason::Unnamed => Phrase::new(key!("select-dropped-unnamed")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            DropReason::Gone
            | DropReason::NotBuilt { .. }
            | DropReason::Split { .. }
            | DropReason::Merged { .. }
            | DropReason::Rejoined
            | DropReason::Unnamed => Tone::Warning,
        }
    }
}

impl Said for Dropped {
    fn phrase(&self) -> Phrase {
        self.why.phrase()
    }

    fn tone(&self) -> Tone {
        self.why.tone()
    }
}

impl Picked {
    /// Why this thing no longer exists in `view` with the names of `names`, or `None` while it does: the judge
    /// [`Selection::revalidate`] drops a selected thing by, for a thing held elsewhere (a slot of the tool in hand).
    #[must_use]
    pub fn fate(&self, view: &DocView<'_>, names: &NameTable) -> Option<DropReason> {
        Ground::of(*view, names).fate(self)
    }
}

impl Selection {
    /// Drops every selected thing that no longer exists in `view` with the names of `names`, and says why for each,
    /// in the order they were selected. The anchor goes too when it no longer exists. Run by the session after every
    /// operation that changes topology.
    pub fn revalidate(&mut self, view: &DocView<'_>, names: &NameTable) -> Vec<Dropped> {
        let ground = Ground::of(*view, names);
        let mut dropped = Vec::new();
        let mut items = std::mem::take(&mut self.items);
        items.retain(|picked| match ground.fate(picked) {
            Some(why) => {
                dropped.push(Dropped { item: *picked, why });
                false
            }
            None => true,
        });
        self.hold(items);
        if self.anchor.is_some_and(|anchor| ground.fate(&anchor).is_some()) {
            self.anchor = None;
        }
        dropped
    }
}

/// Whether a node of the timeline is built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Standing {
    /// Switched on and above the rollback bar.
    Built,
    /// Switched off, or below the bar.
    Unbuilt,
}

/// A node of the timeline as the check sees it.
#[derive(Clone, Copy, Debug)]
struct NodeAt {
    id: Id<Node>,
    standing: Standing,
}

/// What the check reads: the document, the names, and every node by the key the kernel names faces after.
struct Ground<'a> {
    view: DocView<'a>,
    names: &'a NameTable,
    nodes: BTreeMap<NodeKey, NodeAt>,
}

impl<'a> Ground<'a> {
    fn of(view: DocView<'a>, names: &'a NameTable) -> Ground<'a> {
        let timeline = view.timeline();
        // the nodes the bars put aside, in one walk of the order ([`qymcad_doc::Timeline::put_aside_by`])
        let aside = timeline.put_aside_by(qymcad_doc::BarsAt::AsSet);
        let mut nodes = BTreeMap::new();
        for node in timeline.in_order() {
            let built = node.state == NodeState::Active && !aside.contains(&node.id);
            let standing = if built { Standing::Built } else { Standing::Unbuilt };
            nodes.insert(node.id.key(), NodeAt { id: node.id, standing });
        }
        Ground { view, names, nodes }
    }

    /// Why `picked` no longer exists, or `None` when it does.
    fn fate(&self, picked: &Picked) -> Option<DropReason> {
        self.item_fate(picked.item).or_else(|| picked.sub.and_then(|sub| self.sub_fate(sub)))
    }

    fn item_fate(&self, item: ItemRef) -> Option<DropReason> {
        match item {
            ItemRef::Body(body) => self.body_fate(body),
            ItemRef::Record(id) => (!self.view.holds(id)).then_some(DropReason::Gone),
            // what a workbench lays stands while it is laid: the program lets a pick of it go once it is not
            ItemRef::Laid(_) => None,
        }
    }

    /// A body exists while the node that makes it is built, a copy of a pattern while the pattern holds its copy, and
    /// no built split has taken it into pieces.
    fn body_fate(&self, body: BodyRef) -> Option<DropReason> {
        if let Some(why) = self.node_fate(body.node.key()).or_else(|| self.copy_fate(body)) {
            return Some(why);
        }
        self.view
            .timeline()
            .in_order()
            .filter(|node| self.built(node.id.key()))
            .find(|node| if let FeatureKind::SplitBody(split) = &node.kind { split.source == body } else { false })
            .map(|node| DropReason::Split { by: node.id })
    }

    /// Why the body of a pattern of components at `body.slot` no longer exists: the pattern holds no copy in that
    /// place. `None` for a body of any other node.
    fn copy_fate(&self, body: BodyRef) -> Option<DropReason> {
        let FeatureKind::CompPattern(pattern) = &self.view.node(body.node)?.kind else { return None };
        let copies = self.view.comp_pattern(*pattern).map_or(0, |p| p.copies.len());
        let held = usize::try_from(body.slot.index).is_ok_and(|place| place < copies);
        (!held).then_some(DropReason::Gone)
    }

    /// Why an element of a body no longer exists; an element of what a workbench lays stands while it is laid, the
    /// program lets it go once it is not.
    fn sub_fate(&self, sub: SubRef) -> Option<DropReason> {
        let body = sub.body()?;
        if let Some(why) = self.body_fate(body) {
            return Some(why);
        }
        if self.names.kind(sub.name()) != Some(sub.kind()) {
            return Some(DropReason::Unnamed);
        }
        match sub.kind() {
            TopoKind::Face => self.face_fate(sub.name()),
            TopoKind::Edge => self.edge_fate(sub.name()),
            TopoKind::Vertex => self.vertex_fate(sub.name()),
        }
    }

    /// Why the node of `key` does not build, or `None` when it does.
    fn node_fate(&self, key: NodeKey) -> Option<DropReason> {
        match self.nodes.get(&key) {
            None => Some(DropReason::Gone),
            Some(NodeAt { id, standing: Standing::Unbuilt }) => Some(DropReason::NotBuilt { node: *id }),
            Some(NodeAt { id: _, standing: Standing::Built }) => None,
        }
    }

    fn built(&self, key: NodeKey) -> bool {
        self.nodes.get(&key).is_some_and(|at| at.standing == Standing::Built)
    }

    /// The merge the kernel recorded for `name`, when it gave way.
    fn merged(&self, name: NameId) -> Option<DropReason> {
        self.names
            .absorptions()
            .find(|merge| merge.loser == name)
            .map(|merge| DropReason::Merged { into: merge.winner })
    }

    fn face_fate(&self, id: NameId) -> Option<DropReason> {
        if let Some(why) = self.merged(id) {
            return Some(why);
        }
        let Some(name) = self.names.face_name(id) else {
            return Some(DropReason::Unnamed);
        };
        if let Some(why) = self.node_fate(name.node) {
            return Some(why);
        }
        match name.cut {
            Some(cut) if !self.built(cut.node) => Some(DropReason::Rejoined),
            None if name.piece == 0 => self.split_of(name),
            Some(_) | None => None,
        }
    }

    /// The built split that cut the whole face `whole` into pieces: a piece of the same recipe named after a cut by
    /// a built node is in the table. The piece names stay in the table after the split is deleted, so the cutting
    /// node is asked whether it builds.
    fn split_of(&self, whole: &TopoName) -> Option<DropReason> {
        self.names.face_ids().filter_map(|id| self.names.face_name(id)).find_map(|piece| {
            let cut = piece.cut?;
            let same_recipe = piece.node == whole.node && piece.role == whole.role && piece.source == whole.source;
            let at = self.nodes.get(&cut.node).filter(|at| at.standing == Standing::Built)?;
            same_recipe.then_some(DropReason::Split { by: at.id })
        })
    }

    fn edge_fate(&self, id: NameId) -> Option<DropReason> {
        if let Some(why) = self.merged(id) {
            return Some(why);
        }
        let Some(edge) = self.names.edge_name(id) else {
            return Some(DropReason::Unnamed);
        };
        self.face_fate(edge.faces.low()).or_else(|| self.face_fate(edge.faces.high()))
    }

    fn vertex_fate(&self, id: NameId) -> Option<DropReason> {
        let Some(vertex) = self.names.vertex_name(id) else {
            return Some(DropReason::Unnamed);
        };
        vertex.edges().iter().find_map(|edge| self.edge_fate(*edge))
    }
}
