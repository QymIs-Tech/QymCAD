//! THE ASSEMBLY SOLVED IN THE FRAME of a gesture that changes only what the solve reads (a drive of a joint dragged
//! or played, parts pulled): the bodies, the sketches and the datums of the last derived data stand as they are, the
//! anchors are placed on them again and the assembly is solved for the revision of the frame, in the frame. The one
//! job owned here: the derived data of such a frame ([`crate::Rebuilder::moved`], [`crate::Moved::Solve`]).
//!
//! A run of the rebuild for every frame lays the revision of the frame and derives it on a job: the next frame lays a
//! newer one before it lands, and the run is asked to stop, so no frame of the drag showed a part moved. Reported
//! behaviour: the middle of a chain of parts dragged by 120 points moved 0.000 mm, the play of a slider ran 0 mm.

use qymcad_doc::DocState;
use qymcad_threads::ThreadBudget;

use crate::Derived;
use crate::anchors::{AnchorCtx, OnBodies, place_anchors};
use crate::assembly::{LaidOn, solve_assembly};
use crate::derived::{DerivedParts, Settle};

/// Which frame of a gesture is solved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameOf {
    /// A frame while the gesture goes on: no run is started for its revision.
    Going,
    /// The revision the gesture finished as: a run from the derived data follows once, so every node that reads a
    /// value the gesture set and every sketch on a face of a part it moved are built again.
    Finished,
}

/// The derived data of `state` with its assembly solved over the bodies of `memo`, the bodies, sketches and datums of
/// `memo` as they stand.
pub(crate) fn solved_frame(memo: &Derived, state: &DocState, threads: &ThreadBudget, frame: FrameOf) -> Derived {
    let view = state.view();
    let on = OnBodies { view, bodies: memo.bodies(), names: memo.names(), solved: memo.assembly() };
    let anchors = place_anchors(&AnchorCtx { on, evaluation: &state.evaluation });
    let laid = LaidOn { datums: memo.datums(), bodies: memo.bodies(), names: memo.names() };
    let assembly = solve_assembly(view, &state.evaluation, anchors, &laid, threads);
    let settle = match frame {
        FrameOf::Going => Settle::Settled,
        FrameOf::Finished => Settle::Again,
    };
    Derived::from_parts(DerivedParts {
        rev: memo.rev().next(),
        for_doc: Some(state.rev),
        for_key: Some(state.key),
        nodes: memo.nodes().clone(),
        bodies: memo.bodies().clone(),
        sketches: memo.sketches().clone(),
        datums: memo.datums().clone(),
        part_bodies: memo.part_bodies().clone(),
        assembly,
        names: memo.names_shared(),
        sources: memo.sources().clone(),
        report: memo.report().clone(),
        settle,
        witnesses: memo.witnesses_shared(),
        meshed_at: memo.meshed_at(),
    })
}
