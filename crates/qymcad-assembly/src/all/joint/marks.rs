//! THE MARKS OF A JOINT REOPENED, drawn while its tool edits it, as the released view drew them (`joint_limits`,
//! `joint_axis_refs`): the range of every bounded freedom - an arc along the turn from its least to its greatest angle,
//! dashes along the travel from its least to its greatest offset, a tick across each stop - and the axis each freedom
//! turns about or runs along, through the anchor it is measured in. The axis and the zero of a turn are the solver's
//! own ([`qymcad_ops::slot_axis`]), so the range drawn is the range the solve holds.

use qymcad_doc::{Axis3, JointRec, JointSlot, JointValue, RelationMotion, SlotRole, ValueKey};
use qymcad_math::{Frame3, Point3, Vec3};
use qymcad_ops::{JointEnd, slot_axis, slot_frees};
use qymcad_raster::{Dash, OverDepth, Overlay, OverlayRole, Space, Stroke};
use qymcad_tool::ToolRead;
use std::sync::Arc;

/// How far an axis and a range reach from the anchor, mm: the released handle's length.
const REACH: f64 = 30.0;
/// The share of the reach a tick across a stop stands out on each side.
const TICK: f64 = 0.12;
/// The pieces an arc of a turn is drawn with: the released 24.
const ARC_PIECES: u32 = 24;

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
            let arc =
                (0..=ARC_PIECES).map(|k| at(least + (most - least) * f64::from(k) / f64::from(ARC_PIECES))).collect();
            let mut marks = vec![line(arc, OverlayRole::Measure, 3.0)];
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
