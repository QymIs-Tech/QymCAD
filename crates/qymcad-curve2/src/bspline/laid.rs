//! WHAT A SPLINE IS LAID AS, REMEMBERED WITH IT: its points laid within a sag ([`crate::Curve::polyline`]) and its
//! length, each worked out once for the value and shared by its clones. The arrangement of the regions of a sketch
//! asks them of one piece of a spline again and again - its box, its meetings, the area and the length of each way
//! along it, the area and the middle of the contour it bounds - and each is a walk over every span: on the sample
//! test-bspline (a spline of 774 poles cut in two) a frame of a drag laid the pieces 60 times, 67 ms of its 100 ms.
//!
//! The memory is no part of what the spline is: two splines of the same knots and poles are equal whatever either
//! remembers, and the file keeps only the knots and the poles. A spline is never changed after it is made, so what it
//! remembers stays its own; a spline made otherwise starts with nothing remembered.

use std::fmt;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use qymcad_math::{Length, Point2};

/// How many laid forms a spline keeps, one per sag asked: the arrangement asks two.
const KEPT: usize = 4;

/// The laid forms and the length of one spline.
#[derive(Default)]
pub(crate) struct Laid {
    laid: Mutex<Vec<LaidAt>>,
    length: OnceLock<f64>,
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
        if let Some(kept) = self.laid.lock().unwrap_or_else(PoisonError::into_inner).iter().find(|l| l.sag == bits) {
            return kept.points.to_vec();
        }
        let points = lay();
        let mut laid = self.laid.lock().unwrap_or_else(PoisonError::into_inner);
        if laid.len() >= KEPT {
            laid.remove(0);
        }
        laid.push(LaidAt { sag: bits, points: points.clone().into() });
        points
    }

    /// The length, measured by `measure` the first time.
    pub(crate) fn length(&self, measure: impl FnOnce() -> f64) -> f64 {
        *self.length.get_or_init(measure)
    }
}

impl PartialEq for Laid {
    /// What a spline remembers is no part of what it is.
    fn eq(&self, _other: &Laid) -> bool {
        true
    }
}

impl fmt::Debug for Laid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("..")
    }
}
