//! The flat view of a sketch: a sheet in the sketch's own plane, seen square on. The one job owned here: map sheet
//! points to the screen and back, move the sheet, and the camera that sees it square on.

use qymcad_math::{Angle, Box2, Frame3, Point2, Point3, Relative, Vec2, tol};

use crate::state::ZoomLimits;
use crate::{
    Applied, Camera, Orbit, Projection, Scale, SceneExtent, ScreenPoint, ScreenRect, ScreenVec, orbit_towards,
};

/// A sketch whose larger side is under this many millimetres has no extent and is framed as 1 mm; a side under this
/// share of the larger one is taken as that share, so a lone line divides nothing.
const NO_EXTENT: f64 = 1e-9;

/// The flat view of a sketch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheet {
    /// The sheet point at the centre of the viewport.
    pub centre: Point2,
    /// Points per millimetre.
    pub scale: Scale,
    /// The scale the sheet was last framed at: the zoom's limits come from it.
    pub framed_at: Scale,
    /// The rectangle the sheet is drawn into.
    pub viewport: ScreenRect,
    /// The sketch's plane in space: what a sheet point is, lifted.
    pub frame: Frame3,
}

impl Sheet {
    /// Where a sheet point lands on screen.
    #[must_use]
    pub fn project(&self, p: Point2) -> ScreenPoint {
        let centre = self.viewport.centre();
        ScreenPoint {
            x: centre.x + (p.x - self.centre.x) * self.scale.px_per_mm,
            y: centre.y - (p.y - self.centre.y) * self.scale.px_per_mm,
        }
    }

    /// The sheet point under a screen point.
    #[must_use]
    pub fn unproject(&self, s: ScreenPoint) -> Point2 {
        let centre = self.viewport.centre();
        let scale = self.scale.px_per_mm.max(tol::DIRECTION);
        Point2 { x: self.centre.x + (s.x - centre.x) / scale, y: self.centre.y - (s.y - centre.y) / scale }
    }

    /// THE CAMERA OF THE SHEET: the parallel camera that sees the sketch's plane square on, the sketch's X axis to the
    /// right and its Y axis up, the sheet's centre in the middle and at the sheet's scale, so a point of the sketch lands
    /// where [`Sheet::project`] puts it and the one renderer draws the flat view as it draws the 3D one. `scene` is the
    /// extent of what is shown, for the camera's depth range.
    #[must_use]
    pub fn camera(&self, scene: SceneExtent) -> Camera {
        let frame = self.frame;
        let level = orbit_towards(frame.normal());
        let basis = level.basis();
        let x = frame.x.get();
        let roll = Angle::radians(x.dot(basis.up.get()).atan2(x.dot(basis.right.get())));
        Camera {
            frame: qymcad_math::Placement::IDENTITY,
            orbit: Orbit { roll, ..level },
            target: frame.lift(self.centre),
            scale: self.scale,
            framed_at: self.framed_at,
            projection: Projection::Ortho,
            viewport: self.viewport,
            scene,
        }
    }

    /// The sheet point under a screen point, lifted into space by the sketch's plane.
    #[must_use]
    pub fn lift(&self, s: ScreenPoint) -> Point3 {
        self.frame.lift(self.unproject(s))
    }

    /// The scale changed by `factor` within `limits`, the sheet point under `anchor` held where it is on screen.
    /// Changing the scale alone keeps the middle of the viewport still, and what a person looks at slides away from the
    /// cursor as the view grows.
    pub(crate) fn zoom_at(&mut self, anchor: ScreenPoint, factor: f64, limits: ZoomLimits) -> Applied {
        let before = self.scale.px_per_mm;
        let after = (before * factor).clamp(limits.least, limits.most);
        if (after - before).abs() <= tol::VALUE * before {
            return Applied::Unchanged;
        }
        let held = self.unproject(anchor);
        self.scale = Scale::px_per_mm(after);
        let now = self.unproject(anchor);
        self.centre += held - now;
        Applied::Changed
    }

    /// The sheet moved by a pointer movement: what was under the pointer stays under it.
    pub(crate) fn pan(&mut self, by: ScreenVec) {
        let scale = self.scale.px_per_mm.max(tol::DIRECTION);
        self.centre += Vec2 { x: -by.x / scale, y: by.y / scale };
    }

    /// The sheet framed on `bounds` with `margin` of the viewport left round it, at a scale no larger than `most` when
    /// given. Without a cap a sketch under 1 mm is framed at its own size; only one with no extent at all, a single
    /// point, takes 1 mm, and a side of no length (a lone line) divides nothing.
    pub(crate) fn fit(
        &mut self,
        bounds: Box2,
        margin: Relative,
        room: Option<ScreenRect>,
        most: Option<Scale>,
    ) -> Applied {
        let Box2::Spanned(span) = bounds else { return Applied::Unchanged };
        let size = span.max - span.min;
        let raw = size.x.max(size.y);
        let width = if raw > NO_EXTENT { size.x.max(raw * NO_EXTENT) } else { 1.0 };
        let height = if raw > NO_EXTENT { size.y.max(raw * NO_EXTENT) } else { 1.0 };
        // framed in the part no panel covers, its middle there
        let room = room.filter(|room| room.width() >= 1.0 && room.height() >= 1.0).unwrap_or(self.viewport);
        let fills = (room.width() / width).min(room.height() / height) * margin.share;
        let scale = most.map_or(fills, |most| fills.min(most.px_per_mm));
        self.scale = Scale::px_per_mm(scale);
        self.framed_at = self.scale;
        let (to, from) = (room.centre(), self.viewport.centre());
        let off = ScreenVec { x: to.x - from.x, y: to.y - from.y };
        let pixels = scale.max(tol::DIRECTION);
        self.centre = span.min.lerp(span.max, 0.5) + Vec2 { x: -off.x / pixels, y: off.y / pixels };
        Applied::Changed
    }
}
