//! The side of its curves a contour and a chamfer are cut on: chosen in the box of the tool, or turned over by a click
//! on the arrow that stands on the curve and points to the cutter. The one job owned here: that choice, its row, its
//! arrow, and the side a request asks.

use qymcad_cam::{CamSection, ContourSide, CurvesTaken, OperationDraft, OperationKind};
use qymcad_curve2::{Closure, Contour, Winding};
use qymcad_math::{Point2, Unit3, Vec2};
use qymcad_phrase::key;
use qymcad_tool::kit::KitFault;
use qymcad_tool::{
    BoxRow, Drives, HandleClick, HandleItem, HandleKey, HandleKind, HandlePlace, HandleRate, HandleSpec, ModeCase,
    ModeIs, Outcome, SectionRequest, ToolSpec, ToolState,
};

use crate::card_fields::{Choosable, Offered};
use crate::op_choice::OpChoice;
use crate::path_view::setup_measured;

/// THE SIDE THE CUTTER RUNS ON: outside until the other is chosen.
const SIDE: OpChoice<ContourSide> = OpChoice {
    group: "side",
    caption: key!("cam-contour-side"),
    all: &[
        Offered::new(ContourSide::Outside, Choosable { code: "outside", word: key!("cam-contour-outside") }),
        Offered::new(ContourSide::Inside, Choosable { code: "inside", word: key!("cam-contour-inside") }),
    ],
    usual: ContourSide::Outside,
};

/// The arrow on the curve that points to the cutter.
const ARROW: &str = "side-arrow";

/// How far along the edge it stands on the arrow is, a share of the edge: off its middle, where the arrow of the depth
/// of an open run stands, and off its ends, where the mark of the start stands.
const ALONG: f64 = 0.25;

/// The choice of the side and its arrow put on the spec of a tool.
///
/// # Errors
///
/// A code is no code.
pub(crate) fn put_on(spec: &mut ToolSpec) -> Result<(), KitFault> {
    spec.modes.push(SIDE.spec()?);
    spec.handles.push(HandleSpec::of_command(&HandleKey::new(ARROW)?, HandleKind::Arrow, Drives::Clicked));
    Ok(())
}

/// The row of the choice in the box of the tool of `spec`; `None` for a tool that has no such choice.
pub(crate) fn row(spec: &ToolSpec) -> Option<BoxRow> {
    SIDE.row(spec)
}

/// What is chosen, as a request carries it.
pub(crate) fn chosen(state: &ToolState) -> Option<ModeIs> {
    SIDE.chosen(state)
}

/// What the contract of a tool chooses, each side making what `made` says.
///
/// # Errors
///
/// A code is no code.
pub(crate) fn cases(made: &Outcome) -> Result<Vec<ModeCase>, KitFault> {
    SIDE.cases(made)
}

/// The side `request` asks.
pub(crate) fn asked(request: &SectionRequest) -> ContourSide {
    SIDE.asked(request)
}

/// `state` with `side` chosen: a contour or a chamfer reopened.
pub(crate) fn reopened(state: ToolState, side: ContourSide) -> ToolState {
    SIDE.put(state, side)
}

/// THE ARROW CLICKED: the cutter on the other side of the curves; `None` for a click on another handle.
pub(crate) fn clicked(state: &ToolState, click: &HandleClick) -> Option<ToolState> {
    if click.handle.as_str() != ARROW {
        return None;
    }
    let inside = SIDE.key_of(ContourSide::Inside).ok()?;
    let side = if SIDE.chosen(state)?.choice == inside { ContourSide::Inside } else { ContourSide::Outside };
    Some(SIDE.put(state.clone(), side.of_hole()))
}

/// WHERE THE ARROW STANDS in the world: on the longest outline of the curves of `op` in `held`, square to it, toward
/// the side the cutter runs on. `None` for an operation of no side, and for curves on a part gone or not read.
pub(crate) fn arrow(op: &OperationDraft, held: &CamSection) -> Option<HandlePlace> {
    let side = match &op.kind {
        OperationKind::Contour(record) => record.side,
        OperationKind::Chamfer(record) => record.side,
        OperationKind::Surface(_)
        | OperationKind::Pocket(_)
        | OperationKind::Flats(_)
        | OperationKind::Face(_)
        | OperationKind::Slot(_)
        | OperationKind::Drill(_)
        | OperationKind::Bore(_)
        | OperationKind::Thread(_)
        | OperationKind::Engrave(_)
        | OperationKind::VCarve(_) => return None,
    };
    let curves: &CurvesTaken = op.kind.curves().first().copied()?;
    let placed = held.part(curves.part)?.placed;
    let up = setup_measured(op.setup, held).ok()?.frame.rotation.apply_unit(Unit3::Z);
    let runs = curves.contours().ok()?;
    // a hole of an outline is cut on the other side of it than the record says: the arrow stands on no hole
    let is_hole = |one: &Contour<u32>| {
        runs.iter()
            .any(|other| other.closure() == Closure::Closed && !std::ptr::eq(other, one) && other.holds_whole(one))
    };
    let run = runs.iter().filter(|one| !is_hole(one)).max_by(|one, other| one.length().total_cmp(&other.length()))?;
    let Stands { at, along } = stands_on(run)?;
    let in_world = |place: Point2| placed.point(curves.plane.lift(place));
    let foot = in_world(at);
    let out = match run.closure() {
        // out of a closed run, whichever way it is walked and seen
        Closure::Closed => {
            let right = Vec2 { x: along.y, y: -along.x };
            let out = match Winding::of_signed(run.signed_area()) {
                Winding::CounterClockwise => right,
                Winding::Clockwise => -right,
            };
            in_world(at + out) - foot
        }
        // the left of an open run as the spindle sees it
        Closure::Open => up.get().cross(in_world(at + along) - foot),
    };
    let to_cutter = match side {
        ContourSide::Outside => out,
        ContourSide::Inside => -out,
    };
    Some(HandlePlace {
        handle: HandleKey::new(ARROW).ok()?,
        at: foot,
        dir: to_cutter.unit()?,
        rate: HandleRate::AsDragged,
        item: HandleItem::Whole,
    })
}

/// A place on a run and the way the run goes there.
struct Stands {
    /// The place.
    at: Point2,
    /// The way the run goes, of length one.
    along: Vec2,
}

/// Where the arrow stands on `run`: [`ALONG`] the edge half way through it.
fn stands_on(run: &Contour<u32>) -> Option<Stands> {
    let edge = run.edges().get(run.edges().len() / 2)?;
    let range = edge.curve.range();
    let t = range.from + (range.to - range.from) * ALONG;
    Some(Stands { at: edge.curve.at(t), along: edge.curve.tangent(t)?.get() })
}
