//! The poses of the assembly solve: a turn as a rotation vector and back, the step applied to a pose, and the world
//! frame of an anchor.
//!
//! A step is applied on the left, in world axes, about the body's own origin: `R' = Exp(w) R`, `t' = t + dt`. About
//! the world origin instead, a turn drags a body standing away from it by `(Exp(w) - I) t`, turn and shift couple, and
//! a constraint asking for 17 mm of travel was answered by a turn of 0.8 rad that rolled the body 14 mm off.

use qymcad_math::{Angle, Matrix3, Placement, Rotation3, Unit3, Vec3};

use super::AxisIndex;

/// A step of a body: a shift and a turn (a rotation vector, radians), both in world axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Twist {
    pub(crate) shift: Vec3,
    pub(crate) turn: Vec3,
}

/// The rotation by the rotation vector `w`.
pub(crate) fn exp(w: Vec3) -> Rotation3 {
    Rotation3::of_vector(w)
}

/// The rotation vector of a rotation.
pub(crate) fn log(r: Rotation3) -> Vec3 {
    r.vector()
}

/// The pose a step away from `pose`.
pub(crate) fn retract(pose: Placement, step: Twist) -> Placement {
    Placement { rotation: exp(step.turn).after(pose.rotation), shift: pose.shift + step.shift }
}

/// An axis of a frame in the world.
pub(crate) fn axis(frame: Placement, which: AxisIndex) -> Vec3 {
    frame.rotation.apply(unit_of(which).get())
}

/// The unit vector of an axis.
pub(crate) fn unit_of(which: AxisIndex) -> Unit3 {
    match which {
        AxisIndex::X => Unit3::X,
        AxisIndex::Y => Unit3::Y,
        AxisIndex::Z => Unit3::Z,
    }
}

/// The turn about one axis of a frame, applied in the frame: `local` then turned.
pub(crate) fn turned(local: Placement, about: AxisIndex, angle: Angle) -> Placement {
    let turn = Placement { rotation: Rotation3::about(unit_of(about), angle), shift: Vec3::ZERO };
    turn.then(local)
}

/// A shift in the frame of `local`.
pub(crate) fn shifted(local: Placement, by: Vec3) -> Placement {
    Placement::shift(by).then(local)
}

/// The frame turned so that its axis `which` becomes its main axis: motion along a secondary axis is then held by the
/// primitives written for the main one.
pub(crate) fn main_along(local: Placement, which: AxisIndex) -> Placement {
    match which {
        AxisIndex::X => turned(local, AxisIndex::Y, Angle::radians(core::f64::consts::FRAC_PI_2)),
        AxisIndex::Y => turned(local, AxisIndex::X, Angle::radians(-core::f64::consts::FRAC_PI_2)),
        AxisIndex::Z => local,
    }
}

/// Whether every number of a pose is finite.
pub(crate) fn finite(pose: Placement) -> bool {
    let Matrix3 { x, y, z } = pose.rotation.matrix();
    pose.shift.is_finite() && x.is_finite() && y.is_finite() && z.is_finite()
}
