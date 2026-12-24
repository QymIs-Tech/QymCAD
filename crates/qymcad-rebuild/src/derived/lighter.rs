//! The mesh a node made of a mesh body reads: the body's mesh made lighter within the simplification the node asks
//! ([`BodyDerived::lighter`]). The one job owned here: hand that mesh, simplified at most once per distance for one
//! mesh of a body, so the count of a recognition before Enter and the build after it read one mesh and pay its
//! simplification once.
//!
//! The lighter meshes are kept beside the body ([`LighterMemo`]), shared by every copy of its record: the next
//! revision takes a body it does not build again as a copy of the last one, and so finds what the count made. Each is
//! held against the mesh it was made of, so a record whose mesh another build replaced makes its own.

use std::sync::{Arc, Mutex, PoisonError, Weak};

use qymcad_doc::NameId;
use qymcad_math::Length;
use qymcad_mesh::{Built, Mesh, Simplifying};

use super::BodyDerived;

/// How many lighter meshes the bodies sharing one memo keep, the latest asked first: the count of a recognition and
/// its build ask one distance, so one serves both; the second keeps the distance asked before it, so a value typed and
/// typed back, or a body rebuilt beside the one it was copied from, does not simplify again. Each is lighter than the
/// mesh it was made of.
const KEPT: usize = 2;

/// The lighter meshes of a body. A copy shares them (a clone of the record carries them to the next revision); a body
/// built anew starts with none. What a body is does not depend on what was remembered of it, so two memos are always
/// equal.
#[derive(Clone, Default)]
pub(crate) struct LighterMemo {
    kept: Arc<Mutex<Vec<Lighter>>>,
}

impl PartialEq for LighterMemo {
    fn eq(&self, _other: &LighterMemo) -> bool {
        true
    }
}

impl core::fmt::Debug for LighterMemo {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("LighterMemo").finish_non_exhaustive()
    }
}

/// One lighter mesh: the body's mesh it is made of (by its place; the weak hold keeps the place from being given to
/// another mesh while it is kept), the distance, and the mesh once it is made.
struct Lighter {
    of: Weak<Built<NameId>>,
    within: Within,
    mesh: Arc<MadeOnce>,
}

/// A lighter mesh once it is made: held locked while it is made, so a second reader asking meanwhile waits for that one
/// instead of making it again - and makes its own where the first was stopped.
#[derive(Default)]
struct MadeOnce {
    mesh: Mutex<Option<Arc<Mesh>>>,
}

/// The distance a mesh is made lighter within, by the bits of its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Within {
    /// Zero, less, or not a number: every triangle kept as the mesh came.
    AsItCame,
    /// Simplified within this distance.
    Simplified {
        /// The bits of the distance, mm.
        bits: u64,
    },
}

impl Within {
    /// The distance `within` asks.
    fn of(within: Length) -> Within {
        if within.mm > 0.0 { Within::Simplified { bits: within.mm.to_bits() } } else { Within::AsItCame }
    }
}

impl BodyDerived {
    /// THE MESH A NODE MADE OF A MESH BODY READS - a recognition, the count of its surfaces before Enter, a mesh made
    /// solid: the body's mesh made lighter within `within` ([`Mesh::simplified`]); `within` of zero or less, or not a
    /// number, keeps every triangle as the mesh came. Made once per distance and kept beside the body, so every reader
    /// of one distance reads the same mesh. `None` when `how` said to stop, and nothing is kept.
    #[must_use]
    pub fn lighter(&self, within: Length, how: Simplifying<'_>) -> Option<Arc<Mesh>> {
        let asked = Within::of(within);
        let cell = self.lighter.cell(&self.built, asked);
        let mut made = cell.mesh.lock().unwrap_or_else(PoisonError::into_inner);
        if made.is_none() {
            *made = Some(Arc::new(mesh_within(self.built.mesh(), within, how)?));
        }
        made.clone()
    }
}

/// `mesh` made lighter within `within`, every triangle kept where it asks for no simplification: what a node made of a
/// mesh body reads ([`BodyDerived::lighter`]), of a mesh that stands as no body yet. `None` when `how` said to stop.
#[must_use]
pub fn mesh_within(mesh: &Mesh, within: Length, how: Simplifying<'_>) -> Option<Mesh> {
    match Within::of(within) {
        Within::Simplified { .. } => mesh.simplified(within, how),
        Within::AsItCame => Some(mesh.clone()),
    }
}

impl LighterMemo {
    /// Where the mesh `of` made lighter within `within` is kept, taken as the latest asked; a new place, empty, when
    /// none is. Meshes no body holds any more are let go first, then the oldest past [`KEPT`].
    fn cell(&self, of: &Arc<Built<NameId>>, within: Within) -> Arc<MadeOnce> {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        kept.retain(|held| held.of.strong_count() > 0);
        let same = |held: &Lighter| held.within == within && core::ptr::eq(held.of.as_ptr(), Arc::as_ptr(of));
        let held = match kept.iter().position(same) {
            Some(at) => kept.remove(at),
            None => Lighter { of: Arc::downgrade(of), within, mesh: Arc::default() },
        };
        let cell = Arc::clone(&held.mesh);
        kept.insert(0, held);
        kept.truncate(KEPT);
        cell
    }
}
