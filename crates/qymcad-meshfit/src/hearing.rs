//! HOW A PHASE HEARS THAT NOBODY WAITS FOR IT: the one way a stop is asked here ([`heard`], [`heard_at`]), and the stop
//! once told, told for good ([`Told`]).
//!
//! A phase asks in every long loop, not between the regions alone: a mesh of a million triangles may be one region, and
//! one pass over it is a tenth of a second and more.

use core::sync::atomic::{AtomicBool, Ordering};

use crate::{Stop, Stopped};

/// How many triangles, corners or sides a loop looks at between two askings: some milliseconds of the dearest of the
/// loops, the fits of a triangle to a surface.
const LOOKED_AT_A_TIME: usize = 4_096;

/// A STOP TOLD ONCE IS TOLD FOR GOOD. A loop deep in a fit ends its try early with nothing found, or with what it has,
/// and whoever asked for the try hears the same stop next: the caller's stop is asked no more once it said yes, and
/// every asking after it, on any thread, is answered so. A door asks once more before it gives its result, so what an
/// early end left is never given.
pub(crate) struct Told<'a> {
    stop: &'a dyn Stop,
    told: AtomicBool,
}

impl<'a> Told<'a> {
    /// `stop` of the caller of a door, not told yet.
    pub(crate) fn of(stop: &'a dyn Stop) -> Told<'a> {
        Told { stop, told: AtomicBool::new(false) }
    }
}

impl Stop for Told<'_> {
    fn asked(&self) -> bool {
        if self.told.load(Ordering::Relaxed) {
            return true;
        }
        let asked = self.stop.asked();
        if asked {
            self.told.store(true, Ordering::Relaxed);
        }
        asked
    }
}

/// `Err(Stopped)` once `stop` says so: the one way a phase asks.
pub(crate) fn heard(stop: &dyn Stop) -> Result<(), Stopped> {
    if stop.asked() { Err(Stopped) } else { Ok(()) }
}

/// [`heard`] at the item `place` of a long loop: asked at the last of every [`LOOKED_AT_A_TIME`], so a loop of fewer
/// asks nothing and one ended early has looked at some items at the least.
pub(crate) fn heard_at(stop: &dyn Stop, place: usize) -> Result<(), Stopped> {
    if place.wrapping_add(1).is_multiple_of(LOOKED_AT_A_TIME) { heard(stop) } else { Ok(()) }
}
