//! THE REGIONS OF A SKETCH, REMEMBERED WITH IT: the geometry curves of a sketch and the regions they enclose
//! ([`SketchRec::arranged`]), worked out once for the points, the curves and the curves laid over them, and given to
//! every reader - the scene, a tool showing its arrows, a profile of the rebuild, an export. Asked by each on its own,
//! a drawing of 3236 curves was arranged three to five times for one click of a region, 1 s each.
//!
//! The memory is no part of what the sketch is: two sketches of the same records are equal whatever either remembers,
//! and the file does not keep it. It is shared by the copies of a sketch, an edited one too: what is remembered is held
//! with the very stores it was worked out from, so a store written since is another store and is asked anew, and only
//! the groups of curves the write changed are cut again ([`KeptArrangement`]).
//!
//! The first pass over a drawing cuts every curve of it, some 1 s for 3236 curves: the job that opens a document or
//! reads a drawing makes it ([`SketchRec::arrange_ahead`]), and the sketch a drawing lands as takes it over under the
//! ids of its own curves ([`SketchRec::take_over_regions`]).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use qymcad_curve2::Curve;
use qymcad_curve2::arrange::{KeptArrangement, Pieces, Regions, TaggedCurve};
use qymcad_math::tol;
use qymcad_threads::ThreadBudget;

use super::{EntityRec, EntityUse, Id, LaidCurves, SketchPointRec, SketchRec};
use crate::Store;

/// How many arrangements a sketch remembers: read as its points stand and with the curves of the last rebuild laid
/// over them, for the revision shown and the one an edit makes from it.
const KEPT: usize = 4;

/// The geometry curves of a sketch and the regions they enclose.
#[derive(Clone, Debug)]
pub struct ArrangedCurves {
    /// The curves, as [`SketchRec::geometry_curves`] gives them.
    pub curves: Arc<[TaggedCurve<Id<EntityRec>>]>,
    /// What they enclose, points closer than [`tol::SKETCH_WELD`] taken as one.
    pub regions: Regions<Id<EntityRec>>,
}

/// WHAT A SKETCH REMEMBERS OF ITS REGIONS ([`SketchRec::arranged`]): empty when made, shared by its copies. The locks
/// are held one at a time but the one of the groups, which the others are taken under. Those of the
/// groups are held while curves are cut, one for each way of laying the pieces, so the picture, which reads joined
/// pieces, does not wait for a rebuild that cuts them at their meetings; the one of the answers is held only to read or to keep one.
#[derive(Clone, Default)]
pub struct RememberedRegions {
    /// The threads the curves are cut on; `None` for the thread that asks. Apart from the groups, or naming the threads
    /// would wait for a cut.
    threads: Arc<Mutex<Option<ThreadBudget>>>,
    /// The groups of the curves read in [`Pieces::Joined`].
    joined: Arc<Mutex<Groups>>,
    /// The groups of the curves read in [`Pieces::AtMeetings`].
    at_meetings: Arc<Mutex<Groups>>,
    /// The arrangements remembered, the oldest first.
    answers: Arc<Mutex<Vec<Held>>>,
    /// The geometry curves laid last ([`SketchRec::geometry_curves`]).
    curves: Arc<Mutex<Option<CurvesHeld>>>,
}

/// The groups of the curves of a sketch, as laid out last.
type Groups = KeptArrangement<Id<EntityRec>>;

/// THE GEOMETRY CURVES OF A SKETCH LAID LAST and what they were laid from. A spline remembers its length and the points
/// it was laid as and shares them with its clones: laid anew at every asking, a drawing of 3236 curves measured each
/// of them again after every step.
struct CurvesHeld {
    points: Store<SketchPointRec>,
    entities: Store<EntityRec>,
    laid: BTreeMap<Id<EntityRec>, Curve>,
    curves: Arc<[TaggedCurve<Id<EntityRec>>]>,
}

/// The points and the curves of a sketch that are not the records they were.
struct Rewritten {
    points: BTreeSet<Id<SketchPointRec>>,
    entities: BTreeSet<Id<EntityRec>>,
}

impl CurvesHeld {
    /// Whether these are the curves of `sketch` as it stands, read through `laid`.
    fn answers(&self, sketch: &SketchRec, laid: LaidCurves<'_>) -> bool {
        self.points.shares(&sketch.points) && self.entities.shares(&sketch.entities) && laid.same_as(&self.laid)
    }

    /// What `sketch` holds otherwise than what these curves were laid from; `None` where the logs of its stores do not
    /// reach back to it.
    fn rewritten(&self, sketch: &SketchRec) -> Option<Rewritten> {
        let points = sketch.points.written_between(&self.points).known()?;
        let entities = sketch.entities.written_between(&self.entities).known()?;
        Some(Rewritten {
            points: points.into_iter().filter(|id| sketch.points.get(*id) != self.points.get(*id)).collect(),
            entities: entities.into_iter().filter(|id| sketch.entities.get(*id) != self.entities.get(*id)).collect(),
        })
    }
}

impl RememberedRegions {
    /// Works out the regions asked from now on, of this sketch and its copies, on `threads`: what is found does not
    /// depend on it.
    pub fn spread_on(&self, threads: &ThreadBudget) {
        *held(&self.threads) = Some(threads.clone());
    }

    /// Forgets what the frames of a drag carried ([`SketchRec::remember_frame`]): the drag is over, and every
    /// asking from now on is answered from the curves themselves.
    pub fn forget_followed(&self) {
        held(&self.answers).retain(|held| held.answers_as == HeldAs::Exact);
    }

    /// The groups of the curves read in `pieces`, under their lock.
    fn groups_of(&self, pieces: Pieces) -> MutexGuard<'_, Groups> {
        held(match pieces {
            Pieces::Joined => &self.joined,
            Pieces::AtMeetings => &self.at_meetings,
        })
    }

    /// What is remembered for `sketch` read as `asked`, made the last to go.
    fn answer(&self, sketch: &SketchRec, asked: Asked<'_>) -> Option<Arc<ArrangedCurves>> {
        let mut answers = held(&self.answers);
        let at = answers.iter().position(|held| held.answers(sketch, asked))?;
        let answer = answers.remove(at);
        let found = Arc::clone(&answer.found);
        answers.push(answer);
        Some(found)
    }

    /// `answer` remembered; the oldest goes where the memory is full.
    fn keep(&self, answer: Held) {
        let mut answers = held(&self.answers);
        if answers.len() >= KEPT {
            answers.remove(0);
        }
        answers.push(answer);
    }
}

/// What `lock` guards, under it: what is remembered is whole after every write, so a reader that failed spoils nothing.
fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

/// How closely what a sketch remembers is what its curves enclose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeldAs {
    /// What cutting them finds, bit for bit.
    Exact,
    /// What a frame of a drag carried ([`KeptArrangement::regions_followed`]).
    Followed,
}

/// One arrangement and what it was worked out from.
struct Held {
    points: Store<SketchPointRec>,
    entities: Store<EntityRec>,
    laid: BTreeMap<Id<EntityRec>, Curve>,
    pieces: Pieces,
    answers_as: HeldAs,
    found: Arc<ArrangedCurves>,
}

impl Held {
    /// Whether this is what `sketch` read as `asked` gives.
    fn answers(&self, sketch: &SketchRec, asked: Asked<'_>) -> bool {
        let Asked { laid, pieces } = asked;
        self.pieces == pieces
            && self.points.shares(&sketch.points)
            && self.entities.shares(&sketch.entities)
            && laid.same_as(&self.laid)
    }
}

/// How a sketch is read into an arrangement.
#[derive(Clone, Copy)]
struct Asked<'a> {
    laid: LaidCurves<'a>,
    pieces: Pieces,
}

impl SketchRec {
    /// Every geometry curve of the sketch (construction aids left out), tagged by its id, each read through
    /// [`SketchRec::curve_as_laid`]: what the regions and the profiles of the sketch are found from. THE ONE PLACE its
    /// curves are laid: a curve whose record, points and curve laid over it are as they were at the asking before is
    /// that very curve, with what it remembers of its laying, and the list of a sketch asked again is the very list.
    #[must_use]
    pub fn geometry_curves(&self, laid: LaidCurves<'_>) -> Arc<[TaggedCurve<Id<EntityRec>>]> {
        let mut memory = held(&self.remembered.curves);
        if let Some(known) = memory.as_ref().filter(|held| held.answers(self, laid)) {
            return Arc::clone(&known.curves);
        }
        let before = memory.take();
        let changed = before.as_ref().and_then(|held| held.rewritten(self));
        let known = before.as_ref().zip(changed.as_ref());
        let mut kept = known.map(|(held, _)| &*held.curves).unwrap_or_default().iter().peekable();
        let stands = |entity: &EntityRec| {
            known.is_some_and(|(held, changed)| {
                !changed.entities.contains(&entity.id)
                    && laid.over(entity.id) == held.laid.get(&entity.id)
                    && (changed.points.is_empty() || !entity.kind.stands_on(|point| changed.points.contains(&point)))
            })
        };
        let mut curves = Vec::with_capacity(self.entities.len());
        for entity in self.entities.iter().filter(|e| e.usage == EntityUse::Geometry) {
            while kept.next_if(|curve| curve.tag < entity.id).is_some() {}
            let was = kept.next_if(|curve| curve.tag == entity.id);
            let curve =
                if stands(entity) { was.map(|was| was.curve.clone()) } else { self.curve_as_laid(entity, laid) };
            curves.extend(curve.map(|curve| TaggedCurve { curve, tag: entity.id }));
        }
        let curves: Arc<[TaggedCurve<Id<EntityRec>>]> = curves.into();
        *memory = Some(CurvesHeld {
            points: self.points.clone(),
            entities: self.entities.clone(),
            laid: laid.kept(),
            curves: Arc::clone(&curves),
        });
        curves
    }

    /// THE GEOMETRY CURVES OF THE SKETCH AND THE REGIONS THEY ENCLOSE, the boundaries made of `pieces`: what
    /// [`qymcad_curve2::arrange::regions_laid`] finds in [`SketchRec::geometry_curves`], worked out at the first
    /// asking and remembered while the points, the curves and `laid` stay as they are. A second reader asking while it
    /// is worked out waits for it.
    #[must_use]
    pub fn arranged(&self, laid: LaidCurves<'_>, pieces: Pieces) -> Arc<ArrangedCurves> {
        let asked = Asked { laid, pieces };
        if let Some(found) = self.remembered.answer(self, asked) {
            return found;
        }
        let mut groups = self.remembered.groups_of(pieces);
        // who waited while another reader worked it out is answered by what that one found
        if let Some(found) = self.remembered.answer(self, asked) {
            return found;
        }
        if let Some(threads) = &*held(&self.remembered.threads) {
            groups.spread_on(threads);
        }
        let curves = self.geometry_curves(laid);
        let regions = groups.regions_laid(&curves, tol::SKETCH_WELD, pieces);
        let found = Arc::new(ArrangedCurves { curves, regions });
        self.remembered.keep(self.answered(asked, HeldAs::Exact, &found));
        found
    }

    /// BEGINS `frames`, the memory of the regions of the frames of a drag, from what the sketch remembers of its groups
    /// in joined pieces ([`KeptArrangement::begin_from`]). Where they are being laid out now on another thread,
    /// `frames` stays as it is: a frame does not wait for them.
    pub fn begin_frames(&self, frames: &mut KeptArrangement<Id<EntityRec>>) {
        if let Ok(known) = self.remembered.joined.try_lock() {
            frames.begin_from(&known);
        }
    }

    /// FINDS THE REGIONS OF THE SKETCH AHEAD of the picture and the edits that ask for them, its curves cut on
    /// `threads`: for a job that makes or reads the sketch, off the thread of the window.
    pub fn arrange_ahead(&self, threads: &ThreadBudget) {
        self.remembered.spread_on(threads);
        let _remembered = self.arranged(LaidCurves::Nothing, Pieces::Joined);
    }

    /// TAKES OVER WHAT `drawn` REMEMBERS OF ITS REGIONS, a sketch of the same curves in the same order under ids of its
    /// own: this one answers with them and cuts none. Nothing is taken over where a curve is another one.
    pub fn take_over_regions(&self, drawn: &SketchRec) {
        let asked = Asked { laid: LaidCurves::Nothing, pieces: Pieces::Joined };
        let Some(known) = drawn.remembered.answer(drawn, asked) else { return };
        let curves = self.geometry_curves(asked.laid);
        let same = curves.len() == known.curves.len()
            && curves.iter().zip(known.curves.iter()).all(|(own, theirs)| own.curve == theirs.curve);
        if !same {
            return;
        }
        let own: BTreeMap<Id<EntityRec>, Id<EntityRec>> =
            known.curves.iter().zip(curves.iter()).map(|(theirs, own)| (theirs.tag, own.tag)).collect();
        // every tag of what is taken over is one of a curve of it
        let name = |tag: Id<EntityRec>| own.get(&tag).copied().unwrap_or(tag);
        let groups = drawn.remembered.groups_of(asked.pieces).tagged(&name);
        *self.remembered.groups_of(asked.pieces) = groups;
        let found = Arc::new(ArrangedCurves { curves, regions: known.regions.tagged(&name) });
        self.remembered.keep(self.answered(asked, HeldAs::Exact, &found));
    }

    /// REMEMBERS `found`, WHAT A FRAME OF A DRAG WORKED OUT, as what [`SketchRec::arranged`] answers for the sketch as
    /// it stands, its curves read through `laid` in joined pieces: the view draws the frame from it and cuts nothing.
    /// What was carried ([`HeldAs::Followed`]) answers until the drag is over
    /// ([`RememberedRegions::forget_followed`]).
    pub fn remember_frame(&self, laid: LaidCurves<'_>, answers_as: HeldAs, found: &Arc<ArrangedCurves>) {
        self.remembered.keep(self.answered(Asked { laid, pieces: Pieces::Joined }, answers_as, found));
    }

    /// `found` as what the sketch as it stands, read as `asked`, is answered with.
    fn answered(&self, asked: Asked<'_>, answers_as: HeldAs, found: &Arc<ArrangedCurves>) -> Held {
        Held {
            points: self.points.clone(),
            entities: self.entities.clone(),
            laid: asked.laid.kept(),
            pieces: asked.pieces,
            answers_as,
            found: Arc::clone(found),
        }
    }
}

impl PartialEq for RememberedRegions {
    /// What a sketch remembers is no part of what it is.
    fn eq(&self, _other: &RememberedRegions) -> bool {
        true
    }
}

impl fmt::Debug for RememberedRegions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("..")
    }
}
