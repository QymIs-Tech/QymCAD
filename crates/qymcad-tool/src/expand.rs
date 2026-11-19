//! THE EXPANSION OF A PICK: what a tool in hand can be told about a face or an edge clicked - "every edge of this
//! face", "every face parallel to it", "the topmost", "the largest", "the tangent chain", "the seam with another face",
//! "every face of the node that made it" - each item a description ([`TopoQuery`]) built from the pick. The one job
//! owned here: the table of the items and the rule of which of them a tool can take.
//!
//! One table for the menu and for the queries ([`Expansion::ALL`]): an item and the query it builds live in one place,
//! so the menu never offers an item no query stands behind. What an item gives (edges or faces, one or a set) is
//! declared, not read off its query: the seam is assembled only after its second pick, and a declaration read off a
//! stand-in would lie to the filter.
//!
//! Only what the tool in hand takes is offered: a tool that rounds edges gets the items that give edges, one that
//! takes a set of faces the items that give faces, one that takes one face only the items that give one. Outside a
//! tool there is nowhere for a description to go, and in an assembly faces and edges are no tool's to describe: the
//! menu stands empty there. Reported behaviour: the menu dumped every item whatever the tool, offering "every parallel
//! face" to a tool that takes one; it opened outside any tool and in assemblies.

use qymcad_doc::{Axis3, ComponentKind, ExtremeEnd, Id, Node, Picked as TopoPick, RoleFilter, TopoKind, TopoQuery};
use qymcad_math::tol;
use qymcad_phrase::{Key, key};
use qymcad_pick::WantKind;
use qymcad_select::SubRef;

use crate::{SlotKey, Takes, ToolSpec};

/// AN ITEM OF THE EXPANSION, in the order the menu lists them: from the common to the rare.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Expansion {
    /// Every edge of the face clicked.
    FaceEdges,
    /// Every face parallel to the face clicked.
    Parallel,
    /// The topmost face of the body.
    Topmost,
    /// The largest face of the body.
    Largest,
    /// The tangent chain of the edge clicked.
    TangentChain,
    /// The seam between the face clicked and a second face, clicked next.
    Between,
    /// Every face of the node that made the face clicked.
    NodeFaces,
}

/// What an item is reckoned from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExpandFrom {
    /// A face clicked.
    Face,
    /// An edge clicked.
    Edge,
}

/// How many an item gives, or a slot takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExpandCount {
    /// One element.
    One,
    /// A set.
    Many,
}

/// What an item gives: edges or faces, one or a set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ExpandGives {
    /// Edges or faces.
    pub kind: TopoKind,
    /// One or a set.
    pub count: ExpandCount,
}

/// One row of the table; the rows stand in the order of [`Expansion::ALL`], each found by its item's place.
struct Row {
    from: ExpandFrom,
    gives: ExpandGives,
    words: Key,
}

const EDGES: ExpandGives = ExpandGives { kind: TopoKind::Edge, count: ExpandCount::Many };
const FACES: ExpandGives = ExpandGives { kind: TopoKind::Face, count: ExpandCount::Many };
const ONE_FACE: ExpandGives = ExpandGives { kind: TopoKind::Face, count: ExpandCount::One };

/// THE TABLE: every item, what it is reckoned from, what it gives, its words.
const TABLE: [Row; 7] = [
    Row { from: ExpandFrom::Face, gives: EDGES, words: key!("expand-face-edges") },
    Row { from: ExpandFrom::Face, gives: FACES, words: key!("expand-parallel") },
    Row { from: ExpandFrom::Face, gives: ONE_FACE, words: key!("expand-topmost") },
    Row { from: ExpandFrom::Face, gives: ONE_FACE, words: key!("expand-largest") },
    Row { from: ExpandFrom::Edge, gives: EDGES, words: key!("expand-tangent-chain") },
    Row { from: ExpandFrom::Face, gives: EDGES, words: key!("expand-between") },
    Row { from: ExpandFrom::Face, gives: FACES, words: key!("expand-feature-faces") },
];

impl Expansion {
    /// Every item, in the order of the menu.
    pub const ALL: [Expansion; 7] = [
        Expansion::FaceEdges,
        Expansion::Parallel,
        Expansion::Topmost,
        Expansion::Largest,
        Expansion::TangentChain,
        Expansion::Between,
        Expansion::NodeFaces,
    ];

    fn row(self) -> &'static Row {
        let at = match self {
            Expansion::FaceEdges => 0,
            Expansion::Parallel => 1,
            Expansion::Topmost => 2,
            Expansion::Largest => 3,
            Expansion::TangentChain => 4,
            Expansion::Between => 5,
            Expansion::NodeFaces => 6,
        };
        &TABLE[at]
    }

    /// The words of the item in the menu.
    #[must_use]
    pub fn words(self) -> Key {
        self.row().words
    }

    /// What it is reckoned from.
    #[must_use]
    pub fn from(self) -> ExpandFrom {
        self.row().from
    }

    /// What it gives.
    #[must_use]
    pub fn gives(self) -> ExpandGives {
        self.row().gives
    }

    /// Whether the item needs a second face before it is a description (the seam).
    #[must_use]
    pub fn needs_second(self) -> bool {
        self == Expansion::Between
    }

    /// THE DESCRIPTION the item builds from what was clicked; `None` while it waits for its second face, or when what
    /// was clicked is not what it is reckoned from, or when "every face of the node" has no node to name. A direction
    /// of a face is the one it was seen with when picked, in the body's own frame, as a stored reference keeps it.
    #[must_use]
    pub fn query(self, on: &ExpandOn) -> Option<TopoQuery> {
        let one = TopoQuery::Pick(on.picked);
        Some(match self {
            Expansion::FaceEdges => TopoQuery::Adjacent { faces: Box::new(one) },
            Expansion::Parallel => TopoQuery::Oriented { direction: on.picked.seen?.way?, within: tol::DESCRIBED_TURN },
            Expansion::Topmost => TopoQuery::Extreme { axis: Axis3::Z, end: ExtremeEnd::Greatest },
            Expansion::Largest => TopoQuery::Largest,
            Expansion::TangentChain => TopoQuery::TangentChain { seed: Box::new(one), within: tol::DESCRIBED_TURN },
            Expansion::Between => {
                TopoQuery::Between { first: Box::new(one), second: Box::new(TopoQuery::Pick(on.second?)) }
            }
            Expansion::NodeFaces => TopoQuery::OfNode { node: on.node?, roles: RoleFilter::Every },
        })
    }
}

/// What an item is built from: the element clicked, the second face of a seam, the node that made the face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExpandOn {
    /// The element clicked, with where it was seen.
    pub picked: TopoPick,
    /// The second face of a seam, once it was clicked.
    pub second: Option<TopoPick>,
    /// The node that made the face clicked.
    pub node: Option<Id<Node>>,
}

/// What a tool in hand can be told: the slot a description fills, and what that slot takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpandInto {
    /// The slot.
    pub slot: SlotKey,
    /// Edges or faces, one or a set.
    pub takes: ExpandGives,
}

/// Where the person stands when the menu is asked for.
#[derive(Clone, Copy, Debug)]
pub struct ExpandAt<'a> {
    /// The spec of the tool in hand; `None` with nothing in hand.
    pub held: Option<&'a ToolSpec>,
    /// The kind of the component worked in.
    pub worked_in: ComponentKind,
    /// The element under the pointer.
    pub on: Option<SubRef>,
}

/// THE MENU OF AN EXPANSION: the slot it fills and the items that slot can take, in the order of the table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpandMenu {
    /// The slot the description fills and what it takes.
    pub into: ExpandInto,
    /// The element the items are reckoned from.
    pub on: SubRef,
    /// The items offered.
    pub items: Vec<Expansion>,
}

/// The slot of a tool a description of faces or edges of a body fills: the first slot taking edges (a tool that
/// takes both edges and faces rounds the edges of a face), else the first taking faces; none for a tool that takes
/// neither.
#[must_use]
pub fn expand_into(spec: &ToolSpec) -> Option<ExpandInto> {
    let slot_of = |want: WantKind| spec.slots.iter().find(|slot| slot.wants.takes(want));
    let kind = if slot_of(WantKind::Edge).is_some() { TopoKind::Edge } else { TopoKind::Face };
    let slot = slot_of(WantKind::Edge).or_else(|| slot_of(WantKind::Face))?;
    let count = match slot.takes {
        Takes::One | Takes::Exactly { count: 1 } => ExpandCount::One,
        Takes::Many { .. } | Takes::Exactly { .. } => ExpandCount::Many,
    };
    Some(ExpandInto { slot: slot.key.clone(), takes: ExpandGives { kind, count } })
}

/// THE ITEMS A TOOL CAN TAKE about what is under the pointer; `None` when there is no menu: nothing in hand, an
/// assembly worked in, a tool that takes no faces or edges, nothing or a vertex under the pointer.
#[must_use]
pub fn expansions(at: &ExpandAt<'_>) -> Option<ExpandMenu> {
    if at.worked_in != ComponentKind::Part {
        return None;
    }
    let into = expand_into(at.held?)?;
    let on = at.on?;
    let from = match on.kind() {
        TopoKind::Face => ExpandFrom::Face,
        TopoKind::Edge => ExpandFrom::Edge,
        TopoKind::Vertex => return None,
    };
    let items: Vec<Expansion> = Expansion::ALL
        .into_iter()
        .filter(|item| item.from() == from)
        .filter(|item| item.gives().kind == into.takes.kind)
        .filter(|item| into.takes.count == ExpandCount::Many || item.gives().count == ExpandCount::One)
        .collect();
    (!items.is_empty()).then_some(ExpandMenu { into, on, items })
}
