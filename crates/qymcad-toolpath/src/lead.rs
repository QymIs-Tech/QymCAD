//! The leads of a course cut along a wall: the pieces that bring the cutter from the air, or from the floor cut
//! already, onto the wall and take it off again, laid on the side of the way away from the material, and a closed loop
//! run with them. The one job owned here: the leads and the helix beside them, laid one way for a contour, for the
//! walls of a pocket and for those of flat areas; whether they stay off the part is the check of each strategy.
//!
//! A straight lead runs square to the path; an arc lead is a quarter circle tangent to the path where it meets it, so
//! the cutter joins the wall moving along it.

use qymcad_curve2::{Arc2, Ends2, OffsetSide, Segment2};
use qymcad_math::{Length, Point2, tol};

use crate::cut::{Along, LeadRun, led_off, led_on, run};
use crate::entry::{Meet, Turning};
use crate::piece::{Piece, begun_in_turn, reversed};
use crate::told_line::ToldWall;
use crate::{HelixEntry, Lead, Leads, MoveKind, MoveRefusal, ToolpathWriter};

/// The most places a loop is tried to be begun at for its leads to fit: a loop of lines and arcs has under a dozen
/// pieces to try the middles of, one laid along a spline hundreds, of which the longest are tried.
const MOST_BEGINNINGS: usize = 64;

/// The pieces of the lead in and of the lead out of one course; none of a direct one.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct LeadPieces {
    /// Onto the course.
    pub(crate) lead_in: Vec<Piece>,
    /// Off it.
    pub(crate) lead_out: Vec<Piece>,
}

/// Leads asked of a course: where it is come onto and left.
#[derive(Clone, Copy)]
pub(crate) struct LeadsOn {
    /// The leads.
    pub(crate) leads: Leads,
    /// How long a straight run stands before an arc in and after an arc out - the radius of the cutter where the
    /// controller compensates it, going on and off along a straight move; `None` for none.
    pub(crate) run: Option<Length>,
    /// Where the course begins.
    pub(crate) enter: Meet,
    /// Where it ends.
    pub(crate) leave: Meet,
}

impl LeadsOn {
    /// THE LEADS LAID at the ends of their course; `None` where an arc of one is not laid.
    pub(crate) fn laid(self) -> Option<LeadPieces> {
        let LeadsOn { leads, run, enter, leave } = self;
        let onto = lead_in(leads.lead_in, enter)?;
        let off = lead_out(leads.lead_out, leave)?;
        Some(match run {
            Some(radius) => LeadPieces { lead_in: run_up(onto, radius)?, lead_out: run_out(off, radius)? },
            None => LeadPieces { lead_in: onto, lead_out: off },
        })
    }
}

/// How the loops along the walls of a pocket are led on and off.
#[derive(Clone, Copy)]
pub(crate) struct Leading {
    /// The leads.
    pub(crate) leads: Leads,
    /// The straight run before an arc in and after an arc out ([`LeadsOn::run`]).
    pub(crate) run: Option<Length>,
    /// The side of the way of every such loop away from the walls: one for the outline and for the islands, each run
    /// its own way round.
    pub(crate) air: OffsetSide,
}

impl Leading {
    /// The closed loop `pieces` with its leads where it begins; `None` where one of them is not laid.
    pub(crate) fn of_loop(self, pieces: Vec<Piece>) -> Option<LedLoop> {
        let Leading { leads, run, air } = self;
        let first = *pieces.first()?;
        let last = *pieces.last()?;
        let enter = Meet { at: first.start(), way: first.way_at_start()?, air };
        let leave = Meet { at: last.end(), way: last.way_at_end()?, air };
        let leads = LeadsOn { leads, run, enter, leave }.laid()?;
        Some(LedLoop { pieces, leads, told: None })
    }

    /// The closed loop `pieces` with its leads, begun at the first place they `fit`: where it begins, then the middle
    /// of each of its pieces, the longest first. `None` where they fit at none of them.
    pub(crate) fn fitted(self, pieces: &[Piece], fit: impl Fn(&LedLoop) -> bool) -> Option<LedLoop> {
        begun_in_turn(pieces).take(MOST_BEGINNINGS).filter_map(|begun| self.of_loop(begun)).find(fit)
    }
}

/// A closed loop run at one level with its leads.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LedLoop {
    /// The loop, from where it is come onto.
    pub(crate) pieces: Vec<Piece>,
    /// Its leads.
    pub(crate) leads: LeadPieces,
    /// What the controller is told along it; `None` for nothing.
    pub(crate) told: Option<ToldWall>,
}

impl LedLoop {
    /// The loop `pieces` with no leads.
    pub(crate) fn bare(pieces: Vec<Piece>) -> LedLoop {
        LedLoop { pieces, leads: LeadPieces::default(), told: None }
    }

    /// Whether it has a lead.
    pub(crate) fn is_led(&self) -> bool {
        !(self.leads.lead_in.is_empty() && self.leads.lead_out.is_empty())
    }

    /// Whether the course itself comes back to where it begins.
    pub(crate) fn closes(&self) -> bool {
        self.start().zip(self.pieces.last()).is_some_and(|(start, last)| start.distance(last.end()) <= tol::WELD.mm)
    }

    /// Where the loop itself begins, past its lead in.
    pub(crate) fn start(&self) -> Option<Point2> {
        self.pieces.first().map(|piece| piece.start())
    }

    /// Where the cutter comes to run it: the start of its lead in, of the loop with none.
    pub(crate) fn begins(&self) -> Option<Point2> {
        self.way_on().first().map(|piece| piece.start())
    }

    /// Where the cutter stands after it: the end of its lead out, of the loop with none.
    pub(crate) fn ends(&self) -> Option<Point2> {
        self.leads.lead_out.last().or(self.pieces.last()).map(|piece| piece.end())
    }

    /// What it is come onto along: its lead in, the loop itself with none.
    pub(crate) fn way_on(&self) -> &[Piece] {
        if self.leads.lead_in.is_empty() { &self.pieces } else { &self.leads.lead_in }
    }

    /// The way back from where it ends to where the loop itself does; empty with no lead out.
    pub(crate) fn back_on(&self) -> Option<Vec<Piece>> {
        reversed(&self.leads.lead_out)
    }

    /// The way back from where it ends to where it begins, along its own leads, so it takes nothing off; empty with
    /// none.
    pub(crate) fn back_out(&self) -> Option<Vec<Piece>> {
        let mut back = self.back_on()?;
        back.extend(reversed(&self.leads.lead_in)?);
        Some(back)
    }

    /// Every piece of it in the order run.
    pub(crate) fn whole(&self) -> impl Iterator<Item = &Piece> {
        self.leads.lead_in.iter().chain(&self.pieces).chain(&self.leads.lead_out)
    }

    /// THE MOVES OF IT at the level `z`, the cutter where it begins: led on, round and led off.
    pub(crate) fn run_at(&self, writer: &mut ToolpathWriter, z: f64) -> Result<(), MoveRefusal> {
        let told = self.told.as_ref().map(ToldWall::told);
        led_on(writer, LeadRun { pieces: &self.leads.lead_in, z, told })?;
        run(writer, Along { kind: MoveKind::Cut, pieces: &self.pieces, z })?;
        led_off(writer, LeadRun { pieces: &self.leads.lead_out, z, told })
    }
}

/// The pieces of the lead into the path at `meet`, ending there; none for [`Lead::Direct`];
/// `None` where the arc of the lead is not laid.
fn lead_in(lead: Lead, meet: Meet) -> Option<Vec<Piece>> {
    match lead {
        Lead::Direct => Some(Vec::new()),
        Lead::Straight(size) => {
            let from = meet.at + meet.to_air() * size.length().mm;
            Some(vec![Piece::Line(Segment2 { from, to: meet.at })])
        }
        Lead::Arc(size) => {
            let r = size.length().mm;
            let centre = meet.at + meet.to_air() * r;
            let from = centre - meet.way.get() * r;
            Arc2::from_ends(centre, Ends2 { start: from, end: meet.at }, meet.turn()).map(|arc| vec![Piece::Arc(arc)])
        }
    }
}

/// The pieces of the lead out of the path at `meet`, starting there; none for [`Lead::Direct`];
/// `None` where the arc of the lead is not laid.
fn lead_out(lead: Lead, meet: Meet) -> Option<Vec<Piece>> {
    match lead {
        Lead::Direct => Some(Vec::new()),
        Lead::Straight(size) => {
            let to = meet.at + meet.to_air() * size.length().mm;
            Some(vec![Piece::Line(Segment2 { from: meet.at, to })])
        }
        Lead::Arc(size) => {
            let r = size.length().mm;
            let centre = meet.at + meet.to_air() * r;
            let to = centre + meet.way.get() * r;
            Arc2::from_ends(centre, Ends2 { start: meet.at, end: to }, meet.turn()).map(|arc| vec![Piece::Arc(arc)])
        }
    }
}

/// The lead in `lead` with a straight run-up of `radius` in front of an arc, square to the arc's way at its start; a
/// straight lead as it is.
fn run_up(lead: Vec<Piece>, radius: Length) -> Option<Vec<Piece>> {
    let Some(Piece::Arc(_)) = lead.first() else { return Some(lead) };
    let start = lead.first()?.start();
    let from = start - lead.first()?.way_at_start()?.get() * radius.mm;
    let mut out = vec![Piece::Line(Segment2 { from, to: start })];
    out.extend(lead);
    Some(out)
}

/// The lead out `lead` with a straight run-out of `radius` after an arc, along the arc's way at its end; a straight
/// lead as it is.
fn run_out(mut lead: Vec<Piece>, radius: Length) -> Option<Vec<Piece>> {
    let Some(Piece::Arc(_)) = lead.last() else { return Some(lead) };
    let end = lead.last()?.end();
    let to = end + lead.last()?.way_at_end()?.get() * radius.mm;
    lead.push(Piece::Line(Segment2 { from: end, to }));
    Some(lead)
}

/// The circle of the helix `helix` down to the start of the lead `lead` into the path at `meet`, or to the path
/// itself with none: its centre towards the air of the path, so it stands no nearer the wall than its start; `None`
/// where it is not laid.
pub(crate) fn helix_down(helix: HelixEntry, lead: &[Piece], meet: Meet) -> Option<Vec<Piece>> {
    let at = lead.first().map_or(meet.at, |piece| piece.start());
    Turning::beside(Meet { at, ..meet }, helix).pieces()
}
