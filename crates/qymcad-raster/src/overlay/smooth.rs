//! A LINE OF STRAIGHT RUNS AND EXACT CURVES, laid for the screen it is seen on. The one job owned here: the curves of
//! such a line laid as points within a sag, kept while the sag stands, and which of them the camera sees at all.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use qymcad_curve2::{Curve, PointAlong};
use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Frame3, Length, Point3};
use qymcad_view::Camera;

/// How far past the edge of the view a curve is still laid, points: more than half of any line drawn.
const EDGE_PX: f64 = 8.0;

/// How the height of a curve off its sheet runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Rise {
    /// The curve lies on its sheet.
    Flat,
    /// Evenly along the curve, from the height of `from` to that of `to`; it starts and ends at these very points.
    Between {
        /// Where it starts.
        from: Point3,
        /// Where it ends.
        to: Point3,
    },
}

/// An exact curve of a smooth line, on a sheet of its own.
#[derive(Clone, Debug, PartialEq)]
pub struct RisenCurve {
    /// The sheet the curve is given on, in the space of the line.
    pub sheet: Frame3,
    /// The curve in the coordinates of the sheet.
    pub curve: Curve,
    /// How its height off the sheet runs.
    pub rise: Rise,
}

/// The heights a curve starts and ends at off its sheet, mm.
#[derive(Clone, Copy, Debug)]
struct Heights {
    from: f64,
    to: f64,
}

impl RisenCurve {
    /// The heights it starts and ends at.
    fn heights(&self) -> Heights {
        match self.rise {
            Rise::Flat => Heights { from: 0.0, to: 0.0 },
            Rise::Between { from, to } => Heights { from: self.sheet.depth(from), to: self.sheet.depth(to) },
        }
    }

    /// The curve as points within `sag`, counted as [`WorkKind::CurveDrawn`].
    fn laid(&self, sag: Length) -> Vec<Point3> {
        did(WorkKind::CurveDrawn, 1);
        let Rise::Between { from, to } = self.rise else {
            return self.curve.polyline(sag).into_iter().map(|at| self.sheet.lift(at)).collect();
        };
        let up = self.sheet.normal().get();
        let heights = self.heights();
        let risen =
            |PointAlong { at, share }| self.sheet.lift(at) + up * (heights.from + (heights.to - heights.from) * share);
        let mut points: Vec<Point3> = self.curve.polyline_along(sag).into_iter().map(risen).collect();
        // the ends are the ones given, not the curve's a rounding off them: what follows on joins exactly
        if let Some(first) = points.first_mut() {
            *first = from;
        }
        if let Some(end) = points.last_mut() {
            *end = to;
        }
        points
    }

    /// A ball the curve cannot leave, read off its numbers without laying it.
    fn ball(&self) -> Ball {
        let held = self.curve.held_in();
        let middle = held.centre().map_or(self.sheet.origin, |at| self.sheet.lift(at));
        let heights = self.heights();
        let centre = middle + self.sheet.normal().get() * f64::midpoint(heights.from, heights.to);
        Ball { centre, radius: (held.size().length() / 2.0).hypot((heights.to - heights.from) / 2.0) }
    }
}

/// A ball a curve stands in.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ball {
    /// Its centre.
    pub(crate) centre: Point3,
    /// Its radius, mm.
    pub(crate) radius: f64,
}

impl Ball {
    /// WHETHER ANY OF THE BALL MAY STAND ON THE SCREEN of `camera`, its centre given in the world. In perspective the
    /// nearest place of the ball is the largest on screen; one that reaches the eye is taken as seen.
    pub(crate) fn on_screen(self, camera: &Camera) -> bool {
        let placed = camera.project(self.centre);
        let inv = camera.inv_d_eye();
        let nearest = 1.0 + (placed.depth.mm - self.radius) * inv;
        if nearest <= 0.0 {
            return true;
        }
        let view = camera.viewport;
        // the radius by the scale of its nearest place, and how far that scale carries its centre from the middle
        let off = placed.screen.distance(view.centre());
        let reach = self.radius * (camera.scale.px_per_mm + off * inv) / nearest + EDGE_PX;
        placed.screen.x + reach >= view.min.x
            && placed.screen.x - reach <= view.max.x
            && placed.screen.y + reach >= view.min.y
            && placed.screen.y - reach <= view.max.y
    }
}

/// A piece of a smooth line.
#[derive(Clone, Debug, PartialEq)]
pub enum SmoothPiece {
    /// Straight from point to point.
    Through(Arc<[Point3]>),
    /// Along an exact curve.
    Along(RisenCurve),
}

/// The points the curves of a line were laid as, by the place of each in the line.
#[derive(Debug, Default)]
struct Kept {
    /// The bits of the sag they were laid within.
    sag: u64,
    curves: BTreeMap<usize, Arc<[Point3]>>,
}

/// A LINE SMOOTH AT ANY SCALE: straight runs and exact curves following on. A curve is laid once for a sag and its
/// points are kept, so a view that stands or turns lays nothing again ([`qymcad_math::tol::sag_on_screen`] gives one
/// sag for a range of scales).
#[derive(Debug)]
pub struct SmoothLine {
    pieces: Vec<SmoothPiece>,
    kept: Mutex<Kept>,
}

/// Two lines are one when their pieces are: what each has laid is no part of what it is.
impl PartialEq for SmoothLine {
    fn eq(&self, other: &SmoothLine) -> bool {
        self.pieces == other.pieces
    }
}

impl SmoothLine {
    /// The line of `pieces` in their order.
    #[must_use]
    pub fn new(pieces: Vec<SmoothPiece>) -> SmoothLine {
        SmoothLine { pieces, kept: Mutex::default() }
    }

    /// The line of `curves` following on, lying on the sheet the line is given on.
    #[must_use]
    pub fn flat(curves: &[Curve]) -> SmoothLine {
        let risen = |curve: &Curve| RisenCurve { sheet: Frame3::WORLD, curve: curve.clone(), rise: Rise::Flat };
        SmoothLine::new(curves.iter().map(risen).map(SmoothPiece::Along).collect())
    }

    /// Its pieces, in order.
    #[must_use]
    pub fn pieces(&self) -> &[SmoothPiece] {
        &self.pieces
    }

    /// The whole line as points within `sag`, kept nowhere.
    #[must_use]
    pub fn points(&self, sag: Length) -> Vec<Point3> {
        let mut points = Vec::new();
        for piece in &self.pieces {
            match piece {
                SmoothPiece::Through(run) => points.extend(run.iter().copied()),
                SmoothPiece::Along(curve) => points.extend(curve.laid(sag)),
            }
        }
        points
    }

    /// THE PIECES AS POINTS WITHIN `sag`: every straight run, and the curves whose ball is `seen`. A curve laid by the
    /// last call within the same sag is handed out as it was laid; one that is not seen is let go.
    pub(crate) fn laid(&self, sag: Length, seen: &dyn Fn(Ball) -> bool) -> Vec<Arc<[Point3]>> {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let held = std::mem::take(&mut kept.curves);
        let mut before = if kept.sag == sag.mm.to_bits() { held } else { BTreeMap::new() };
        kept.sag = sag.mm.to_bits();
        let mut out = Vec::new();
        for (at, piece) in self.pieces.iter().enumerate() {
            match piece {
                SmoothPiece::Through(run) => out.push(Arc::clone(run)),
                SmoothPiece::Along(curve) if seen(curve.ball()) => {
                    let points = before.remove(&at).unwrap_or_else(|| curve.laid(sag).into());
                    kept.curves.insert(at, Arc::clone(&points));
                    out.push(points);
                }
                SmoothPiece::Along(_) => {}
            }
        }
        out
    }
}
