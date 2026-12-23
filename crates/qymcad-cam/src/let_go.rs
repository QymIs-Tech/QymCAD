//! WHAT IS CUT FREE BEFORE IT IS WORKED: a contour or a slot run round a loop through the whole stock, with no tab
//! left, lets go of the piece inside the loop, and an operation after it cuts a piece nothing holds. The one job owned
//! here: which operation of the plan lets go of the piece another is cut in.

use qymcad_curve2::arrange::Region;
use qymcad_curve2::{Closure, Contour};
use qymcad_math::{Box2, Length, Point2, tol};
use qymcad_toolpath::Side;

use crate::path::{SidesAsked, contour_laid, plane_laid, runs_laid};
use crate::{
    CamSection, CurvesTaken, OperationDraft, OperationEntry, OperationId, OperationKind, OperationParts, RowUse,
    SetupLaid,
};

/// How many places of a curve are held against a loop: a line from edge to edge of a piece has some inside it, and one
/// that runs past it on both sides where it crosses more than a sixteenth of the line.
const ALONG: u8 = 16;

/// An operation asked and where in the plan it is cut.
#[derive(Clone, Copy, Debug)]
pub struct AskedAt<'a> {
    /// The operation.
    pub asked: &'a OperationDraft,
    /// The operation of the plan it is; `None` for a fresh one, which is cut after all of them.
    pub id: Option<OperationId>,
}

/// An operation of the plan cut in a piece another let go of before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CutLoose {
    /// The operation.
    pub operation: OperationId,
    /// The one that let go of the piece.
    pub by: OperationId,
}

/// The loops an operation cuts through the whole stock round a piece nothing holds after it.
struct LetGo {
    id: OperationId,
    loops: Vec<Contour<u32>>,
}

impl CamSection {
    /// THE OPERATION THAT LETS GO OF WHAT `at` CUTS: the first worked before it in its setup that runs through the
    /// stock round a piece `at` cuts in, with no tab left along it. A facing is cut over the whole stock, so any piece
    /// let go before it counts. `None` where what it cuts is still held, and for a setup that does not measure.
    #[must_use]
    pub fn lets_go_before(&self, at: AskedAt<'_>) -> Option<OperationId> {
        let AskedAt { asked, id } = at;
        let laid = self.measured(self.setup(asked.setup)?).ok()?;
        let before = self.rows().take_while(|row| Some(row.id) != id).filter(|row| row.used == RowUse::Worked);
        let entries = before.filter_map(crate::RowEntry::operation).filter(|entry| entry.op.setup == asked.setup);
        let cuts: Vec<LetGo> = entries.filter_map(|entry| self.let_go_by(entry, laid)).collect();
        self.first_of(&cuts, &asked.kind, laid)
    }

    /// EVERY OPERATION WORKED THAT IS CUT IN A PIECE LET GO BEFORE IT ([`CamSection::lets_go_before`]), setup by setup:
    /// each loop laid once for the whole plan.
    #[must_use]
    pub fn cut_loose(&self) -> Vec<CutLoose> {
        let mut loose = Vec::new();
        for setup in self.setups() {
            let Ok(laid) = self.measured(setup.setup) else { continue };
            let mut cuts: Vec<LetGo> = Vec::new();
            for entry in self.worked_in(setup.id) {
                let by = self.first_of(&cuts, &entry.op.kind, laid);
                loose.extend(by.map(|by| CutLoose { operation: entry.id, by }));
                cuts.extend(self.let_go_by(entry, laid));
            }
        }
        loose
    }

    /// The first of `cuts` that lets go of what `kind` cuts.
    fn first_of(&self, cuts: &[LetGo], kind: &OperationKind, laid: SetupLaid) -> Option<OperationId> {
        // few plans let go of anything before their last operation: what is cut is laid only against those that do
        let first = cuts.first()?;
        if matches!(kind, OperationKind::Face(_)) {
            return Some(first.id);
        }
        let cleared = if matches!(kind, OperationKind::Pocket(_) | OperationKind::Flats(_)) {
            Cleared::Inside
        } else {
            Cleared::Along
        };
        let traces = self.traces(kind, laid);
        let found = cuts
            .iter()
            .find(|cut| cut.loops.iter().any(|round| traces.iter().any(|trace| cut_within(round, trace, cleared))));
        found.map(|cut| cut.id)
    }

    /// What `entry` lets go of: the closed loops it cuts through the whole stock of its setup with no tab, a piece left
    /// inside each; `None` for nothing.
    fn let_go_by(&self, entry: OperationEntry<'_>, laid: SetupLaid) -> Option<LetGo> {
        let cut = entry.op.kind.cut()?;
        let stock = laid.block;
        let refs = self.height_refs(entry.op.setup, cut.curves).ok()?;
        if refs.level(cut.under().bottom) > stock.min.z + tol::HELD.mm {
            return None;
        }
        let radius = self.tool(entry.op.tool)?.radius();
        let mut loops: Vec<Contour<u32>> = Vec::new();
        match &entry.op.kind {
            OperationKind::Contour(contour) if contour.tabs.is_none() => {
                let parts = OperationParts::of(self, &entry.op.kind);
                // the cutter clears its own width inside a loop it runs inside: a hole no wider leaves no piece
                let inside = Length::mm(2.0 * radius.mm + contour.stock_to_leave.mm.max(0.0));
                for sided in
                    contour_laid(SidesAsked { curves: &contour.curves, side: contour.side }, laid, &parts).ok()?.chains
                {
                    let left = match sided.side {
                        Side::Outside => piece_left(&sided.chain, Length::mm(0.0)),
                        Side::Inside => piece_left(&sided.chain, inside),
                        Side::Left | Side::Right | Side::On => false,
                    };
                    loops.extend(left.then_some(sided.chain));
                }
            }
            OperationKind::Slot(slot) => {
                let runs = self.runs_in(&slot.curves, laid);
                let clears = slot.width.map_or(radius, |width| Length::mm(width.mm / 2.0));
                loops.extend(runs.into_iter().filter(|run| piece_left(run, clears)));
            }
            // a pocket leaves nothing inside its loops, the others cut no loop out
            OperationKind::Contour(_)
            | OperationKind::Pocket(_)
            | OperationKind::Flats(_)
            | OperationKind::Face(_)
            | OperationKind::Engrave(_)
            | OperationKind::VCarve(_)
            | OperationKind::Chamfer(_)
            | OperationKind::Surface(_)
            | OperationKind::Drill(_)
            | OperationKind::Bore(_)
            | OperationKind::Thread(_) => {}
        }
        (!loops.is_empty()).then_some(LetGo { id: entry.id, loops })
    }

    /// Where `kind` cuts, in the plane of its setup: places along each run of its curves, the mouth of each hole.
    fn traces(&self, kind: &OperationKind, laid: SetupLaid) -> Vec<Trace> {
        if let Some(holes) = kind.holes() {
            let Some(part) = self.part(holes.part) else { return Vec::new() };
            let mouths = holes.holes.iter().map(|hole| laid.in_setup(part.placed.point(hole.top)).flat());
            return mouths.map(|mouth| Trace::through(vec![mouth])).collect();
        }
        let runs = kind.curves().into_iter().flat_map(|curves| self.runs_in(curves, laid));
        runs.map(|run| Trace::through(run.edges().iter().flat_map(|edge| along(&edge.curve)).collect())).collect()
    }

    /// The runs of `curves` in the plane of the setup `laid`; none where they do not lie in it.
    fn runs_in(&self, curves: &CurvesTaken, laid: SetupLaid) -> Vec<Contour<u32>> {
        let part = self.part(curves.part);
        let plane = part.and_then(|part| plane_laid(curves, laid, part).ok());
        plane.and_then(|plane| runs_laid(curves, plane).ok()).unwrap_or_default()
    }
}

/// Whether a piece is left inside the closed loop `round` by a cutter that clears `clears` in from it.
fn piece_left(round: &Contour<u32>, clears: Length) -> bool {
    let region = || Region { outer: round.clone(), holes: Vec::new() };
    round.closure() == Closure::Closed
        && (clears.mm <= 0.0 || region().shrunk(clears).is_ok_and(|left| !left.is_empty()))
}

/// The places of `curve` held against a loop: its start and [`ALONG`] more, its end among them.
fn along(curve: &qymcad_curve2::Curve) -> impl Iterator<Item = Point2> {
    let range = curve.range();
    (0..=ALONG).map(move |k| curve.at(range.from + (range.to - range.from) * f64::from(k) / f64::from(ALONG)))
}

/// The places a run of a cut goes through, and their box.
struct Trace {
    places: Vec<Point2>,
    bounds: Box2,
}

impl Trace {
    /// The trace through `places`.
    fn through(places: Vec<Point2>) -> Trace {
        Trace { bounds: Box2::of_points(places.iter().copied()), places }
    }
}

/// What an operation takes away against its curves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cleared {
    /// What lies along them.
    Along,
    /// All that lies inside them.
    Inside,
}

/// Whether a run cut along `trace` is cut in the piece inside `round`: some of it stands inside; one that clears all
/// inside itself, on the very loop too.
fn cut_within(round: &Contour<u32>, trace: &Trace, cleared: Cleared) -> bool {
    if !round.bounds().meets(trace.bounds) {
        return false;
    }
    let mut all_on = true;
    for place in &trace.places {
        let on = round.distance_to(*place).is_some_and(|off| off <= tol::SAME_POINT.mm);
        if !on && round.contains(*place) {
            return true;
        }
        all_on &= on;
    }
    all_on && cleared == Cleared::Inside
}
