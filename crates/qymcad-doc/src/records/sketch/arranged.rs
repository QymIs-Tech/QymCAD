//! THE REGIONS OF A SKETCH, REMEMBERED WITH IT: the geometry curves of a sketch and the regions they enclose
//! ([`SketchRec::arranged`]), worked out once for the points, the curves and the curves laid over them, and given to
//! every reader - the scene, a tool showing its arrows, a profile of the rebuild, an export. Asked by each on its own,
//! a drawing of 3236 curves was arranged three to five times for one click of a region, 1 s each.
//!
//! The memory is no part of what the sketch is: two sketches of the same records are equal whatever either remembers,
//! and the file does not keep it. It is shared by the copies of a sketch, an edited one too: what is remembered is held
//! with the very stores it was worked out from, so a store written since is another store and is asked anew, and only
//! the groups of curves the write changed are cut again ([`KeptArrangement`]).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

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
    pub curves: Vec<TaggedCurve<Id<EntityRec>>>,
    /// What they enclose, points closer than [`tol::SKETCH_WELD`] taken as one.
    pub regions: Regions<Id<EntityRec>>,
}

/// WHAT A SKETCH REMEMBERS OF ITS REGIONS ([`SketchRec::arranged`]): empty when made, shared by its copies.
#[derive(Clone, Default)]
pub struct RememberedRegions {
    memory: Arc<Mutex<Memory>>,
    /// The geometry curves laid last ([`SketchRec::geometry_curves`]), under a lock of their own: the regions ask for
    /// the curves while `memory` is held. Taken after `memory`, never before it.
    curves: Arc<Mutex<Option<CurvesHeld>>>,
}

/// THE GEOMETRY CURVES OF A SKETCH LAID LAST and what they were laid from. A spline remembers its length and the points
/// it was laid as and shares them with its clones: laid anew at every asking, a drawing of 3236 curves measured each
/// of them again after every step.
struct CurvesHeld {
    points: Store<SketchPointRec>,
    entities: Store<EntityRec>,
    laid: BTreeMap<Id<EntityRec>, Curve>,
    curves: Vec<TaggedCurve<Id<EntityRec>>>,
}

/// The points and the curves of a sketch that are not the records they were.
struct Rewritten {
    points: BTreeSet<Id<SketchPointRec>>,
    entities: BTreeSet<Id<EntityRec>>,
}

impl CurvesHeld {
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
        let mut memory = self.memory.lock().unwrap_or_else(PoisonError::into_inner);
        memory.joined.spread_on(threads);
        memory.at_meetings.spread_on(threads);
    }

    /// Forgets what the frames of a drag carried ([`SketchRec::remember_frame`]): the drag is over, and every
    /// asking from now on is answered from the curves themselves.
    pub fn forget_followed(&self) {
        let mut memory = self.memory.lock().unwrap_or_else(PoisonError::into_inner);
        memory.held.retain(|held| held.answers_as == HeldAs::Exact);
    }
}

/// The arrangements remembered, the oldest first, and the groups of the curves of the last one of each kind of pieces.
#[derive(Default)]
struct Memory {
    held: Vec<Held>,
    /// The groups of the curves read in [`Pieces::Joined`]; the readers of the two kinds of pieces come by turns.
    joined: KeptArrangement<Id<EntityRec>>,
    /// The groups of the curves read in [`Pieces::AtMeetings`].
    at_meetings: KeptArrangement<Id<EntityRec>>,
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
    /// Whether this is what `sketch` read through `laid` in `pieces` gives.
    fn answers(&self, sketch: &SketchRec, laid: LaidCurves<'_>, pieces: Pieces) -> bool {
        self.pieces == pieces
            && self.points.shares(&sketch.points)
            && self.entities.shares(&sketch.entities)
            && match laid {
                LaidCurves::Nothing => self.laid.is_empty(),
                LaidCurves::Over(laid) => self.laid == *laid,
            }
    }
}

/// How a sketch is read into an arrangement.
#[derive(Clone, Copy)]
struct Read<'a> {
    laid: LaidCurves<'a>,
    pieces: Pieces,
    answers_as: HeldAs,
}

impl SketchRec {
    /// Every geometry curve of the sketch (construction aids left out), tagged by its id, each read through
    /// [`SketchRec::curve_as_laid`]: what the regions and the profiles of the sketch are found from. THE ONE PLACE its
    /// curves are laid: a curve whose record, points and curve laid over it are as they were at the asking before is
    /// that very curve, with what it remembers of its laying.
    #[must_use]
    pub fn geometry_curves(&self, laid: LaidCurves<'_>) -> Vec<TaggedCurve<Id<EntityRec>>> {
        let mut memory = self.remembered.curves.lock().unwrap_or_else(PoisonError::into_inner);
        let before = memory.take();
        let changed = before.as_ref().and_then(|held| held.rewritten(self));
        let known = before.as_ref().zip(changed.as_ref());
        let mut kept = known.map(|(held, _)| held.curves.as_slice()).unwrap_or_default().iter().peekable();
        let stands = |entity: &EntityRec| {
            known.is_some_and(|(held, changed)| {
                !changed.entities.contains(&entity.id)
                    && laid.over(entity.id) == held.laid.get(&entity.id)
                    && (changed.points.is_empty()
                        || !entity.kind.points().iter().any(|point| changed.points.contains(point)))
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
        *memory = Some(CurvesHeld {
            points: self.points.clone(),
            entities: self.entities.clone(),
            laid: match laid {
                LaidCurves::Nothing => BTreeMap::new(),
                LaidCurves::Over(laid) => laid.clone(),
            },
            curves: curves.clone(),
        });
        curves
    }

    /// THE GEOMETRY CURVES OF THE SKETCH AND THE REGIONS THEY ENCLOSE, the boundaries made of `pieces`: what
    /// [`qymcad_curve2::arrange::regions_laid`] finds in [`SketchRec::geometry_curves`], worked out at the first
    /// asking and remembered while the points, the curves and `laid` stay as they are. A second reader asking while it
    /// is worked out waits for it.
    #[must_use]
    pub fn arranged(&self, laid: LaidCurves<'_>, pieces: Pieces) -> Arc<ArrangedCurves> {
        let mut memory = self.remembered.memory.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(at) = memory.held.iter().position(|held| held.answers(self, laid, pieces)) {
            // the one asked last is the last to go
            let held = memory.held.remove(at);
            let found = Arc::clone(&held.found);
            memory.held.push(held);
            return found;
        }
        let curves = self.geometry_curves(laid);
        let groups = match pieces {
            Pieces::Joined => &mut memory.joined,
            Pieces::AtMeetings => &mut memory.at_meetings,
        };
        let regions = groups.regions_laid(&curves, tol::SKETCH_WELD, pieces);
        let found = Arc::new(ArrangedCurves { curves, regions });
        self.hold(&mut memory, Read { laid, pieces, answers_as: HeldAs::Exact }, &found);
        found
    }

    /// REMEMBERS `found`, WHAT A FRAME OF A DRAG WORKED OUT, as what [`SketchRec::arranged`] answers for the sketch as
    /// it stands, its curves read through `laid` in joined pieces: the view draws the frame from it and cuts nothing.
    /// What was carried ([`HeldAs::Followed`]) answers until the drag is over
    /// ([`RememberedRegions::forget_followed`]).
    pub fn remember_frame(&self, laid: LaidCurves<'_>, answers_as: HeldAs, found: &Arc<ArrangedCurves>) {
        let mut memory = self.remembered.memory.lock().unwrap_or_else(PoisonError::into_inner);
        self.hold(&mut memory, Read { laid, pieces: Pieces::Joined, answers_as }, found);
    }

    /// `found` held in `memory` for the sketch as it stands, read as `read` says; the oldest goes where it is full.
    fn hold(&self, memory: &mut Memory, read: Read<'_>, found: &Arc<ArrangedCurves>) {
        if memory.held.len() >= KEPT {
            memory.held.remove(0);
        }
        memory.held.push(Held {
            points: self.points.clone(),
            entities: self.entities.clone(),
            laid: match read.laid {
                LaidCurves::Nothing => BTreeMap::new(),
                LaidCurves::Over(laid) => laid.clone(),
            },
            pieces: read.pieces,
            answers_as: read.answers_as,
            found: Arc::clone(found),
        });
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
