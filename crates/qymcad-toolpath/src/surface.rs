//! THE PART AS A CUTTER FEELS IT FROM ABOVE: its triangles in the axes of the setup, and how low the tip of a cutter
//! may stand over a place without going into any of them. The one job owned here: the exact drop of a cutter onto
//! triangles - onto their corners, their sides and their faces - for every form of a cutter and every leave.
//!
//! Every triangle is an obstacle, whichever way it faces and whether or not the mesh closes: a mesh with flipped
//! windings or cracks holds the cutter up as a sound one does. No height map is made, so no answer hangs on a cell.
//!
//! - [`Surface`] - the triangles, in a hierarchy of their boxes.
//! - [`Dropped`] - a cutter with what it leaves over a surface: [`Dropped::rest`] at one place, [`Dropped::lowered`]
//!   along a line, [`Dropped::free_at`] the places the tip may stand at one height.

use qymcad_curve2::{ContourRefusal, arrange::Region};
use qymcad_math::{Box3, Length, Point2, Point3, Span2, Span3, Unit2, Unit3, Vec2, Vec3, tol, work};
use qymcad_mesh::{Bvh, HighestAsk, Straightened, Triangle3};
use qymcad_threads::{ThreadBudget, map_counted};

use crate::sweep::CutterSwept;

mod floors;
pub(crate) mod form;
mod free;
mod lowered;

pub use form::Leave;
use form::{Climb, TouchForm};

/// The part as triangles in the axes of the setup, searched by their boxes.
#[derive(Clone, Debug)]
pub struct Surface {
    /// In the order of the leaves of the hierarchy: the triangles of a leaf stand side by side.
    triangles: Vec<Triangle3>,
    boxes: Bvh,
    span: Span3,
    /// The threads it was laid on: what is asked of many places of it is asked on them.
    threads: Option<ThreadBudget>,
}

/// A CUTTER OVER A SURFACE: its form with what it leaves.
#[derive(Clone, Copy, Debug)]
pub struct Dropped<'a> {
    surface: &'a Surface,
    form: TouchForm,
    cutter: CutterSwept,
    leave: Leave,
}

/// Where a cutter rests on a part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rest {
    /// The height of the tip.
    pub z: f64,
    /// The place of the part that holds the cutter up; with a leave, the place it is kept off.
    pub touch: Point3,
    /// The way the cutter is held up there, out of the part: square to the bottom of the cutter at the touch.
    pub normal: Unit3,
}

/// What of a plane a cutter is asked to stand on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FreeAsk {
    /// The height of the tip.
    pub z: f64,
    /// The box the places are asked in.
    pub over: Span2,
    /// How far into the part a place answered may stand, sideways or in height, whichever is less, and how far the
    /// edges answered lie off the true ones.
    pub tolerance: Length,
}

/// Why a surface is not laid, or not read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SurfaceRefusal {
    /// There is no triangle.
    NoTriangles,
    /// A corner of a triangle is no place: not a number, or past [`tol::MAX_COORD`].
    NotFinite {
        /// The place of the triangle in the list given.
        triangle: usize,
    },
    /// Nothing is left of the cutter once drawn in by a leave under zero, or its sizes are no sizes.
    NoCutter,
    /// The tolerance is no length above zero.
    NoTolerance,
    /// The box asked over is empty or not finite.
    NoBox,
    /// The box asked over takes more cells at that tolerance than are laid.
    TooFine {
        /// The tolerance asked.
        tolerance: Length,
    },
    /// The edges of the free places did not close: a fault of the walk, never of the part.
    LoopOpen,
    /// The asker let the walk go before it was done.
    Stopped,
    /// A loop of the free places made no contour: a fault of the walk, never of the part.
    LoopNotLaid {
        /// Why.
        refusal: ContourRefusal,
    },
}

/// A place a form touches a triangle, and how high the bottom of the form stands there.
#[derive(Clone, Copy, Debug)]
struct Touch {
    height: f64,
    at: Point3,
    on: TouchOn,
}

/// What of a triangle is touched.
#[derive(Clone, Copy, Debug)]
enum TouchOn {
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
/// A way up whose level part is under this points straight up.
const LEVEL: f64 = 1e-6;
/// How many items a thread works between two questions of whether the path is still wanted: rows of a relief of a
/// million triangles take about a millisecond each.
const ITEMS_A_THREAD: usize = 32;

impl Surface {
    /// THE SURFACE OF `triangles`, in the axes of the setup, in any order and any winding.
    ///
    /// # Errors
    ///
    /// [`SurfaceRefusal::NoTriangles`] for none, [`SurfaceRefusal::NotFinite`] for a corner that is no place.
    pub fn of(triangles: &[Triangle3]) -> Result<Surface, SurfaceRefusal> {
        Surface::of_on(triangles, None)
    }

    /// [`Surface::of`] ON `threads`: the hierarchy grown on them, and the paths over the surface laid on them - the
    /// same on any number of them.
    ///
    /// # Errors
    ///
    /// Those of [`Surface::of`].
    pub fn of_on(triangles: &[Triangle3], threads: Option<&ThreadBudget>) -> Result<Surface, SurfaceRefusal> {
        let held = |at: &Point3| [at.x, at.y, at.z].iter().all(|c| c.abs() <= tol::MAX_COORD.mm);
        if let Some(triangle) = triangles.iter().position(|one| !one.corners.iter().all(held)) {
            return Err(SurfaceRefusal::NotFinite { triangle });
        }
        let spans: Vec<Span3> = triangles
            .iter()
            .filter_map(|one| match Box3::of_points(one.corners) {
                Box3::Spanned(span) => Some(span),
                Box3::Empty => None,
            })
            .collect();
        let tree = threads.map_or_else(|| Bvh::build(&spans), |threads| Bvh::build_on(&spans, threads));
        work::did(work::WorkKind::TriangleBoxed, spans.len());
        let Straightened { tree: boxes, order } = tree.straightened();
        let span = boxes.bounds().ok_or(SurfaceRefusal::NoTriangles)?;
        let place = |at: &u32| usize::try_from(*at).ok().and_then(|at| triangles.get(at)).copied();
        let triangles = order.iter().filter_map(place).collect();
        Ok(Surface { triangles, boxes, span, threads: threads.cloned() })
    }

    /// `work` OF EVERY ONE OF `items` ON THE THREADS OF THE SURFACE, in their order; `None` once `stopped`, asked
    /// between batches on the calling thread, says the answer is wanted no more.
    pub(crate) fn abreast<In: Sync, Out: Send>(
        &self,
        items: &[In],
        stopped: &dyn Fn() -> bool,
        work: impl Fn(&In) -> Out + Sync,
    ) -> Option<Vec<Out>> {
        let threads = self.threads.as_ref();
        let batch = threads.map_or(1, |one| one.threads().get()).saturating_mul(ITEMS_A_THREAD);
        let mut out = Vec::with_capacity(items.len());
        for items in items.chunks(batch) {
            if stopped() {
                return None;
            }
            out.extend(map_counted(threads, items, 1, &work));
        }
        Some(out)
    }

    /// The threads it was laid on; `None` for one laid on its caller's own.
    #[must_use]
    pub fn threads(&self) -> Option<&ThreadBudget> {
        self.threads.as_ref()
    }

    /// The box of the part.
    #[must_use]
    pub fn span(&self) -> Span3 {
        self.span
    }

    /// THE HIGHEST TOUCH of `form` with its axis over `at`, as `ask` bounds it; `None` where nothing is under the form
    /// higher than asked.
    fn highest(&self, form: &TouchForm, at: Point2, ask: HighestAsk) -> Option<Touch> {
        let reach = form.reach();
        let most = |span: &Span3| {
            let off = long(Vec2 {
                x: (span.min.x - at.x).max(at.x - span.max.x).max(0.0),
                y: (span.min.y - at.y).max(at.y - span.max.y).max(0.0),
            });
            if off > reach { f64::NEG_INFINITY } else { span.max.z - form.over(off) }
        };
        let own = |triangle: &Triangle3| {
            let [a, b, c] = triangle.corners;
            most(&Span3 {
                min: Point3 { x: a.x.min(b.x).min(c.x), y: a.y.min(b.y).min(c.y), z: a.z },
                max: Point3 { x: a.x.max(b.x).max(c.x), y: a.y.max(b.y).max(c.y), z: a.z.max(b.z).max(c.z) },
            })
        };
        let mut found: Option<Touch> = None;
        let mut tried = 0_usize;
        self.boxes.walk_highest(ask, most, |place, over| {
            let triangle = usize::try_from(place).ok().and_then(|place| self.triangles.get(place));
            let triangle = triangle.filter(|triangle| own(triangle) > over);
            tried += usize::from(triangle.is_some());
            match triangle.and_then(|triangle| touch_of(form, triangle, Over { at, height: over })) {
                Some(touch) => {
                    let height = touch.height;
                    found = Some(touch);
                    height
                }
                None => over,
            }
        });
        work::did(work::WorkKind::TriangleTouched, tried);
        found
    }
}

/// Where the axis of a form stands, and the height a touch must be over to be told.
#[derive(Clone, Copy, Debug)]
struct Over {
    at: Point2,
    height: f64,
}

/// WHERE `form` DROPPED WITH ITS AXIS OVER `over.at` TOUCHES `triangle`, if higher than `over.height`. The height left
/// under the form is concave over the triangle, so a touch on its face is the only one, and where its plane is touched
/// past the triangle the touch is on a side that faces that place, or at an end of one.
fn touch_of(form: &TouchForm, triangle: &Triangle3, over: Over) -> Option<Touch> {
    let square = triangle.area_vector();
    let mut facing = [true; 3];
    if square.z.abs() > UPRIGHT * long(Vec2 { x: square.x, y: square.y }) {
        let climb = Vec2 { x: -square.x / square.z, y: -square.y / square.z };
        let slope = long(climb);
        let off = form.plane_touch(slope);
        let foot = if slope > 0.0 { over.at + climb * (off / slope) } else { over.at };
        let [first, ..] = triangle.corners;
        let z = first.z + climb.dot(foot - first.flat());
        let height = z - form.over(off);
        // the whole plane holds the form no higher than that: a triangle of it holds it no higher either
        if height <= over.height {
            return None;
        }
        let [a, b, c] = triangle.corners.map(Point3::flat);
        let past = |from: Point2, to: Point2| (to - from).cross(foot - from) * square.z < 0.0;
        facing = [past(a, b), past(b, c), past(c, a)];
        if facing == [false; 3] {
            let up = if square.z < 0.0 { square * -1.0 } else { square };
            return Some(Touch { height, at: Point3::at(foot, z), on: TouchOn::Face(up) });
        }
    }
    let [a, b, c] = triangle.corners;
    let mut best: Option<Touch> = None;
    let mut height = over.height;
    let sides = [SideOf { from: a, to: b }, SideOf { from: b, to: c }, SideOf { from: c, to: a }];
    for (side, _) in sides.into_iter().zip(facing).filter(|(_, facing)| *facing) {
        if let Some(touch) = touch_of_side(form, side, Over { height, ..over }) {
            height = touch.height;
            best = Some(touch);
        }
    }
    best
}

/// How long `way` is. The root of the squares and not [`Vec2::length`]: what is read here stands far from where a
/// square overflows, and `hypot` was a tenth of the time of a drop.
fn long(way: Vec2) -> f64 {
    (way.x * way.x + way.y * way.y).sqrt()
}

/// Where `form` touches a side of a triangle, its ends included, if higher than `over.height`.
fn touch_of_side(form: &TouchForm, side: SideOf, over: Over) -> Option<Touch> {
    let SideOf { from, to } = side;
    let way = to.flat() - from.flat();
    let length = long(way);
    let reach = form.reach();
    let low = if from.z < to.z { from } else { to };
    let high = if from.z < to.z { to } else { from };
    let touched = |at: Point3, off: f64| {
        let height = at.z - form.over(off);
        (height > over.height).then_some(Touch { height, at, on: TouchOn::Edge })
    };
    if length <= tol::DIRECTION {
        let off = high.flat().distance(over.at);
        return if off <= reach { touched(high, off) } else { None };
    }
    // seen from above, up the side from the foot of the axis on its line
    let up = (high.flat() - low.flat()) * (1.0 / length);
    let to_low = low.flat() - over.at;
    let aside = up.cross(to_low).abs();
    if aside > reach || high.z - form.over(aside) <= over.height {
        return None;
    }
    let start = up.dot(to_low);
    let half = (reach * reach - aside * aside).sqrt();
    let near = start.max(-half);
    let far = (start + length).min(half);
    if near > far {
        return None;
    }
    let climb = Climb { aside, slope: (high.z - low.z) / length };
    let along = form.line_touch(climb).clamp(near, far);
    touched(low.lerp(high, ((along - start) / length).clamp(0.0, 1.0)), long(Vec2 { x: aside, y: along }).min(reach))
}

impl<'a> Dropped<'a> {
    /// `cutter` over `surface`, leaving `leave` on it.
    ///
    /// # Errors
    ///
    /// [`SurfaceRefusal::NoCutter`] for a leave under zero that takes the whole of the cutter, or a cutter of no size.
    pub fn new(surface: &'a Surface, cutter: CutterSwept, leave: Leave) -> Result<Dropped<'a>, SurfaceRefusal> {
        let form = TouchForm::of(cutter, leave).ok_or(SurfaceRefusal::NoCutter)?;
        Ok(Dropped { surface, form, cutter, leave })
    }

    /// The part.
    #[must_use]
    pub fn surface(&self) -> &'a Surface {
        self.surface
    }

    /// The cutter.
    #[must_use]
    pub fn cutter(&self) -> CutterSwept {
        self.cutter
    }

    /// What it leaves.
    #[must_use]
    pub fn leave(&self) -> Leave {
        self.leave
    }

    /// HOW LOW THE TIP MAY STAND AT `at` without going into the part; `None` where no part is under the cutter.
    #[must_use]
    pub fn rest(&self, at: Point2) -> Option<Rest> {
        let ask = HighestAsk { over: f64::NEG_INFINITY, enough: f64::INFINITY };
        let touch = self.surface.highest(&self.form, at, ask)?;
        Some(Rest { z: touch.height + self.form.lift(), touch: touch.at, normal: self.held_up(at, touch) })
    }

    /// WHETHER THE TIP MAY STAND AT `at` with the part cut into by `within` at most, sideways or in height, whichever
    /// is less - what [`Dropped::free_at`] and [`Dropped::lowered`] hold their ways to.
    #[must_use]
    pub(crate) fn stands(&self, at: Point3, within: Length) -> bool {
        self.stopped_by(&self.form, at.flat(), at.z + within.mm).is_none()
            || self.stopped_by(&self.form.wider(-within.mm), at.flat(), at.z).is_none()
    }

    /// How far apart the places of a way may be tried for what is missed between them to go in by `within` at most.
    #[must_use]
    pub(crate) fn apart(&self, within: Length) -> f64 {
        2.0 * self.form.room(within.mm)
    }

    /// The way the form is held up at `touch`: square to the face touched, else to the form there.
    fn held_up(&self, at: Point2, touch: Touch) -> Unit3 {
        let square = match touch.on {
            TouchOn::Face(square) => square,
            TouchOn::Edge => {
                let out = touch.at.flat() - at;
                let off = out.length();
                match (out.unit(), self.form.slope(off)) {
                    (None, _) => return Unit3::Z,
                    (Some(out), Some(slope)) => Vec3 { x: -out.get().x * slope, y: -out.get().y * slope, z: 1.0 },
                    (Some(out), None) => Vec3 { x: -out.get().x, y: -out.get().y, z: 0.0 },
                }
            }
        };
        square.unit().unwrap_or(Unit3::Z)
    }

    /// Something of the part that keeps `form` at `at` over the height `z` of its tip - the first found, not the
    /// highest; `None` where it may stand there.
    fn stopped_by(&self, form: &TouchForm, at: Point2, z: f64) -> Option<Touch> {
        let bottom = z - self.form.lift();
        self.surface.highest(form, at, HighestAsk { over: bottom, enough: bottom })
    }

    /// THE WAY THE TIP GOES DOWN from `at` off the `touch` that stops it, seen from above: down the slope it is held up
    /// by, away from the touch where it lies under the flat of the cutter. `None` right over it.
    fn way_down(&self, at: Point2, touch: Touch) -> Option<Unit2> {
        let up = self.held_up(at, touch).get();
        let down = Vec2 { x: up.x, y: up.y };
        if down.length() > LEVEL { down.unit() } else { (at - touch.at.flat()).unit() }
    }

    /// THE PLACES THE TIP MAY STAND AT THE HEIGHT `ask.z` within the box `ask.over`: regions told apart, each with the
    /// islands standing in it ([`free`]). The edge of the box closes them.
    ///
    /// # Errors
    ///
    /// [`SurfaceRefusal::NoTolerance`], [`SurfaceRefusal::NoBox`], [`SurfaceRefusal::TooFine`] for what was asked;
    /// [`SurfaceRefusal::Stopped`] once `stopped` says so; [`SurfaceRefusal::LoopOpen`],
    /// [`SurfaceRefusal::LoopNotLaid`] for a fault of the walk.
    pub fn free_at(&self, ask: FreeAsk, stopped: &dyn Fn() -> bool) -> Result<Vec<Region<()>>, SurfaceRefusal> {
        self.free_drawn(ask, Length::mm(ask.tolerance.mm * free::THINNED_SHARE), stopped)
    }

    /// Those places ([`Dropped::free_at`]) with their edge drawn as coarse as `off`: a point of it no farther than that
    /// from the straight way past it is left out, so the edge stands off the true one by as much more. A roughing goes
    /// round it ring after ring, and every point is a move of each.
    ///
    /// # Errors
    ///
    /// Those of [`Dropped::free_at`].
    pub(crate) fn free_drawn(
        &self,
        ask: FreeAsk,
        off: Length,
        stopped: &dyn Fn() -> bool,
    ) -> Result<Vec<Region<()>>, SurfaceRefusal> {
        free::free_at(self, ask, off, stopped)
    }

    /// THE LINE `line` LOWERED ONTO THE PART, as the runs of it the cutter stands over the part on: between two points
    /// of a run the cutter goes straight, and stands off the part by no more than `tolerance` and in it by no more,
    /// sideways or in height, whichever is less ([`lowered`]).
    ///
    /// # Errors
    ///
    /// [`SurfaceRefusal::NoTolerance`] for a tolerance that is no length above zero.
    pub fn lowered(&self, line: &[Point2], tolerance: Length) -> Result<Vec<Vec<Point3>>, SurfaceRefusal> {
        lowered::lowered(self, line, tolerance)
    }
}

/// `tolerance` as a length above zero.
fn sound(tolerance: Length) -> Result<f64, SurfaceRefusal> {
    if tolerance.mm.is_finite() && tolerance.mm > 0.0 { Ok(tolerance.mm) } else { Err(SurfaceRefusal::NoTolerance) }
}
