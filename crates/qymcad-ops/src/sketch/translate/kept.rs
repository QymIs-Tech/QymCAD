//! THE PROBLEM A SKETCH PUTS TO THE SOLVER, PATCHED FROM THE ONE BEFORE: where points moved, were made or taken out,
//! constraints were laid, changed or taken out, lines were written, made or taken out, circles and arcs were made at
//! the end or taken out, a circle was resized about its centre, and figures of no typed turn were made, changed or taken
//! out since the problem kept - read through the logs of the stores ([`qymcad_doc::Store::written_between`]) - the problem kept
//! takes those changes at the places a whole build puts them; every other row stands as it was. The patterns,
//! offsets and projections must stand as they stood (their stores shared, what the patterns hold by their images read
//! anew alike, no curve or point they lay written). The problem is what [`super::sketch_problem`] builds, bit for bit.
//! A sketch with numbers typed on its curves or figures, another frame, an arc, an ellipse or a spline written, a
//! curve of another kind, a point made before another the problem holds, a pin, a
//! touching or a held radius written, or a store that does not tell what changed is built whole.

use std::collections::{BTreeMap, BTreeSet};

use qymcad_doc::{
    ConstraintKind, ConstraintRec, DimensionValue, EntityKind, EntityRec, Evaluation, FigureRec, FigureShape, Id,
    SketchPointRec, SketchRec, Store, ValueKey,
};
use qymcad_math::Latest;
use qymcad_solver::sketch::{ConstraintKey, Fixedness, PointKey, PointVar, SketchProblem, Touched};

use super::{
    Arm, HeldByPattern, Keying, Laid, Owner, RoundReaders, RowKey, intrinsic, keyed, laid_by_layer, laid_whole,
    layer_curves, on_the_arc, owner_of, radius_var, sketch_problem,
};

/// The problem of the last sketch asked, with what it was built from.
#[derive(Clone, Debug, Default)]
pub(crate) struct KeptProblem {
    /// The problems of the last sketches asked.
    kept: Latest<Kept, PROBLEMS_KEPT>,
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
    /// The place of the radius of every circle and arc among the radii of the problem.
    radius_at: BTreeMap<Id<EntityRec>, usize>,
    /// The centres the constraints read a circle or an arc about. Constant while the problem is patched: a held radius
    /// or a touching written is built whole ([`reads_more`]).
    rounds: RoundReaders,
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
        let patched = self.kept.iter().find_map(|kept| kept.patched(sketch, evaluation, mark));
        if let Some(Patch { kept, change }) = patched {
            // the same problem asked again takes the place of the one it stands for: a value typed figure after figure
            // asks it once a figure, and the problem of the step before would be let go for copies of this one
            if change.touched.points.is_empty() && change.touched.rows.is_empty() {
                let _same = self.kept.take(|kept| kept.mark == change.from);
            }
            return Given { problem: self.keep(kept), mark, since: Some(change) };
        }
        let laid = laid_whole(sketch, evaluation);
        if typed(sketch) {
            self.kept.clear();
            return Given { problem: laid.problem, mark, since: None };
        }
        Given { problem: self.keep(Kept::of(sketch, evaluation, Built { laid, mark })), mark, since: None }
    }

    /// THE PROBLEM `sketch` PUTS TO THE SOLVER, read without a mark: patched from the problem kept where the sketch
    /// allows, else built whole, and nothing kept or given out - the marks the solver tells what changed by stand as
    /// they stood. What a settle reads of the sketch it wrote, to mark it standing solved.
    pub(crate) fn peeked(&self, sketch: &SketchRec, evaluation: &Evaluation) -> SketchProblem {
        let patched = self.kept.iter().find_map(|kept| kept.patched(sketch, evaluation, self.next));
        patched.map_or_else(|| sketch_problem(sketch, evaluation), |patch| patch.kept.problem)
    }

    /// `made` kept as the latest, the oldest let go past [`PROBLEMS_KEPT`]: its problem.
    fn keep(&mut self, made: Kept) -> SketchProblem {
        let problem = made.problem.clone();
        self.kept.keep(made);
        problem
    }
}

/// Whether `sketch` holds a number typed on a curve or a figure that a row reads beside the dimensions: the size or
/// the turn of an ellipse, the turn of a regular polygon (whose row reads the first line of the polygon too). A
/// parameter such a number reads may be typed anew with nothing of the sketch written, so its problem is built whole.
/// Read when the problem is built whole; a patch writes no ellipse and makes no figure of a turn.
fn typed(sketch: &SketchRec) -> bool {
    let oval = sketch.entities.iter().any(|e| {
        matches!(&e.kind, EntityKind::Ellipse { values, .. }
            if values.width.is_some() || values.height.is_some() || values.turn.is_some())
    });
    let turned = sketch.figures.iter().any(|f| turned(&f.shape));
    oval || turned
}

/// Whether a figure is a regular polygon: the row of its turn typed reads a number beside the dimensions, and its
/// corners are held by the turns of [`super::polygon::steps`], laid by a whole build alone - a patch would leave the
/// turns of a polygon made, recounted or deleted as they stood.
fn turned(shape: &FigureShape) -> bool {
    matches!(shape, FigureShape::Polygon(_))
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

/// A problem patched, and what the patch changed: what it touched, told from the problem it was patched from.
struct Patch {
    kept: Kept,
    change: Change,
}

/// A problem built whole, with the centres its constraints read rounds about, and the mark it is given out under.
struct Built {
    laid: Laid,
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
        let Built { laid: Laid { problem, rounds }, mark } = built;
        let numbers = sketch
            .constraints
            .iter()
            .filter(|c| c.dimension.is_some())
            .map(|c| (c.id, number_of(sketch, evaluation, c)))
            .collect();
        let mut arcs_at: BTreeMap<Id<SketchPointRec>, Vec<ArcAt>> = BTreeMap::new();
        let mut radius_at = BTreeMap::new();
        let mut place = 0;
        for entity in sketch.entities.iter() {
            if radius_var(sketch, entity).is_none() {
                continue;
            }
            let _was = radius_at.insert(entity.id, place);
            if let EntityKind::Arc(arc) = &entity.kind {
                let at = ArcAt { place, entity: entity.id };
                arcs_at.entry(arc.centre).or_default().push(at);
                arcs_at.entry(arc.start).or_default().push(at);
            }
            place += 1;
        }
        let layers = Layers::of(sketch, evaluation);
        Kept { sketch: sketch.clone(), problem, mark, numbers, arcs_at, radius_at, rounds, layers }
    }

    /// The problem kept patched to `sketch`, as a copy given out under `mark`, with what the patch touched; `None`
    /// where it cannot be, the problem then to be built whole.
    fn patched(&self, sketch: &SketchRec, evaluation: &Evaluation, mark: u64) -> Option<Patch> {
        if sketch.frame != self.sketch.frame || !self.layers_stand(sketch, evaluation) {
            return None;
        }
        let points = sketch.points.written_between(&self.sketch.points).known()?;
        let curves = sketch.entities.written_between(&self.sketch.entities).known()?;
        let mut constraints = sketch.constraints.written_between(&self.sketch.constraints).known()?;
        let figures = sketch.figures.written_between(&self.sketch.figures).known()?;
        // a step that wrote more than a share of the sketch (a pattern laying its copies) is built whole: patched, it
        // walks what it wrote once for every problem kept, past what one whole build walks
        let writes = points.len() + curves.len() + constraints.len();
        let records = sketch.points.len() + sketch.entities.len() + sketch.constraints.len();
        if writes.saturating_mul(PATCHED_SHARE) > records {
            return None;
        }
        let landing = self.landing(sketch, &Writes { points: &points, curves: &curves, figures: &figures })?;
        constraints.extend(self.held_by_figures(sketch, &figures));
        constraints.extend(self.numbers_moved(sketch, evaluation));
        let read_more = constraints.iter().any(|id| {
            [sketch.constraints.get(*id), self.sketch.constraints.get(*id)]
                .into_iter()
                .flatten()
                .any(|c| reads_more(&c.kind))
        });
        if read_more {
            return None;
        }
        let walked = points.len() + curves.len() + constraints.len();
        qymcad_math::work::did(qymcad_math::work::WorkKind::RecordWalked, walked);
        let mut next = self.clone();
        next.take_points(&landing.gone);
        let taken = next.take_rounds(&landing.taken);
        next.append_points(sketch, &points);
        next.move_points(sketch, &points);
        let mut moved: BTreeSet<PointKey> = points.iter().map(|p| super::pk(*p)).collect();
        moved.extend(next.resize_circles(sketch, &landing.resized)?);
        moved.extend(taken.centres);
        let mut rows: BTreeSet<ConstraintKey> = taken.rows;
        rows.extend(next.append_curves(sketch, &landing.made));
        next.lay_rows(sketch, evaluation, &constraints);
        rows.extend(constraints.iter().map(|c| ConstraintKey { raw: c.raw() }));
        next.sketch = sketch.clone();
        next.mark = mark;
        let change = Change { from: self.mark, touched: Touched { points: moved, rows } };
        Some(Patch { kept: next, change })
    }

    /// The constraints the `figures` made, changed or taken out held themselves by before and now: laid again, each takes
    /// the role the figures give it now.
    fn held_by_figures(&self, sketch: &SketchRec, figures: &BTreeSet<Id<FigureRec>>) -> Vec<Id<ConstraintRec>> {
        let both = figures.iter().flat_map(|id| [sketch.figures.get(*id), self.sketch.figures.get(*id)]);
        both.flatten().flat_map(|figure| figure.own.iter().copied()).collect()
    }

    /// The dimensions whose number moved, a parameter they read typed anew: laid again as ones written.
    fn numbers_moved(&self, sketch: &SketchRec, evaluation: &Evaluation) -> Vec<Id<ConstraintRec>> {
        qymcad_math::work::did(qymcad_math::work::WorkKind::RecordWalked, self.numbers.len());
        let now = |id: Id<ConstraintRec>| sketch.constraints.get(id).and_then(|c| number_of(sketch, evaluation, c));
        self.numbers.iter().filter(|&(id, was)| now(*id) != *was).map(|(id, _)| *id).collect()
    }

    /// WHERE WHAT WAS WRITTEN LANDS IN A WHOLE BUILD, `None` where it moves a row the patch does not lay: the curves
    /// ([`Kept::curves_landing`]), the points ([`Kept::points_landing`]), and each figure written of no turn typed,
    /// before or now.
    fn landing(&self, sketch: &SketchRec, written: &Writes<'_>) -> Option<Landing> {
        let past =
            Past { points: self.problem.points.last().map(|p| p.key.raw), entities: self.sketch.entities.last_id() };
        let mut landing = Landing::default();
        self.curves_landing(sketch, written.curves, past, &mut landing)?;
        landing.gone = self.points_landing(sketch, written.points, Ends { past, taken: &landing.taken })?;
        let turned_now_or_then = written.figures.iter().any(|id| {
            [sketch.figures.get(*id), self.sketch.figures.get(*id)].into_iter().flatten().any(|f| turned(&f.shape))
        });
        (!turned_now_or_then).then_some(landing)
    }

    /// Where the curves `written` land, put in `landing`; `None` where one moves a row the patch does not lay: each
    /// written a line before and now, made a line, or taken out a line; a circle made after every curve the problem
    /// was built from (`past`) or taken out, about a centre no held radius names, an arc made so or taken out about a
    /// centre no touching names; a circle written about the same centre, which no held radius names; no curve of a
    /// layer.
    fn curves_landing(
        &self,
        sketch: &SketchRec,
        written: &BTreeSet<Id<EntityRec>>,
        past: Past,
        landing: &mut Landing,
    ) -> Option<()> {
        let RoundReaders { held_radii, touched_centres } = &self.rounds;
        for id in written {
            if self.layers.curves.contains(id) {
                return None;
            }
            let now = sketch.entities.get(*id).map(|e| &e.kind);
            let was = self.sketch.entities.get(*id).map(|e| &e.kind);
            let made = was.is_none() && past.entities.is_none_or(|last| *id > last);
            match (was, now) {
                (Some(EntityKind::Line(_)), Some(EntityKind::Line(_)) | None) => {}
                (None, Some(EntityKind::Line(_))) if made => {}
                (None, Some(EntityKind::Circle { centre, .. })) if made && !held_radii.contains(centre) => {
                    landing.made.push(*id);
                }
                (None, Some(EntityKind::Arc(arc))) if made && !touched_centres.contains(&arc.centre) => {
                    landing.made.push(*id);
                }
                (Some(EntityKind::Circle { centre, .. }), None) if !held_radii.contains(centre) => {
                    let _new = landing.taken.insert(*id);
                }
                (Some(EntityKind::Arc(arc)), None) if !touched_centres.contains(&arc.centre) => {
                    let _new = landing.taken.insert(*id);
                }
                (Some(EntityKind::Circle { centre: before, .. }), Some(EntityKind::Circle { centre, .. }))
                    if before == centre && !held_radii.contains(centre) =>
                {
                    landing.resized.push(*id);
                }
                _ => return None,
            }
        }
        Some(())
    }

    /// The points of `written` taken out; `None` where a point written lands where the patch lays none: each held
    /// before or made after every point the problem holds, or taken out where no arc but one taken out with it stands on
    /// it and no frame or layer pins it.
    fn points_landing(
        &self,
        sketch: &SketchRec,
        written: &BTreeSet<Id<SketchPointRec>>,
        ends: Ends<'_>,
    ) -> Option<Vec<Id<SketchPointRec>>> {
        let Ends { past, taken } = ends;
        let mut gone = Vec::new();
        for id in written {
            let made = past.points.is_none_or(|last| id.raw() > last);
            let was = self.sketch.points.contains(*id);
            if sketch.points.contains(*id) {
                if !made && !was {
                    return None;
                }
            } else if was {
                let pinned = self.layers.laid.contains(id) || sketch.frame.holds(*id);
                let stands = self.arcs_at.get(id).into_iter().flatten().any(|at| !taken.contains(&at.entity));
                if pinned || stands {
                    return None;
                }
                gone.push(*id);
            }
        }
        Some(gone)
    }

    /// The points `gone` taken out of the problem: a whole build lays no point the sketch does not hold.
    fn take_points(&mut self, gone: &[Id<SketchPointRec>]) {
        for id in gone {
            if let Ok(place) = self.problem.points.binary_search_by_key(&super::pk(*id), |p| p.key) {
                let _gone = self.problem.points.remove(place);
            }
        }
    }

    /// THE CIRCLES AND ARCS `taken` OUT OF THE PROBLEM: their radii, each radius after one a place nearer the start, and
    /// the two rows of each arc. Answers what went, whose parts the solve poses again.
    fn take_rounds(&mut self, taken: &BTreeSet<Id<EntityRec>>) -> RoundsTaken {
        let mut out = RoundsTaken::default();
        if taken.is_empty() {
            return out;
        }
        let places: BTreeSet<usize> = taken.iter().filter_map(|id| self.radius_at.remove(id)).collect();
        let mut place = 0;
        self.problem.radii.retain(|radius| {
            let goes = places.contains(&place);
            place += 1;
            if goes {
                out.centres.push(radius.centre);
            }
            !goes
        });
        let gone: Vec<usize> = places.into_iter().collect();
        let nearer = |place: usize| place - gone.partition_point(|gone| *gone < place);
        for place in self.radius_at.values_mut() {
            *place = nearer(*place);
        }
        self.arcs_at.retain(|_, arcs| {
            arcs.retain(|at| !taken.contains(&at.entity));
            for at in arcs.iter_mut() {
                at.place = nearer(at.place);
            }
            !arcs.is_empty()
        });
        let ends = taken.iter().flat_map(|id| [RowKey::ArcStart.key(id.raw()), RowKey::ArcEnd.key(id.raw())]);
        let ends: BTreeSet<ConstraintKey> = ends.collect();
        self.problem.constraints.retain(|row| {
            let goes = ends.contains(&row.key);
            if goes {
                let _new = out.rows.insert(row.key);
            }
            !goes
        });
        out
    }

    /// The circles `resized` with their radius at its place; answers their centres, whose parts the solve poses again.
    /// `None` where a circle has no radius at a place of the problem: the problem is then built whole.
    fn resize_circles(&mut self, sketch: &SketchRec, resized: &[Id<EntityRec>]) -> Option<Vec<PointKey>> {
        let mut centres = Vec::new();
        for id in resized {
            let var = sketch.entities.get(*id).and_then(|e| radius_var(sketch, e))?;
            let place = self.radius_at.get(id)?;
            *self.problem.radii.get_mut(*place)? = var;
            centres.push(var.centre);
        }
        Some(centres)
    }

    /// THE CIRCLES AND ARCS `made` LAID AT THE END, where a whole build lays a curve made after every other: the
    /// radius after every radius, an arc's two rows after every row of the curves and before the rows of the images
    /// of patterns, which a whole build lays last. An arc made is no projection (the projections stand as they
    /// stood), so it holds both its ends; no touching names its centre ([`Kept::landing`]), so each end is held on its
    /// circle. Answers the keys of the rows laid.
    fn append_curves(&mut self, sketch: &SketchRec, made: &[Id<EntityRec>]) -> Vec<ConstraintKey> {
        let mut laid = Vec::new();
        for id in made {
            let Some(entity) = sketch.entities.get(*id) else { continue };
            let Some(var) = radius_var(sketch, entity) else { continue };
            let place = self.problem.radii.len();
            self.problem.radii.push(var);
            let _was = self.radius_at.insert(*id, place);
            let EntityKind::Arc(arc) = &entity.kind else { continue };
            let at = ArcAt { place, entity: *id };
            self.arcs_at.entry(arc.centre).or_default().push(at);
            self.arcs_at.entry(arc.start).or_default().push(at);
            let raw = id.raw();
            let start =
                intrinsic(RowKey::ArcStart.key(raw), on_the_arc(sketch, Arm { centre: arc.centre, end: arc.start }));
            let end = intrinsic(RowKey::ArcEnd.key(raw), on_the_arc(sketch, Arm { centre: arc.centre, end: arc.end }));
            let image = |key: ConstraintKey| matches!(owner_of(key), Owner::Row { row: RowKey::PatternImage, .. });
            let tail = self.problem.constraints.partition_point(|k| !image(k.key));
            laid.push(start.key);
            laid.push(end.key);
            self.problem.constraints.insert(tail, end);
            self.problem.constraints.insert(tail, start);
        }
        laid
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
        let Kept { problem, numbers, layers, .. } = self;
        let read = Keying {
            evaluation,
            own: sketch.figures.iter().flat_map(|f| f.own.iter().copied()).collect(),
            stepped: super::polygon::stepped(sketch),
            offset_sizes: &layers.offset_sizes,
            held: &layers.held,
        };
        for id in laid {
            let raw = id.raw();
            let person = problem.constraints.partition_point(|k| matches!(owner_of(k.key), Owner::Constraint(_)));
            let at = problem.constraints[..person].binary_search_by_key(&raw, |k| k.key.raw);
            if let Ok(place) = at {
                let _was = problem.constraints.remove(place);
            }
            let row = sketch.constraints.get(*id).and_then(|c| keyed(sketch, &read, c));
            if let Some(row) = row {
                let place = at.unwrap_or_else(|place| place);
                problem.constraints.insert(place, row);
            }
            let dimension = sketch.constraints.get(*id).filter(|c| c.dimension.is_some());
            let number = dimension.map(|c| number_of(sketch, evaluation, c));
            match number {
                Some(number) => {
                    let _was = numbers.insert(*id, number);
                }
                None => {
                    let _gone = numbers.remove(id);
                }
            }
        }
    }
}

/// The ids written into the points, the curves and the figures since the problem kept.
struct Writes<'w> {
    points: &'w BTreeSet<Id<SketchPointRec>>,
    curves: &'w BTreeSet<Id<EntityRec>>,
    figures: &'w BTreeSet<Id<FigureRec>>,
}

/// What a step wrote into the curves and the points, read where it lands in a whole build.
#[derive(Default)]
struct Landing {
    /// The circles and arcs made after every curve the problem was built from, in the order of their ids: their
    /// radii and rows go at the end of the radii and of the rows of the curves.
    made: Vec<Id<EntityRec>>,
    /// The circles written about the same centre: their radius at its place.
    resized: Vec<Id<EntityRec>>,
    /// The circles and arcs taken out.
    taken: BTreeSet<Id<EntityRec>>,
    /// The points taken out.
    gone: Vec<Id<SketchPointRec>>,
}

/// What went from a problem with the circles and arcs taken out of it.
#[derive(Default)]
struct RoundsTaken {
    /// The centres of their radii.
    centres: Vec<PointKey>,
    /// The rows of the ends of the arcs.
    rows: BTreeSet<ConstraintKey>,
}

/// What tells a point written where it lands: where the problem ends, and the circles and arcs taken out.
#[derive(Clone, Copy)]
struct Ends<'e> {
    past: Past,
    taken: &'e BTreeSet<Id<EntityRec>>,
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
