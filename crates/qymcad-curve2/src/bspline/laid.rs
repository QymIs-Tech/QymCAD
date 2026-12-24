//! WHAT A SPLINE IS LAID AS, REMEMBERED WITH IT: its points laid within a sag ([`crate::Curve::polyline`]) and its
//! length and area, each worked out once for the value and shared by its clones. The arrangement of the regions of a
//! sketch asks them of one piece of a spline again and again - its box, its meetings, the area and the length of each
//! way along it, the area and the middle of the contour it bounds - and each is a walk over every span: on the sample
//! test-bspline (a spline of 774 poles cut in two) a frame of a drag laid the pieces 60 times, 67 ms of its 100 ms.
//!
//! The memory is no part of what the spline is: two splines of the same knots and poles are equal whatever either
//! remembers, and the file keeps only the knots and the poles. A spline is never changed after it is made, so what it
//! remembers stays its own; a spline made otherwise starts with nothing remembered, but one carried whole by a frame
//! of a drag ([`crate::BSpline::carried`]), which takes what is remembered along, and one run the other way
//! ([`crate::BSpline::reversed`]), which keeps the length: summed from the other end it may differ in its last bit.

use std::fmt;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use qymcad_math::work::{WorkKind, did};
use qymcad_math::{Box2, Length, Point2, Vec2};

/// How many laid forms a spline keeps, one per sag asked: the arrangement asks two.
const KEPT: usize = 4;

/// The laid forms, the length and the area of one spline.
#[derive(Default)]
pub(crate) struct Laid {
    lines: Mutex<Vec<LaidAt>>,
    bounds: OnceLock<Box2>,
    hull: OnceLock<Box2>,
    length: OnceLock<f64>,
    area: OnceLock<f64>,
}

impl super::BSpline {
    /// The points laid within `sag`, laid by `lay` the first time this spline (or a clone of it) is asked.
    pub(crate) fn laid_points(&self, sag: Length, lay: impl FnOnce() -> Vec<Point2>) -> Vec<Point2> {
        self.laid.points(sag, lay)
    }

    /// The box of the points it is laid at, found by `find` the first time this spline (or a clone of it) is asked.
    pub(crate) fn kept_bounds(&self, find: impl FnOnce() -> Box2) -> Box2 {
        *self.laid.bounds.get_or_init(find)
    }

    /// The box of the poles, the box the spline cannot leave, read off them the first time this spline (or a clone of
    /// it) is asked: the pointer led over a drawing asks it of every curve at every frame.
    pub(crate) fn hull(&self) -> Box2 {
        *self.laid.hull.get_or_init(|| Box2::of_points(self.poles().iter().copied()))
    }

    /// The length, measured by `measure` the first time this spline (or a clone of it) is asked.
    pub(crate) fn kept_length(&self, measure: impl FnOnce() -> f64) -> f64 {
        measured_once(&self.laid.length, WorkKind::LengthMeasured, measure)
    }

    /// The area between the spline and the origin, measured by `measure` the first time this spline (or a clone of it)
    /// is asked.
    pub(crate) fn kept_area(&self, measure: impl FnOnce() -> f64) -> f64 {
        measured_once(&self.laid.area, WorkKind::AreaMeasured, measure)
    }
}

/// The points of a spline laid within one sag, by the bits of the sag.
struct LaidAt {
    sag: u64,
    points: Arc<[Point2]>,
}

impl Laid {
    /// The points laid within `sag`, laid by `lay` the first time.
    pub(crate) fn points(&self, sag: Length, lay: impl FnOnce() -> Vec<Point2>) -> Vec<Point2> {
        let bits = sag.mm.to_bits();
        if let Some(kept) = self.lines.lock().unwrap_or_else(PoisonError::into_inner).iter().find(|l| l.sag == bits) {
            return kept.points.to_vec();
        }
        let points = lay();
        let mut laid = self.lines.lock().unwrap_or_else(PoisonError::into_inner);
        if laid.len() >= KEPT {
            laid.remove(0);
        }
        laid.push(LaidAt { sag: bits, points: points.clone().into() });
        points
    }

    /// What is remembered, carried by `by`: the points laid so far gone with it, the length as it was; the
    /// area is measured from the origin and is another.
    pub(crate) fn carried(&self, by: Vec2) -> Laid {
        let laid = self.lines.lock().unwrap_or_else(PoisonError::into_inner);
        let gone = |kept: &LaidAt| LaidAt { sag: kept.sag, points: kept.points.iter().map(|p| *p + by).collect() };
        Laid { lines: Mutex::new(laid.iter().map(gone).collect()), length: self.length.clone(), ..Laid::default() }
    }

    /// What stands for the spline run the other way: its length alone, for the points are laid from the other end.
    pub(crate) fn turned(&self) -> Laid {
        Laid { length: self.length.clone(), ..Laid::default() }
    }
}

/// The number `kept` holds, measured by `measure` the first time and counted then as work of `kind`.
fn measured_once(kept: &OnceLock<f64>, kind: WorkKind, measure: impl FnOnce() -> f64) -> f64 {
    *kept.get_or_init(|| {
        did(kind, 1);
        measure()
    })
}

impl PartialEq for super::BSpline {
    /// The same knots, poles and closure, whatever either remembers; a clone shares them and is equal unread.
    fn eq(&self, other: &super::BSpline) -> bool {
        self.closure == other.closure
            && (Arc::ptr_eq(&self.knots, &other.knots) || self.knots == other.knots)
            && (Arc::ptr_eq(&self.poles, &other.poles) || self.poles == other.poles)
    }
}

impl fmt::Debug for Laid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("..")
    }
}
