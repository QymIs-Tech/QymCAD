//! The compensation of a profile: the checks of a job told to the controller, the side a course is told on and the
//! lines of the part it may be told by. The one job owned here: what a profile asks of the line told
//! ([`crate::told_line`]) and how its refusals are said of a contour.
//!
//! Only the courses along the walls are told: the courses of the step down before a finishing pass stay the centre,
//! as a finishing pass alone is compensated.

use qymcad_curve2::{Contour, LineJoints, Offset};
use qymcad_math::Length;

use super::{Course, HeldWall, ProfileJob, ProfileRefusal, Side};
use crate::compensation::{CompSide, Told};
use crate::cut::{Stand, Way};
use crate::lead::LeadPieces;
use crate::piece::{Piece, pieces_of, reversed};
use crate::tabs::{Held, ToldTabs};
use crate::told_line::{ToldPieces, ToldRefusal, ToldWall, WallLaid, told_of, told_on_the_wall};
use crate::{InnerCorners, Lead};

/// THE CHECKS OF A JOB TOLD TO THE CONTROLLER, before anything is laid: a side (a cutter on the chain has none), a lead
/// in and out (compensation goes on along a move onto the course and off along one off it), and corners left
/// round (a relief runs back on itself).
///
/// # Errors
///
/// [`ProfileRefusal::CompensationOnCentreline`], [`ProfileRefusal::CompensationNeedsLead`],
/// [`ProfileRefusal::CompensationWithRelief`].
pub(super) fn checked<T: Copy>(job: &ProfileJob<'_, T>) -> Result<(), ProfileRefusal> {
    let told = job.compensation.told();
    if told == Told::Nothing {
        return Ok(());
    }
    if job.chains.iter().any(|one| one.side == Side::On) {
        return Err(ProfileRefusal::CompensationOnCentreline);
    }
    if matches!(job.leads.lead_in, Lead::Direct) || matches!(job.leads.lead_out, Lead::Direct) {
        return Err(ProfileRefusal::CompensationNeedsLead);
    }
    if job.corners == InnerCorners::Relieved {
        return Err(ProfileRefusal::CompensationWithRelief);
    }
    Ok(())
}

/// The side the controller is told for `course` under the compensation of `job`; `None` for a course run on the
/// chain or a job told nothing.
pub(super) fn side_of<T: Copy>(job: &ProfileJob<'_, T>, course: &Course) -> Option<CompSide> {
    if job.compensation.told() == Told::Nothing {
        return None;
    }
    course.air.map(|air| job.compensation.side_told(CompSide::of_air(air)))
}

/// A wall as it is cut and told.
pub(super) struct WallTold<'a> {
    /// Its course with its tabs.
    pub(super) held: Held<'a>,
    /// What the controller is told along it; `None` for nothing.
    pub(super) told: Option<ToldWall>,
}

/// THE WALL `wall` LED BY `leads` AS IT IS CUT AND TOLD: where the line of the part is told, over the tabs of the
/// course, which rises where the controller told that line rises ([`Held::told_on`]).
///
/// # Errors
///
/// Those of [`told_wall`]; [`ProfileRefusal::CompensationWithTabs`] where a tab stands over the corner the course
/// begins at.
pub(super) fn told_over_tabs<'a, T: Copy>(
    job: &ProfileJob<'_, T>,
    wall: &HeldWall<'a>,
    leads: &LeadPieces,
) -> Result<WallTold<'a>, ProfileRefusal> {
    let HeldWall { course, held } = wall;
    match told_wall(job, course, leads)? {
        Some(ToldWall { side, line: Some(line) }) => {
            let over = held.told_on(&line.course).ok_or(ProfileRefusal::CompensationWithTabs)?;
            let ToldTabs { held, on_line } = over;
            let line = ToldPieces { tabbed: on_line, ..line };
            Ok(WallTold { held, told: Some(ToldWall { side, line: Some(line) }) })
        }
        told @ (Some(ToldWall { line: None, .. }) | None) => Ok(WallTold { held: held.clone(), told }),
    }
}

/// WHAT THE CONTROLLER IS TOLD ALONG THE WALL COURSE `course` led by `leads`: the side, and the line of the part where
/// the radius is left to it; `None` for a course run on the chain or a job told nothing.
///
/// # Errors
///
/// [`ProfileRefusal::CompensationGouges`] where the controller would not run the course told its line;
/// [`ProfileRefusal::PieceNotLaid`] for a piece not laid, a fault.
fn told_wall<T: Copy>(
    job: &ProfileJob<'_, T>,
    course: &Course,
    leads: &LeadPieces,
) -> Result<Option<ToldWall>, ProfileRefusal> {
    let (Some(side), Some(air)) = (side_of(job, course), course.air) else { return Ok(None) };
    let line = match job.compensation.told() {
        Told::Nothing | Told::WearOnly => None,
        Told::Radius => {
            let lines = lines_of(job, course)?;
            let radius = job.tool.radius();
            let laid = WallLaid { course: &course.pieces, closure: course.closure, air, leads, lines: &lines, radius };
            Some(told_of(laid).map_err(|refused| match refused {
                ToldRefusal::Gouges => gouge(job, course),
                ToldRefusal::NotLaid => ProfileRefusal::PieceNotLaid { chain: course.chain },
            })?)
        }
    };
    Ok(Some(ToldWall { side, line }))
}

/// The refusal of a course the controller would not run told its line.
fn gouge<T: Copy>(job: &ProfileJob<'_, T>, course: &Course) -> ProfileRefusal {
    ProfileRefusal::CompensationGouges { chain: course.chain, diameter: job.tool.diameter().length() }
}

/// The lines `course` may be told by: its chain offset by the stock alone, the chain itself with none, each run the way
/// the course runs.
fn lines_of<T: Copy>(job: &ProfileJob<'_, T>, course: &Course) -> Result<Vec<Vec<Piece>>, ProfileRefusal> {
    let not_laid = ProfileRefusal::PieceNotLaid { chain: course.chain };
    let sided = job.chains.get(course.chain).ok_or(not_laid)?;
    let laying = ProfileJob::<T>::laying(course.chain, sided)?;
    let Stand::Beside(side) = laying.stand else { return Err(ProfileRefusal::CompensationOnCentreline) };
    let stock = job.stock_to_leave.mm;
    let base: Vec<Contour<T>> = if told_on_the_wall(job.stock_to_leave) {
        vec![laying.base.clone()]
    } else {
        // a stock below zero stands the line past the chain, into the material
        let side = if stock > 0.0 { side } else { side.other() };
        let by = Offset { distance: Length::mm(stock.abs()), side };
        laying.base.offset_joined(by, LineJoints::Rounded).map_err(|_| gouge(job, course))?
    };
    let run = |one: &Contour<T>| {
        let pieces = pieces_of(one)?;
        match course.way {
            Way::Along => Some(pieces),
            Way::Against => reversed(&pieces),
        }
    };
    base.iter().map(|one| run(one).ok_or(not_laid)).collect()
}
