//! What a drag of a body leads in an assembly context, read from the records alone (no solve), so the session's pull
//! of a mechanism and the gizmo of a component that tells which handles it shows read one rule. Which joints and mates
//! a context shows is the document's ([`qymcad_doc::joint_acts_in`], [`qymcad_doc::mate_home`]).
//!
//! A drag of a body leads, in this order: the joint that drives the grabbed component (or the component of the
//! context holding it) when that joint acts in the context; else the nearest component above the body that a joint
//! or a mate of the context acts on, moved by the solver; else the component standing directly in the context, moved
//! as it is, when nothing anywhere holds it; else nothing, and the drag goes to the camera. A grounded component is
//! never led: it is the reference. Reported behaviour: a part that no mate held handed the drag to the camera and could
//! be moved only by its gizmo; a joint promoted to the root was driven there by its handle but not by the pointer.

use std::collections::BTreeSet;

use qymcad_doc::{ComponentRec, DocView, Grounding, Id, JointRec, joint_acts_in, joint_parts, mate_home, mate_parts};

/// What a drag of a body leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragLead {
    /// The drag drives this joint.
    Joint {
        /// The joint.
        joint: Id<JointRec>,
    },
    /// The solver moves this component, and the mechanism follows.
    Pull {
        /// The component.
        component: Id<ComponentRec>,
    },
    /// This component, held by nothing, follows the pointer as it is.
    Free {
        /// The component.
        component: Id<ComponentRec>,
    },
    /// Nothing is led: the drag goes to the camera.
    Nothing,
}

/// A body grabbed in an assembly context: the component its body belongs to, and the context.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grab {
    /// The component whose body is grabbed.
    pub owner: Id<ComponentRec>,
    /// The assembly context the drag is made in.
    pub at: Id<ComponentRec>,
}

fn grounded(view: DocView<'_>, component: Id<ComponentRec>) -> bool {
    view.component(component).is_some_and(|c| c.grounding == Grounding::Grounded)
}

fn parent_of(view: DocView<'_>, component: Id<ComponentRec>) -> Option<Id<ComponentRec>> {
    view.component(component).and_then(|c| c.parent)
}

/// The joint that places `component` in the placement tree of the assembly: the first joint reaching it from the
/// grounded components (or, none of them held by a joint, from the joint owner of the smallest id), one joint per
/// component; `None` for a component the tree starts from or no joint reaches.
pub(super) fn driving_joint(view: DocView<'_>, component: Id<ComponentRec>) -> Option<Id<JointRec>> {
    let joints: Vec<&JointRec> = view.joints().iter().collect();
    let held: BTreeSet<Id<ComponentRec>> = joints.iter().flat_map(|j| joint_parts(view, j)).collect();
    let mut placed: BTreeSet<Id<ComponentRec>> =
        view.components().store().iter().filter(|c| c.grounding == Grounding::Grounded).map(|c| c.id).collect();
    if placed.iter().all(|p| !held.contains(p))
        && let Some(seed) = held.iter().next()
    {
        placed.insert(*seed);
    }
    if placed.contains(&component) {
        return None;
    }
    let mut grew = true;
    while grew {
        grew = false;
        for joint in &joints {
            let owners = joint_parts(view, joint);
            let [a, b] = owners[..] else { continue };
            let reached = match (placed.contains(&a), placed.contains(&b)) {
                (true, false) => b,
                (false, true) => a,
                (true, true) | (false, false) => continue,
            };
            if reached == component {
                return Some(joint.id);
            }
            placed.insert(reached);
            grew = true;
        }
    }
    None
}

/// The component standing directly in the context that holds the grabbed one; `None` when it is not under the
/// context.
fn child_of_context(view: DocView<'_>, grab: Grab) -> Option<Id<ComponentRec>> {
    let Grab { owner: mut walking, at } = grab;
    for _ in 0..=view.components().store().len() {
        let parent = parent_of(view, walking)?;
        if parent == at {
            return Some(walking);
        }
        walking = parent;
    }
    None
}

/// The joint a drag of `owner`'s body drives in the context `at`.
fn drive_joint(view: DocView<'_>, grab: Grab) -> Option<Id<JointRec>> {
    let Grab { owner, at } = grab;
    let acts = |joint: Id<JointRec>| view.joint(joint).is_some_and(|j| joint_acts_in(view, j, at));
    if !grounded(view, owner)
        && let Some(joint) = driving_joint(view, owner).filter(|j| acts(*j))
    {
        return Some(joint);
    }
    let held = child_of_context(view, grab).unwrap_or(owner);
    if held == owner || grounded(view, held) {
        return None;
    }
    driving_joint(view, held).filter(|j| acts(*j))
}

/// The nearest component from `owner` up to `at` that a joint or a mate of the context acts on.
fn pulled(view: DocView<'_>, grab: Grab) -> Option<Id<ComponentRec>> {
    let Grab { owner, at } = grab;
    let mut acting: BTreeSet<Id<ComponentRec>> = BTreeSet::new();
    for joint in view.joints().iter().filter(|j| joint_acts_in(view, j, at)) {
        acting.extend(joint_parts(view, joint));
    }
    for mate in view.mates().iter() {
        let owners = mate_parts(view, mate);
        let home = mate_home(view, mate);
        if home == Some(at) || (home.is_none() && owners.len() >= 2 && at == view.root()) {
            acting.extend(owners);
        }
    }
    let mut walking = Some(owner);
    for _ in 0..=view.components().store().len() {
        let component = walking?;
        if !grounded(view, component) && acting.contains(&component) {
            return Some(component);
        }
        if component == at {
            return None;
        }
        walking = parent_of(view, component);
    }
    None
}

/// The component directly in `at` holding `owner`, when nothing anywhere holds it or anything above it.
fn free(view: DocView<'_>, grab: Grab) -> Option<Id<ComponentRec>> {
    let Grab { owner, at } = grab;
    let mut held: BTreeSet<Id<ComponentRec>> = view.joints().iter().flat_map(|j| joint_parts(view, j)).collect();
    for mate in view.mates().iter() {
        held.extend(mate_parts(view, mate));
    }
    let mut walking = owner;
    for _ in 0..=view.components().store().len() {
        if held.contains(&walking) {
            return None;
        }
        let parent = parent_of(view, walking)?;
        if parent == at {
            return (!grounded(view, walking)).then_some(walking);
        }
        walking = parent;
    }
    None
}

/// WHAT A DRAG LEADS: the drag of the grabbed body in its context, by the order of the module documentation.
#[must_use]
pub fn drag_lead(view: DocView<'_>, grab: Grab) -> DragLead {
    if let Some(joint) = drive_joint(view, grab) {
        return DragLead::Joint { joint };
    }
    if let Some(component) = pulled(view, grab) {
        return DragLead::Pull { component };
    }
    match free(view, grab) {
        Some(component) => DragLead::Free { component },
        None => DragLead::Nothing,
    }
}
