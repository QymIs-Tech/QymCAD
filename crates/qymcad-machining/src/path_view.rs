//! The path of an operation as the Machining shows and writes it: computed by the one door of the CAM's data
//! ([`qymcad_cam::laid_path`], at every copy of the operation) against the section's setup and part, and drawn in the
//! world in the four looks of a
//! path. The one job owned here: the path of any operation for the preview of its tool, the view at rest and the
//! program written.

use std::any::Any;
use std::sync::Arc;

use qymcad_cam::{
    CamOperation, CamRefusal, CamSection, OperationDraft, OperationInput, OperationParts, PathOf, SetupId, SetupLaid,
};
use qymcad_doc::Refusal;
use qymcad_math::{Fnv128, tol};
use qymcad_ops::{Derive, DeriveAsk, DerivedFacts, Keeps};
use qymcad_phrase::{Phrase, Said, key};
use qymcad_raster::{Dash, OverDepth, Overlay, OverlayRole, Space, Stroke};
use qymcad_toolpath::RunKind;

use crate::derived::{Seen, seen};
use crate::section::told;

/// The width of the lines of the path drawn, points: a line of a sketch at rest, so the path reads beside the edges.
const PATH_LINE: f64 = 1.5;
/// The dash of a rapid, points: the rapids of a path read apart from its cuts as a broken line.
const RAPID_DASH: f64 = 4.0;

/// The operation `op` of `held` as a draft with its tool whole ([`CamSection::draft`]).
///
/// # Errors
///
/// The table does not hold its tool.
pub(crate) fn held_draft(op: &CamOperation, held: &CamSection) -> Result<OperationDraft, Refusal> {
    held.draft(op).ok_or_else(|| told(&CamRefusal::NoSuchTool { tool: op.tool }))
}

/// The setup `id` of `held` as it stands in the world.
///
/// # Errors
///
/// The setup is gone, or does not measure.
pub(crate) fn setup_measured(id: SetupId, held: &CamSection) -> Result<SetupLaid, CamRefusal> {
    held.measured(held.setup(id).ok_or(CamRefusal::NoSuchSetup { setup: id })?)
}

/// THE PATH OF THE OPERATION `op` as the section holds its setup and its part, at every copy of it
/// ([`qymcad_cam::laid_path`]).
///
/// # Errors
///
/// The setup or the part is gone, the setup does not measure, the path is refused.
pub(crate) fn path_of(op: &OperationDraft, held: &CamSection) -> Result<PathOf, Refusal> {
    asked_of(op, held, |input| qymcad_cam::laid_path(input, &op.copies))
}

/// What `ask` answers of the operation `op` as the section holds its setup and its part.
fn asked_of<R>(
    op: &OperationDraft,
    held: &CamSection,
    ask: impl FnOnce(OperationInput<'_>) -> Result<R, CamRefusal>,
) -> Result<R, Refusal> {
    let refused = |refusal: CamRefusal| told(&refusal);
    let laid = setup_measured(op.setup, held).map_err(refused)?;
    let parts = OperationParts::of(held, &op.kind);
    ask(OperationInput { kind: &op.kind, tool: &op.tool, setup: laid, parts: &parts }).map_err(refused)
}

/// How many flat areas the cutter of `op` does not get over ([`qymcad_cam::flats_unreached`]).
///
/// # Errors
///
/// That of [`path_of`].
pub(crate) fn unreached(op: &OperationDraft, held: &CamSection) -> Result<usize, Refusal> {
    asked_of(op, held, qymcad_cam::flats_unreached)
}

/// THE PATH OF THE OPERATION `op` LAID IN THE WORLD: every run of its path drawn by the toolpath's one drawing, its
/// points carried from the frame of the setup to the world by the setup's zero - the preview of a tool and the path at
/// rest drawn alike. The refusal of a path that is not computed.
pub(crate) fn path_in_world(op: &OperationDraft, held: &CamSection) -> Result<Vec<Overlay>, Refusal> {
    path_of(op, held).map(|path| laid(&path))
}

/// The runs of `path` laid in the world.
pub(crate) fn laid(path: &PathOf) -> Vec<Overlay> {
    path.drawn(tol::SAG_MAX)
        .into_iter()
        .map(|run| {
            let look = run_look(run.kind);
            let points = run.points.into_iter().map(|p| path.frame.point(p)).collect();
            Overlay::Lines { space: Space::World, points, role: look.role, stroke: look.stroke }
        })
        .collect()
}

/// `run` of a path as it stands aside: while another path is the one looked at.
pub(crate) fn aside(mut run: Overlay) -> Overlay {
    if let Overlay::Lines { role, .. } = &mut run {
        *role = OverlayRole::PathAside;
    }
    run
}

/// The path of an operation, computed.
#[derive(Debug)]
pub(crate) struct PathFound {
    /// The path, in the frame of its setup: what a program is made of.
    pub(crate) path: PathOf,
    /// Its runs laid in the world: what the view draws.
    pub(crate) runs: Vec<Overlay>,
}

/// THE OPERATION `op` OF A SECTION READY TO BE ASKED FOR ITS PATH: its tool found, its setup measured, and the key its
/// path and what is worked out of it are held under.
pub(crate) struct PathAt<'a> {
    asked: PathAsked<'a>,
    held: &'a CamSection,
    setup: SetupLaid,
    key: u128,
}

impl<'a> PathAt<'a> {
    /// The operation `op` of `held`.
    ///
    /// # Errors
    ///
    /// The table does not hold its tool; its setup is gone or does not measure.
    pub(crate) fn of(op: &'a CamOperation, held: &'a CamSection) -> Result<PathAt<'a>, CamRefusal> {
        let tool = held.tool(op.tool).ok_or(CamRefusal::NoSuchTool { tool: op.tool })?;
        let setup = setup_measured(op.setup, held)?;
        let asked = PathAsked { op, tool };
        let mut hash = Fnv128::new();
        hash.bytes(PATH_TAG.as_bytes());
        operation_in(&mut hash, asked, held);
        setup_in(&mut hash, setup);
        Ok(PathAt { asked, held, setup, key: hash.value() })
    }

    /// What the path is held under: equal keys, equal paths.
    pub(crate) fn key(&self) -> u128 {
        self.key
    }

    /// The operation and its tool.
    pub(crate) fn asked(&self) -> PathAsked<'a> {
        self.asked
    }

    /// Its setup, measured.
    pub(crate) fn laid(&self) -> SetupLaid {
        self.setup
    }

    /// THE PATH AT REST, in its setup and laid in the world: asked of the seat of derived values under its key
    /// ([`qymcad_ops::DerivedFacts::derived`]), so it is computed once by a job and every frame reads it - the view
    /// that draws it, the row of the plan that says why it is not there, the sample of a program.
    pub(crate) fn seen(&self, facts: &dyn DerivedFacts) -> Seen<Arc<PathFound>> {
        // the parts it cuts copied only when the path is not held yet: what the job reads the copy of each chain from
        let make = || -> Arc<dyn Derive> {
            let PathAsked { op, tool } = self.asked;
            let parts = OperationParts::of(self.held, &op.kind);
            let op = op.asked_with(tool.clone());
            Arc::new(PathLaid { op, setup: self.setup, parts })
        };
        seen(facts, &DeriveAsk { key: self.key, make: &make, keeps: Keeps::Document }, key!("cam-path-unfinished"))
    }
}

/// The path at rest of the operation `op` of `held` ([`PathAt::seen`]), or why there is none to ask for.
pub(crate) fn path_seen(op: &CamOperation, held: &CamSection, facts: &dyn DerivedFacts) -> Seen<Arc<PathFound>> {
    match PathAt::of(op, held) {
        Ok(at) => at.seen(facts),
        Err(refusal) => Seen::Refused(refusal.phrase()),
    }
}

/// An operation held and the tool of the table it names: what its path is keyed by.
#[derive(Clone, Copy)]
pub(crate) struct PathAsked<'a> {
    /// The operation.
    pub(crate) op: &'a CamOperation,
    /// Its tool.
    pub(crate) tool: &'a qymcad_cam::CamTool,
}

/// What the path of an operation is computed from put into the key `hash`: the digest of its kind with its values, of
/// its tool and of every part of `held` it cuts ([`qymcad_doc::record_digest`]) - equal keys, equal paths; a tool
/// changed in the table changes the key, a name given to the operation does not. Read every frame, so nothing is
/// cloned for it.
pub(crate) fn operation_in(hash: &mut Fnv128, asked: PathAsked<'_>, held: &CamSection) {
    hash.bytes(&qymcad_doc::record_digest(&asked.op.kind).to_le_bytes());
    hash.bytes(&qymcad_doc::record_digest(&asked.op.copies).to_le_bytes());
    hash.bytes(&qymcad_doc::record_digest(asked.tool).to_le_bytes());
    for part in asked.op.parts().into_iter().filter_map(|part| held.part(part)) {
        hash.bytes(&qymcad_doc::record_digest(part).to_le_bytes());
    }
}

/// The numbers of a setup as measured put into the key `hash`.
pub(crate) fn setup_in(hash: &mut Fnv128, setup: SetupLaid) {
    // the axes of the setup with its stock: a flat stock turned over keeps its zero, not its axes
    let axes = setup.frame.rotation.matrix();
    let turned = [axes.x, axes.y, axes.z].into_iter().flat_map(|v| [v.x, v.y, v.z]);
    let points = [setup.block.min, setup.block.max, setup.zero].into_iter().flat_map(|p| [p.x, p.y, p.z]);
    for number in points.chain(turned) {
        hash.bytes(&number.to_le_bytes());
    }
}

/// What tells the path of an operation apart from another value the Machining derives under its digest.
const PATH_TAG: &str = "machining-path";

/// The path of an operation laid in the world, computed off the window's thread.
struct PathLaid {
    op: OperationDraft,
    setup: SetupLaid,
    parts: OperationParts,
}

impl Derive for PathLaid {
    fn derive(&self) -> Result<Arc<dyn Any + Send + Sync>, Phrase> {
        let input = OperationInput { kind: &self.op.kind, tool: &self.op.tool, setup: self.setup, parts: &self.parts };
        let path = qymcad_cam::laid_path(input, &self.op.copies).map_err(|refusal| refusal.phrase())?;
        let runs = laid(&path);
        Ok(Arc::new(Arc::new(PathFound { path, runs })))
    }
}

/// How a run of a path is drawn.
#[derive(Clone, Copy, Debug)]
struct RunLook {
    /// Its colour by role.
    role: OverlayRole,
    /// Its line.
    stroke: Stroke,
}

/// The look of a run of a path: its role by its kind, the rapids dashed, hidden where the part stands in front.
fn run_look(kind: RunKind) -> RunLook {
    let solid = Stroke { width: PATH_LINE, dash: Dash::Solid, depth: OverDepth::Hidden };
    match kind {
        RunKind::Cut => RunLook { role: OverlayRole::PathCut, stroke: solid },
        RunKind::Rapid => RunLook {
            role: OverlayRole::PathRapid,
            stroke: Stroke { dash: Dash::Dashed { length: RAPID_DASH }, ..solid },
        },
        RunKind::Lead => RunLook { role: OverlayRole::PathLead, stroke: solid },
        RunKind::Plunge => RunLook { role: OverlayRole::PathPlunge, stroke: solid },
    }
}
