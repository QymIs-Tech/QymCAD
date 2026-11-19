//! THE PROBLEM A SKETCH PUTS TO THE SOLVER, PATCHED FROM THE ONE BEFORE: where only points moved, constraints were
//! laid, changed or taken out and lines were rewritten since the problem kept - read through the logs of the stores
//! ([`qymcad_doc::Store::written_since`]) - the problem kept takes the new places of those points, the radii of the
//! arcs they stand at the centre or the start of, and the rows of those constraints, at the places a whole build puts
//! them; every other row stands as it was. The problem is what [`super::sketch_problem`] builds, bit for bit. A sketch
//! with patterns, offsets or projections, or numbers typed on its curves or figures, a figure changed, a point made or
//! taken away, a pin, a touching or a held radius written, a curve other than a line written, or a store that does not
//! tell what changed is built whole.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_doc::{
    ConstraintKind, ConstraintRec, DimensionValue, EntityKind, EntityRec, Evaluation, FigureShape, Id, SketchPointRec,
    SketchRec, Store, ValueKey, Written,
};
use qymcad_solver::sketch::{ConstraintKey, SketchProblem, Touched};

use super::{HeldByPattern, Keying, Owner, keyed, owner_of, radius_var, sketch_problem};

/// The problem of the last sketch asked, with what it was built from.
#[derive(Clone, Debug, Default)]
pub(crate) struct KeptProblem {
    /// The problems of the last sketches asked, the latest last, at most [`PROBLEMS_KEPT`].
    kept: std::collections::VecDeque<Kept>,
    /// The mark the next problem given out takes.
    next: u64,
}

/// A problem given out, told by its mark, and what changed in it since the problem it was patched from.
#[derive(Clone, Debug)]
pub(crate) struct Given {
    pub(crate) problem: SketchProblem,
    /// What tells this problem from every other given out by the same [`KeptProblem`].
    pub(crate) mark: u64,
    /// The problem it was patched from and what the patch touched; `None` for a problem built whole.
    pub(crate) since: Option<Change>,
}

/// What a patch changed in the problem given out under the mark `from`.
#[derive(Clone, Debug)]
pub(crate) struct Change {
    pub(crate) from: u64,
    pub(crate) touched: Touched,
}

/// How many problems are kept: a step undone and done again starts from the revision a step before made, so the
/// problem of that revision is still among them.
const PROBLEMS_KEPT: usize = 4;

/// A problem and what it was built from.
#[derive(Clone, Debug)]
struct Kept {
    sketch: SketchRec,
    problem: SketchProblem,
    /// The mark this problem was given out under.
    mark: u64,
    /// The number of every dimension of the sketch as the problem read it, by its constraint, by its bits; a constraint
    /// of no dimension is not among them.
    numbers: BTreeMap<Id<ConstraintRec>, Option<u64>>,
    /// The arcs whose centre or start each point is, with the places of their radii.
    arcs_at: BTreeMap<Id<SketchPointRec>, Vec<ArcAt>>,
}

/// An arc and the place of its radius among the radii of the problem.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct ArcAt {
    place: usize,
    entity: Id<EntityRec>,
}

impl KeptProblem {
    /// THE PROBLEM `sketch` PUTS TO THE SOLVER with the numbers of `evaluation`, as [`sketch_problem`] builds it:
    /// patched from the problem kept where the sketch allows, else built whole and kept.
    pub(crate) fn problem(&mut self, sketch: &SketchRec, evaluation: &Evaluation) -> SketchProblem {
        self.given(sketch, evaluation).problem
    }

    /// [`KeptProblem::problem`], told by a mark of its own and by what changed since the problem it was patched from.
    pub(crate) fn given(&mut self, sketch: &SketchRec, evaluation: &Evaluation) -> Given {
        let mark = self.next;
        self.next = self.next.wrapping_add(1);
        // the latest a patch can start from, patched as a copy: the problem it started from stays for a step undone
        let patched = self.kept.iter().rev().find_map(|kept| kept.patched(sketch, evaluation, mark));
        if let Some(Patch { kept, change }) = patched {
            return Given { problem: self.keep(kept), mark, since: Some(change) };
        }
        let problem = sketch_problem(sketch, evaluation);
        if !patchable(sketch) || typed(sketch) {
            self.kept.clear();
            return Given { problem, mark, since: None };
        }
        Given { problem: self.keep(Kept::of(sketch, evaluation, Built { problem, mark })), mark, since: None }
    }

    /// `made` kept as the latest, the oldest let go past [`PROBLEMS_KEPT`]: its problem.
    fn keep(&mut self, made: Kept) -> SketchProblem {
        let problem = made.problem.clone();
        self.kept.push_back(made);
        while self.kept.len() > PROBLEMS_KEPT {
            let _oldest = self.kept.pop_front();
        }
        problem
    }
}

/// Whether the problem of `sketch` may be patched at all: nothing in it holds points or rows by another record.
fn patchable(sketch: &SketchRec) -> bool {
    sketch.patterns.is_empty() && sketch.offsets.is_empty() && sketch.projections.is_empty()
}

/// Whether `sketch` holds a number typed on a curve or a figure that a row reads beside the dimensions: the size or
/// the turn of an ellipse, the turn of a regular polygon (whose row reads the first line of the polygon too). A
/// parameter such a number reads may be typed anew with nothing of the sketch written, so its problem is built whole.
/// Read once, when the problem is built whole: a patch writes no curve but lines, and changes no figure.
fn typed(sketch: &SketchRec) -> bool {
    let oval = sketch.entities.iter().any(|e| {
        matches!(&e.kind, EntityKind::Ellipse { values, .. }
            if values.width.is_some() || values.height.is_some() || values.turn.is_some())
    });
    let turned = sketch.figures.iter().any(|f| matches!(&f.shape, FigureShape::Polygon(p) if p.turn.is_some()));
    oval || turned
}

/// Whether a constraint of `kind` reads more of the sketch than its own record and the points it names: a pin fixes
/// its point, a touching holds the rows of the arcs it meets, a held radius reads the circle about its centre.
fn reads_more(kind: &ConstraintKind) -> bool {
    matches!(kind, ConstraintKind::Fixed { .. } | ConstraintKind::Tangent { .. } | ConstraintKind::FixedRadius { .. })
}

/// The number the problem reads of the dimension of `constraint`, by its bits; `None` without a dimension or a number.
fn number_of(sketch: &SketchRec, evaluation: &Evaluation, constraint: &ConstraintRec) -> Option<u64> {
    constraint.dimension.as_ref()?;
    let key = ValueKey::Dimension(DimensionValue { sketch: sketch.id, constraint: constraint.id });
    evaluation.number(&key).ok().map(f64::to_bits)
}

/// A problem patched, and what the patch changed.
struct Patch {
    kept: Kept,
    change: Change,
}

/// A problem built whole and the mark it is given out under.
struct Built {
    problem: SketchProblem,
    mark: u64,
}

impl Kept {
    fn of(sketch: &SketchRec, evaluation: &Evaluation, built: Built) -> Kept {
        let Built { problem, mark } = built;
        let numbers = sketch
            .constraints
            .iter()
            .filter(|c| c.dimension.is_some())
            .map(|c| (c.id, number_of(sketch, evaluation, c)))
            .collect();
        let mut arcs_at: BTreeMap<Id<SketchPointRec>, Vec<ArcAt>> = BTreeMap::new();
        let mut place = 0;
        for entity in sketch.entities.iter() {
            if radius_var(sketch, entity).is_none() {
                continue;
            }
            if let EntityKind::Arc(arc) = &entity.kind {
                let at = ArcAt { place, entity: entity.id };
                arcs_at.entry(arc.centre).or_default().push(at);
                arcs_at.entry(arc.start).or_default().push(at);
            }
            place += 1;
        }
        Kept { sketch: sketch.clone(), problem, mark, numbers, arcs_at }
    }

    /// The problem kept patched to `sketch`, as a copy given out under `mark`, with what the patch touched; `None`
    /// where it cannot be, the problem then to be built whole.
    fn patched(&self, sketch: &SketchRec, evaluation: &Evaluation, mark: u64) -> Option<Patch> {
        if !patchable(sketch) || sketch.frame != self.sketch.frame || !sketch.figures.shares(&self.sketch.figures) {
            return None;
        }
        let points = ids(Since { now: &sketch.points, before: &self.sketch.points })?;
        let lines = ids(Since { now: &sketch.entities, before: &self.sketch.entities })?;
        let mut constraints = ids(Since { now: &sketch.constraints, before: &self.sketch.constraints })?;
        let lines_only = lines.iter().all(|id| {
            let line = |s: &SketchRec| s.entities.get(*id).map(|e| matches!(e.kind, EntityKind::Line(_)));
            line(sketch) == Some(true) && line(&self.sketch) == Some(true)
        });
        let points_kept = points.iter().all(|id| sketch.points.contains(*id) && self.sketch.points.contains(*id));
        if !lines_only || !points_kept {
            return None;
        }
        // a dimension whose number moved (a parameter it reads typed anew) is laid again as one written
        qymcad_math::work::did(qymcad_math::work::WorkKind::RecordWalked, self.numbers.len());
        for (id, was) in &self.numbers {
            let now = sketch.constraints.get(*id).and_then(|c| number_of(sketch, evaluation, c));
            if now != *was {
                let _new = constraints.insert(*id);
            }
        }
        let read_more = constraints.iter().any(|id| {
            [sketch.constraints.get(*id), self.sketch.constraints.get(*id)]
                .into_iter()
                .flatten()
                .any(|c| reads_more(&c.kind))
        });
        if read_more {
            return None;
        }
        let walked = points.len() + lines.len() + constraints.len();
        qymcad_math::work::did(qymcad_math::work::WorkKind::RecordWalked, walked);
        let mut next = self.clone();
        next.move_points(sketch, &points);
        next.lay_rows(sketch, evaluation, &constraints);
        next.sketch = sketch.clone();
        next.mark = mark;
        let touched = Touched {
            points: points.iter().map(|p| super::pk(*p)).collect(),
            rows: constraints.iter().map(|c| ConstraintKey { raw: c.raw() }).collect(),
        };
        Some(Patch { kept: next, change: Change { from: self.mark, touched } })
    }

    /// The points `moved` at their places, and the radii of the arcs they stand at the centre or the start of.
    fn move_points(&mut self, sketch: &SketchRec, moved: &BTreeSet<Id<SketchPointRec>>) {
        let mut arcs = BTreeSet::new();
        for id in moved {
            let key = super::pk(*id);
            let place = self.problem.points.binary_search_by_key(&key, |p| p.key).ok();
            if let Some(point) = place.and_then(|place| self.problem.points.get_mut(place))
                && let Some(at) = sketch.point_at(*id)
            {
                point.at = at;
            }
            arcs.extend(self.arcs_at.get(id).into_iter().flatten().copied());
        }
        for ArcAt { place, entity } in arcs {
            let var = sketch.entities.get(entity).and_then(|e| radius_var(sketch, e));
            if let Some(slot) = self.problem.radii.get_mut(place)
                && let Some(var) = var
            {
                *slot = var;
            }
        }
    }

    /// The rows of the constraints `laid` laid again at the places a whole build puts them: the rows of the person
    /// first, by the id of their constraint.
    fn lay_rows(&mut self, sketch: &SketchRec, evaluation: &Evaluation, laid: &BTreeSet<Id<ConstraintRec>>) {
        let read = Keying {
            evaluation,
            own: sketch.figures.iter().flat_map(|f| f.own.iter().copied()).collect(),
            offset_sizes: BTreeSet::new(),
            held: HeldByPattern::of(sketch, evaluation),
        };
        for id in laid {
            let raw = id.raw();
            let person = self.problem.constraints.partition_point(|k| matches!(owner_of(k.key), Owner::Constraint(_)));
            let at = self.problem.constraints[..person].binary_search_by_key(&raw, |k| k.key.raw);
            if let Ok(place) = at {
                let _was = self.problem.constraints.remove(place);
            }
            let row = sketch.constraints.get(*id).and_then(|c| keyed(sketch, &read, c));
            if let Some(row) = row {
                let place = at.unwrap_or_else(|place| place);
                self.problem.constraints.insert(place, row);
            }
            let dimension = sketch.constraints.get(*id).filter(|c| c.dimension.is_some());
            let number = dimension.map(|c| number_of(sketch, evaluation, c));
            match number {
                Some(number) => {
                    let _was = self.numbers.insert(*id, number);
                }
                None => {
                    let _gone = self.numbers.remove(id);
                }
            }
        }
    }
}

/// A store as it stands and as the problem kept was built from it.
struct Since<'s, T> {
    now: &'s Store<T>,
    before: &'s Store<T>,
}

impl<T> Clone for Since<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Since<'_, T> {}

/// The ids written into the store since the problem kept, empty where it is the same store; `None` where it is not
/// known.
fn ids<T>(stores: Since<'_, T>) -> Option<BTreeSet<Id<T>>> {
    let Since { now, before } = stores;
    match now.written_since(before) {
        Written::Nothing => Some(BTreeSet::new()),
        Written::Ids(ids) => Some(ids),
        Written::Unknown => None,
    }
}
