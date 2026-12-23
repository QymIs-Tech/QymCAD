//! WHAT IS FOUND OF A SKETCH, remembered by the key of the document: its freedom and the standing of each of its
//! constraints, and what its node is built on and what is built on it - found once for a document as it stands and
//! shared by everything a frame shows of the sketch (its panel, the line of its freedom on the status line, the badges
//! over its sheet, the card of a sketch not open) and by the frames after it until the document changes. Found again
//! by every one of them, a frame of the window at rest on the sample of the report (973 curves, 1 089 constraints,
//! 26 000 contours) took 2.8 s in the test build, the released window's 0.17 s.

use std::sync::{Arc, Mutex};

use qymcad_doc::{DocKey, Evaluation, Id, SketchRec};
use qymcad_ops::{FreedomAnswer, SketchFreedom, TrialProbe, sketch_freedom};

use qymcad_tool::UiRow;

use qymcad_pick::BadgeRow;

use crate::common::CurveNames;
use crate::constraint_badges::{Standings, badge_rows};

/// What a sketch was read to: how free it is and how its constraints stand.
#[derive(Debug)]
pub(crate) struct Reading {
    /// The freedom it leaves.
    pub(crate) freedom: Arc<SketchFreedom>,
    /// How its constraints stand.
    pub(crate) standings: Arc<Standings>,
    /// The rows of the badges of its constraints ([`crate::constraint_badges::badge_rows`]): they follow the document
    /// and the standings alone, so they are found with them, not again on every frame the badges are laid.
    pub(crate) badges: Vec<BadgeRow>,
}

/// What the panel and the card of a sketch know of it: its reading (`None` while no solve answers) and the lines of
/// what its node is built on and what is built on it.
pub(crate) struct Known {
    /// The reading.
    pub(crate) reading: Option<Arc<Reading>>,
    /// The lines of its lineage.
    pub(crate) lineage: Arc<Vec<UiRow>>,
    /// The names of its curves.
    pub(crate) names: Arc<CurveNames>,
}

/// What was found of one sketch of one document, kept.
#[derive(Debug)]
struct Kept<T> {
    key: DocKey,
    sketch: Id<SketchRec>,
    found: Arc<T>,
}

/// What a sketch is read from: the document's key, the sketch as the document holds it, its values, the trials of the
/// session that solve it.
pub(crate) struct ReadFrom<'a> {
    /// The key of the document the sketch is of.
    pub(crate) key: DocKey,
    /// The key of the committed head ([`qymcad_tool::BenchView::head`]): another than `key` while a gesture is held.
    pub(crate) head: DocKey,
    /// The sketch.
    pub(crate) sketch: &'a SketchRec,
    /// The values of the document.
    pub(crate) evaluation: &'a Evaluation,
    /// The trials of the session.
    pub(crate) probe: &'a dyn TrialProbe,
}

/// WHAT WAS FOUND OF EACH SKETCH OF THE DOCUMENT AS IT STANDS, remembered for the frames after it: a reading, the lines
/// of what it is built on - one for every sketch asked of the same document, so the sketch open and a closed one whose
/// card stands beside it are each found once. What was found of an earlier document is let go when a sketch of a newer
/// one is found.
#[derive(Debug)]
pub(crate) struct SketchMemory<T> {
    kept: Mutex<Vec<Kept<T>>>,
}

impl<T> Default for SketchMemory<T> {
    fn default() -> SketchMemory<T> {
        SketchMemory { kept: Mutex::new(Vec::new()) }
    }
}

impl<T> SketchMemory<T> {
    /// What was found of `sketch` in the document of `key`: the one kept when it was found for them, else found by
    /// `find` now and kept. `None` when `find` finds nothing (a solve not answered yet): nothing is kept then, and the
    /// next frame asks again.
    pub(crate) fn found(&self, key: DocKey, sketch: Id<SketchRec>, find: impl FnOnce() -> Option<T>) -> Option<Arc<T>> {
        if let Ok(kept) = self.kept.lock()
            && let Some(kept) = kept.iter().find(|kept| kept.key == key && kept.sketch == sketch)
        {
            return Some(Arc::clone(&kept.found));
        }
        let found = Arc::new(find()?);
        if let Ok(mut kept) = self.kept.lock() {
            kept.retain(|kept| kept.key == key && kept.sketch != sketch);
            kept.push(Kept { key, sketch, found: Arc::clone(&found) });
        }
        Some(found)
    }

    /// What was found of `sketch` in the document of `key` and is kept, without finding it.
    pub(crate) fn kept(&self, key: DocKey, sketch: Id<SketchRec>) -> Option<Arc<T>> {
        let kept = self.kept.lock().ok()?;
        kept.iter().find(|kept| kept.key == key && kept.sketch == sketch).map(|kept| Arc::clone(&kept.found))
    }
}

/// The readings of the sketches shown: those of the document at rest, and that of the frame of a gesture held, apart,
/// so a frame does not put out the reading of the head it is read by.
#[derive(Debug, Default)]
pub(crate) struct Readings {
    head: SketchMemory<Reading>,
    frame: SketchMemory<Reading>,
}

/// The reading of the sketch of `from`, kept in `readings`: `None` while no solve answers for it. While a gesture is
/// held its frames read the freedom and the standings of the head it began on, and only the badges, which stand on the
/// points as they move, are laid again, once a frame: a drag solved each frame anyway, and read again the freedom of a
/// sketch costs its trials on every frame of the hand.
pub(crate) fn read(readings: &Readings, from: &ReadFrom<'_>) -> Option<Arc<Reading>> {
    if from.key != from.head
        && let Some(before) = readings.head.kept(from.head, from.sketch.id)
    {
        return readings.frame.found(from.key, from.sketch.id, || {
            Some(Reading {
                freedom: Arc::clone(&before.freedom),
                standings: Arc::clone(&before.standings),
                badges: badge_rows(from.sketch, &before.standings),
            })
        });
    }
    readings.head.found(from.key, from.sketch.id, || {
        let FreedomAnswer::Counted(freedom) = sketch_freedom(from.sketch, from.evaluation, from.probe) else {
            return None;
        };
        let standings = Standings::judged(from.sketch, from.evaluation, from.probe)?;
        let badges = badge_rows(from.sketch, &standings);
        Some(Reading { freedom: Arc::new(freedom), standings: Arc::new(standings), badges })
    })
}
