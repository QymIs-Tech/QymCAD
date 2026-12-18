//! The compensation of a profile: the checks of a job told to the controller, the straight run-up an arc lead gets,
//! and the line of the part a wall course is told by when the radius is left to the controller. The one job owned
//! here: the line a controller is told in place of the centre, laid so the controller's centre is the centre the
//! program lays itself.
//!
//! Only the courses along the walls are told: the courses of the step down before a finishing pass stay the centre,
//! as a finishing pass alone is compensated. Compensation goes on along the first piece of the lead in and off along
//! the last piece of the lead out, both straight: a controller turns it on and off along a straight move only, so an
//! arc lead gets a straight run-up of the radius in front of it and a run-out after it, square to the arc's way.
//!
//! The line of a wall course is the chain offset by the stock alone - the chain itself with none - run the way the
//! course runs and begun at the foot of its start. Its straight lead in begins where the centre lead begins and ends on
//! the line, the radius longer, so the controller's start-up ends at the start of the centre course; its arc lead is
//! the centre arc grown by the radius about the same centre, which the controller offsets back to the centre arc. A
//! controller refuses to offset a concave arc or a nook tighter than the cutter: the line offset by the radius must
//! keep every piece of it and run where the centre runs - a line told below a stock under zero keeps sharp corners a
//! controller rounds by the whole radius - else the job is refused before any file is written.

use qymcad_curve2::{Arc2, Closure, Contour, Ends2, LineJoints, Offset, Segment2, TaggedEdge};
use qymcad_math::{Length, Point2, tol};

use super::{Course, ProfileJob, ProfileRefusal, Side};
use crate::compensation::{CompSide, Told};
use crate::cut::{Stand, Way};
use crate::piece::{Piece, begun_at, nearest, pieces_of, reversed, turn_of};
use crate::{InnerCorners, Lead};

/// How many stretches each piece of the centre is checked in against the controller's run: the middle of a corner
/// arc rounded by 2.74 in place of 3 stands 0.26 off, caught at the middle of the arc, where 8 stretches put a place.
const PLACES_ALONG: u32 = 8;

/// The line of the part a wall course is told by, with its leads.
pub(super) struct ToldPieces {
    /// The lead in: from where the centre's begins onto the line.
    pub(super) lead_in: Vec<Piece>,
    /// The line along the wall.
    pub(super) course: Vec<Piece>,
    /// The lead out: off the line to where the centre's ends.
    pub(super) lead_out: Vec<Piece>,
}

/// THE CHECKS OF A JOB TOLD TO THE CONTROLLER, before anything is laid: a side (a cutter on the chain has none), a lead
/// in and out (compensation goes on along a move onto the course and off along one off it), corners left round (a
/// relief runs back on itself), and no tabs where the line is told (over a tab the cutter rises off its level).
///
/// # Errors
///
/// [`ProfileRefusal::CompensationOnCentreline`], [`ProfileRefusal::CompensationNeedsLead`],
/// [`ProfileRefusal::CompensationWithRelief`], [`ProfileRefusal::CompensationWithTabs`].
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
    if told == Told::Radius && job.tabs.is_some() {
        return Err(ProfileRefusal::CompensationWithTabs);
    }
    Ok(())
}

/// The lead in `lead` with a straight run-up of `radius` in front of an arc, square to the arc's way at its start; a
/// straight lead as it is.
pub(super) fn run_up(lead: Vec<Piece>, radius: Length) -> Option<Vec<Piece>> {
    let Some(Piece::Arc(_)) = lead.first() else { return Some(lead) };
    let start = lead.first()?.start();
    let from = start - lead.first()?.way_at_start()?.get() * radius.mm;
    let mut out = vec![Piece::Line(Segment2 { from, to: start })];
    out.extend(lead);
    Some(out)
}

/// The lead out `lead` with a straight run-out of `radius` after an arc, along the arc's way at its end; a straight
/// lead
/// as it is.
pub(super) fn run_out(mut lead: Vec<Piece>, radius: Length) -> Option<Vec<Piece>> {
    let Some(Piece::Arc(_)) = lead.last() else { return Some(lead) };
    let end = lead.last()?.end();
    let to = end + lead.last()?.way_at_end()?.get() * radius.mm;
    lead.push(Piece::Line(Segment2 { from: end, to }));
    Some(lead)
}

/// The side the controller is told for `course` under the compensation of `job`; `None` for a course run on the
/// chain or a job told nothing.
pub(super) fn side_of<T: Copy>(job: &ProfileJob<'_, T>, course: &Course) -> Option<CompSide> {
    if job.compensation.told() == Told::Nothing {
        return None;
    }
    course.air.map(|air| job.compensation.side_told(CompSide::of_air(air)))
}

/// THE LINE OF THE PART THE WALL COURSE `course` IS TOLD BY, with its leads `lead_in` and `lead_out` as the centre's
/// run: the chain of the course offset by the stock alone, run the way the course runs, begun at the foot of its start.
///
/// # Errors
///
/// [`ProfileRefusal::CompensationGouges`] where the line has no loop the radius off the start of the course, or the
/// controller would lose a piece of it offsetting it by the radius or run its centre elsewhere than the course; [`ProfileRefusal::PieceNotLaid`] for a piece not
/// laid, a fault.
pub(super) fn told_of<T: Copy>(job: &ProfileJob<'_, T>, laid: CentreLaid<'_>) -> Result<ToldPieces, ProfileRefusal> {
    let course = laid.course;
    let chain = course.chain;
    let gouge = ProfileRefusal::CompensationGouges { chain, diameter: job.tool.diameter().length() };
    let not_laid = ProfileRefusal::PieceNotLaid { chain };
    let radius = job.tool.radius();
    let air = course.air.ok_or(ProfileRefusal::CompensationOnCentreline)?;
    let line = line_of(job, course)?;
    let run = controller_run(&line, Offset { distance: radius, side: air }, course.closure).ok_or(gouge)?;
    if !runs_the_centre(RunAndCentre { run: &run, centre: &course.pieces }) {
        return Err(gouge);
    }
    let start = course.pieces.first().ok_or(not_laid)?.start();
    let end = course.pieces.last().ok_or(not_laid)?.end();
    let line_start = line.first().ok_or(not_laid)?.start();
    let line_end = line.last().ok_or(not_laid)?.end();
    // the start-up and the cancel are square to the course, the radius long, where the centre stands off the line
    let off = |centre: Point2, told: Point2| (centre.distance(told) - radius.mm).abs() > tol::OFFSET.mm;
    if off(start, line_start) || off(end, line_end) {
        return Err(gouge);
    }
    let lead_in = told_lead_in(laid.lead_in, line_start, radius).ok_or(not_laid)?;
    let lead_out = told_lead_out(laid.lead_out, line_end, radius).ok_or(not_laid)?;
    Ok(ToldPieces { lead_in, course: line, lead_out })
}

/// A wall course with the leads of its centre, as laid.
#[derive(Clone, Copy)]
pub(super) struct CentreLaid<'a> {
    /// The course.
    pub(super) course: &'a Course,
    /// The lead in of the centre, its run-up in front.
    pub(super) lead_in: &'a [Piece],
    /// The lead out of the centre, its run-out after.
    pub(super) lead_out: &'a [Piece],
}

/// The chain of `course` offset by the stock alone, run the way the course runs and begun at the foot of its start: the
/// loop or the run of it nearest that start.
fn line_of<T: Copy>(job: &ProfileJob<'_, T>, course: &Course) -> Result<Vec<Piece>, ProfileRefusal> {
    let chain = course.chain;
    let gouge = ProfileRefusal::CompensationGouges { chain, diameter: job.tool.diameter().length() };
    let not_laid = ProfileRefusal::PieceNotLaid { chain };
    let sided = job.chains.get(chain).ok_or(not_laid)?;
    let laying = ProfileJob::<T>::laying(chain, sided)?;
    let Stand::Beside(side) = laying.stand else { return Err(ProfileRefusal::CompensationOnCentreline) };
    let stock = job.stock_to_leave.mm;
    let base: Vec<Contour<T>> = if stock.abs() <= tol::SAME_POINT.mm {
        vec![laying.base.clone()]
    } else {
        // a stock below zero stands the line past the chain, into the material
        let side = if stock > 0.0 { side } else { side.other() };
        let by = Offset { distance: Length::mm(stock.abs()), side };
        laying.base.offset_joined(by, LineJoints::Rounded).map_err(|_| gouge)?
    };
    let start = course.pieces.first().ok_or(not_laid)?.start();
    let mut best: Option<Vec<Piece>> = None;
    let off = |pieces: &[Piece]| nearest(pieces, start).map_or(f64::INFINITY, |near| near.distance);
    for one in &base {
        let pieces = pieces_of(one).ok_or(not_laid)?;
        let pieces = match course.way {
            Way::Along => pieces,
            Way::Against => reversed(&pieces).ok_or(not_laid)?,
        };
        if best.as_deref().is_none_or(|kept| off(&pieces) < off(kept)) {
            best = Some(pieces);
        }
    }
    let pieces = best.ok_or(gouge)?;
    match course.closure {
        Closure::Closed => begun_at(&pieces, nearest(&pieces, start).ok_or(not_laid)?.place).ok_or(not_laid),
        Closure::Open => Ok(pieces),
    }
}

/// THE CENTRE A CONTROLLER RUNS told the line `line`: the line offset `by` as a controller offsets it, its convex
/// joints rounded; `None` where it loses a piece of the line - a concave arc or a nook tighter than the cutter, where a
/// controller stops in alarm.
fn controller_run(line: &[Piece], by: Offset, closure: Closure) -> Option<Vec<Piece>> {
    let edges = line.iter().enumerate().map(|piece| TaggedEdge { curve: piece.1.curve(), tag: piece.0 }).collect();
    let contour = Contour::new(edges).ok().filter(|contour| contour.closure() == closure)?;
    let offset = contour.offset_joined(by, LineJoints::Rounded).ok()?;
    let [run] = offset.as_slice() else { return None };
    let mut kept = vec![false; line.len()];
    for edge in run.edges() {
        if let Some(slot) = kept.get_mut(edge.tag) {
            *slot = true;
        }
    }
    kept.into_iter().all(|one| one).then(|| pieces_of(run)).flatten()
}

/// The run a controller lays from the told line, and the centre the program lays.
#[derive(Clone, Copy)]
struct RunAndCentre<'a> {
    /// The controller's run.
    run: &'a [Piece],
    /// The program's centre.
    centre: &'a [Piece],
}

/// WHETHER THE CONTROLLER'S RUN IS THE CENTRE the program lays: every one of [`PLACES_ALONG`] places along each piece
/// of `told.centre` within an offset of `told.run`. A line told below a stock under zero keeps the sharp
/// corners of the part, which a controller rounds by the whole radius: past the corner the program rounds by the
/// radius less the stock - a gouge.
fn runs_the_centre(told: RunAndCentre<'_>) -> bool {
    let RunAndCentre { run, centre } = told;
    centre.iter().all(|piece| {
        let curve = piece.curve();
        (0..=PLACES_ALONG).all(|k| {
            let at = curve.at(f64::from(k) / f64::from(PLACES_ALONG));
            nearest(run, at).is_some_and(|near| near.distance <= tol::OFFSET.mm)
        })
    })
}

/// The lead in told in place of the centre's `lead`, onto the line at `onto`: a straight lead from where the centre's
/// begins; an arc lead grown about its centre by `radius`, its run-up from where the centre's begins.
fn told_lead_in(lead: &[Piece], onto: Point2, radius: Length) -> Option<Vec<Piece>> {
    match lead {
        [Piece::Line(line)] => Some(vec![Piece::Line(Segment2 { from: line.from, to: onto })]),
        [Piece::Line(up), Piece::Arc(arc)] => {
            let grown = Piece::Arc(grown(*arc, radius)?);
            (grown.end().distance(onto) <= tol::OFFSET.mm)
                .then(|| vec![Piece::Line(Segment2 { from: up.from, to: grown.start() }), grown])
        }
        _ => None,
    }
}

/// The lead out told in place of the centre's `lead`, off the line at `from`: a straight lead to where the centre's
/// ends; an arc lead grown about its centre by `radius`, its run-out to where the centre's ends.
fn told_lead_out(lead: &[Piece], from: Point2, radius: Length) -> Option<Vec<Piece>> {
    match lead {
        [Piece::Line(line)] => Some(vec![Piece::Line(Segment2 { from, to: line.to })]),
        [Piece::Arc(arc), Piece::Line(out)] => {
            let grown = Piece::Arc(grown(*arc, radius)?);
            (grown.start().distance(from) <= tol::OFFSET.mm)
                .then(|| vec![grown, Piece::Line(Segment2 { from: grown.end(), to: out.to })])
        }
        _ => None,
    }
}

/// The arc `arc` grown by `radius` about its centre, its ends pushed out along their radii.
fn grown(arc: Arc2, radius: Length) -> Option<Arc2> {
    let start = arc.centre + (Piece::Arc(arc).start() - arc.centre).unit()?.get() * (arc.radius + radius.mm);
    let end = arc.centre + (Piece::Arc(arc).end() - arc.centre).unit()?.get() * (arc.radius + radius.mm);
    Arc2::from_ends(arc.centre, Ends2 { start, end }, turn_of(arc))
}
