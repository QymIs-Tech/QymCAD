//! A SKETCH SPLIT INTO PARTS no constraint ties together, and the check of what a problem may be solved from.
//!
//! The unknowns of a part are its free points and its radii; a radius belongs to the part of its centre. Every free
//! point and radius a constraint names ties that constraint to the others naming it; a fixed point ties nothing, as it
//! adds no unknown: two lines held to the fixed origin are two parts, each solved alone, the origin read by both.
//! Reported behaviour: after a mirror, whose every tie names the two fixed ends of its axis, dragging any point solved
//! every mirrored pair as one system on every frame. 300 separate lines are 300 systems of 4 unknowns, not one of
//! 1 200: the work of a step grows faster than its unknowns.

use qymcad_math::{Groups, Joined};
use std::collections::{BTreeMap, BTreeSet};

use super::layout::{Layout, Unreadable, points_of, radii_needed, readable};
use super::{Fixedness, KeyedConstraint, PointKey, PointVar, RadiusVar, SketchProblem, SketchRefusal};

/// What of a problem a solve may take: points of one key once and finite, radii of one centre once with their centre
/// present, constraints that can be read. Each list remembers where its entries stand in the problem.
pub(crate) struct Accepted<'p> {
    pub(crate) points: Vec<PointVar>,
    pub(crate) point_places: Vec<usize>,
    pub(crate) radii: Vec<RadiusVar>,
    pub(crate) radius_places: Vec<usize>,
    pub(crate) constraints: Vec<&'p KeyedConstraint>,
    pub(crate) constraint_places: Vec<usize>,
    pub(crate) refusals: Vec<SketchRefusal>,
}

/// The accepted part of `problem`. A fixed point stays fixed under the pointer too: dragged, it does not move.
pub(crate) fn accept(problem: &SketchProblem) -> Accepted<'_> {
    let mut refusals = Vec::new();
    let mut seen = BTreeSet::new();
    let mut points = Vec::new();
    let mut point_places = Vec::new();
    for (place, point) in problem.points.iter().enumerate() {
        if !point.at.is_finite() {
            refusals.push(SketchRefusal::PointNotFinite { point: point.key });
            continue;
        }
        if !seen.insert(point.key) {
            refusals.push(SketchRefusal::DuplicatePoint { point: point.key });
            continue;
        }
        points.push(*point);
        point_places.push(place);
    }
    let mut centres = BTreeSet::new();
    let mut radii = Vec::new();
    let mut radius_places = Vec::new();
    for (place, radius) in problem.radii.iter().enumerate() {
        if !seen.contains(&radius.centre) {
            refusals.push(SketchRefusal::RadiusWithoutPoint { centre: radius.centre });
            continue;
        }
        if !centres.insert(radius.centre) || !radius.value.mm.is_finite() {
            refusals.push(SketchRefusal::DuplicateRadius { centre: radius.centre });
            continue;
        }
        radii.push(*radius);
        radius_places.push(place);
    }
    let whole = Layout::of(&points, &radii).layout;
    let mut constraints = Vec::new();
    let mut constraint_places = Vec::new();
    for (place, keyed) in problem.constraints.iter().enumerate() {
        match readable(&keyed.constraint, &whole) {
            Ok(()) => {
                constraints.push(keyed);
                constraint_places.push(place);
            }
            Err(Unreadable::Point(point)) => {
                refusals.push(SketchRefusal::UnknownPoint { constraint: keyed.key, point });
            }
            Err(Unreadable::Radius(centre)) => {
                refusals.push(SketchRefusal::NoRadius { constraint: keyed.key, centre });
            }
            Err(Unreadable::Spline) => refusals.push(SketchRefusal::UnreadableSpline { constraint: keyed.key }),
        }
    }
    Accepted { points, point_places, radii, radius_places, constraints, constraint_places, refusals }
}

/// A part: its points, radii and constraints by their places in the accepted lists, each ascending.
#[derive(Clone, Debug, Default)]
pub(crate) struct Part {
    pub(crate) points: Vec<usize>,
    pub(crate) radii: Vec<usize>,
    pub(crate) constraints: Vec<usize>,
}

/// The points, radii and constraints of one part, copied out of the accepted lists.
pub(crate) struct Own<'p> {
    pub(crate) points: Vec<PointVar>,
    pub(crate) radii: Vec<RadiusVar>,
    pub(crate) constraints: Vec<&'p KeyedConstraint>,
}

impl Part {
    /// THE FIRST FREE POINT OF THE PART, what names it: a fixed point it reads may be read by other parts too.
    pub(crate) fn first_free(&self, accepted: &Accepted<'_>) -> Option<PointKey> {
        self.points.iter().filter_map(|i| accepted.points.get(*i)).find(|p| p.fixed == Fixedness::Free).map(|p| p.key)
    }

    pub(crate) fn own<'p>(&self, accepted: &Accepted<'p>) -> Own<'p> {
        Own {
            points: self.points.iter().filter_map(|i| accepted.points.get(*i).copied()).collect(),
            radii: self.radii.iter().filter_map(|j| accepted.radii.get(*j).copied()).collect(),
            constraints: self.constraints.iter().filter_map(|k| accepted.constraints.get(*k).copied()).collect(),
        }
    }
}

/// The parts of an accepted problem, in the order of their first free point, then of their first radius, then of the
/// key of their first constraint: a key stays when a constraint before it is laid or taken out, so a solve of what a
/// step touched keeps the parts of neither in their order without walking the rows.
pub(crate) fn parts(accepted: &Accepted<'_>) -> Vec<Part> {
    let point_count = accepted.points.len();
    // A point is a node of the union at its place; only a free one joins the constraints naming it.
    let place_of_point: BTreeMap<PointKey, usize> =
        accepted.points.iter().enumerate().map(|(i, point)| (point.key, i)).collect();
    let node_of_radius: BTreeMap<PointKey, usize> =
        accepted.radii.iter().enumerate().map(|(j, r)| (r.centre, point_count + j)).collect();
    let mut union = Groups::new(point_count + accepted.radii.len());
    for (j, radius) in accepted.radii.iter().enumerate() {
        if let Some(&node) = place_of_point.get(&radius.centre) {
            union.join(Joined { one: node, other: point_count + j });
        }
    }
    let nodes_of = |keyed: &KeyedConstraint| -> Vec<usize> {
        let constraint = &keyed.constraint;
        let mut nodes: Vec<usize> = points_of(constraint)
            .iter()
            .filter_map(|p| place_of_point.get(p).copied())
            .filter(|i| accepted.points.get(*i).is_some_and(|point| point.fixed == Fixedness::Free))
            .collect();
        nodes.extend(radii_needed(constraint).iter().filter_map(|c| node_of_radius.get(c).copied()));
        nodes
    };
    let mut first_node = Vec::with_capacity(accepted.constraints.len());
    for keyed in &accepted.constraints {
        let nodes = nodes_of(keyed);
        for pair in nodes.windows(2) {
            if let [one, other] = pair {
                union.join(Joined { one: *one, other: *other });
            }
        }
        first_node.push(nodes.first().copied());
    }
    let mut part_of_root: BTreeMap<usize, usize> = BTreeMap::new();
    let mut out: Vec<Part> = Vec::new();
    let mut part_at = |union: &mut Groups, node: usize, out: &mut Vec<Part>| -> usize {
        let root = union.group(node);
        *part_of_root.entry(root).or_insert_with(|| {
            out.push(Part::default());
            out.len() - 1
        })
    };
    for i in 0..point_count {
        if accepted.points.get(i).is_some_and(|p| p.fixed == Fixedness::Free) {
            let k = part_at(&mut union, i, &mut out);
            push_to(&mut out, k, PartList::Points, i);
        }
    }
    for (j, radius) in accepted.radii.iter().enumerate() {
        let k = part_at(&mut union, point_count + j, &mut out);
        push_to(&mut out, k, PartList::Radii, j);
        if let Some(&i) = place_of_point.get(&radius.centre) {
            push_to(&mut out, k, PartList::Points, i);
        }
    }
    let of_neither = out.len();
    for (c, first) in first_node.iter().enumerate() {
        let k = if let Some(node) = first {
            part_at(&mut union, *node, &mut out)
        } else {
            out.push(Part::default());
            out.len() - 1
        };
        push_to(&mut out, k, PartList::Constraints, c);
        if let Some(keyed) = accepted.constraints.get(c) {
            for point in points_of(&keyed.constraint) {
                if let Some(&i) = place_of_point.get(&point) {
                    push_to(&mut out, k, PartList::Points, i);
                }
            }
        }
    }
    for part in &mut out {
        part.points.sort_unstable();
        part.points.dedup();
    }
    if let Some(tail) = out.get_mut(of_neither..) {
        tail.sort_by_key(|part| part.constraints.first().and_then(|c| accepted.constraints.get(*c)).map(|k| k.key));
    }
    out
}

/// Which list of a part an entry goes to.
#[derive(Clone, Copy)]
enum PartList {
    Points,
    Radii,
    Constraints,
}

fn push_to(parts: &mut [Part], part: usize, list: PartList, entry: usize) {
    if let Some(part) = parts.get_mut(part) {
        match list {
            PartList::Points => part.points.push(entry),
            PartList::Radii => part.radii.push(entry),
            PartList::Constraints => part.constraints.push(entry),
        }
    }
}
