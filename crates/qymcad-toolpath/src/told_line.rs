//! The line of the part a wall course is told by when the radius is left to the controller, along a contour and along
//! the walls of a pocket alike. The one job owned here: the line a controller is told in place of the centre, laid so
//! the controller's centre is the centre the program lays itself.
//!
//! Compensation goes on along the first piece of the lead in and off along the last piece of the lead out, both
//! straight: a controller turns it on and off along a straight move only, so an arc lead gets a straight run-up of the
//! radius in front of it and a run-out after it, square to the arc's way ([`crate::lead::LeadsOn::run`]).
//!
//! The line of a wall course is the wall offset by the stock alone - the wall itself with none - run the way the
//! course runs and begun at the foot of its start. Its straight lead in begins where the centre lead begins and ends on
//! the line, the radius longer, so the controller's start-up ends at the start of the centre course; its arc lead is
//! the centre arc grown by the radius about the same centre, which the controller offsets back to the centre arc. A
//! controller refuses to offset a concave arc or a nook tighter than the cutter: the line offset by the radius must
//! keep every piece of it and run where the centre runs - a line told below a stock under zero keeps sharp corners a
//! controller rounds by the whole radius - else the job is refused before any file is written.

use qymcad_curve2::{Arc2, Closure, Contour, Ends2, LineJoints, Offset, OffsetSide, Segment2, TaggedEdge, Winding};
use qymcad_math::{Length, Point2, tol};

use crate::compensation::CompSide;
use crate::cut::{PassTold, ToldLine};
use crate::lead::LeadPieces;
use crate::piece::{Piece, begun_at, nearest, pieces_of, turn_of};
use crate::tabs::Tabbed;

/// How many stretches each piece of the centre is checked in against the controller's run: the middle of a corner
/// arc rounded by 2.74 in place of 3 stands 0.26 off, caught at the middle of the arc, where 8 stretches put a place.
const PLACES_ALONG: u32 = 8;

/// The line of the part a wall course is told by, with its leads.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ToldPieces {
    /// The lead in: from where the centre's begins onto the line.
    pub(crate) lead_in: Vec<Piece>,
    /// The line along the wall.
    pub(crate) course: Vec<Piece>,
    /// The line parted at the tabs of the centre; `None` for none.
    pub(crate) tabbed: Option<Tabbed>,
    /// The lead out: off the line to where the centre's ends.
    pub(crate) lead_out: Vec<Piece>,
}

/// What a controller is told along a course cut along a wall.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ToldWall {
    /// The side it compensates on.
    pub(crate) side: CompSide,
    /// The line of the part told in place of the leads and the course; `None` where the centre itself is told.
    pub(crate) line: Option<ToldPieces>,
}

impl ToldWall {
    /// It as a pass writes it.
    pub(crate) fn told(&self) -> PassTold<'_> {
        let line = self.line.as_ref();
        let line = line.map(|ToldPieces { lead_in, course, tabbed, lead_out }| ToldLine {
            lead_in,
            course,
            tabbed: tabbed.as_ref(),
            lead_out,
        });
        PassTold { side: self.side, line }
    }
}

/// A wall course as its centre is laid, with the lines it may be told by.
#[derive(Clone, Copy)]
pub(crate) struct WallLaid<'a> {
    /// The course of the centre.
    pub(crate) course: &'a [Piece],
    /// Whether it closes.
    pub(crate) closure: Closure,
    /// The side of its motion the cutter stands on, away from the wall.
    pub(crate) air: OffsetSide,
    /// The leads of the centre, run up to and out of.
    pub(crate) leads: &'a LeadPieces,
    /// The lines: the walls offset by the stock alone, each run the way the course runs.
    pub(crate) lines: &'a [Vec<Piece>],
    /// The radius the controller offsets by.
    pub(crate) radius: Length,
}

/// Why no line is told in place of a wall course.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ToldRefusal {
    /// The controller offsetting the line by the radius loses a piece of it or runs elsewhere than the centre.
    Gouges,
    /// A piece was not laid: a fault of the strategy.
    NotLaid,
}

/// THE LINE OF THE PART THE WALL COURSE `laid` IS TOLD BY, with its leads as the centre's run: the one of its lines
/// nearest the start of the course, begun at the foot of that start.
///
/// # Errors
///
/// [`ToldRefusal::Gouges`] where no line stands the radius off the start of the course, or the controller would lose a
/// piece of it offsetting it by the radius or run its centre elsewhere than the course; [`ToldRefusal::NotLaid`] for a
/// piece not laid, a fault.
pub(crate) fn told_of(laid: WallLaid<'_>) -> Result<ToldPieces, ToldRefusal> {
    let WallLaid { course, closure, air, leads, lines, radius } = laid;
    let start = course.first().ok_or(ToldRefusal::NotLaid)?.start();
    let end = course.last().ok_or(ToldRefusal::NotLaid)?.end();
    let off = |line: &Vec<Piece>| nearest(line, start).map_or(f64::INFINITY, |near| near.distance);
    let line = lines.iter().min_by(|one, other| off(one).total_cmp(&off(other))).ok_or(ToldRefusal::Gouges)?;
    let line = without_hairs(line);
    let line = match closure {
        Closure::Closed => {
            let foot = nearest(&line, start).ok_or(ToldRefusal::NotLaid)?.place;
            begun_at(&line, foot).ok_or(ToldRefusal::NotLaid)?
        }
        Closure::Open => line,
    };
    let run = controller_run(&line, Offset { distance: radius, side: air }, closure).ok_or(ToldRefusal::Gouges)?;
    if !runs_the_centre(RunAndCentre { run: &run, centre: course }) {
        return Err(ToldRefusal::Gouges);
    }
    let line_start = line.first().ok_or(ToldRefusal::NotLaid)?.start();
    let line_end = line.last().ok_or(ToldRefusal::NotLaid)?.end();
    // the start-up and the cancel are square to the course, the radius long, where the centre stands off the line
    let strays = |centre: Point2, told: Point2| (centre.distance(told) - radius.mm).abs() > tol::OFFSET.mm;
    if strays(start, line_start) || strays(end, line_end) {
        return Err(ToldRefusal::Gouges);
    }
    let lead_in = told_lead_in(&leads.lead_in, line_start, radius).ok_or(ToldRefusal::NotLaid)?;
    let lead_out = told_lead_out(&leads.lead_out, line_end, radius).ok_or(ToldRefusal::NotLaid)?;
    Ok(ToldPieces { lead_in, course: line, tabbed: None, lead_out })
}

/// Whether the line told under `stock` is the wall itself: a stock no more than [`tol::WELD`] is none, as it moves the
/// line by less than a controller reads. The offset of a triangle of 35 mm sides inward by 4.7e-5 mm comes back as
/// nothing at all.
pub(crate) fn told_on_the_wall(stock: Length) -> bool {
    stock.mm.abs() <= tol::WELD.mm
}

/// The line `line` with every piece no longer than [`tol::WELD`] left out, the pieces beside it meeting within that: a
/// stock of a hair, or a bend of a hair, rounds a corner by an arc whose ends stand too near to give it a way. Told an
/// arc of 6.5e-7 mm a controller lays its centre 0.04 mm aside; told the corner sharp it rounds it by the radius.
fn without_hairs(line: &[Piece]) -> Vec<Piece> {
    line.iter().filter(|piece| piece.length() > tol::WELD.mm).copied().collect()
}

/// THE CENTRE A CONTROLLER RUNS told the line `line`: the line offset `by` as a controller offsets it, its convex
/// joints rounded; `None` where it loses a piece of the line - a concave arc or a nook tighter than the cutter, where a
/// controller stops in alarm. A convex arc no longer than [`tol::PROFILE_WELD`] ([`rounds_a_hair`]) grows and is never
/// lost: one of 2e-4 mm comes back named as the joint of the sides it stands between.
fn controller_run(line: &[Piece], by: Offset, closure: Closure) -> Option<Vec<Piece>> {
    let edges = line.iter().enumerate().map(|piece| TaggedEdge { curve: piece.1.curve(), tag: piece.0 }).collect();
    let contour = Contour::new(edges).ok().filter(|contour| contour.closure() == closure)?;
    let offset = contour.offset_joined(by, LineJoints::Rounded).ok()?;
    let [run] = offset.as_slice() else { return None };
    let mut kept: Vec<bool> = line.iter().map(|piece| rounds_a_hair(*piece, by.side)).collect();
    for edge in run.edges() {
        if let Some(slot) = kept.get_mut(edge.tag) {
            *slot = true;
        }
    }
    kept.into_iter().all(|one| one).then(|| pieces_of(run)).flatten()
}

/// Whether `piece` is an arc no longer than [`tol::PROFILE_WELD`] that grows offset to `side`, its centre on the other.
fn rounds_a_hair(piece: Piece, side: OffsetSide) -> bool {
    let Piece::Arc(arc) = piece else { return false };
    let grows = match turn_of(arc) {
        Winding::CounterClockwise => side == OffsetSide::Right,
        Winding::Clockwise => side == OffsetSide::Left,
    };
    grows && piece.length() <= tol::PROFILE_WELD.mm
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
