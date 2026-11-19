//! How the camera moves: zoom holding a point, pan holding a grabbed point, orbit about a point, fit. The one job owned
//! here: the arithmetic of each move, applied only through [`crate::ViewState::apply`].

use qymcad_math::{Angle, Box3, Point3, Relative, tol};

use crate::state::ZoomLimits;
use crate::{Applied, Camera, Depth, Scale, ScreenPoint, ScreenRect, ScreenVec};

/// Radians of turn per point of pointer movement.
pub(crate) const ORBIT_RATE: f64 = 0.01;
/// The pitch is held inside this many radians either side of the horizon, so a drag never turns the view over the
/// pole, where the up of the picture would flip.
const PITCH_LIMIT: f64 = 1.5;
/// A slide of the centre that would bring it within this share of the eye's distance to the eye leaves the view as it
/// is: a point at or behind the eye has no depth to slide to.
const BEHIND_EYE: f64 = 1e-3;
/// A model with no extent at all, a single point, is framed as 1 mm; one under 1 mm is framed at its own size.
const NO_EXTENT_MM: f64 = 1e-9;

impl Camera {
    /// The centre slid along the line of sight to the depth of `p`, the picture left as it is. In orthographic the
    /// depth of the centre changes nothing on screen; in perspective the eye stays where it stands and the scale
    /// follows the centre, which is nearer or farther. Measured: held in the plane of the centre as it stood, a view
    /// framed at 4 m and zoomed down to 100 mm at a part kept its centre metres away, and every turn afterwards swung
    /// the part out of the frame. Reported behaviour: "everything flies off into space, it turns fast and touchy".
    pub(crate) fn centre_at_depth_of(&mut self, p: Point3) {
        let forward = self.basis().forward.get();
        let along = (p - self.target).dot(forward);
        let inv = self.inv_d_eye();
        if inv > 0.0 {
            let eye_distance = 1.0 / inv;
            let new_distance = eye_distance + along;
            if new_distance <= eye_distance * BEHIND_EYE {
                return;
            }
            self.scale = Scale::px_per_mm(self.scale.px_per_mm * eye_distance / new_distance);
        }
        self.target += forward * along;
    }

    /// The scale changed by `factor` within `limits`, the point of the plane of the centre under `anchor` held where it
    /// is on screen. A point of that plane projects at the same spot in both projections, so holding it is one step.
    pub(crate) fn zoom_at(&mut self, anchor: ScreenPoint, factor: f64, limits: ZoomLimits) -> Applied {
        let before = self.scale.px_per_mm;
        let after = (before * factor).clamp(limits.least, limits.most);
        if (after - before).abs() <= tol::VALUE * before {
            return Applied::Unchanged;
        }
        let held = self.on_ray_at_depth(anchor, Depth::CENTRE);
        self.scale = Scale::px_per_mm(after);
        let now = self.on_ray_at_depth(anchor, Depth::CENTRE);
        self.target += held - now;
        Applied::Changed
    }

    /// The view moved so the model point `grabbed` lands at `to`. The centre is slid to the depth of the grabbed point
    /// first, so in perspective a point nearer or farther than the centre follows the pointer exactly instead of
    /// sliding away under the hand.
    pub(crate) fn pan_to(&mut self, grabbed: Point3, to: ScreenPoint) -> Applied {
        self.centre_at_depth_of(grabbed);
        let now = self.project(grabbed).screen;
        if now.distance(to) <= tol::VALUE {
            return Applied::Unchanged;
        }
        let held = self.on_ray_at_depth(to, Depth::CENTRE);
        let at = self.on_ray_at_depth(now, Depth::CENTRE);
        self.target += at - held;
        Applied::Changed
    }

    /// The eye turned by a pointer movement: yaw against the movement across, pitch with the movement down, the pitch
    /// held off the poles. About a point, the centre is carried by the same turn: the point keeps its coordinates in
    /// the camera's own frame, so it stays on its spot of the screen at its depth, in perspective too, and turning
    /// back returns the view to where it was. Sliding the centre in the screen plane until the point came back kept
    /// the spot but not the depth, and the centre wandered off with every frame.
    pub(crate) fn orbit_by(&mut self, by: ScreenVec, about: Option<Point3>) -> Applied {
        if by.length() <= tol::VALUE {
            return Applied::Unchanged;
        }
        let before = self.basis();
        self.orbit.yaw = Angle::radians(self.orbit.yaw.to_radians() - by.x * ORBIT_RATE);
        self.orbit.pitch =
            Angle::radians((self.orbit.pitch.to_radians() + by.y * ORBIT_RATE).clamp(-PITCH_LIMIT, PITCH_LIMIT));
        if let Some(point) = about {
            self.carry_about(point, before);
        }
        Applied::Changed
    }

    /// The view tilted about the line of sight, the centre carried about `about` as a turn carries it.
    pub(crate) fn tilt_by(&mut self, by: Angle, about: Option<Point3>) -> Applied {
        if by.to_radians().abs() <= tol::VALUE {
            return Applied::Unchanged;
        }
        let before = self.basis();
        self.orbit.roll = Angle::radians(self.orbit.roll.to_radians() + by.to_radians());
        if let Some(point) = about {
            self.carry_about(point, before);
        }
        Applied::Changed
    }

    /// The centre moved so that `point` keeps its coordinates in the camera's frame as the frame went from `before` to
    /// the camera's own now.
    fn carry_about(&mut self, point: Point3, before: crate::Basis) {
        let rel = point - self.target;
        let side = rel.dot(before.right.get());
        let height = rel.dot(before.up.get());
        let depth = rel.dot(before.forward.get());
        let after = self.basis();
        self.target = point - (after.right.get() * side + after.up.get() * height + after.forward.get() * depth);
    }

    /// The view framed on `bounds`: centred on its middle, its largest side spanning `margin` of the viewport's smaller
    /// side, and the zoom's limits taken from here. An empty box leaves the view as it is.
    pub(crate) fn fit(&mut self, bounds: Box3, margin: Relative, room: Option<ScreenRect>) -> Applied {
        let Some(centre) = bounds.centre() else { return Applied::Unchanged };
        let size = bounds.size();
        let raw = size.x.max(size.y).max(size.z);
        let extent = if raw > NO_EXTENT_MM { raw } else { 1.0 };
        // framed in the part no panel covers, its middle there: a panel over the view hides nothing of the model
        let room = room.filter(|room| room.width() >= 1.0 && room.height() >= 1.0).unwrap_or(self.viewport);
        let shorter = room.width().min(room.height());
        self.scale = Scale::px_per_mm(shorter / extent * margin.share);
        self.framed_at = self.scale;
        let scale = self.scale.px_per_mm.max(tol::DIRECTION);
        let (to, from) = (room.centre(), self.viewport.centre());
        let off = ScreenVec { x: to.x - from.x, y: to.y - from.y };
        let basis = self.basis();
        self.target = centre - basis.right.get() * (off.x / scale) + basis.up.get() * (off.y / scale);
        Applied::Changed
    }
}
