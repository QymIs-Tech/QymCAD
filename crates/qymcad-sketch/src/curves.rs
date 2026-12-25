//! THE SKETCH TOOLS ON A SKETCH OF ONE CURVE OF EACH KIND: what every tool whose slot takes the curves of a sketch
//! makes when its ordinary clicks start on a line, an arc, a circle, an ellipse and a spline, each alone in a sketch of
//! the harness. The one job owned here: the table tool x kind of curve is written once, beside the counts of each
//! curve's sketch, and joined to the contracts as they are registered.
//!
//! The sketches of the harness ([`CurveKind`]): a line from (-20, 0) to (20, 0); a quarter arc of radius 20 about the
//! origin from (20, 0) to (0, 20), laid by its centre, start and end; a circle of radius 10 about the origin; an
//! ellipse about the origin with its major radius 20 along X and its minor 10, laid by its centre and the ends of its
//! radii; a spline through (-20, 0), (-10, 10), (10, -10), (20, 0). A click on the curve is [`Aim::OnCurve`]: the curve
//! clicked at its place nearest a point beside it, so a spline is clicked on its line though its points are the
//! kernel's.

use qymcad_math::Point2;
use qymcad_phrase::key;
use qymcad_tool::kit::builtin;
use qymcad_tool::{
    Aim, ContractPoint, CurveCase, CurveKind, ModeOutcome, Outcome, RefusalKind, SketchOutcome, Skip, SkipWhy,
    ToolContract,
};

use crate::common::{Counted, tool_id};
use crate::names::SketchTool;

/// The counts of the sketch the rectangle fixture of the drawing tools holds before an Apply: four corners and the
/// centre, four sides. What a drawing adds is its result less these.
const RECTANGLE: Counted = Counted {
    points: 5,
    lines: 4,
    arcs: 0,
    circles: 0,
    ellipses: 0,
    splines: 0,
    notes: 0,
    constraints: None,
    line_length: None,
};

/// A place of the sheet clear of every curve sketch, where a base, a target, a centre or the side of an offset is
/// clicked: below and left of the curves, which all stand within 20 of the origin.
const CLEAR: Point2 = Point2 { x: -40.0, y: -40.0 };

/// A second place clear of every curve sketch: the target of a move or a copy, 30 to the right of [`CLEAR`].
const CLEAR_TARGET: Point2 = Point2 { x: -10.0, y: -40.0 };

/// The sheet's Y axis below every curve sketch: what a mirror reflects about.
const Y_AXIS_BELOW: Point2 = Point2 { x: 0.0, y: -30.0 };

/// A sketch of one curve: its kind, what it holds, and a place beside the middle of its curve.
#[derive(Clone, Copy)]
struct CurveSketch {
    kind: CurveKind,
    held: Counted,
    near: Point2,
}

/// The sketch of a kind: its points (the ends and the centre a curve stands on, the nodes of a spline) and its curve.
fn sketch_of(kind: CurveKind) -> CurveSketch {
    let held = |points: u32, curve: Counted| Counted { points, ..curve };
    let one = Counted::default();
    match kind {
        CurveKind::Line => {
            CurveSketch { kind, held: held(2, Counted { lines: 1, ..one }), near: Point2 { x: 10.0, y: 1.0 } }
        }
        CurveKind::Arc => {
            CurveSketch { kind, held: held(3, Counted { arcs: 1, ..one }), near: Point2 { x: 17.0, y: 10.5 } }
        }
        CurveKind::Circle => {
            CurveSketch { kind, held: held(1, Counted { circles: 1, ..one }), near: Point2 { x: 7.5, y: 7.5 } }
        }
        CurveKind::Ellipse => {
            CurveSketch { kind, held: held(3, Counted { ellipses: 1, ..one }), near: Point2 { x: 14.5, y: 7.5 } }
        }
        CurveKind::Spline => {
            CurveSketch { kind, held: held(4, Counted { splines: 1, ..one }), near: Point2 { x: -15.0, y: 7.0 } }
        }
    }
}

/// What a tool makes of a sketch of one curve, as its row of the table says.
#[derive(Clone)]
enum Makes {
    /// The sketch as it was, counted.
    Kept,
    /// The curve and its points twice.
    Doubled,
    /// The curve and its points three times.
    Tripled,
    /// Nothing: the curve and the points it stood on gone.
    Gone,
    /// The document unchanged.
    Unchanged,
    /// Refused with this cause.
    Refused(RefusalKind),
    /// The sketch counted so: a copy that shares the points it leaves in place, or is laid of another kind.
    Exactly(Counted),
    /// The curve broken in two at the click, a curve with ends there alone and a closed one there and half way round:
    /// one new point or two, the two pieces of a circle arcs.
    Broken,
}

impl Makes {
    fn outcome(self, sketch: CurveSketch) -> ModeOutcome {
        let times = |n: u32| Counted {
            points: sketch.held.points * n,
            lines: sketch.held.lines * n,
            arcs: sketch.held.arcs * n,
            circles: sketch.held.circles * n,
            ellipses: sketch.held.ellipses * n,
            splines: sketch.held.splines * n,
            notes: 0,
            constraints: None,
            line_length: None,
        };
        match self {
            Makes::Kept => ModeOutcome::Builds(times(1).outcome()),
            Makes::Doubled => ModeOutcome::Builds(times(2).outcome()),
            Makes::Tripled => ModeOutcome::Builds(times(3).outcome()),
            Makes::Gone => ModeOutcome::Builds(times(0).outcome()),
            Makes::Unchanged => ModeOutcome::Builds(Outcome::Unchanged),
            Makes::Refused(cause) => ModeOutcome::Refuses(cause),
            Makes::Exactly(counted) => ModeOutcome::Builds(counted.outcome()),
            Makes::Broken => {
                let added = match sketch.kind {
                    CurveKind::Circle | CurveKind::Ellipse => 2,
                    CurveKind::Line | CurveKind::Arc | CurveKind::Spline => 1,
                };
                let pieces = times(2);
                let broken = Counted {
                    points: sketch.held.points + added,
                    arcs: pieces.arcs + pieces.circles,
                    circles: 0,
                    ..pieces
                };
                ModeOutcome::Builds(broken.outcome())
            }
        }
    }
}

/// The cases of every kind of curve of a tool that takes a curve by a press and leaves the sketch counted as it was (the
/// drag of a curve: it moves, nothing is laid or taken away).
pub(crate) fn pressed_kept() -> Vec<CurveCase> {
    CurveKind::ALL
        .into_iter()
        .map(|kind| {
            let sketch = sketch_of(kind);
            let led = Aim::Sheet(Point2 { x: sketch.near.x + 5.0, y: sketch.near.y + 5.0 });
            CurveCase { curve: kind, picks: vec![Aim::OnCurve(sketch.near), led], outcome: Makes::Kept.outcome(sketch) }
        })
        .collect()
}

/// THE CONTRACT WITH ITS CASES OF EVERY KIND OF CURVE, for a tool of the table; any other contract as it is.
#[must_use]
pub(crate) fn with_curves(mut contract: ToolContract) -> ToolContract {
    let Some(tool) = TABLE.iter().copied().find(|tool| tool_id(*tool).is_ok_and(|id| id == contract.tool)) else {
        return contract;
    };
    if tool == SketchTool::Paste {
        contract.skips.push(Skip { point: ContractPoint::CurveKinds, why: SkipWhy::NeedsClipboard });
        return contract;
    }
    contract.curves = CurveKind::ALL.into_iter().map(|kind| case_of(tool, &contract, sketch_of(kind))).collect();
    contract
}

/// The sketch tools whose slots take the curves of a sketch.
const TABLE: [SketchTool; 34] = [
    SketchTool::Point,
    SketchTool::Line,
    SketchTool::Rect,
    SketchTool::Circle,
    SketchTool::Arc,
    SketchTool::Polygon,
    SketchTool::Slot,
    SketchTool::Ellipse,
    SketchTool::Spline,
    SketchTool::Text,
    SketchTool::Construction,
    SketchTool::Delete,
    SketchTool::Mirror,
    SketchTool::PatternLinear,
    SketchTool::PatternCircular,
    SketchTool::PatternPath,
    SketchTool::Corner,
    SketchTool::CornerChamfer,
    SketchTool::Offset,
    SketchTool::Move,
    SketchTool::Copy,
    SketchTool::Rotate,
    SketchTool::Scale,
    SketchTool::Trim,
    SketchTool::Extend,
    SketchTool::Break,
    SketchTool::Dim,
    SketchTool::DimAngle,
    SketchTool::DimRadius,
    SketchTool::Measure,
    SketchTool::Constrain,
    SketchTool::Paste,
    SketchTool::ClipCopy,
    SketchTool::ClipCut,
];

/// The clicks of a row of the table and what they make.
struct Row {
    picks: Vec<Aim>,
    makes: Makes,
}

/// The case of one tool on the sketch of one curve.
fn case_of(tool: SketchTool, contract: &ToolContract, sketch: CurveSketch) -> CurveCase {
    let on = Aim::OnCurve(sketch.near);
    let clear = Aim::Sheet(CLEAR);
    let row = |picks: Vec<Aim>, makes: Makes| Row { picks, makes };
    let made = match tool {
        SketchTool::Point
        | SketchTool::Line
        | SketchTool::Rect
        | SketchTool::Circle
        | SketchTool::Arc
        | SketchTool::Polygon
        | SketchTool::Slot
        | SketchTool::Ellipse
        | SketchTool::Spline
        | SketchTool::Text
        | SketchTool::Construction => return drawn(contract, sketch, ends_taken(tool, sketch.kind)),
        SketchTool::Delete | SketchTool::Trim => row(vec![on], Makes::Gone),
        SketchTool::Mirror => row(vec![on, Aim::Sheet(Y_AXIS_BELOW)], mirrored(sketch.kind)),
        SketchTool::PatternLinear => row(vec![on], Makes::Tripled),
        SketchTool::PatternCircular => row(vec![on, clear], Makes::Tripled),
        // the curve copied along itself: the path is the curve clicked again
        SketchTool::PatternPath => row(vec![on.clone(), on], along_itself(sketch.kind)),
        SketchTool::Offset => row(vec![on, clear], offset(sketch.kind)),
        SketchTool::Copy => row(vec![on, clear, Aim::Sheet(CLEAR_TARGET)], Makes::Doubled),
        SketchTool::Move => row(vec![on, clear, Aim::Sheet(CLEAR_TARGET)], Makes::Kept),
        SketchTool::Rotate | SketchTool::Scale | SketchTool::Dim => row(vec![on, clear], Makes::Kept),
        SketchTool::Corner | SketchTool::CornerChamfer => row(vec![on], cornered(sketch.kind)),
        SketchTool::DimAngle => row(vec![on], angled(sketch.kind)),
        SketchTool::Extend => row(vec![on, clear], kept_on_line(sketch.kind)),
        // a break cuts every kind of curve in two at the click
        SketchTool::Break => row(vec![on], Makes::Broken),
        SketchTool::DimRadius => row(vec![on, clear], round_kept(sketch.kind)),
        SketchTool::Measure | SketchTool::ClipCopy | SketchTool::ClipCut => row(vec![on, clear], Makes::Unchanged),
        // a curve is the first pick of a coincidence, a point to land on it awaited: nothing is laid, nothing refused
        SketchTool::Select | SketchTool::Project | SketchTool::Paste | SketchTool::Constrain => {
            row(vec![on], Makes::Unchanged)
        }
    };
    CurveCase { curve: sketch.kind, picks: made.picks, outcome: made.makes.outcome(sketch) }
}

/// What an extension towards a place clear of everything makes: a line goes to it; a curve goes to the next curve on
/// its way, and there is none.
fn kept_on_line(kind: CurveKind) -> Makes {
    match kind {
        CurveKind::Line => Makes::Kept,
        CurveKind::Arc | CurveKind::Circle | CurveKind::Ellipse | CurveKind::Spline => {
            said(key!("sketch-extend-meets-nothing"))
        }
    }
}

/// What a tool that sizes a round curve and refuses the others in words makes: an ellipse sized by its major half
/// axis, a curve of no radius refused with the ask to click nearer a circle.
fn round_kept(kind: CurveKind) -> Makes {
    match kind {
        CurveKind::Arc | CurveKind::Circle | CurveKind::Ellipse => Makes::Kept,
        CurveKind::Line | CurveKind::Spline => said(key!("sk-click-nearer-circle")),
    }
}

/// A refusal in the words of `key`.
fn said(key: qymcad_phrase::Key) -> Makes {
    Makes::Refused(RefusalKind::Said(builtin(key)))
}

/// What a mirror about the Y axis makes: every curve twice, a point on the axis its own image - the centres at the
/// origin, the end (0, 20) of the arc, the end (0, 10) of the minor radius of the ellipse - shared, not laid again.
fn mirrored(kind: CurveKind) -> Makes {
    let one = Counted::default();
    match kind {
        CurveKind::Line | CurveKind::Spline => Makes::Doubled,
        CurveKind::Arc => Makes::Exactly(Counted { points: 4, arcs: 2, ..one }),
        CurveKind::Circle => Makes::Exactly(Counted { points: 1, circles: 2, ..one }),
        CurveKind::Ellipse => Makes::Exactly(Counted { points: 4, ellipses: 2, ..one }),
    }
}

/// What a pattern of three along the curve itself makes: every curve three times, turned as the path turns; a round
/// one turns about its own centre, which every copy shares.
fn along_itself(kind: CurveKind) -> Makes {
    let one = Counted::default();
    match kind {
        CurveKind::Line | CurveKind::Ellipse | CurveKind::Spline => Makes::Tripled,
        CurveKind::Arc => Makes::Exactly(Counted { points: 7, arcs: 3, ..one }),
        CurveKind::Circle => Makes::Exactly(Counted { points: 1, circles: 3, ..one }),
    }
}

/// What an offset makes: a line, an arc and a circle laid again beside themselves; an ellipse and a spline, whose true
/// offsets are neither, beside a B-spline fitted within `tol::OFFSET` - 15 nodes beside the ellipse, 17 beside the
/// spline, counts the fit gives and a change of the tolerance moves.
fn offset(kind: CurveKind) -> Makes {
    let one = Counted::default();
    match kind {
        CurveKind::Line | CurveKind::Arc | CurveKind::Circle => Makes::Doubled,
        CurveKind::Ellipse => Makes::Exactly(Counted { points: 19, ellipses: 1, splines: 1, ..one }),
        CurveKind::Spline => Makes::Exactly(Counted { points: 21, splines: 2, ..one }),
    }
}

/// What a corner of one curve makes: no corner, refused in words - a curve with ends at the end clicked, a closed one
/// with the ask for a corner, having none.
fn cornered(kind: CurveKind) -> Makes {
    match kind {
        CurveKind::Line | CurveKind::Arc | CurveKind::Spline => said(key!("sketch-corner-not-two-curves")),
        CurveKind::Circle | CurveKind::Ellipse => said(key!("sk-click-corner")),
    }
}

/// What an angle between two lines makes of one curve: a line taken and the second asked for; a curve that is not
/// straight not taken.
fn angled(kind: CurveKind) -> Makes {
    match kind {
        CurveKind::Line => said(key!("sk-line1-picked")),
        CurveKind::Arc | CurveKind::Circle | CurveKind::Ellipse | CurveKind::Spline => {
            Makes::Refused(RefusalKind::pick_not_taken())
        }
    }
}

/// How many ends of the curve the clicks after the first land on: the arc about the middle of the line from (0, 0) to
/// (20, 2) starts 10 beside it, 1 from the end of the line, and takes that end.
fn ends_taken(tool: SketchTool, kind: CurveKind) -> u32 {
    u32::from(tool == SketchTool::Arc && kind == CurveKind::Line)
}

/// A DRAWING STARTED ON THE CURVE: the tool's ordinary clicks moved so their first lands on the curve, the others kept
/// where they stand from it; it lays on the curve's sketch what it lays on the rectangle's, but for the `ends_taken` of
/// the curve its clicks land on, which the drawing stands on and lays no points of its own for.
fn drawn(contract: &ToolContract, sketch: CurveSketch, ends_taken: u32) -> CurveCase {
    let first = contract.picks.first().and_then(|aim| match aim {
        Aim::Sheet(at) => Some(*at),
        Aim::Face(_)
        | Aim::Edge(_)
        | Aim::Vertex(_)
        | Aim::OnCurve(_)
        | Aim::Space(_)
        | Aim::DatumAxis(_)
        | Aim::DatumPoint(_)
        | Aim::Row(_)
        | Aim::Named(_)
        | Aim::Press(_)
        | Aim::Handle { .. } => None,
    });
    let picks = contract
        .picks
        .iter()
        .enumerate()
        .map(|(place, aim)| {
            let Aim::Sheet(at) = aim else { return aim.clone() };
            let Some(start) = first else { return aim.clone() };
            if place == 0 {
                Aim::OnCurve(sketch.near)
            } else {
                Aim::Sheet(Point2 { x: sketch.near.x + at.x - start.x, y: sketch.near.y + at.y - start.y })
            }
        })
        .collect();
    let added = match &contract.result {
        Outcome::Sketch(laid) => added_to_rectangle(laid),
        Outcome::Body(_)
        | Outcome::Pieces(_)
        | Outcome::Bodies(_)
        | Outcome::Sheet(_)
        | Outcome::Parts(_)
        | Outcome::Datum(_)
        | Outcome::Section(_)
        | Outcome::Unchanged
        | Outcome::Within(_) => Counted::default(),
    };
    let held = sketch.held;
    let laid = Counted {
        points: (held.points + added.points).saturating_sub(ends_taken),
        lines: held.lines + added.lines,
        arcs: held.arcs + added.arcs,
        circles: held.circles + added.circles,
        ellipses: held.ellipses + added.ellipses,
        splines: held.splines + added.splines,
        notes: held.notes + added.notes,
        constraints: None,
        line_length: None,
    };
    CurveCase { curve: sketch.kind, picks, outcome: ModeOutcome::Builds(laid.outcome()) }
}

/// What a drawing laid on the rectangle's sketch, the rectangle taken away.
fn added_to_rectangle(laid: &SketchOutcome) -> Counted {
    Counted {
        points: laid.points.saturating_sub(RECTANGLE.points),
        lines: laid.lines.saturating_sub(RECTANGLE.lines),
        arcs: laid.arcs,
        circles: laid.circles,
        ellipses: laid.ellipses,
        splines: laid.splines,
        notes: laid.notes,
        constraints: None,
        line_length: None,
    }
}
