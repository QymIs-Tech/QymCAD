//! THE COPIES OF AN OPERATION: the same cut again at copies laid in a row, a grid or round a centre in the XY of its
//! setup - parts on one sheet, the pockets of a flange - by the numbers of a pattern of the CAD
//! ([`PatternNumbers`], [`pattern_maps`]), not a second description of them, or at the points of a sketch. The one job
//! owned here: the copies an operation keeps, their law, and the path of the operation at every copy - the one path the
//! preview, the view at rest, the time, the simulation and the program read ([`laid_path`]).

use qymcad_curve2::Map2;
use qymcad_doc::{Id, PatternNumbers, SketchRec, pattern_maps};
use qymcad_math::{Vec2, tol};
use serde::{Deserialize, Serialize};

use crate::path::path_at;
use crate::{
    CamRefusal, CutsWhat, DrillCycles, OperationInput, OperationKind, PathOf, PathWork, SketchPick, operation_path,
};

/// The most copies an operation is laid at, the original counted: a sheet of 2440 x 1220 mm under parts of 50 x 50 mm
/// laid 5 mm apart is 44 x 22 = 968 copies; 2 000 leaves room while the path of a contour of 2 000 moves stays under
/// 4 M moves for the preview to draw.
const MOST_COPIES: usize = 2_000;

/// WHERE AN OPERATION IS CUT: once, or again at copies.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum OpCopies {
    /// Once, where it was made.
    #[default]
    One,
    /// At every copy of a row, a grid or a turn, the original first, in the XY of its setup.
    Laid(PatternNumbers),
    /// At every point of a sketch, the original at the first.
    AtPoints(PointCopies),
}

/// IN WHAT ORDER THE COPIES OF OPERATIONS STANDING ONE AFTER ANOTHER ARE CUT.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CopiesOrder {
    /// Each operation at all its copies, then the next: one change of the cutter for all of them.
    #[default]
    EachOperation,
    /// All the operations at the first copy, then all at the second: every part finished before the next is begun, the
    /// cutters changed for each.
    WholePart,
}

impl CopiesOrder {
    /// Whether it is each operation at all its copies: the shape `skip_serializing_if` calls, so a file of no other
    /// order reads as before.
    #[must_use]
    pub fn is_each(&self) -> bool {
        *self == CopiesOrder::EachOperation
    }
}

/// THE COPIES ONE GOING OF THE CUTTER CUTS of an operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CopyCut {
    /// Every copy, one after another.
    Every,
    /// The one of this place, the original at 0.
    At(usize),
}

/// THE COPIES AT THE POINTS OF A SKETCH: how far every point stands from the first in the XY of the setup, and what
/// was picked of the sketch, read again when it changes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PointCopies {
    /// The sketch.
    pub sketch: Id<SketchRec>,
    /// What was picked of it.
    pub picks: Vec<SketchPick>,
    /// From the first point to each, the first (nothing) with them, in the order picked.
    pub shifts: Vec<Vec2>,
}

impl PointCopies {
    /// WHETHER THE COPIES STAND WHERE `other` STAND: as many, each within [`tol::SAME_POINT`]. Told by the places and
    /// not by a print of their digits: a part turned in the CAD and back gives the same places a last digit off.
    #[must_use]
    pub fn stand_as(&self, other: &PointCopies) -> bool {
        let mut pairs = self.shifts.iter().zip(&other.shifts);
        self.shifts.len() == other.shifts.len()
            && pairs.all(|(held, now)| (*held - *now).length() <= tol::SAME_POINT.mm)
    }
}

impl OpCopies {
    /// Whether it is cut once: the shape `skip_serializing_if` calls, so a file of no copies reads as before.
    #[must_use]
    pub fn is_one(&self) -> bool {
        *self == OpCopies::One
    }

    /// THE MAP OF EVERY COPY, the original (the identity) first.
    #[must_use]
    pub fn maps(&self) -> Vec<Map2> {
        match self {
            OpCopies::One => vec![Map2::IDENTITY],
            OpCopies::Laid(numbers) => pattern_maps(numbers),
            OpCopies::AtPoints(points) => points.shifts.iter().map(|shift| Map2::shift(*shift)).collect(),
        }
    }

    /// How many times it is cut.
    #[must_use]
    pub fn count(&self) -> usize {
        match self {
            OpCopies::One => 1,
            OpCopies::Laid(PatternNumbers::Linear { first, second }) => {
                first.count.saturating_mul(second.map_or(1, |second| second.count))
            }
            OpCopies::Laid(PatternNumbers::Circular { count, .. }) => *count,
            OpCopies::AtPoints(points) => points.shifts.len(),
        }
    }

    /// WHY THE COPIES ARE NONE: fewer than two or more than [`MOST_COPIES`], a step or an angle that is not finite, a
    /// step of no length along a row of more than one, a first point away from the original. `None` when they hold.
    #[must_use]
    pub fn refused(&self) -> Option<CamRefusal> {
        let count = self.count();
        let bad = match self {
            OpCopies::One => return None,
            OpCopies::AtPoints(points) => {
                let away = points.shifts.first().is_none_or(|first| first.length() > tol::SAME_POINT.mm);
                away || points.shifts.iter().any(|shift| !shift.x.is_finite() || !shift.y.is_finite())
            }
            OpCopies::Laid(PatternNumbers::Linear { first, second }) => {
                let rows = std::iter::once(first).chain(second.iter());
                rows.into_iter().any(|row| {
                    let still = row.step.length() <= tol::SAME_POINT.mm;
                    row.count == 0 || !row.step.x.is_finite() || !row.step.y.is_finite() || (row.count > 1 && still)
                })
            }
            OpCopies::Laid(PatternNumbers::Circular { centre, count: _, total }) => {
                let total = total.to_radians();
                !centre.x.is_finite() || !centre.y.is_finite() || !total.is_finite() || total == 0.0
            }
        };
        (bad || !(2..=MOST_COPIES).contains(&count)).then_some(CamRefusal::CopiesBad { most: MOST_COPIES })
    }

    /// Why an operation of `kind` is not cut at the copies: they are none ([`OpCopies::refused`]), or it clears the
    /// stock to its edge and with it the places of the other copies.
    pub(crate) fn refused_for(&self, kind: &OperationKind) -> Option<CamRefusal> {
        let clears_all = matches!(kind, OperationKind::Contour(contour) if contour.clears_stock());
        self.refused().or_else(|| (clears_all && !self.is_one()).then_some(CamRefusal::AsideCopied))
    }
}

/// THE PATH OF AN OPERATION AT EVERY COPY of `copies`: the path of one ([`operation_path`]) moved to each copy, the
/// copies one after another in the order of their maps - one change of the cutter for all of them. One that cuts the
/// rest is planned at every copy at once against the one stock it finds, as what is left differs from copy to copy.
/// Given up once `stopped` says so.
///
/// # Errors
///
/// The refusal of [`operation_path`]; [`CamRefusal::CopiesBad`] for copies that break their law.
pub fn laid_path(
    input: OperationInput<'_>,
    copies: &OpCopies,
    stopped: &dyn Fn() -> bool,
) -> Result<PathOf, CamRefusal> {
    qymcad_math::work::did(qymcad_math::work::WorkKind::PathComputed, 1);
    if copies.is_one() {
        return operation_path(input, stopped);
    }
    if input.kind.cuts() == CutsWhat::Rest {
        return match copies.refused_for(input.kind) {
            Some(refusal) => Err(refusal),
            None => path_at(&input, &copies.maps(), stopped),
        };
    }
    let path = operation_path(input, stopped)?;
    if let Some(refusal) = copies.refused_for(input.kind) {
        return Err(refusal);
    }
    moved_to(&path, &copies.maps())
}

/// One copy of an operation.
#[derive(Clone, Copy)]
pub(crate) struct CopyOf<'a> {
    /// The copies of the operation.
    pub(crate) copies: &'a OpCopies,
    /// The place of the one cut, the original at 0.
    pub(crate) copy: usize,
}

/// THE PATH OF ONE COPY OF AN OPERATION: that of the operation moved to it, as [`laid_path`] lays it among the others.
///
/// # Errors
///
/// Those of [`laid_path`]; [`CamRefusal::CopiesBad`] for a copy there is none of.
pub(crate) fn copy_path(
    input: &OperationInput<'_>,
    of: CopyOf<'_>,
    stopped: &dyn Fn() -> bool,
) -> Result<PathOf, CamRefusal> {
    if let Some(refusal) = of.copies.refused_for(input.kind) {
        return Err(refusal);
    }
    let map = of.copies.maps().get(of.copy).copied().ok_or_else(|| bad(()))?;
    moved_to(&laid_path(*input, &OpCopies::One, stopped)?, &[map])
}

/// The path `path` of one at every map of `maps`, one after another.
///
/// # Errors
///
/// [`CamRefusal::CopiesBad`] for a path that cannot be moved or joined.
fn moved_to(path: &PathOf, maps: &[Map2]) -> Result<PathOf, CamRefusal> {
    let work = match &path.work {
        PathWork::Moves(toolpath) => {
            let moved = maps.iter().map(|map| toolpath.moved(*map)).collect::<Result<Vec<_>, _>>().map_err(bad)?;
            PathWork::Moves(qymcad_toolpath::Toolpath::joined(moved).ok_or_else(|| bad(()))?)
        }
        PathWork::Cycles(cycles) => PathWork::Cycles(cycles_laid(cycles, maps)?),
    };
    Ok(PathOf { work, frame: path.frame, uncut: path.uncut })
}

impl PathOf {
    /// THE PATH OF THE COPIES `cut` OUT OF THIS ONE, the path of an operation at every copy of `copies`
    /// ([`laid_path`]): itself for every copy, or the first copy in it moved to the one asked.
    ///
    /// # Errors
    ///
    /// [`CamRefusal::CopiesBad`] for a copy there is none of, or a path that is not so many copies.
    pub fn of_copy(&self, copies: &OpCopies, cut: CopyCut) -> Result<PathOf, CamRefusal> {
        let CopyCut::At(place) = cut else { return Ok(self.clone()) };
        let maps = copies.maps();
        let map = maps.get(place).copied().ok_or_else(|| bad(()))?;
        let work = match &self.work {
            PathWork::Moves(toolpath) => PathWork::Moves(toolpath.first_of(maps.len()).ok_or_else(|| bad(()))?),
            PathWork::Cycles(cycles) => PathWork::Cycles(first_cycles(cycles, maps.len())?),
        };
        moved_to(&PathOf { work, frame: self.frame, uncut: self.uncut }, &[map])
    }
}

/// The first of `count` copies of the cycles `cycles`.
///
/// # Errors
///
/// [`CamRefusal::CopiesBad`] for cycles that are not so many copies.
fn first_cycles(cycles: &DrillCycles, count: usize) -> Result<DrillCycles, CamRefusal> {
    let size = cycles.cycles.len().checked_div(count).filter(|size| size * count == cycles.cycles.len());
    let size = size.ok_or_else(|| bad(()))?;
    Ok(DrillCycles {
        cycles: cycles.cycles.iter().take(size).cloned().collect(),
        feeds: cycles.feeds,
        drawn: cycles.drawn.iter().take(size).cloned().collect(),
    })
}

/// The refusal of copies whose path cannot be moved or joined.
fn bad<E>(_: E) -> CamRefusal {
    CamRefusal::CopiesBad { most: MOST_COPIES }
}

/// The cycles `cycles` laid at every map of `maps`, the copies one after another.
///
/// # Errors
///
/// [`CamRefusal::CopiesBad`] for a cycle or a drawing that cannot be moved.
fn cycles_laid(cycles: &DrillCycles, maps: &[Map2]) -> Result<DrillCycles, CamRefusal> {
    let mut laid = DrillCycles { cycles: Vec::new(), feeds: cycles.feeds, drawn: Vec::new() };
    for map in maps {
        for cycle in &cycles.cycles {
            laid.cycles.push(cycle.moved(*map).map_err(bad)?);
        }
        for drawn in &cycles.drawn {
            laid.drawn.push(drawn.moved(*map).map_err(bad)?);
        }
    }
    Ok(laid)
}
