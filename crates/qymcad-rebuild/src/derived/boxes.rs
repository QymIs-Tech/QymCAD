//! THE BOX OF A BODY WHERE IT STANDS IN THE WORLD, kept beside the body: the one job owned here is that box, made once
//! for a place of the body. A tool laying its handles on every frame reads the box of what its component shows (the
//! gizmo stands at its middle): with nothing kept, the gizmo of the sample frame placed every vertex of its 137
//! bodies four times a frame, the view only turning.
//!
//! The boxes are kept with the body ([`BoxMemo`]), shared by every copy of its record as the lighter meshes are: the
//! next revision takes a body it does not build again as a copy of the last one, and finds the box laid there. A body
//! standing again under another key starts with none of its own: the bodies of one shape stand at as many places as
//! there are of them, and one memo between them would let go of a place at every body.

use std::sync::{Arc, Mutex, PoisonError};

use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Box3, Placement};

use super::BodyDerived;

/// How many places of a body a memo keeps a box for, the latest first: the place it stands, and the one it stood at
/// when a gesture began (the gizmo reads the data of that moment while the frames move the body).
const KEPT: usize = 2;

/// The boxes of a body in the world, by place. A copy shares them; a body built anew starts with none. What a body is
/// does not depend on what was remembered of it, so two memos are always equal.
#[derive(Clone, Default)]
pub(crate) struct BoxMemo {
    kept: Arc<Mutex<Vec<PlacedBox>>>,
}

/// The box of the body at one place.
#[derive(Clone, Copy)]
struct PlacedBox {
    world: Placement,
    bounds: Box3,
}

impl PartialEq for BoxMemo {
    fn eq(&self, _other: &BoxMemo) -> bool {
        true
    }
}

impl core::fmt::Debug for BoxMemo {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("BoxMemo").finish_non_exhaustive()
    }
}

impl BodyDerived {
    /// THE BOX OF THIS BODY STANDING AT `world`: the box of its mesh where it stands as it was made, else every vertex
    /// of its mesh placed, once for a place; [`Box3::Empty`] for a mesh of no vertex.
    #[must_use]
    pub fn world_box(&self, world: Placement) -> Box3 {
        if world == Placement::IDENTITY {
            return self.built.mesh().bounds();
        }
        let mut kept = self.boxes.kept.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(found) = kept.iter().find(|placed| placed.world == world) {
            return found.bounds;
        }
        let vertices = self.built.mesh().vertices();
        did(WorkKind::VertexPlaced, vertices.len());
        let bounds = Box3::of_points(vertices.iter().map(|p| world.point(*p)));
        kept.insert(0, PlacedBox { world, bounds });
        kept.truncate(KEPT);
        bounds
    }
}
