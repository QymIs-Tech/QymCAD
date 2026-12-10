//! THE SOLVE OF WHAT A STEP TOUCHED: a problem told by its caller which points moved and which rows were laid, changed
//! or taken out since the problem solved last through a layout is posed to the solver as the parts those touch alone,
//! each judged by the size of the whole sketch, and the answer of every other part is the one the last solve gave.
//! The parts are put together in the order a whole split puts them (by their first free point, then by their first
//! radius, then by the key of their first row), the verdict read over every part, and the readings of the rows not
//! touched taken from the last solve: the answer [`super::KeptLayout::solve`] gives, bit for bit. Points made or taken
//! out are laid by their keys, radii made after the last ones. A level laid among 2 000 separate rectangles poses the
//! points of the rectangle it ties, at most 16, not the 8 000 of the sketch.
//!
//! The whole solve answers instead where the last solve is not a ground to stand on or the step reaches past what it
//! names: a drag, a clock out, other steps or another hold of sizes, a refusal, points out of the order of their keys,
//! a point made or taken out the step does not name, a radius taken out or made before the last one, the size of the
//! sketch changed, a part cut by the clock, more than half the parts touched.

use qymcad_math::lm::TimeLeft;
use std::collections::{BTreeMap, BTreeSet};

use super::super::layout::{points_of, radii_needed};
use super::super::memory::PartMemory;
use super::super::parts::{Accepted, Part};
use super::super::run::{Scale, Size, Sizing, SplitSolved, split_solved, verdict_of};
use super::super::{
    ConstraintKey, KeyedConstraint, PartOutcome, PartReport, PointKey, PointVar, RadiusVar, Reading, SizeHold,
    SketchProblem, SketchSolution, SolveRequest, SolvedGeometry,
};
use qymcad_math::Point2;

/// WHAT A STEP TOUCHED in a problem since the problem solved last through a layout: the points that stand elsewhere,
/// and the rows laid, changed or taken out. The caller answers for it; a layout told it of another problem answers
/// wrong.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Touched {
    /// The points that stand elsewhere.
    pub points: BTreeSet<PointKey>,
    /// The rows laid, changed or taken out.
    pub rows: BTreeSet<ConstraintKey>,
}

/// Where a part stands among the parts of a whole split: parts with a free point first, by the key of their first
/// free point (the points of a problem a layout keeps stand in the order of their keys, so the key orders them as
/// their place does and stays when a point before them is made or taken out), then parts of a radius, by the place of
/// their first radius, then parts of neither, by the key of their first row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Order {
    Free(PointKey),
    Radius(usize),
    Rows(ConstraintKey),
}

/// A part of the last solve: its report and what it holds.
#[derive(Clone, Debug)]
struct KeptPart {
    report: PartReport,
    points: Vec<PointKey>,
    rows: Vec<ConstraintKey>,
    /// The centres of its radii.
    centres: Vec<PointKey>,
}

/// THE LAST SOLVE OF A LAYOUT, by part: what a solve of what a step touched starts from.
#[derive(Clone, Debug)]
pub(super) struct Last {
    solution: SketchSolution,
    scale: Scale,
    steps: u32,
    sizes: SizeHold,
    /// The keys of the points of the problem solved, in its order: ascending.
    keys: Vec<PointKey>,
    /// The centres of the radii of the problem solved, in its order.
    centres: Vec<PointKey>,
    parts: BTreeMap<Order, KeptPart>,
    /// The parts that read each point: a free point is of one part, a fixed point is read by every part naming it.
    part_of_point: BTreeMap<PointKey, BTreeSet<Order>>,
    part_of_row: BTreeMap<ConstraintKey, Order>,
    readings: BTreeMap<ConstraintKey, Reading>,
}

/// A solve and what it ran on: the parts of what was accepted, the size of the whole sketch, the request.
#[derive(Clone, Copy)]
pub(super) struct Solved<'s> {
    pub(super) accepted: &'s Accepted<'s>,
    pub(super) parts: &'s [Part],
    pub(super) solution: &'s SketchSolution,
    pub(super) scale: Scale,
    pub(super) request: &'s SolveRequest<'s>,
}

/// The places of the radii of a problem a part was taken out of, in the problem it stands in.
#[derive(Clone, Copy)]
struct Places<'p> {
    radii: &'p RadiusPlaces,
}

/// The places of the points of a problem taken out of another, in that other.
struct PointPlaces {
    at: Vec<usize>,
}

/// The places of the radii of a problem taken out of another, in that other.
struct RadiusPlaces {
    at: Vec<usize>,
}

impl Places<'_> {
    fn radius(self, place: usize) -> Option<usize> {
        self.radii.at.get(place).copied()
    }
}

/// Where `part` stands among the parts of a whole split, its radii read as places in the whole problem by `whole`;
/// `None` for a part of nothing.
fn order_of(part: &Part, accepted: &Accepted<'_>, whole: Places<'_>) -> Option<Order> {
    if let Some(point) = part.first_free(accepted) {
        return Some(Order::Free(point));
    }
    if let Some(radius) = part.radii.first() {
        return accepted.radius_places.get(*radius).and_then(|place| whole.radius(*place)).map(Order::Radius);
    }
    let row = part.constraints.first()?;
    accepted.constraints.get(*row).map(|keyed| Order::Rows(keyed.key))
}

/// A part of a solve and where it stands among the parts of a whole split.
struct Ordered {
    order: Order,
    part: KeptPart,
}

/// The parts of a solve with their reports, each where it stands among the parts of a whole split; `None` where a
/// part holds nothing, or the clock cut or did not begin one.
fn kept_parts(solved: Solved<'_>, whole: Places<'_>) -> Option<Vec<Ordered>> {
    let Solved { accepted, parts, solution, .. } = solved;
    if solution.parts.len() != parts.len() {
        return None;
    }
    let mut out = Vec::with_capacity(parts.len());
    for (part, report) in parts.iter().zip(&solution.parts) {
        if matches!(report.outcome, PartOutcome::Cut | PartOutcome::NotBegun) {
            return None;
        }
        let order = order_of(part, accepted, whole)?;
        let part = KeptPart {
            report: report.clone(),
            points: part.points.iter().filter_map(|i| accepted.points.get(*i)).map(|p| p.key).collect(),
            centres: part.radii.iter().filter_map(|j| accepted.radii.get(*j)).map(|r| r.centre).collect(),
            rows: part.constraints.iter().filter_map(|k| accepted.constraints.get(*k)).map(|c| c.key).collect(),
        };
        out.push(Ordered { order, part });
    }
    Some(out)
}

/// The places of a problem in itself: `count` places, each its own.
fn own_places(count: usize) -> Vec<usize> {
    (0..count).collect()
}

impl Last {
    /// The last solve of a whole problem, by part; `None` where a solve of what a step touched could not start from
    /// it: a drag, a refusal, points out of the order of their keys, a part the clock cut or did not begin.
    pub(super) fn of(solved: Solved<'_>) -> Option<Last> {
        let Solved { accepted, solution, scale, request, .. } = solved;
        if request.drag.is_some() || !accepted.refusals.is_empty() {
            return None;
        }
        let ascending = accepted.points.windows(2).all(|pair| matches!(pair, [one, next] if one.key < next.key));
        if !ascending {
            return None;
        }
        let radii = RadiusPlaces { at: own_places(accepted.radii.len()) };
        let ordered = kept_parts(solved, Places { radii: &radii })?;
        let mut last = Last {
            solution: solution.clone(),
            scale,
            steps: request.budget.steps,
            sizes: request.sizes,
            keys: accepted.points.iter().map(|p| p.key).collect(),
            centres: accepted.radii.iter().map(|r| r.centre).collect(),
            parts: BTreeMap::new(),
            part_of_point: BTreeMap::new(),
            part_of_row: BTreeMap::new(),
            readings: solution.geometry.readings.iter().map(|r| (r.key, *r)).collect(),
        };
        for Ordered { order, part } in ordered {
            last.lay(order, part);
        }
        Some(last)
    }

    /// `part` laid at `order`, its points and rows told to it.
    fn lay(&mut self, order: Order, part: KeptPart) {
        for point in part.points.iter().chain(&part.centres) {
            let _new = self.part_of_point.entry(*point).or_default().insert(order);
        }
        for row in &part.rows {
            let _was = self.part_of_row.insert(*row, order);
        }
        let _was = self.parts.insert(order, part);
    }

    /// The part at `order` taken out, with what tells its points and rows to it.
    fn take(&mut self, order: Order) {
        if let Some(part) = self.parts.remove(&order) {
            for point in part.points.iter().chain(&part.centres) {
                if let Some(orders) = self.part_of_point.get_mut(point) {
                    let _gone = orders.remove(&order);
                    if orders.is_empty() {
                        let _empty = self.part_of_point.remove(point);
                    }
                }
            }
            for row in &part.rows {
                if self.part_of_row.get(row) == Some(&order) {
                    let _gone = self.part_of_row.remove(row);
                }
            }
        }
    }

    /// Whether a solve of what a step touched may start from this for `request`.
    fn asks_alike(&self, request: &SolveRequest<'_>) -> bool {
        request.drag.is_none()
            && request.budget.clock.left() != TimeLeft::Out
            && request.budget.steps == self.steps
            && request.sizes == self.sizes
    }

    /// THE SOLVE OF `problem`, the problem solved last through the layout with `touched` touched: the parts it touches
    /// solved by themselves through `memory`, the others answered as the last solve answered them. `None` where the
    /// whole solve answers instead (see the module).
    pub(super) fn solve(&mut self, asked: Asked<'_>, memory: &mut PartMemory) -> Option<SketchSolution> {
        let Asked { problem, touched, request } = asked;
        if !self.asks_alike(request) {
            return None;
        }
        let base = self.based(problem, touched)?;
        let scale = if touched.points.is_empty() { self.scale } else { Scale::of(&problem.points) };
        if scale.span.to_bits() != self.scale.span.to_bits() || scale.extent.to_bits() != self.scale.extent.to_bits() {
            return None;
        }
        // a radius made is posed with the part of its centre
        let mut told = touched.clone();
        told.points.extend(problem.radii.iter().skip(self.centres.len()).map(|r| r.centre));
        let laid: Vec<&KeyedConstraint> = problem.constraints.iter().filter(|k| told.rows.contains(&k.key)).collect();
        let reach = self.reach(&told, &laid);
        if 2 * reach.parts.len() > self.parts.len() {
            return None;
        }
        let posed = Posed::of(problem, &reach);
        let SplitSolved { accepted, parts: split, solution: answer } =
            split_solved(&posed.problem, request, Sizing { size: Size::Whole(scale), memory: Some(memory) });
        if !accepted.refusals.is_empty() {
            return None;
        }
        let solved = Solved { accepted: &accepted, parts: &split, solution: &answer, scale, request };
        let ordered = kept_parts(solved, Places { radii: &posed.radius_places })?;
        Some(self.merged(Merging { answer: &answer, posed: &posed, ordered, reach: &reach, problem, base }))
    }

    /// THE LAST GEOMETRY LAID ON THE PLACES OF `problem`: the points by their keys, a point made at the place of the
    /// problem; the radii as they were, a radius made after them at its value. `None` where the last solve is no ground
    /// for `problem`: a radius other than the last ones or made before them, points out of the order of their keys,
    /// or a point made or taken out that `touched` does not tell.
    fn based(&self, problem: &SketchProblem, touched: &Touched) -> Option<SolvedGeometry> {
        let radii_kept = problem.radii.len() >= self.centres.len()
            && problem.radii.iter().zip(&self.centres).all(|(radius, centre)| radius.centre == *centre);
        if !radii_kept {
            return None;
        }
        let mut radii = self.solution.geometry.radii.clone();
        radii.extend(problem.radii.iter().skip(self.centres.len()).map(|r| r.value));
        let same = problem.points.len() == self.keys.len()
            && problem.points.iter().zip(&self.keys).all(|(point, key)| point.key == *key);
        let points = if same { self.solution.geometry.points.clone() } else { self.points_on(problem, touched)? };
        Some(SolvedGeometry { points, radii, readings: Vec::new() })
    }

    /// The last places of the points laid on the points of `problem`, walked side by side by their keys: a point the
    /// last solve held at its last place, a point made where the problem has it; `None` where the keys are out of order
    /// or a point made or taken out is not in `touched`.
    fn points_on(&self, problem: &SketchProblem, touched: &Touched) -> Option<Vec<Point2>> {
        let told = |key: &PointKey| touched.points.contains(key);
        let mut was = self.keys.iter().zip(&self.solution.geometry.points).peekable();
        let mut points = Vec::with_capacity(problem.points.len());
        let mut last: Option<PointKey> = None;
        for var in &problem.points {
            if last.is_some_and(|key| key >= var.key) {
                return None;
            }
            last = Some(var.key);
            while let Some((gone, _)) = was.next_if(|(key, _)| **key < var.key) {
                if !told(gone) {
                    return None;
                }
            }
            match was.next_if(|(key, _)| **key == var.key) {
                Some((_, at)) => points.push(*at),
                None if told(&var.key) => points.push(var.at),
                None => return None,
            }
        }
        if was.any(|(gone, _)| !told(gone)) {
            return None;
        }
        Some(points)
    }

    /// The parts `touched` and the rows `laid` reach, and the points they name that no part holds.
    fn reach(&self, touched: &Touched, laid: &[&KeyedConstraint]) -> Reach {
        let mut reach = Reach::default();
        let named = |point: PointKey, reach: &mut Reach| match self.part_of_point.get(&point) {
            Some(orders) => reach.parts.extend(orders.iter().copied()),
            None => {
                let _new = reach.loose.insert(point);
            }
        };
        for point in &touched.points {
            named(*point, &mut reach);
        }
        for row in &touched.rows {
            if let Some(order) = self.part_of_row.get(row) {
                let _new = reach.parts.insert(*order);
            }
        }
        for keyed in laid {
            for point in points_of(&keyed.constraint).into_iter().chain(radii_needed(&keyed.constraint)) {
                named(point, &mut reach);
            }
        }
        reach.rows.clone_from(&touched.rows);
        for order in &reach.parts {
            if let Some(part) = self.parts.get(order) {
                reach.points.extend(part.points.iter().chain(&part.centres).copied());
                reach.rows.extend(part.rows.iter().copied());
            }
        }
        reach.points.extend(reach.loose.iter().copied());
        reach
    }

    /// The answer of the parts posed put together with the last answer of the others, and kept as the last solve.
    fn merged(&mut self, merging: Merging<'_>) -> SketchSolution {
        let Merging { answer, posed, ordered, reach, problem, base } = merging;
        let mut geometry = base;
        for (k, place) in posed.point_places.at.iter().enumerate() {
            if let (Some(slot), Some(at)) = (geometry.points.get_mut(*place), answer.geometry.points.get(k)) {
                *slot = *at;
            }
        }
        for (k, place) in posed.radius_places.at.iter().enumerate() {
            if let (Some(slot), Some(value)) = (geometry.radii.get_mut(*place), answer.geometry.radii.get(k)) {
                *slot = *value;
            }
        }
        for order in &reach.parts {
            self.take(*order);
        }
        for row in &reach.rows {
            let _gone = self.readings.remove(row);
            let _gone = self.part_of_row.remove(row);
        }
        for reading in &answer.geometry.readings {
            let _was = self.readings.insert(reading.key, *reading);
        }
        for Ordered { order, part } in ordered {
            self.lay(order, part);
        }
        geometry.readings = problem.constraints.iter().filter_map(|k| self.readings.get(&k.key)).copied().collect();
        let reports: Vec<PartReport> = self.parts.values().map(|p| p.report.clone()).collect();
        let verdict = verdict_of(&reports);
        self.keys = problem.points.iter().map(|p| p.key).collect();
        self.centres = problem.radii.iter().map(|r| r.centre).collect();
        self.solution = SketchSolution { geometry, verdict, parts: reports, refusals: Vec::new() };
        self.solution.clone()
    }
}

/// A problem asked of a solve of what a step touched: the problem, what touched it, the request.
#[derive(Clone, Copy)]
pub(super) struct Asked<'a> {
    pub(super) problem: &'a SketchProblem,
    pub(super) touched: &'a Touched,
    pub(super) request: &'a SolveRequest<'a>,
}

/// What a step reaches: the parts it touches, the points and rows of them and of the step, and the points it names
/// that no part holds.
#[derive(Default)]
struct Reach {
    parts: BTreeSet<Order>,
    points: BTreeSet<PointKey>,
    rows: BTreeSet<ConstraintKey>,
    loose: BTreeSet<PointKey>,
}

/// The problem of the parts a step reaches, taken out of the whole one in its order, with the places of its points and
/// radii in the whole.
struct Posed {
    problem: SketchProblem,
    point_places: PointPlaces,
    radius_places: RadiusPlaces,
}

impl Posed {
    fn of(whole: &SketchProblem, reach: &Reach) -> Posed {
        let mut point_places = Vec::new();
        let points: Vec<PointVar> = whole
            .points
            .iter()
            .enumerate()
            .filter(|(_, p)| reach.points.contains(&p.key))
            .map(|(place, p)| {
                point_places.push(place);
                *p
            })
            .collect();
        let mut radius_places = Vec::new();
        let radii: Vec<RadiusVar> = whole
            .radii
            .iter()
            .enumerate()
            .filter(|(_, r)| reach.points.contains(&r.centre))
            .map(|(place, r)| {
                radius_places.push(place);
                *r
            })
            .collect();
        let constraints = whole.constraints.iter().filter(|k| reach.rows.contains(&k.key)).cloned().collect();
        Posed {
            problem: SketchProblem { points, radii, constraints },
            point_places: PointPlaces { at: point_places },
            radius_places: RadiusPlaces { at: radius_places },
        }
    }
}

/// What the answer of the parts posed is put together from.
struct Merging<'m> {
    answer: &'m SketchSolution,
    posed: &'m Posed,
    ordered: Vec<Ordered>,
    reach: &'m Reach,
    problem: &'m SketchProblem,
    /// The last geometry on the places of `problem` ([`Last::based`]).
    base: SolvedGeometry,
}
