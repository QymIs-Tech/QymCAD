//! THE PARTS A RUN IS HELD AGAINST and how far an operation may go into them. The one job owned here: the parts as the
//! cuts meant to go into them leave them, whether a cut goes in further, and what is spoilt by then.

use qymcad_math::{Box2, Length, tol};
use qymcad_threads::ThreadBudget;
use qymcad_toolpath::{BlockLeft, CellAt, HoleCutter, Sweep3, SweepTurn};

use super::GOUGED;
use super::hollows::Hollow;
use crate::{CamRefusal, CurvesTaken, HeightAt, HeightFrom, OperationDraft, OperationKind};

/// How an operation goes into the parts.
#[derive(Clone, Copy, Debug)]
pub(super) enum GoesIn {
    /// By what it is for: an engraving, a slot, and a cut along a sketch, go into a part where the drawing asks it - a
    /// pocket drawn on a solid block is meant to go into it - and a cut taken by the outline of the part goes into it
    /// by the depth typed: a flat on a cylinder laid on its side.
    Meant,
    /// This far at most: a drill leaves the cone of its own point, whatever the end of the hole is drawn like, a
    /// counterbore a flat floor; a cut over a surface strays from it within the tolerance it is asked.
    UpTo(Length),
    /// Not at all.
    Never,
}

impl GoesIn {
    /// Of the operation `asked`.
    pub(super) fn of(asked: &OperationDraft) -> GoesIn {
        let drawn = |curves: &CurvesTaken| curves.sketch().is_some() || curves.outlines_part();
        match &asked.kind {
            OperationKind::Engrave(_)
            | OperationKind::VCarve(_)
            | OperationKind::Chamfer(_)
            | OperationKind::Slot(_)
            | OperationKind::Thread(_) => GoesIn::Meant,
            // a drawing goes under the surface by its depth
            OperationKind::Surface(surface) if surface.way.curves().is_some() => GoesIn::Meant,
            OperationKind::Surface(surface) => GoesIn::UpTo(surface.tolerance),
            OperationKind::Contour(contour) if contour.curves.iter().all(drawn) => GoesIn::Meant,
            OperationKind::Pocket(pocket) if pocket.curves.iter().all(drawn) => GoesIn::Meant,
            // the holes of a sketch go into the part where the drawing asks them
            OperationKind::Drill(drill) if drill.holes.sketch().is_some() => GoesIn::Meant,
            OperationKind::Bore(bore) if bore.holes.sketch().is_some() => GoesIn::Meant,
            // a facing whose depth was typed past its own level - the top of the part, the face picked - cuts a flat
            // into the part as asked; the tool told how deep it goes in before it was made
            OperationKind::Face(face) if under_its_level(face.heights.bottom) => GoesIn::Meant,
            // a cone, a tap and a reamer cut past the plain wall of the hole drawn: a countersink, a thread, a size
            OperationKind::Drill(_) => match asked.tool.hole_cutter() {
                Ok(HoleCutter::Twist(drill)) => GoesIn::UpTo(drill.tip_length()),
                Ok(HoleCutter::Counterbore(_)) => GoesIn::UpTo(Length::mm(0.0)),
                Ok(HoleCutter::Cone(_) | HoleCutter::Tap(_) | HoleCutter::Reamer(_)) => GoesIn::Meant,
                Err(_) => GoesIn::Never,
            },
            OperationKind::Contour(_)
            | OperationKind::Pocket(_)
            | OperationKind::Flats(_)
            | OperationKind::Face(_)
            | OperationKind::Bore(_) => GoesIn::Never,
        }
    }
}

/// Whether `bottom` stands under the level of the cut it is counted from by more than [`tol::HELD`]: past that the
/// tool of the cut says how deep it goes into the part.
fn under_its_level(bottom: HeightAt) -> bool {
    bottom.from == HeightFrom::Chain && bottom.offset.mm < -tol::HELD.mm
}

/// THE PARTS A RUN IS HELD AGAINST, drawn in from their walls but for [`PartsHeld::asked`].
#[derive(Clone, Debug)]
pub(super) struct PartsHeld {
    /// With what was engraved into them: what a cut is weighed against.
    pub(super) engraved: BlockLeft,
    /// With the cones the points of the drills left too: what is under them is spoilt.
    pub(super) allowed: BlockLeft,
    /// As they are asked to come out, their walls where they stand: the shape of the CAD with what is cut into it as
    /// meant. What the stock left is compared with.
    pub(super) asked: BlockLeft,
}

impl PartsHeld {
    /// Whether each of the cuts `swept` of an operation that goes in as `into` goes into the parts further, on
    /// `threads`. The cone of a drill is weighed against the parts without those of the strokes before it, so steps
    /// down are weighed together. What is meant to go in leaves the parts as it cuts them.
    pub(super) fn gouged(&mut self, swept: &[&Sweep3], into: GoesIn, threads: Option<&ThreadBudget>) -> Vec<bool> {
        let most = match into {
            GoesIn::Meant => {
                let turns = cuts_of(swept);
                for parts in [&mut self.engraved, &mut self.allowed, &mut self.asked] {
                    let _taken = parts.cut_in_turn(&turns, &[], threads);
                }
                return vec![false; swept.len()];
            }
            GoesIn::UpTo(most) => most.mm + GOUGED,
            GoesIn::Never => GOUGED,
        };
        let weighed: Vec<SweepTurn<'_>> = swept.iter().copied().map(SweepTurn::Weighed).collect();
        let deepest: Vec<f64> =
            self.engraved.cut_in_turn(&weighed, &[], threads).done.into_iter().map(|done| done.deepest).collect();
        if matches!(into, GoesIn::UpTo(_)) {
            let within = |deepest: f64| deepest > 0.0 && deepest <= most;
            let held: Vec<&Sweep3> =
                swept.iter().zip(&deepest).filter(|(_, deepest)| within(**deepest)).map(|(one, _)| *one).collect();
            let turns = cuts_of(&held);
            for parts in [&mut self.allowed, &mut self.asked] {
                let _taken = parts.cut_in_turn(&turns, &[], threads);
            }
        }
        deepest.into_iter().map(|deepest| deepest > most).collect()
    }

    /// THE HOLLOWS A POCKET WAS DRAWN AS asked of the parts whole: what its cutter left in their corners is material
    /// left, not the shape asked for.
    ///
    /// # Errors
    ///
    /// [`CamRefusal::Stopped`] once `stopped`, asked at every hollow and in it, says so.
    pub(super) fn ask_hollows(&mut self, hollows: &[Hollow], stopped: &dyn Fn() -> bool) -> Result<(), CamRefusal> {
        for hollow in hollows {
            if let Box2::Spanned(over) = hollow.region.outer.bounds() {
                let inside = |y: f64| if stopped() { Vec::new() } else { hollow.region.runs_at(y) };
                let _top = self.asked.sink(over, hollow.bottom, inside);
            }
            if stopped() {
                return Err(CamRefusal::Stopped);
            }
        }
        Ok(())
    }

    /// The parts after an operation, `before` as they stood before it with `stock` over them: what was spoilt then
    /// stays spoilt, however deep the operation was meant to go there.
    pub(super) fn after(&mut self, before: &PartsHeld, stock: &BlockLeft) {
        let spoilt = |at: CellAt| stands_in(&before.allowed, at, stock);
        self.allowed = self.allowed.with_cells_of(&before.allowed, spoilt);
        self.asked = self.asked.with_cells_of(&before.asked, spoilt);
    }
}

/// The turns that take off what each of `swept` does.
fn cuts_of<'a>(swept: &[&'a Sweep3]) -> Vec<SweepTurn<'a>> {
    swept.iter().copied().map(SweepTurn::Cuts).collect()
}

/// Whether the cell `at` of the stock `left` stands under the parts `parts`.
pub(super) fn stands_in(parts: &BlockLeft, at: CellAt, left: &BlockLeft) -> bool {
    let gone = parts.height(at).zip(left.height(at)).map(|(part, left)| f64::from(part) - f64::from(left));
    gone.is_some_and(|gone| gone > GOUGED)
}
