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

use std::cell::Cell;

use qymcad_curve2::{ContourRefusal, arrange::Region};
use qymcad_math::{Box3, Length, Point2, Point3, Span2, Span3, Unit2, Unit3, Vec2, Vec3, tol, work};
use qymcad_mesh::{Bvh, HighestAsk, Straightened, Triangle3};
use qymcad_threads::{Handed, ThreadBudget, map_until};

use crate::sweep::CutterSwept;

mod floors;
pub(crate) mod form;
mod free;
mod lowered;
mod short;
mod touch;

pub use form::Leave;
use form::TouchForm;
pub use lowered::Followed;
use short::{Short, most_of};
use touch::{Faced, Over, Planed, Touch, TouchOn, touch_past};

/// The part as triangles in the axes of the setup, searched by their boxes.
#[derive(Clone, Debug)]
pub struct Surface {
    /// In the order of the leaves of the hierarchy: the triangles of a leaf stand side by side.
    triangles: Vec<Faced>,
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

/// A touch found, and what it is on.
#[derive(Clone, Copy, Debug)]
struct Found {
    touch: Touch,
    /// The place of the triangle among those of the surface.
    by: u32,
}

/// What a triangle is looked for by: the form over a place, the heights asked, and the triangle tried first - the one
/// that held the form a step before most often holds it still.
#[derive(Clone, Copy, Debug)]
struct Sought<'a> {
    form: &'a TouchForm,
    at: Point2,
    ask: HighestAsk,
    near: Option<u32>,
    /// The triangles picked for a way the place stands on; `None` where all of the part is looked through.
    short: Option<&'a Short>,
}

/// A way up whose level part is under this points straight up.
const LEVEL: f64 = 1e-6;
/// The highest touch of all, however low.
const HIGHEST: HighestAsk = HighestAsk { over: f64::NEG_INFINITY, enough: f64::INFINITY };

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
        let triangles = order.iter().filter_map(place).map(Faced::of).collect();
        Ok(Surface { triangles, boxes, span, threads: threads.cloned() })
    }

    /// `work` OF EVERY ONE OF `items` ON THE THREADS OF THE SURFACE, handed out as `handed` says, the answers in their
    /// order; `None` once `stopped`, asked between items on the calling thread, says the answer is wanted no more
    /// ([`map_until`]).
    pub(crate) fn abreast<In: Sync, Out: Send>(
        &self,
        items: &[In],
        handed: Handed<'_, In>,
        stopped: &dyn Fn() -> bool,
        work: impl Fn(&In) -> Out + Sync,
    ) -> Option<Vec<Out>> {
        map_until(self.threads.as_ref(), items, handed, stopped, work)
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

    /// THE HIGHEST TOUCH of the form of `sought` with its axis over the place, as the heights asked bound it; `None`
    /// where nothing is under the form higher than asked. The triangle tried first is a triangle of the part like any
    /// other, so the height found is the same with it and without: only fewer boxes are walked. Of triangles that hold
    /// the form at one height the one tried first is told, so the touch may be on another of them.
    fn highest(&self, sought: Sought<'_>) -> Option<Found> {
        let ask = sought.ask;
        let first = self.nearest(sought);
        let over = first.map_or(ask.over, |first| first.touch.height);
        if first.is_some() && over > ask.enough {
            return first;
        }
        self.higher(Sought { ask: HighestAsk { over, ..ask }, ..sought }).or(first)
    }

    /// Whether the highest touch of `sought` stands over the lower of the heights asked and not over the higher.
    fn held_within(&self, sought: Sought<'_>) -> bool {
        let HighestAsk { enough, .. } = sought.ask;
        let within = |found: Found| found.touch.height <= enough;
        match self.nearest(sought) {
            // one stands between them: what is left to ask is whether any stands over both
            Some(first) => {
                let over = HighestAsk { over: enough, enough };
                within(first) && self.higher(Sought { ask: over, ..sought }).is_none()
            }
            None => self.higher(sought).is_some_and(within),
        }
    }

    /// The touch of the triangle of `sought` tried first, higher than asked.
    fn nearest(&self, sought: Sought<'_>) -> Option<Found> {
        let mut highest = Highest { surface: self, sought, found: None, tried: 0 };
        let _height = highest.held(sought.near?, sought.ask.over);
        highest.told()
    }

    /// The highest touch of every triangle ([`Surface::highest`]). Among the triangles picked for a way nothing under
    /// the height they were picked over is told, so a place held no higher is looked for through all of the part.
    fn higher(&self, sought: Sought<'_>) -> Option<Found> {
        let Some(short) = sought.short else { return self.walked(sought) };
        let found = self.among(sought, short);
        let best = found.map_or(sought.ask.over, |found| found.touch.height);
        if best < short.over && best <= sought.ask.enough { self.walked(sought) } else { found }
    }

    /// The highest touch of `sought` through the boxes of the whole part.
    fn walked(&self, sought: Sought<'_>) -> Option<Found> {
        let mut highest = Highest { surface: self, sought, found: None, tried: 0 };
        let asked = Cell::new(0_usize);
        let most = |span: &Span3| {
            asked.set(asked.get() + 1);
            most_of(sought.form, span, spot(sought.at))
        };
        let _height = self.boxes.walk_highest(sought.ask, most, |by, over| highest.held(by, over));
        work::did(work::WorkKind::BoxAsked, asked.get());
        highest.told()
    }

    /// The highest touch of `sought` among the triangles of `short`.
    fn among(&self, sought: Sought<'_>, short: &Short) -> Option<Found> {
        let mut highest = Highest { surface: self, sought, found: None, tried: 0 };
        let mut best = sought.ask.over;
        for picked in &short.picked {
            if picked.most <= best || best > sought.ask.enough {
                break;
            }
            best = highest.held(picked.by, best);
        }
        highest.told()
    }

    /// The triangle at the place `by` among those of the surface.
    fn faced(&self, by: u32) -> Option<&Faced> {
        self.triangles.get(usize::try_from(by).ok()?)
    }
}

/// The highest touch of a form over a place, triangle after triangle.
struct Highest<'a> {
    surface: &'a Surface,
    sought: Sought<'a>,
    found: Option<Found>,
    /// How many triangles were tried.
    tried: usize,
}

impl Highest<'_> {
    /// The height the triangle `by` holds the form at where it is over `over`; `over` where it is not.
    fn held(&mut self, by: u32, over: f64) -> f64 {
        let Sought { form, at, .. } = self.sought;
        let Some(faced) = self.surface.faced(by) else { return over };
        let on = faced.on_plane(form, at);
        if on.is_some_and(|on| on.height <= over) || most_of(form, &faced.span(), spot(at)) <= over {
            return over;
        }
        self.tried += 1;
        let Some(touch) = touch_past(form, Planed { faced, on }, Over { at, height: over }) else { return over };
        self.found = Some(Found { touch, by });
        touch.height
    }

    /// What was found, the triangles tried counted.
    fn told(self) -> Option<Found> {
        work::did(work::WorkKind::TriangleTouched, self.tried);
        self.found
    }
}

/// The place `at` as a box of no size.
fn spot(at: Point2) -> Span2 {
    Span2 { min: at, max: at }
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
        self.rest_near(at, &Cell::new(None))
    }

    /// [`Dropped::rest`] of one of many places near each other: the triangle that held the tip at the place before is
    /// tried first, and that of this one put by in `near`.
    pub(crate) fn rest_near(&self, at: Point2, near: &Cell<Option<u32>>) -> Option<Rest> {
        let sought = Sought { form: &self.form, at, ask: HIGHEST, near: near.get(), short: None };
        let Found { touch, by } = self.surface.highest(sought)?;
        near.set(Some(by));
        Some(Rest { z: touch.height + self.form.lift(), touch: touch.at, normal: self.held_up(at, touch) })
    }

    /// Whether anything of the part lies under the cutter at `at`: the first found, where [`Dropped::rest`] looks for
    /// the highest.
    #[must_use]
    pub(crate) fn meets_at(&self, at: Point2) -> bool {
        let any = HighestAsk { over: f64::NEG_INFINITY, enough: f64::NEG_INFINITY };
        self.surface.highest(Sought { form: &self.form, at, ask: any, near: None, short: None }).is_some()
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
        let ask = HighestAsk { over: bottom, enough: bottom };
        self.surface.highest(Sought { form, at, ask, near: None, short: None }).map(|found| found.touch)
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
    /// of a run the cutter goes straight, and stands off the part by no more than the tolerance of `followed` - this
    /// cutter's own, [`Dropped::followed`] - and in it by no more, sideways or in height, whichever is less
    /// ([`lowered`]).
    #[must_use]
    pub fn lowered(&self, line: &[Point2], followed: Followed) -> Vec<Vec<Point3>> {
        lowered::lowered(self, line, followed)
    }

    /// How lines are followed to `tolerance` by this cutter: worked out once for all the lines of a job.
    ///
    /// # Errors
    ///
    /// [`SurfaceRefusal::NoTolerance`] for a tolerance that is no length above zero.
    pub fn followed(&self, tolerance: Length) -> Result<Followed, SurfaceRefusal> {
        let tolerance = Length::mm(sound(tolerance)?);
        Ok(Followed::of(tolerance, self.apart(tolerance)))
    }
}

/// `tolerance` as a length above zero.
fn sound(tolerance: Length) -> Result<f64, SurfaceRefusal> {
    if tolerance.mm.is_finite() && tolerance.mm > 0.0 { Ok(tolerance.mm) } else { Err(SurfaceRefusal::NoTolerance) }
}
