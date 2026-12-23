//! THE COPIES OF AN OPERATION: the same cut again at copies laid in a row, a grid or round a centre in the XY of its
//! setup - parts on one sheet, the pockets of a flange - by the numbers of a pattern of the CAD
//! ([`PatternNumbers`], [`pattern_maps`]), not a second description of them. The one job owned here: the copies an
//! operation keeps, their law, and the path of the operation at every copy - the one path the preview, the view at
//! rest, the time, the simulation and the program read ([`laid_path`]).

use qymcad_curve2::Map2;
use qymcad_doc::{PatternNumbers, pattern_maps};
use serde::{Deserialize, Serialize};

use crate::path::path_at;
use crate::{CamRefusal, CutsWhat, DrillCycles, OperationInput, PathOf, PathWork, operation_path};

/// The most copies an operation is laid at, the original counted: a sheet of 2440 x 1220 mm under parts of 50 x 50 mm
/// laid 5 mm apart is 44 x 22 = 968 copies; 2 000 leaves room while the path of a contour of 2 000 moves stays under
/// 4 M moves for the preview to draw.
const MOST_COPIES: usize = 2_000;

/// WHERE AN OPERATION IS CUT: once, or again at copies.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum OpCopies {
    /// Once, where it was made.
    #[default]
    One,
    /// At every copy of a row, a grid or a turn, the original first, in the XY of its setup.
    Laid(PatternNumbers),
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
        }
    }

    /// WHY THE COPIES ARE NONE: fewer than two or more than [`MOST_COPIES`], a step or an angle that is not finite, a
    /// step of no length along a row of more than one. `None` when they hold.
    #[must_use]
    pub fn refused(&self) -> Option<CamRefusal> {
        let OpCopies::Laid(numbers) = self else { return None };
        let count = self.count();
        let bad = match numbers {
            PatternNumbers::Linear { first, second } => {
                let rows = std::iter::once(first).chain(second.iter());
                rows.into_iter().any(|row| {
                    let still = row.step.length() <= qymcad_math::tol::SAME_POINT.mm;
                    row.count == 0 || !row.step.x.is_finite() || !row.step.y.is_finite() || (row.count > 1 && still)
                })
            }
            PatternNumbers::Circular { centre, count: _, total } => {
                let total = total.to_radians();
                !centre.x.is_finite() || !centre.y.is_finite() || !total.is_finite() || total == 0.0
            }
        };
        (bad || !(2..=MOST_COPIES).contains(&count)).then_some(CamRefusal::CopiesBad { most: MOST_COPIES })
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
        return match copies.refused() {
            Some(refusal) => Err(refusal),
            None => path_at(&input, &copies.maps(), stopped),
        };
    }
    let path = operation_path(input, stopped)?;
    if let Some(refusal) = copies.refused() {
        return Err(refusal);
    }
    let maps = copies.maps();
    let work = match path.work {
        PathWork::Moves(toolpath) => {
            let moved = maps.iter().map(|map| toolpath.moved(*map)).collect::<Result<Vec<_>, _>>().map_err(bad)?;
            PathWork::Moves(qymcad_toolpath::Toolpath::joined(moved).ok_or_else(|| bad(()))?)
        }
        PathWork::Cycles(cycles) => PathWork::Cycles(cycles_laid(&cycles, &maps)?),
    };
    Ok(PathOf { work, ..path })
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
