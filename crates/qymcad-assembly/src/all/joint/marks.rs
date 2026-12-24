//! THE MARKS OF A JOINT REOPENED, drawn while its tool edits it, as the released view drew them (`joint_limits`,
//! `joint_axis_refs`): the range of every bounded freedom - an arc along the turn from its least to its greatest angle,
//! dashes along the travel from its least to its greatest offset, a tick across each stop - and the axis each freedom
//! turns about or runs along, through the anchor it is measured in. The axis and the zero of a turn are the solver's
//! own ([`qymcad_ops::slot_axis`]), so the range drawn is the range the solve holds.

use qymcad_curve2::{Arc2, Curve, Sweep};
use qymcad_doc::{Axis3, JointRec, JointSlot, JointValue, RelationMotion, SlotRole, ValueKey};
use qymcad_math::{Angle, Frame3, FrameAxes, Point2, Point3, Vec3, tol};
use qymcad_ops::{JointEnd, slot_axis, slot_frees};
use qymcad_raster::{Dash, OverDepth, Overlay, OverlayRole, SmoothLine, Space, Stroke};
use qymcad_tool::ToolRead;
use std::sync::Arc;

/// How far an axis and a range reach from the anchor, mm: the released handle's length.
const REACH: f64 = 30.0;
/// The share of the reach a tick across a stop stands out on each side.
const TICK: f64 = 0.12;
/// The width of the line of a range, points.
const RANGE_LINE: f64 = 3.0;

/// THE MARKS of `joint` as `read` places it: the faces its two anchors stand on, lit A in the green of what is added
/// and B in the blue of a preview, as the released view kept both anchors lit while a joint was edited
/// (`pickers.rs`); then each freedom's axis and range, nothing for a slot that is no freedom of its kind.
pub(super) fn marks(joint: &JointRec, read: &ToolRead<'_>) -> Vec<Overlay> {
    let mut marks = crate::all::kit::joint_anchors(joint, read);
    for slot in [JointSlot::First, JointSlot::Second, JointSlot::Third] {
        if !slot_frees(joint.kind, slot) {
            continue;
        }
        let Some(axis) = slot_axis(joint.kind, joint.slide, slot) else { continue };
        let end = match axis.of {
            JointEnd::First => joint.first,
            JointEnd::Second => joint.second,
        };
        let Some(frame) = read.facts.connector_frame(end) else { continue };
        let along = axis_of(&frame, axis.axis);
        marks.push(line(vec![frame.origin + along * -REACH, frame.origin + along * REACH], OverlayRole::Active, 3.0));
        let bound = |role| read.evaluation.number(&ValueKey::Joint(JointValue { joint: joint.id, slot, role })).ok();
        let bounds = Range { least: bound(SlotRole::LimitMin), most: bound(SlotRole::LimitMax) };
        if bounds.least.is_some() || bounds.most.is_some() {
            marks.extend(range(&frame, along, axis.motion, &bounds));
        }
    }
    marks
}

/// The bounds of a freedom; an open end stands half a turn, or the reach, away.
struct Range {
    least: Option<f64>,
    most: Option<f64>,
}

/// The range drawn of a freedom about or along `along` from the anchor `frame`.
fn range(frame: &Frame3, along: Vec3, motion: RelationMotion, bounds: &Range) -> Vec<Overlay> {
    match motion {
        RelationMotion::Turn => {
            let zero = perpendicular_zero(frame, along);
            let side = along.cross(zero);
            let at = |degrees: f64| {
                let (sin, cos) = degrees.to_radians().sin_cos();
                frame.origin + (zero * cos + side * sin) * REACH
            };
            let least = bounds.least.unwrap_or(-180.0);
            let most = bounds.most.unwrap_or(180.0);
            let mut marks: Vec<Overlay> = turn_plane(frame, along)
                .and_then(|sheet| turn_arc(sheet, &Turned { least, most }))
                .into_iter()
                .collect();
            for stop in [least, most] {
                let tip = at(stop);
                let out = (tip.to_vec() - frame.origin.to_vec()) * TICK;
                marks.push(line(vec![tip + out * -1.0, tip + out], OverlayRole::Measure, 2.5));
            }
            marks
        }
        RelationMotion::Travel => {
            let least = bounds.least.unwrap_or(-REACH);
            let most = bounds.most.unwrap_or(REACH);
            let at = |t: f64| frame.origin + along * t;
            let mut marks = vec![Overlay::Lines {
                space: Space::World,
                points: Arc::from([at(least), at(most)]),
                role: OverlayRole::Measure,
                stroke: Stroke { width: 2.0, dash: Dash::Dashed { length: 4.0 }, depth: OverDepth::OnTop },
            }];
            let across = perpendicular_zero(frame, along) * (REACH * TICK);
            for stop in [least, most] {
                marks.push(line(vec![at(stop) + across * -1.0, at(stop) + across], OverlayRole::Measure, 2.5));
            }
            marks
        }
    }
}

/// The angles a turn runs between, degrees.
struct Turned {
    least: f64,
    most: f64,
}

/// The plane a turn about `along` goes round in, through the anchor `frame`, its X the zero of the turn.
fn turn_plane(frame: &Frame3, along: Vec3) -> Option<Frame3> {
    let x_hint = perpendicular_zero(frame, along).unit()?;
    Frame3::from_axes(frame.origin, FrameAxes { normal: along.unit()?, x_hint })
}

/// The arc of a turn on its plane, exact, so it is round at any zoom; the whole circle for a turn of 360 deg or more,
/// `None` where the two stops are one.
fn turn_arc(sheet: Frame3, turned: &Turned) -> Option<Overlay> {
    let swept = turned.most - turned.least;
    if swept.to_radians().abs() <= tol::DIRECTION {
        return None;
    }
    let sweep = if swept.abs() >= 360.0 { Sweep::Whole } else { Sweep::Part(Angle::degrees(swept)) };
    let arc = Arc2 { centre: Point2::ORIGIN, radius: REACH, start: Angle::degrees(turned.least), sweep };
    Some(Overlay::Curves {
        space: Space::Sheet(sheet),
        line: Arc::new(SmoothLine::flat(&[Curve::Round(arc)])),
        role: OverlayRole::Measure,
        stroke: Stroke { width: RANGE_LINE, dash: Dash::Solid, depth: OverDepth::OnTop },
    })
}

/// The direction of an axis of the connector frame.
fn axis_of(frame: &Frame3, axis: Axis3) -> Vec3 {
    let x = frame.x.get();
    let y = frame.y.get();
    match axis {
        Axis3::X => x,
        Axis3::Y => y,
        Axis3::Z => x.cross(y),
    }
}

/// The zero of a turn about `along`: the X of the connector frame, or Y when X lies along the axis.
fn perpendicular_zero(frame: &Frame3, along: Vec3) -> Vec3 {
    let x = frame.x.get();
    if x.cross(along).length() > 1e-9 { x } else { frame.y.get() }
}

/// A solid line over the bodies in the world.
fn line(points: Vec<Point3>, role: OverlayRole, width: f64) -> Overlay {
    Overlay::Lines {
        space: Space::World,
        points: points.into(),
        role,
        stroke: Stroke { width, dash: Dash::Solid, depth: OverDepth::OnTop },
    }
}
