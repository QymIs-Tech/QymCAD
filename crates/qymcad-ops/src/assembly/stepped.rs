//! A step of a component's placement given in the axes of its parent, as the arrows and rings of its gizmo give it in
//! the assembly worked in, turned into where the component stands in its parent ([`PlaceComponent`]): the one job
//! owned here, so a number typed at the gizmo and a handle dragged land in one place, and the tool knows nothing of the
//! frames of the component's parents.
//!
//! The axes are the parent's, not the world's: the gizmo stands on a component of the assembly worked in, and the old
//! gizmo moved it in that assembly's frame, so inside a subassembly turned in the world an arrow X runs along the
//! subassembly's X.

use qymcad_doc::{AnyId, DocView, Refusal};
use qymcad_math::{Placement, Rotation3};

use crate::seen::seen_world;
use crate::{DerivedFacts, PlaceComponent, PlacementStep};

/// WHERE A STEP PUTS A COMPONENT in its parent: the component as it is seen in its parent, turned by the step's turns
/// about the parent's axes through the point the step names (about X, then Y, then Z), then shifted by the step's
/// shift along the parent's axes. A step of nothing leaves it where it stands.
///
/// # Errors
///
/// The component or its parent stands nowhere known (`seen_world`'s refusal).
pub fn stepped_placement(
    view: DocView<'_>,
    facts: &dyn DerivedFacts,
    step: PlacementStep,
) -> Result<PlaceComponent, Refusal> {
    let world = seen_world(view, facts, AnyId::Component(step.component))?;
    let parent = match view.component(step.component).and_then(|c| c.parent) {
        Some(parent) => seen_world(view, facts, AnyId::Component(parent))?,
        None => Placement::IDENTITY,
    };
    let local = world.then(parent.inverse());
    let about = parent.inverse().point(step.about).to_vec();
    let rotation = Rotation3::from_turns(step.turns);
    let turned = Placement { rotation, shift: about - rotation.apply(about) };
    let moved = local.then(turned).then(Placement::shift(step.shift));
    Ok(PlaceComponent { component: step.component, placement: moved })
}
