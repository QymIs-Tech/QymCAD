//! What the commit does after every edit, before the key is taken: the values evaluated, what counts drive laid, the
//! sketches the edit touched solved, again while a named measure of their points moved. Inside the run that made the
//! change, so a count changed and the copies it lays are one undo step, and a sketch that no longer solves refuses the
//! change instead of landing broken.
//!
//! The settle is also the spec source of the revision it settles: the commit evaluates the new revision with it. The
//! spec of a value depends on its owner (the kind of a node, of a dimension, of a joint), which the edit may have just
//! made or changed; every question to [`Specs`] carries the document it is asked about, so the settle holds no copy
//! of the owners that could lag behind the draft.
//!
//! The sketches are solved on the thread budget the settle is made with: the program's one budget, handed by the
//! session. The settle makes no pool of its own.
//!
//! A run reads the derived data of the latest rebuild ([`OpsSettle::reading`]): a sketch the edit touched has the
//! curves of its projections that follow their body written where the rebuild laid them again, and its contours found
//! from those curves, so a contour is never found from where the body was before it was edited. The settle without
//! derived data ([`OpsSettle`] itself) reads the stored points, as for a document nothing was built for.

use qymcad_doc::{DocView, Edit, Evaluation, Refusal, Settle, SpecSource, ValueKey, evaluate};
use qymcad_threads::ThreadBudget;
use qymcad_value::ValueSpec;

use crate::sketch::{ContourPass, Pace, Settling};
use crate::{DerivedFacts, NothingDerived, Specs};

/// The settle of every run of the edit door, and the spec source of the revision it settles.
#[derive(Clone, Debug)]
pub struct OpsSettle {
    /// The threads the sketch solves run on.
    budget: ThreadBudget,
    /// What the solves of each sketch keep from run to run ([`crate::sketch::KeptSettles`]), shared by the clones.
    kept: crate::sketch::KeptSettles,
}

impl OpsSettle {
    /// The settle that solves on `budget`: the program's thread budget, the one the rebuild and the solvers share.
    #[must_use]
    pub fn new(budget: ThreadBudget) -> OpsSettle {
        OpsSettle { budget, kept: crate::sketch::KeptSettles::default() }
    }

    /// THE SETTLE THAT KEEPS NOTHING FROM RUN TO RUN: every sketch solved, its problem built and its contours found from
    /// nothing, the whole path the kept memories of [`OpsSettle::new`] answer as, bit for bit - what a check compares
    /// them with.
    #[must_use]
    pub fn forgetting(budget: ThreadBudget) -> OpsSettle {
        OpsSettle { budget, kept: crate::sketch::KeptSettles::nothing() }
    }

    /// THE SKETCHES THE SETTLES OF THIS SETTLE LEFT STANDING SOLVED, for the rebuild's copy of a sketch to answer at
    /// once ([`crate::solved_copy`]); shared by its clones, empty for one that keeps nothing.
    #[must_use]
    pub fn solved_marks(&self) -> crate::SolvedMarks {
        self.kept.shared_marks()
    }

    /// What the solves of each sketch keep, for a check that solves as the settle will.
    pub(crate) fn kept(&self) -> &crate::sketch::KeptSettles {
        &self.kept
    }

    /// The thread budget the sketch solves run on.
    pub(crate) fn budget(&self) -> &ThreadBudget {
        &self.budget
    }

    /// How many threads the sketch solves of this settle spread over: the cores of the setting, handed in at the start
    /// of the session and again when its pool moves.
    #[must_use]
    pub fn solve_threads(&self) -> qymcad_threads::ThreadCount {
        self.budget.threads()
    }

    /// The settle of one run that reads `facts`, the derived data of the latest rebuild: what the edit door hands
    /// [`qymcad_doc::History::run`] and the release of a gesture, with the same facts its [`crate::ApplyCtx`] carries.
    /// Its sketch solves take every step, sizes held, no clock.
    #[must_use]
    pub fn reading<'f>(&'f self, facts: &'f dyn DerivedFacts) -> SettleReading<'f> {
        SettleReading { budget: &self.budget, facts, pace: Pace::Whole, contours: ContourPass::Whole, kept: &self.kept }
    }

    /// The settle of one frame of a gesture that follows the frame before ([`qymcad_doc::History::gesture_follow`]) and
    /// reads `facts`: its sketch solves as [`OpsSettle::reading`]'s, its contours found again only round the curves
    /// that moved, those of the group no region holds removed or emptied as in the whole pass
    /// ([`crate::sketch::after_frames`] makes them final when the gesture finishes). The session holds the frames of a
    /// drag instead ([`crate::DragHold`]); a held frame writes what a frame run through this settle writes, and is
    /// checked against it.
    #[must_use]
    pub fn following<'f>(&'f self, facts: &'f dyn DerivedFacts) -> SettleReading<'f> {
        SettleReading { budget: &self.budget, facts, pace: Pace::Whole, contours: ContourPass::Frame, kept: &self.kept }
    }

    /// The settle of one frame of a gesture (a drag) that reads `facts`: its sketch solves take the steps of a frame,
    /// leave sizes free as positions are, stop on `clock` (the caller's: half a second a frame in the released
    /// program), and keep what they reach - the release, settled by [`OpsSettle::reading`], solves the sketch whole.
    #[must_use]
    pub fn frame_reading<'f>(
        &'f self,
        facts: &'f dyn DerivedFacts,
        clock: &'f (dyn qymcad_math::lm::Clock + Sync),
    ) -> SettleReading<'f> {
        SettleReading {
            budget: &self.budget,
            facts,
            pace: Pace::Frame(clock),
            contours: ContourPass::Whole,
            kept: &self.kept,
        }
    }
}

/// The settle of one run, reading the derived data of the latest rebuild ([`OpsSettle::reading`]).
#[derive(Clone, Copy)]
pub struct SettleReading<'f> {
    /// The threads the sketch solves run on.
    budget: &'f ThreadBudget,
    /// The derived data read: the curves of projections as the rebuild laid them again.
    facts: &'f dyn DerivedFacts,
    /// How far its sketch solves go.
    pace: Pace<'f>,
    /// How far the contours of its sketches are found again.
    contours: ContourPass,
    /// What the solves of each sketch keep from run to run.
    kept: &'f crate::sketch::KeptSettles,
}

impl SpecSource for OpsSettle {
    fn spec(&self, view: DocView<'_>, key: &ValueKey) -> ValueSpec {
        Specs.spec(view, key)
    }
}

impl Settle for OpsSettle {
    fn settle(&self, edit: &mut Edit<'_>) -> Result<(), Refusal> {
        self.reading(&NothingDerived).settle(edit)
    }
}

impl SpecSource for SettleReading<'_> {
    fn spec(&self, view: DocView<'_>, key: &ValueKey) -> ValueSpec {
        Specs.spec(view, key)
    }
}

impl Settle for SettleReading<'_> {
    fn settle(&self, edit: &mut Edit<'_>) -> Result<(), Refusal> {
        lay_counts(edit, self.facts)?;
        let mut evaluation = evaluate(edit.view().doc(), &Specs);
        // a name of a place the points measure (the turn of a polygon left to the geometry) reads the points before
        // the solve moves them: solved again while such a named measure moved, so a dimension reading it stands at
        // what the sketch measures after the edit, not one solve behind
        for _ in 0..MEASURED_PASSES {
            let settling = Settling {
                evaluation: &evaluation,
                threads: self.budget,
                facts: self.facts,
                pace: self.pace,
                contours: self.contours,
            };
            crate::sketch::solve_touched(edit, settling, self.kept)?;
            let solved = evaluate(edit.view().doc(), &Specs);
            if !named_measure_moved(edit.view().as_view(), Moved { before: &evaluation, now: &solved }) {
                return Ok(());
            }
            evaluation = solved;
        }
        Ok(())
    }
}

/// How many times a settle solves the sketches at most while a named measure moves: a dimension reading the turn of a
/// polygon it turns settles on the second solve; the bound stops a sketch whose measure and dimension chase each other.
const MEASURED_PASSES: usize = 4;

/// The values before and after a solve.
#[derive(Clone, Copy)]
struct Moved<'e> {
    /// Before the solve.
    before: &'e Evaluation,
    /// After it.
    now: &'e Evaluation,
}

/// Whether a named place the points measure ([`qymcad_doc::reads_geometry`]) has another number after the solve.
fn named_measure_moved(view: DocView<'_>, moved: Moved<'_>) -> bool {
    let Moved { before, now } = moved;
    now.values().iter().any(|(key, number)| {
        qymcad_doc::reads_geometry(key)
            && view.names().name_of(key).is_some()
            && before.number(key).map_or(true, |was| (was - number).abs() > qymcad_math::tol::VALUE)
    })
}

/// LAYS WHAT THE COUNTS DRIVE: the copies of sketch patterns, the sides of polygons and the copies of patterns of
/// components, by the numbers the document works out now. The settle of every run lays them, and so does the check of a
/// count before its scratch commits, so the commit's audit counts what the count asks.
///
/// # Errors
///
/// A pattern whose counts make one instance only or more than the program's pattern limit.
pub(crate) fn lay_counts(edit: &mut Edit<'_>, facts: &dyn DerivedFacts) -> Result<(), Refusal> {
    // a pass that made patterns (those a clone of a sub-assembly carries) is followed by one that reads their counts
    for _ in 0..LAYING_PASSES {
        let evaluation = evaluate(edit.view().doc(), &Specs);
        crate::sketch::materialise_counts(edit, &evaluation)?;
        if !crate::assembly::materialise_counts(edit, &evaluation, facts)? {
            break;
        }
    }
    Ok(())
}

/// The most passes of laying the counts: one for the patterns of a document, and one more for each depth of
/// sub-assemblies whose clones carry patterns of their own - two for a pattern of a sub-assembly holding a pattern;
/// eight carry patterns eight sub-assemblies deep, past any assembly of the examples (three deep at most). A pattern
/// still made by the last pass is left with no copies, and the audit of the run refuses it in words.
const LAYING_PASSES: usize = 8;
