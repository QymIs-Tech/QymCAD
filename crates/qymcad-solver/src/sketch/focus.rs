//! ONE PART OF A SKETCH ALONE: which points, radii and constraints of a problem make the part that holds a point, and
//! the solve of that part given alone as the solve of the whole sketch solves it.
//!
//! A value typed into a dimension and a frame of a drag move one part of a sketch and nothing else; taking that part
//! out once and solving it alone spares a walk over the whole sketch on every figure and every frame (a frame among
//! 70 000 rectangles took 0.5 s with the whole sketch laid out each time). The part is judged by the size of the whole
//! sketch ([`SketchSize`]), as it is inside it: the thresholds of a solve scale with the size, and a part judged by
//! its own size came out at another point than the solve of the whole sketch puts it.

use qymcad_math::Point2;

use super::parts::{accept, parts};
use super::run::{Scale, Size, Sizing, split_solved};
use super::{PointKey, SketchProblem, SketchSolution, SolveRequest};

/// The places in a problem of the points, radii and constraints of one part, each ascending.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PartPlaces {
    /// Places in [`SketchProblem::points`].
    pub points: Vec<usize>,
    /// Places in [`SketchProblem::radii`].
    pub radii: Vec<usize>,
    /// Places in [`SketchProblem::constraints`].
    pub constraints: Vec<usize>,
}

/// THE PART OF `problem` THAT HOLDS `point`, as [`super::solve`] splits the problem; a point no constraint names and
/// no radius is centred on is a part of its own. `None` for a point the problem does not hold, or holds at no number.
#[must_use]
pub fn part_holding(problem: &SketchProblem, point: PointKey) -> Option<PartPlaces> {
    let accepted = accept(problem);
    let at = accepted.points.iter().position(|p| p.key == point)?;
    let found = parts(&accepted).into_iter().find(|part| part.points.contains(&at));
    let Some(part) = found else {
        return Some(PartPlaces {
            points: accepted.point_places.get(at).copied().into_iter().collect(),
            ..PartPlaces::default()
        });
    };
    let places = |list: &[usize], of: &[usize]| list.iter().filter_map(|i| of.get(*i).copied()).collect();
    Some(PartPlaces {
        points: places(&part.points, &accepted.point_places),
        radii: places(&part.radii, &accepted.radius_places),
        constraints: places(&part.constraints, &accepted.constraint_places),
    })
}

/// The size of a whole sketch, which the thresholds of a solve scale with: the largest coordinate and the spread of all
/// coordinates of its points.
#[derive(Clone, Copy, Debug)]
pub struct SketchSize {
    scale: Scale,
}

impl SketchSize {
    /// The size of a sketch of these points; a point at no number is left out, as a solve leaves it out.
    #[must_use]
    pub fn of(points: impl IntoIterator<Item = Point2>) -> SketchSize {
        SketchSize { scale: Scale::over(points) }
    }
}

/// THE SOLVE OF A PART GIVEN ALONE: `part`, taken out of a sketch of size `whole` (by [`part_holding`]), solved as
/// [`super::solve`] solves that part inside the whole sketch - the same request gives the same bits.
#[must_use]
pub fn solve_part(part: &SketchProblem, request: &SolveRequest<'_>, whole: SketchSize) -> SketchSolution {
    split_solved(part, request, Sizing { size: Size::Whole(whole.scale), memory: None }).solution
}
