//! Where the centre of a cutter may stand over a surface: inside the silhouette of the part, its edge felt place by
//! place. The one job owned here.

use qymcad_math::{Box2, Length, Point2};

use super::ParallelRefusal;
use crate::over::Under;
use crate::surface::Dropped;

/// THE PLACES THE CENTRE MAY STAND AT: over the part, up to its edge.
pub(crate) struct Stands<'a> {
    part: Under<'a>,
    /// The radius of the cutter.
    radius: Length,
}

impl<'a> Stands<'a> {
    /// The places the centre of the cutter `over` keeps to.
    ///
    /// # Errors
    ///
    /// The refusal of [`Under::of`].
    pub(crate) fn of(over: &Dropped<'a>) -> Result<Stands<'a>, ParallelRefusal> {
        let part = Under::of(over.surface()).map_err(ParallelRefusal::Surface)?;
        Ok(Stands { part, radius: over.cutter().radius })
    }

    /// Whether the centre may stand at `at`.
    pub(crate) fn holds(&self, at: Point2) -> bool {
        self.part.holds(at)
    }

    /// The corners of a box that holds every place of them and a radius round it.
    pub(crate) fn corners(&self) -> Vec<Point2> {
        let span = self.part.span();
        match Box2::of_points([span.min.flat(), span.max.flat()]).grown(self.radius) {
            Box2::Empty => Vec::new(),
            Box2::Spanned(span) => {
                let corner = |x: f64, y: f64| Point2 { x, y };
                vec![span.min, corner(span.max.x, span.min.y), span.max, corner(span.min.x, span.max.y)]
            }
        }
    }
}
