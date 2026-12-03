//! Where a component stands in its parent and where the numbers of its gizmo put it there, in the axes of its parent
//! ([`PlaceComponent`]): the one job owned here, so a number typed at the gizmo and a handle dragged land in one place,
//! and the tool knows nothing of the frames of the component's parents.
//!
//! The axes are the parent's, not the world's: the gizmo stands on a component of the assembly worked in, and the old
//! gizmo moved it in that assembly's frame, so inside a subassembly turned in the world an arrow X runs along the
//! subassembly's X.

use qymcad_doc::{AnyId, ComponentRec, DocView, Id, Refusal};
use qymcad_math::{Placement, Rotation3};

use crate::seen::seen_world;
use crate::{DerivedFacts, GoalOrigin, PlaceComponent, PlacementGoal};

/// WHERE A COMPONENT STANDS IN ITS PARENT as it is seen: what the numbers of its gizmo read when it is taken.
///
/// # Errors
///
/// The component or its parent stands nowhere known (`seen_world`'s refusal).
pub fn seen_in_parent(
    view: DocView<'_>,
    facts: &dyn DerivedFacts,
    component: Id<ComponentRec>,
) -> Result<Placement, Refusal> {
    Ok(frames(view, facts, component)?.local)
}

/// WHERE A GOAL PUTS A COMPONENT in its parent: turned to the goal's turns, its origin where the goal says - at the
/// point given, or carried by the turn about the point that holds still.
///
/// # Errors
///
/// The component or its parent stands nowhere known (`seen_world`'s refusal).
pub fn placed_toward(
    view: DocView<'_>,
    facts: &dyn DerivedFacts,
    goal: PlacementGoal,
) -> Result<PlaceComponent, Refusal> {
    let Frames { local, parent } = frames(view, facts, goal.component)?;
    let rotation = Rotation3::from_turns(goal.turns);
    let shift = match goal.origin {
        GoalOrigin::At { point } => point.to_vec(),
        GoalOrigin::AtTurnedAbout { point, about } => {
            // the point of the turn in the component's own frame: it goes where the move carries it and holds still
            let own = local.inverse().point(parent.inverse().point(about)).to_vec();
            point.to_vec() + local.rotation.apply(own) - rotation.apply(own)
        }
        GoalOrigin::TurnedAbout { about } => {
            let about = parent.inverse().point(about).to_vec();
            let turn = rotation.after(local.rotation.inverse());
            about + turn.apply(local.shift - about)
        }
    };
    Ok(PlaceComponent { component: goal.component, placement: Placement { rotation, shift } })
}

/// A component as it is seen in its parent, and its parent as it is seen in the world.
struct Frames {
    local: Placement,
    parent: Placement,
}

/// The frames of `component`.
fn frames(view: DocView<'_>, facts: &dyn DerivedFacts, component: Id<ComponentRec>) -> Result<Frames, Refusal> {
    let world = seen_world(view, facts, AnyId::Component(component))?;
    let parent = match view.component(component).and_then(|c| c.parent) {
        Some(parent) => seen_world(view, facts, AnyId::Component(parent))?,
        None => Placement::IDENTITY,
    };
    Ok(Frames { local: world.then(parent.inverse()), parent })
}
