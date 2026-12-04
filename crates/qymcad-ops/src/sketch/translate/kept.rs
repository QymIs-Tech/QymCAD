//! THE PROBLEM A SKETCH PUTS TO THE SOLVER, PATCHED FROM THE ONE BEFORE: where only points moved or were made,
//! constraints were laid, changed or taken out, lines were rewritten or made and figures made since the problem kept -
//! read through the logs of the stores ([`qymcad_doc::Store::written_since`]) - the problem kept takes the new places
//! of those points, the points made at its end (made after every point it holds, where a whole build lays them), the
//! radii of the arcs they stand at the centre or the start of, and the rows of those constraints and of the figures'
//! own, at the places a whole build puts them; every other row stands as it was. The problem is what
//! [`super::sketch_problem`] builds, bit for bit. The patterns, offsets and projections must stand as they stood (their
//! stores shared, what the patterns hold by their images read anew alike, no curve or point they lay written). A
//! sketch with numbers typed on its curves or figures, a figure changed or taken away, a point taken away or made before
//! another the problem holds, a pin, a touching or a held radius written, a curve other than a line written, or a store
//! that does not tell what changed is built whole.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_doc::{
    ConstraintKind, ConstraintRec, DimensionValue, EntityKind, EntityRec, Evaluation, FigureShape, Id, SketchPointRec,
    SketchRec, Store, ValueKey, Written,
};
use qymcad_solver::sketch::{ConstraintKey, Fixedness, PointVar, SketchProblem, Touched};

use super::{HeldByPattern, Keying, Owner, keyed, laid_by_layer, layer_curves, owner_of, radius_var, sketch_problem};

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

/// The share of the records of a sketch a step may write and still be patched, as its inverse: at most half. Measured
/// by `every_tool`: the copies a pattern laid in one step, patched, walked 40 825 records against 6 253 for five whole
/// settles of the sketch.
const PATCHED_SHARE: usize = 2;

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
    /// What the projections, the offsets and the patterns lay, as the problem read it.
    layers: Layers,
}

/// WHAT THE LAYERS OF A SKETCH HOLD as a whole build reads them: the points the projections and offsets pin, their
/// curves, the distances of the held offsets, what the patterns hold by their images. A patch stands on them only while
/// they stand as they stood ([`Kept::layers_stand`]).
#[derive(Clone, Debug)]
struct Layers {
    /// The points a projection that follows its body or an offset lays ([`laid_by_layer`]).
    laid: BTreeSet<Id<SketchPointRec>>,
    /// The curves of those projections and offsets ([`layer_curves`]).
    curves: BTreeSet<Id<EntityRec>>,
    /// The distances of the held offsets, which lay no row.
    offset_sizes: BTreeSet<Id<ConstraintRec>>,
    /// What the patterns hold by the images of their source.
    held: HeldByPattern,
}

impl Layers {
    fn of(sketch: &SketchRec, evaluation: &Evaluation) -> Layers {
        Layers {
            laid: laid_by_layer(sketch),
            curves: layer_curves(sketch),
            offset_sizes: sketch.offsets.iter().filter_map(|o| o.dimension).collect(),
            held: HeldByPattern::of(sketch, evaluation),
        }
    }
}

/// Whether a store stands as it stood: one shared value, or empty both times.
fn same_store<T>(stores: Since<'_, T>) -> bool {
    let Since { now, before } = stores;
    now.shares(before) || (now.is_empty() && before.is_empty())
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
            return Given { problem: self.keep(kept), mark, since: change };
        }
        let problem = sketch_problem(sketch, evaluation);
        if typed(sketch) {
            self.kept.clear();
            return Given { problem, mark, since: None };
        }
        Given { problem: self.keep(Kept::of(sketch, evaluation, Built { problem, mark })), mark, since: None }
    }

    /// THE PROBLEM `sketch` PUTS TO THE SOLVER, read without a mark: patched from the problem kept where the sketch
    /// allows, else built whole, and nothing kept or given out - the marks the solver tells what changed by stand as
    /// they stood. What a settle reads of the sketch it wrote, to mark it standing solved.
    pub(crate) fn peeked(&self, sketch: &SketchRec, evaluation: &Evaluation) -> SketchProblem {
        let patched = self.kept.iter().rev().find_map(|kept| kept.patched(sketch, evaluation, self.next));
        patched.map_or_else(|| sketch_problem(sketch, evaluation), |patch| patch.kept.problem)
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

/// Whether `sketch` holds a number typed on a curve or a figure that a row reads beside the dimensions: the size or
/// the turn of an ellipse, the turn of a regular polygon (whose row reads the first line of the polygon too). A
/// parameter such a number reads may be typed anew with nothing of the sketch written, so its problem is built whole.
/// Read when the problem is built whole; a patch writes no curve but lines and makes no figure of a turn.
fn typed(sketch: &SketchRec) -> bool {
    let oval = sketch.entities.iter().any(|e| {
        matches!(&e.kind, EntityKind::Ellipse { values, .. }
            if values.width.is_some() || values.height.is_some() || values.turn.is_some())
    });
    let turned = sketch.figures.iter().any(|f| turned(&f.shape));
    oval || turned
}

/// Whether a figure is a regular polygon of a turn typed: its row reads a number beside the dimensions.
fn turned(shape: &FigureShape) -> bool {
    matches!(shape, FigureShape::Polygon(p) if p.turn.is_some())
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
    /// What it touched; `None` where it made points: the solver's memory of its parts reads a problem of the same
    /// points, so a problem grown is solved as one given whole.
    change: Option<Change>,
}

/// A problem built whole and the mark it is given out under.
struct Built {
    problem: SketchProblem,
    mark: u64,
}

impl Kept {
    /// WHETHER THE LAYERS OF `sketch` STAND AS THEY STOOD IN THE SKETCH KEPT: the stores of the patterns, the offsets
    /// and the projections the same, and what the patterns hold by their images - read with the numbers of
    /// `evaluation` - read anew alike. The curves and points of the layers written are told by [`Kept::patched`].
    fn layers_stand(&self, sketch: &SketchRec, evaluation: &Evaluation) -> bool {
        let kept = &self.sketch;
        let shared = same_store(Since { now: &sketch.patterns, before: &kept.patterns })
            && same_store(Since { now: &sketch.offsets, before: &kept.offsets })
            && same_store(Since { now: &sketch.projections, before: &kept.projections });
        shared && (sketch.patterns.is_empty() || HeldByPattern::of(sketch, evaluation) == self.layers.held)
    }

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
        Kept { sketch: sketch.clone(), problem, mark, numbers, arcs_at, layers: Layers::of(sketch, evaluation) }
    }

    /// The problem kept patched to `sketch`, as a copy given out under `mark`, with what the patch touched; `None`
    /// where it cannot be, the problem then to be built whole.
    fn patched(&self, sketch: &SketchRec, evaluation: &Evaluation, mark: u64) -> Option<Patch> {
        if sketch.frame != self.sketch.frame || !self.layers_stand(sketch, evaluation) {
            return None;
        }
        let points = ids(Since { now: &sketch.points, before: &self.sketch.points })?;
        let lines = ids(Since { now: &sketch.entities, before: &self.sketch.entities })?;
        let mut constraints = ids(Since { now: &sketch.constraints, before: &self.sketch.constraints })?;
        let figures = ids(Since { now: &sketch.figures, before: &self.sketch.figures })?;
        let written = Writes { points: &points, lines: &lines, figures: &figures };
        // a step that wrote more than a share of the sketch (a pattern laying its copies) is built whole: patched, it
        // walks what it wrote once for every problem kept, past what one whole build walks
        let writes = points.len() + lines.len() + constraints.len();
        let records = sketch.points.len() + sketch.entities.len() + sketch.constraints.len();
        if writes.saturating_mul(PATCHED_SHARE) > records || !self.only_appended_or_kept(sketch, &written) {
            return None;
        }
        // a curve or a point a layer lays written: what it pins or reads is laid by the layer, built whole
        let layer_written = lines.iter().any(|id| self.layers.curves.contains(id))
            || points.iter().any(|id| self.layers.laid.contains(id));
        if layer_written {
            return None;
        }
        for figure in figures.iter().filter_map(|id| sketch.figures.get(*id)) {
            constraints.extend(figure.own.iter().copied());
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
        next.append_points(sketch, &points);
        next.move_points(sketch, &points);
        next.lay_rows(sketch, evaluation, &constraints);
        next.sketch = sketch.clone();
        next.mark = mark;
        let touched = Touched {
            points: points.iter().map(|p| super::pk(*p)).collect(),
            rows: constraints.iter().map(|c| ConstraintKey { raw: c.raw() }).collect(),
        };
        let grown = next.problem.points.len() != self.problem.points.len();
        let change = (!grown).then_some(Change { from: self.mark, touched });
        Some(Patch { kept: next, change })
    }

    /// WHETHER WHAT WAS WRITTEN LANDS WHERE A WHOLE BUILD PUTS IT WITHOUT MOVING A ROW: each line written a line before
    /// and now, or made after every curve the problem was built from; each point written held before, or made after
    /// every point the problem holds; each figure written made anew, of no turn typed.
    fn only_appended_or_kept(&self, sketch: &SketchRec, written: &Writes<'_>) -> bool {
        let past =
            Past { points: self.problem.points.last().map(|p| p.key.raw), entities: self.sketch.entities.last_id() };
        let lines = written.lines.iter().all(|id| {
            let line = |s: &SketchRec| s.entities.get(*id).map(|e| matches!(e.kind, EntityKind::Line(_)));
            let made = past.entities.is_none_or(|last| *id > last);
            line(sketch) == Some(true) && (made || line(&self.sketch) == Some(true))
        });
        let points = written.points.iter().all(|id| {
            let made = past.points.is_none_or(|last| id.raw() > last);
            sketch.points.contains(*id) && (made || self.sketch.points.contains(*id))
        });
        let figures = written.figures.iter().all(|id| {
            let shape = sketch.figures.get(*id).map(|f| &f.shape);
            !self.sketch.figures.contains(*id) && shape.is_some_and(|shape| !turned(shape))
        });
        lines && points && figures
    }

    /// The points of `written` the problem does not hold yet, made after every point it holds, at its end: free, as a
    /// whole build lays a point no pin, frame or layer holds.
    fn append_points(&mut self, sketch: &SketchRec, written: &BTreeSet<Id<SketchPointRec>>) {
        for id in written {
            let key = super::pk(*id);
            let held = self.problem.points.last().is_some_and(|last| last.key.raw >= key.raw);
            if held {
                continue;
            }
            if let Some(point) = sketch.points.get(*id) {
                self.problem.points.push(PointVar { key, at: point.at, fixed: Fixedness::Free });
            }
        }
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
        // keyed with what the layers hold as the problem kept read them: they stand as they stood
        let read = Keying {
            evaluation,
            own: sketch.figures.iter().flat_map(|f| f.own.iter().copied()).collect(),
            offset_sizes: self.layers.offset_sizes.clone(),
            held: self.layers.held.clone(),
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

/// The ids written into the points, the curves and the figures since the problem kept.
struct Writes<'w> {
    points: &'w BTreeSet<Id<SketchPointRec>>,
    lines: &'w BTreeSet<Id<EntityRec>>,
    figures: &'w BTreeSet<Id<qymcad_doc::FigureRec>>,
}

/// The greatest raw id of a point the problem holds and the greatest id of a curve of the sketch it was built from:
/// a record past both is new, laid at the end.
#[derive(Clone, Copy)]
struct Past {
    points: Option<u64>,
    entities: Option<Id<EntityRec>>,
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
