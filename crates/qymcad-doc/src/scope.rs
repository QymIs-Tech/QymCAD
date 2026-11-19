//! Where a joint and a mate of an assembly live, and which assembly context shows them. The one job owned here: the
//! home of a joint or a mate, the parts it joins and whether a context shows it, read by the session (what a drag
//! leads), the path of a value (where a joint's value lives) and the panel of joints of the Assembly alike.
//!
//! A joint belongs to one assembly, its home: the lowest component holding both its connectors' owners. Between parts
//! of the root it is the root's, between parts of a subassembly the subassembly's, and an assembly never shows nor
//! drives the joints of the subassemblies in it. A joint of [`JointScope::Global`] is shown and driven from the root as
//! well, so a slider of a subassembly is moved from the top; at the root its home already is the root and the scope
//! changes nothing. A joint with no home (a connector lost) is shown at the root instead of vanishing: it would be
//! invisible, unselectable and undeletable while still in the document. A mate lives at the lowest component holding
//! every component it holds; one holding fewer than two is shown at the root, for the same reason.

use crate::records::{ComponentRec, JointRec, JointScope, MateKind, MateRec, RelationRec};
use crate::{AnyId, DocView, Id};

/// The lowest component holding every one of `owners`, each counted as holding itself; `None` for no owner or no
/// common holder.
fn holder_of(view: DocView<'_>, owners: &[Id<ComponentRec>]) -> Option<Id<ComponentRec>> {
    let components = view.components();
    let (first, rest) = owners.split_first()?;
    let above: Vec<Vec<Id<ComponentRec>>> = rest.iter().map(|owner| components.ancestry(*owner)).collect();
    components.ancestry(*first).into_iter().find(|c| above.iter().all(|chain| chain.contains(c)))
}

/// The components a joint joins: the owners of its two connectors, first then second; fewer when a connector is gone.
#[must_use]
pub fn joint_parts(view: DocView<'_>, joint: &JointRec) -> Vec<Id<ComponentRec>> {
    [joint.first, joint.second].iter().filter_map(|c| view.connector(*c).map(|c| c.owner)).collect()
}

/// The components a mate holds: the members of a group, the owners of the walls and the tab of a width, the owners of
/// the two surfaces of a tangency.
#[must_use]
pub fn mate_parts(view: DocView<'_>, mate: &MateRec) -> Vec<Id<ComponentRec>> {
    match &mate.kind {
        MateKind::Group { members } => members.clone(),
        MateKind::Width(width) => [width.first_wall, width.second_wall, width.tab]
            .iter()
            .filter_map(|c| view.connector(*c).map(|c| c.owner))
            .collect(),
        MateKind::Tangent(tangent) => vec![tangent.first.owner, tangent.second.owner],
    }
}

/// THE HOME OF A JOINT: the lowest component holding both its connectors' owners; `None` when a connector is gone.
#[must_use]
pub fn joint_home(view: DocView<'_>, joint: &JointRec) -> Option<Id<ComponentRec>> {
    let owners = joint_parts(view, joint);
    if owners.len() == 2 { holder_of(view, &owners) } else { None }
}

/// The home of a mate: the lowest component holding every one of its components; `None` for fewer than two.
#[must_use]
pub fn mate_home(view: DocView<'_>, mate: &MateRec) -> Option<Id<ComponentRec>> {
    let owners = mate_parts(view, mate);
    if owners.len() < 2 { None } else { holder_of(view, &owners) }
}

/// Whether `joint` is shown and driven in the context `at`: in its home, and at the root as well for a global joint.
#[must_use]
pub fn joint_acts_in(view: DocView<'_>, joint: &JointRec, at: Id<ComponentRec>) -> bool {
    let root = view.root();
    match joint_home(view, joint) {
        None => at == root,
        Some(home) => home == at || (joint.scope == JointScope::Global && at == root && home != root),
    }
}

/// Whether `mate` is shown and solved in the context `at`: in its home; at the root when it has none.
#[must_use]
pub fn mate_acts_in(view: DocView<'_>, mate: &MateRec, at: Id<ComponentRec>) -> bool {
    match mate_home(view, mate) {
        Some(home) => home == at,
        None => at == view.root(),
    }
}

/// One rule of an assembly: what holds its parts together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssemblyRule {
    /// A joint between two connectors.
    Joint(Id<JointRec>),
    /// A mate (a group, a width, a tangency).
    Mate(Id<MateRec>),
    /// A relation between the freedoms of joints.
    Relation(Id<RelationRec>),
}

impl AssemblyRule {
    /// The record.
    #[must_use]
    pub fn id(self) -> AnyId {
        match self {
            AssemblyRule::Joint(id) => AnyId::Joint(id),
            AssemblyRule::Mate(id) => AnyId::Mate(id),
            AssemblyRule::Relation(id) => AnyId::Relation(id),
        }
    }

    /// The place it was made at among the records of the document: one allocator makes every id.
    #[must_use]
    pub fn made_at(self) -> u64 {
        match self {
            AssemblyRule::Joint(id) => id.raw(),
            AssemblyRule::Mate(id) => id.raw(),
            AssemblyRule::Relation(id) => id.raw(),
        }
    }
}

/// THE RULES THE ASSEMBLY `at` SHOWS, in the order they were made: the joints and mates acting in it, and the
/// relations of those joints. What the panel of joints and the tree's panel of mates list, one list for both.
#[must_use]
pub fn rules_in(view: DocView<'_>, at: Id<ComponentRec>) -> Vec<AssemblyRule> {
    let acts = |joint: Id<JointRec>| view.joint(joint).is_some_and(|j| joint_acts_in(view, j, at));
    let mut all: Vec<AssemblyRule> =
        view.joints().iter().filter(|j| joint_acts_in(view, j, at)).map(|j| AssemblyRule::Joint(j.id)).collect();
    all.extend(view.mates().iter().filter(|m| mate_acts_in(view, m, at)).map(|m| AssemblyRule::Mate(m.id)));
    all.extend(
        view.relations()
            .iter()
            .filter(|r| acts(r.first.joint) || acts(r.second.joint))
            .map(|r| AssemblyRule::Relation(r.id)),
    );
    all.sort_by_key(|rule| rule.made_at());
    all
}
