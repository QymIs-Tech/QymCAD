//! The path of an operation as the Machining shows and writes it: computed by the one door of the CAM's data
//! ([`qymcad_cam::operation_path`]) against the section's setup and part, and drawn in the world in the four looks of a
//! path. The one job owned here: the path of any operation for the preview of its tool, the view at rest and the
//! program written.

use qymcad_cam::{CamOperation, CamRefusal, CamSection, OperationInput, PathOf, operation_path};
use qymcad_doc::Refusal;
use qymcad_math::tol;
use qymcad_raster::{Dash, OverDepth, Overlay, OverlayRole, Space, Stroke};
use qymcad_toolpath::RunKind;

use crate::section::told;

/// The width of the lines of the path drawn, points: a line of a sketch at rest, so the path reads beside the edges.
const PATH_LINE: f64 = 1.5;
/// The dash of a rapid, points: the rapids of a path read apart from its cuts as a broken line.
const RAPID_DASH: f64 = 4.0;

/// THE PATH OF THE OPERATION `op` as the section holds its setup and its part ([`operation_path`]).
///
/// # Errors
///
/// The setup or the part is gone, the setup does not measure, the path is refused.
pub(crate) fn path_of(op: &CamOperation, held: &CamSection) -> Result<PathOf, Refusal> {
    let refused = |refusal: CamRefusal| told(&refusal);
    let setup = held.setup(op.setup).ok_or_else(|| refused(CamRefusal::NoSuchSetup { setup: op.setup }))?;
    let laid = held.measured(setup).map_err(refused)?;
    let part = held.part(op.part()).ok_or_else(|| refused(CamRefusal::ChainNotOfCopy))?;
    operation_path(OperationInput { op, setup: laid, part }).map_err(refused)
}

/// THE PATH OF THE OPERATION `op` LAID IN THE WORLD: every run of its path drawn by the toolpath's one drawing, its
/// points carried from the frame of the setup to the world by the setup's zero - the preview of a tool and the path at
/// rest drawn alike. The refusal of a path that is not computed.
pub(crate) fn path_in_world(op: &CamOperation, held: &CamSection) -> Result<Vec<Overlay>, Refusal> {
    let path = path_of(op, held)?;
    let zero = path.zero.to_vec();
    Ok(path
        .toolpath
        .drawn(tol::SAG_MAX)
        .into_iter()
        .map(|run| {
            let look = run_look(run.kind);
            let points = run.points.into_iter().map(|p| p + zero).collect();
            Overlay::Lines { space: Space::World, points, role: look.role, stroke: look.stroke }
        })
        .collect())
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
