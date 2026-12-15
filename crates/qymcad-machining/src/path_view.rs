//! The path of an operation as the Machining shows and writes it: computed by the one door of the CAM's data
//! ([`qymcad_cam::operation_path`]) against the section's setup and part, and drawn in the world in the four looks of a
//! path. The one job owned here: the path of any operation for the preview of its tool, the view at rest and the
//! program written.

use std::any::Any;
use std::sync::Arc;

use qymcad_cam::{
    CamOperation, CamRefusal, CamSection, ImportedPart, OperationDraft, OperationInput, OperationParts, PathOf,
    SetupId, SetupLaid, operation_path,
};
use qymcad_doc::Refusal;
use qymcad_math::tol;
use qymcad_ops::{Derive, DeriveAsk, DerivedAnswer, DerivedFacts};
use qymcad_phrase::{Phrase, Said, key};
use qymcad_raster::{Dash, OverDepth, Overlay, OverlayRole, Space, Stroke};
use qymcad_toolpath::RunKind;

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
fn setup_measured(id: SetupId, held: &CamSection) -> Result<SetupLaid, CamRefusal> {
    held.measured(held.setup(id).ok_or(CamRefusal::NoSuchSetup { setup: id })?)
}

/// THE PATH OF THE OPERATION `op` as the section holds its setup and its part ([`operation_path`]).
///
/// # Errors
///
/// The setup or the part is gone, the setup does not measure, the path is refused.
pub(crate) fn path_of(op: &OperationDraft, held: &CamSection) -> Result<PathOf, Refusal> {
    let refused = |refusal: CamRefusal| told(&refusal);
    let laid = setup_measured(op.setup, held).map_err(refused)?;
    let parts = OperationParts::of(held, &op.kind);
    operation_path(OperationInput { kind: &op.kind, tool: &op.tool, setup: laid, parts: &parts }).map_err(refused)
}

/// THE PATH OF THE OPERATION `op` LAID IN THE WORLD: every run of its path drawn by the toolpath's one drawing, its
/// points carried from the frame of the setup to the world by the setup's zero - the preview of a tool and the path at
/// rest drawn alike. The refusal of a path that is not computed.
pub(crate) fn path_in_world(op: &OperationDraft, held: &CamSection) -> Result<Vec<Overlay>, Refusal> {
    path_of(op, held).map(|path| laid(&path))
}

/// The runs of `path` laid in the world.
fn laid(path: &PathOf) -> Vec<Overlay> {
    path.drawn(tol::SAG_MAX)
        .into_iter()
        .map(|run| {
            let look = run_look(run.kind);
            let points = run.points.into_iter().map(|p| path.frame.point(p)).collect();
            Overlay::Lines { space: Space::World, points, role: look.role, stroke: look.stroke }
        })
        .collect()
}

/// The path of an operation at rest, as the view has it.
pub(crate) enum PathSeen {
    /// Computed: the runs laid in the world.
    Laid(Arc<[Overlay]>),
    /// Being computed.
    Waiting,
    /// Not computed, for this reason.
    Refused(Phrase),
}

/// THE PATH OF THE OPERATION `op` AT REST, laid in the world: asked of the seat of derived values under the digest of
/// the operation, its setup as measured and its part ([`qymcad_ops::DerivedFacts::derived`]), so it is computed once
/// by a job and every frame reads it - the view that draws it and the row of the plan that says why it is not there.
pub(crate) fn path_seen(op: &CamOperation, held: &CamSection, facts: &dyn DerivedFacts) -> PathSeen {
    let unfinished = || PathSeen::Refused(Phrase::new(key!("cam-path-unfinished")));
    let Some(tool) = held.tool(op.tool) else {
        return PathSeen::Refused(CamRefusal::NoSuchTool { tool: op.tool }.phrase());
    };
    let setup = match setup_measured(op.setup, held) {
        Ok(setup) => setup,
        Err(refusal) => return PathSeen::Refused(refusal.phrase()),
    };
    let parts: Vec<&ImportedPart> = op.parts().into_iter().filter_map(|part| held.part(part)).collect();
    let key = path_key(PathAsked { op, tool }, setup, &parts);
    // the parts it cuts copied only when the path is not held yet: what the job reads the copy of each chain from
    let make = || -> Arc<dyn Derive> {
        let op = OperationDraft { setup: op.setup, name: op.name.clone(), tool: tool.clone(), kind: op.kind.clone() };
        let parts = OperationParts::of(held, &op.kind);
        Arc::new(PathLaid { op, setup, parts })
    };
    match facts.derived(&DeriveAsk { key, make: &make }) {
        DerivedAnswer::Ready(value) => {
            value.downcast::<Arc<[Overlay]>>().map_or_else(|_| unfinished(), |runs| PathSeen::Laid(Arc::clone(&runs)))
        }
        DerivedAnswer::Waiting => PathSeen::Waiting,
        DerivedAnswer::Refused(phrase) => PathSeen::Refused(phrase),
        DerivedAnswer::Unfinished => unfinished(),
    }
}

/// An operation held and the tool of the table it names: what its path is keyed by.
#[derive(Clone, Copy)]
struct PathAsked<'a> {
    /// The operation.
    op: &'a CamOperation,
    /// Its tool.
    tool: &'a qymcad_cam::CamTool,
}

/// The key of the path of an operation: the digest of the operation, of its tool and of every part it cuts
/// ([`qymcad_doc::record_digest`]), with the numbers of its setup as measured - equal keys, equal paths; a tool changed
/// in the table changes the key. Read every frame, so nothing is cloned for it.
fn path_key(asked: PathAsked<'_>, setup: SetupLaid, parts: &[&ImportedPart]) -> u128 {
    let mut hash = qymcad_math::Fnv128::new();
    hash.bytes(PATH_TAG.as_bytes());
    hash.bytes(&qymcad_doc::record_digest(asked.op).to_le_bytes());
    hash.bytes(&qymcad_doc::record_digest(asked.tool).to_le_bytes());
    for part in parts {
        hash.bytes(&qymcad_doc::record_digest(*part).to_le_bytes());
    }
    // the axes of the setup with its stock: a flat stock turned over keeps its zero, not its axes
    let axes = setup.frame.rotation.matrix();
    let turned = [axes.x, axes.y, axes.z].into_iter().flat_map(|v| [v.x, v.y, v.z]);
    let points = [setup.stock.min, setup.stock.max, setup.zero].into_iter().flat_map(|p| [p.x, p.y, p.z]);
    for number in points.chain(turned) {
        hash.bytes(&number.to_le_bytes());
    }
    hash.value()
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
        let path = operation_path(input).map_err(|refusal| refusal.phrase())?;
        let runs: Arc<[Overlay]> = Arc::from(laid(&path));
        Ok(Arc::new(runs))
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
