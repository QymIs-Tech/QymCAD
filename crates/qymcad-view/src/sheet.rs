//! The flat view of a sketch: a sheet in the sketch's own plane, seen square on, turned by quarters as the person
//! turns it. The one job owned here: map sheet points to the screen and back, move and turn the sheet, and the camera
//! that sees it square on.

use qymcad_math::{Angle, Box2, Frame3, Point2, Point3, Relative, Vec2, tol};

use crate::state::ZoomLimits;
use crate::{
    Applied, Camera, Orbit, Projection, Scale, SceneExtent, ScreenPoint, ScreenRect, ScreenVec, orbit_towards,
};

/// A sketch whose larger side is under this many millimetres has no extent and is framed as 1 mm; a side under this
/// share of the larger one is taken as that share, so a lone line divides nothing.
const NO_EXTENT: f64 = 1e-9;

/// HOW FAR THE VIEW OF A SHEET IS TURNED about the sketch's zero, counter-clockwise on the screen: only the view, the
/// sketch's coordinates stand as they are. Unturned, the sketch's X runs right and its Y up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SheetTurn {
    /// X to the right.
    #[default]
    Square,
    /// X up.
    Quarter,
    /// X to the left.
    Half,
    /// X down.
    ThreeQuarters,
}

impl SheetTurn {
    /// The turn a quarter further counter-clockwise, the last back to the first.
    #[must_use]
    pub fn next(self) -> SheetTurn {
        match self {
            SheetTurn::Square => SheetTurn::Quarter,
            SheetTurn::Quarter => SheetTurn::Half,
            SheetTurn::Half => SheetTurn::ThreeQuarters,
            SheetTurn::ThreeQuarters => SheetTurn::Square,
        }
    }

    /// The angle of the turn.
    #[must_use]
    pub fn angle(self) -> Angle {
        Angle::degrees(match self {
            SheetTurn::Square => 0.0,
            SheetTurn::Quarter => 90.0,
            SheetTurn::Half => 180.0,
            SheetTurn::ThreeQuarters => 270.0,
        })
    }

    /// A vector of the sketch as the turned view shows it, its Y up: exact, no rounding of a sine.
    #[must_use]
    pub fn apply(self, v: Vec2) -> Vec2 {
        match self {
            SheetTurn::Square => v,
            SheetTurn::Quarter => v.left(),
            SheetTurn::Half => -v,
            SheetTurn::ThreeQuarters => -v.left(),
        }
    }

    /// The vector of the sketch a vector of the turned view is: [`SheetTurn::apply`] undone.
    #[must_use]
    pub fn undo(self, v: Vec2) -> Vec2 {
        match self {
            SheetTurn::Square => v,
            SheetTurn::Quarter => -v.left(),
            SheetTurn::Half => -v,
            SheetTurn::ThreeQuarters => v.left(),
        }
    }

    /// Whether the turn lays the sketch's X up or down the screen: its width shown as a height, a level line upright.
    #[must_use]
    pub fn upright(self) -> bool {
        matches!(self, SheetTurn::Quarter | SheetTurn::ThreeQuarters)
    }
}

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
    /// How far the view is turned.
    pub turn: SheetTurn,
}

impl Sheet {
    /// Where a sheet point lands on screen.
    #[must_use]
    pub fn project(&self, p: Point2) -> ScreenPoint {
        let centre = self.viewport.centre();
        let way = self.screen_way(p - self.centre);
        ScreenPoint { x: centre.x + way.x * self.scale.px_per_mm, y: centre.y + way.y * self.scale.px_per_mm }
    }

    /// THE WAY A VECTOR OF THE SKETCH RUNS ON THE SCREEN, a millimetre to a point: turned as the view is, its Y flipped
    /// down. THE door for a direction of the sketch drawn on the screen (the side of a dimension, the way of a leader).
    #[must_use]
    pub fn screen_way(&self, v: Vec2) -> ScreenVec {
        let shown = self.turn.apply(v);
        ScreenVec { x: shown.x, y: -shown.y }
    }

    /// The vector of the sketch a screen vector of points is, at the sheet's scale.
    fn sketch_way(&self, by: ScreenVec) -> Vec2 {
        let scale = self.scale.px_per_mm.max(tol::DIRECTION);
        self.turn.undo(Vec2 { x: by.x / scale, y: -by.y / scale })
    }

    /// The sheet point under a screen point.
    #[must_use]
    pub fn unproject(&self, s: ScreenPoint) -> Point2 {
        let centre = self.viewport.centre();
        self.centre + self.sketch_way(ScreenVec { x: s.x - centre.x, y: s.y - centre.y })
    }

    /// The view turned to `turn` about the sketch's zero: the zero stays where it is on the screen, the scale kept.
    pub(crate) fn turn_to(&mut self, turn: SheetTurn) -> Applied {
        if turn == self.turn {
            return Applied::Unchanged;
        }
        let zero = self.turn.apply(Point2::ORIGIN - self.centre);
        self.turn = turn;
        self.centre = Point2::ORIGIN - turn.undo(zero);
        Applied::Changed
    }

    /// THE CAMERA OF THE SHEET: the parallel camera that sees the sketch's plane square on, the sketch's X axis to the
    /// right and its Y axis up turned as the view is, the sheet's centre in the middle and at the sheet's scale, so a
    /// point of the sketch lands where [`Sheet::project`] puts it and the one renderer draws the flat view as it draws
    /// the 3D one. `scene` is the extent of what is shown, for the camera's depth range.
    #[must_use]
    pub fn camera(&self, scene: SceneExtent) -> Camera {
        let frame = self.frame;
        let level = orbit_towards(frame.normal());
        let basis = level.basis();
        let x = frame.x.get();
        let roll =
            Angle::radians(x.dot(basis.up.get()).atan2(x.dot(basis.right.get())) - self.turn.angle().to_radians());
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
        let Some(after) = limits.zoomed(self.scale, factor) else { return Applied::Unchanged };
        let held = self.unproject(anchor);
        self.scale = after;
        let now = self.unproject(anchor);
        self.centre += held - now;
        Applied::Changed
    }

    /// The sheet moved by a pointer movement: what was under the pointer stays under it.
    pub(crate) fn pan(&mut self, by: ScreenVec) {
        self.centre += self.sketch_way(ScreenVec { x: -by.x, y: -by.y });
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
        let span_size = span.max - span.min;
        // a quarter turn shows the sketch's width as the height of the screen
        let size = if self.turn.upright() { Vec2 { x: span_size.y, y: span_size.x } } else { span_size };
        let raw = size.x.max(size.y);
        let width = if raw > NO_EXTENT { size.x.max(raw * NO_EXTENT) } else { 1.0 };
        let height = if raw > NO_EXTENT { size.y.max(raw * NO_EXTENT) } else { 1.0 };
        // framed in the part no panel covers, its middle there
        let room = room.filter(|room| room.width() >= 1.0 && room.height() >= 1.0).unwrap_or(self.viewport);
        let fills = (room.width() / width).min(room.height() / height) * margin.share;
        let scale = most.map_or(fills, |most| fills.min(most.px_per_mm));
        self.scale = Scale::px_per_mm(scale);
        self.framed_at = self.scale;
        let off = self.viewport.centre().since(room.centre());
        self.centre = span.min.lerp(span.max, 0.5) + self.sketch_way(off);
        Applied::Changed
    }
}
