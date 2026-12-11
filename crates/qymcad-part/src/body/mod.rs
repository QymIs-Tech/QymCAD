//! The body tools of the Part: what works whole bodies. The boolean of two bodies, the mirror and the patterns of a
//! body, a piece made a part, the section of the view (no step, Esc restores the picture), the measure in 3D, and the
//! move of a body inside its part by the arrows and rings of a gizmo (the command "Move", and a Move node reopened). A
//! click on a body with nothing in hand selects it and a drag on it turns the view: the gizmo comes with its command.
//! The one job owned here: these tools, their specs, hooks and contracts, and what only they share - the slots of a
//! body and of a plane, the refusal of a part with no body, the fixtures of their contracts.

mod array;
mod boolean;
mod copied;
mod gizmo;
mod measure;
mod mirror;
mod piece;
mod section;

use std::sync::Arc;
use std::time::Duration;

use qymcad_doc::{Refusal, body_display_name};
use qymcad_math::{Box3, Point3};
use qymcad_phrase::{Key, key};
use qymcad_pick::WantKind;
use qymcad_tool::{
    BodyOutcome, Budget, FixtureRef, OptionWords, Outcome, SlotKey, SlotSpec, SlotValue, Tool, ToolContract, ToolId,
    ToolRead, ToolSpec, ToolStart, ToolState, usual,
};

use crate::common::{
    BUDGET, PartFault, SlotWords, ToolGroup, bench, body_value, command_spec, empty_click, fixture, head, plane_value,
    refused, slot, tool_id,
};

/// The boolean of two bodies.
pub(crate) const BOOLEAN: &str = "boolean";
/// The mirror of a body.
pub(crate) const MIRROR: &str = "mirror";
/// The linear pattern of a body.
pub(crate) const ARRAY_LINEAR: &str = "array-linear";
/// The circular pattern of a body.
pub(crate) const ARRAY_CIRCULAR: &str = "array-circular";
/// A piece of a split made a part of its own.
pub(crate) const PIECE_TO_PART: &str = "piece-to-part";
/// The section of the view.
pub(crate) const SECTION: &str = "section";
/// The measure in 3D.
pub(crate) const MEASURE: &str = "measure";
/// The move of a body inside its part: its numbers at the arms and the rings of a gizmo.
pub(crate) const GIZMO_STEP: &str = "gizmo-step";

/// A tool of the group with its contract, as each module builds it.
struct Built {
    tool: Arc<dyn Tool>,
    contract: ToolContract,
}

/// The body tools and their contracts.
#[must_use]
pub(crate) fn group() -> ToolGroup {
    let mut group = ToolGroup::default();
    let all = [
        boolean::built(),
        mirror::built(),
        array::linear(),
        array::circular(),
        piece::built(),
        section::built(),
        measure::built(),
        gizmo::step(),
    ];
    for built in all {
        match built {
            Ok(built) => {
                group.tools.push(built.tool);
                group.contracts.push(built.contract);
            }
            Err(fault) => group.faults.push(fault),
        }
    }
    // a click on a body of the part worked in, with nothing in hand, stands the gizmo of its move at it, as a click on
    // a part does in an assembly; the click selects what it lands on as well, for a command taken after it
    match id(GIZMO_STEP) {
        Ok(tool) => group.grabs.push(qymcad_tool::BodyGrab {
            by: qymcad_tool::GrabBy::Click,
            wants: qymcad_pick::Wants { kinds: vec![WantKind::Body], scope: qymcad_pick::PickScope::InContext },
            tool: qymcad_tool::ToolRun { tool, preset: None },
            hands: qymcad_tool::GrabHands::Nothing,
        }),
        Err(fault) => group.faults.push(fault),
    }
    group
}

/// The id of a tool of the Part.
fn id(code: &str) -> Result<ToolId, PartFault> {
    Ok(tool_id(&bench()?, code)?)
}

/// The words of a slot of a body tool: what it asks, and the count of what it holds.
fn asking(ask: Key) -> SlotWords {
    SlotWords { ask, readout: key!("opt-selected-n") }
}

/// THE READOUT OF THE BODY A SLOT HOLDS, named in the words `words` (`name` its argument): the released bars said
/// "Body: name" for the body a pattern copies and "A = name", "B = name" for the bodies of a boolean.
fn body_readout(read: &ToolRead<'_>, state: &ToolState, slot: &SlotKey, words: Key) -> Option<OptionWords> {
    let naming = usual::SlotNaming { slot: slot.clone(), words, arg: "name" };
    let body = state.values(slot).first().and_then(SlotValue::body);
    usual::slot_readout(state, &naming, body.map(|body| body_display_name(&read.doc, body)))
}

/// A slot of one body of the part worked in, taken from the selection: a face, an edge or a vertex picked is taken as
/// its body. The Part's one slot ([`crate::common::slot`]) of a body.
fn body_slot(key: SlotKey, ask: Key) -> SlotSpec {
    slot(key, asking(ask), vec![WantKind::Body])
}

/// A tool that works a body of the part refuses to be taken in a part with no body: there is nothing to pick.
///
/// # Errors
///
/// `msg-no-body` when the part worked in holds no node that makes a body.
fn needs_body(read: &ToolRead<'_>) -> Result<(), Refusal> {
    crate::common::needs_body(read, key!("msg-no-body"))
}

/// THE START OF A BODY TOOL that takes what was selected and asks nothing more: refused in a part with no body
/// ([`needs_body`]), else in hand with the selection ([`qymcad_tool::usual::start_from_selection`]).
///
/// # Errors
///
/// `msg-no-body` when the part worked in holds no node that makes a body.
fn start_with_body(spec: &ToolSpec, start: &ToolStart, read: &ToolRead<'_>) -> Result<ToolState, Refusal> {
    needs_body(read)?;
    Ok(usual::start_from_selection(spec, start))
}

/// The fixtures the contracts of the group start from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fixture {
    /// A 40 x 30 x 10 block in the first part: a 40 x 30 rectangle on XY extruded 10.
    Block,
    /// A 40 x 20 x 10 block far off the vertical axis, from (200, -10) to (240, 10): seen from that axis it is 5.7 deg
    /// wide, so even 52 copies turned about it stand apart.
    BlockOffAxis,
    /// The block split 5 below its top, the lower piece grown by a boss reaching 1000 mm^3 into the upper one, the
    /// upper piece selected.
    PiecesUpperPicked,
    /// A 40 x 30 x 10 box about the origin moved by nothing, opened from a file of the released program.
    BlockMovedInFile,
}

impl Fixture {
    /// The fixture of a contract.
    fn of(self) -> Result<FixtureRef, PartFault> {
        let code = match self {
            Fixture::Block => "block",
            Fixture::BlockOffAxis => "block-off-axis",
            Fixture::PiecesUpperPicked => "overlapping-pieces-upper-picked",
            Fixture::BlockMovedInFile => "block-moved-in-file",
        };
        Ok(fixture(code)?)
    }
}

/// A box-shaped body of the contracts: six faces and twelve edges, its volume and its bounds.
fn block(volume: f64, bounds: Box3) -> Outcome {
    Outcome::Body(BodyOutcome { volume, faces: Some(6), edges: Some(12), bounds })
}

/// The bounds of a body of the contracts: from the origin to `far`, the corner opposite it.
fn from_origin(far: Point3) -> Box3 {
    Box3::of_points([Point3::ORIGIN, far])
}

/// The time a view tool may take: 10 s and 2 s.
const VIEW_BUDGET: Budget = Budget { apply: Duration::from_secs(10), frame: Duration::from_millis(2000) };
