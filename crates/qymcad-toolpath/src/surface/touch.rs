//! A triangle of a part against the form of a cutter. The one job owned here: how high the form dropped onto one
//! triangle is held up, by its face, its sides or its corners.

use qymcad_math::{Point2, Point3, Span3, Vec2, Vec3, tol};
use qymcad_mesh::Triangle3;

use super::form::{Climb, TouchForm};
use crate::plain::Plain;

/// A triangle of a part with the climb of its plane, worked out once: a form is held against it millions of times.
#[derive(Clone, Copy, Debug)]
pub(super) struct Faced {
    pub(super) triangle: Triangle3,
    /// How much the plane climbs for a mm along X and along Y.
    climb: Vec2,
    /// How steep it climbs; infinite for a wall.
    slope: f64,
}

impl Faced {
    /// `triangle` with its climb.
    pub(super) fn of(triangle: Triangle3) -> Faced {
        let square = square_of(&triangle);
        if square.z.abs() > UPRIGHT * (Vec2 { x: square.x, y: square.y }).long() {
            let climb = Vec2 { x: -square.x / square.z, y: -square.y / square.z };
            Faced { triangle, climb, slope: climb.long() }
        } else {
            Faced { triangle, climb: Vec2 { x: 0.0, y: 0.0 }, slope: f64::INFINITY }
        }
    }

    /// The box of the triangle: of three corners, so there is always one, where [`qymcad_mesh::span_of`] answers for a
    /// list that may be empty.
    pub(super) fn span(&self) -> Span3 {
        let [a, b, c] = self.triangle.corners;
        Span3 {
            min: Point3 { x: a.x.min(b.x).min(c.x), y: a.y.min(b.y).min(c.y), z: a.z.min(b.z).min(c.z) },
            max: Point3 { x: a.x.max(b.x).max(c.x), y: a.y.max(b.y).max(c.y), z: a.z.max(b.z).max(c.z) },
        }
    }

    /// WHERE THE WHOLE PLANE OF THE TRIANGLE HOLDS `form` with its axis over `at`: a triangle of it holds it no higher.
    /// `None` for a wall.
    pub(super) fn on_plane(&self, form: &TouchForm, at: Point2) -> Option<OnPlane> {
        if self.slope.is_infinite() {
            return None;
        }
        let off = form.plane_touch(self.slope);
        let foot = if self.slope > 0.0 { at + self.climb * (off / self.slope) } else { at };
        let [first, _, _] = self.triangle.corners;
        let z = first.z + self.climb.by(foot - first.flat());
        Some(OnPlane { foot, z, height: z - form.over(off) })
    }
}

/// Where a plane holds a form.
#[derive(Clone, Copy, Debug)]
pub(super) struct OnPlane {
    foot: Point2,
    z: f64,
    /// The height of the bottom of the form.
    pub(super) height: f64,
}

/// The way square to `triangle`, as long as twice its area: [`Triangle3::area_vector`] by plain multiplying
/// ([`crate::plain`]), for it is asked at every touch of a face.
fn square_of(triangle: &Triangle3) -> Vec3 {
    let [first, second, third] = triangle.corners;
    (second - first).turned(third - first)
}

/// A place a form touches a triangle, and how high the bottom of the form stands there.
#[derive(Clone, Copy, Debug)]
pub(super) struct Touch {
    pub(super) height: f64,
    pub(super) at: Point3,
    pub(super) on: TouchOn,
}

/// What of a triangle is touched.
#[derive(Clone, Copy, Debug)]
pub(super) enum TouchOn {
    /// Its face, square to this.
    Face(Vec3),
    /// A side or a corner.
    Edge,
}

/// A side of a triangle.
#[derive(Clone, Copy, Debug)]
struct SideOf {
    from: Point3,
    to: Point3,
}

/// A triangle whose normal leans this near the level, as a share of the normal, is a wall: seen from above it is a
/// line, and the highest of it lies on its sides.
const UPRIGHT: f64 = 1e-12;

/// Where the axis of a form stands, and the height a touch must be over to be told.
#[derive(Clone, Copy, Debug)]
pub(super) struct Over {
    pub(super) at: Point2,
    pub(super) height: f64,
}

/// WHERE `form` DROPPED WITH ITS AXIS OVER `over.at` TOUCHES `triangle`, if higher than `over.height`. The height left
/// under the form is concave over the triangle, so a touch on its face is the only one, and where its plane is touched
/// past the triangle the touch is on a side that faces that place, or at an end of one.
pub(super) fn touch_of(form: &TouchForm, faced: &Faced, over: Over) -> Option<Touch> {
    touch_past(form, Planed { faced, on: faced.on_plane(form, over.at) }, over)
}

/// A triangle, and where its whole plane holds a form over a place.
#[derive(Clone, Copy, Debug)]
pub(super) struct Planed<'a> {
    pub(super) faced: &'a Faced,
    pub(super) on: Option<OnPlane>,
}

/// [`touch_of`] of a triangle whose plane is asked already.
pub(super) fn touch_past(form: &TouchForm, planed: Planed<'_>, over: Over) -> Option<Touch> {
    let Planed { faced, on } = planed;
    let [first, second, third] = faced.triangle.corners;
    let mut facing = [true; 3];
    if let Some(OnPlane { foot, z, height }) = on {
        if height <= over.height {
            return None;
        }
        let square = square_of(&faced.triangle);
        let [a, b, c] = faced.triangle.corners.map(Point3::flat);
        let past = |from: Point2, to: Point2| (to - from).turned(foot - from) * square.z < 0.0;
        facing = [past(a, b), past(b, c), past(c, a)];
        if facing == [false; 3] {
            let up = if square.z < 0.0 { square * -1.0 } else { square };
            return Some(Touch { height, at: Point3::at(foot, z), on: TouchOn::Face(up) });
        }
    }
    let mut best: Option<Touch> = None;
    let mut height = over.height;
    let sides =
        [SideOf { from: first, to: second }, SideOf { from: second, to: third }, SideOf { from: third, to: first }];
    for (side, _) in sides.into_iter().zip(facing).filter(|(_, facing)| *facing) {
        if let Some(touch) = touch_of_side(form, side, Over { height, ..over }) {
            height = touch.height;
            best = Some(touch);
        }
    }
    best
}

/// Where `form` touches a side of a triangle, its ends included, if higher than `over.height`.
fn touch_of_side(form: &TouchForm, side: SideOf, over: Over) -> Option<Touch> {
    let SideOf { from, to } = side;
    let way = to.flat() - from.flat();
    let length = way.long();
    let reach = form.reach();
    let low = if from.z < to.z { from } else { to };
    let high = if from.z < to.z { to } else { from };
    let touched = |at: Point3, off: f64| {
        let height = at.z - form.over(off);
        (height > over.height).then_some(Touch { height, at, on: TouchOn::Edge })
    };
    if length <= tol::DIRECTION {
        let off = (high.flat() - over.at).long();
        return if off <= reach { touched(high, off) } else { None };
    }
    // seen from above, up the side from the foot of the axis on its line
    let up = (high.flat() - low.flat()) * (1.0 / length);
    let to_low = low.flat() - over.at;
    let aside = up.turned(to_low).abs();
    if aside > reach || high.z - form.over(aside) <= over.height {
        return None;
    }
    let start = up.by(to_low);
    let half = (reach * reach - aside * aside).sqrt();
    let near = start.max(-half);
    let far = (start + length).min(half);
    if near > far {
        return None;
    }
    let climb = Climb { aside, slope: (high.z - low.z) / length };
    let along = form.line_touch(climb).clamp(near, far);
    let off = Vec2 { x: aside, y: along }.long().min(reach);
    touched(low.lerp(high, ((along - start) / length).clamp(0.0, 1.0)), off)
}
