//! The division of the held bodies into parcels for a parallel wave: the groups the rebuild asks for, merged where
//! they would share a shape, so two threads never touch one shape. A body asked in two groups joins them; two bodies
//! sharing a sub-shape (a face, an edge, a vertex of one OCCT shape) join their groups too.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};

use qymcad_kernel_port::{BodyKey, ParcelPlan};

use crate::bridge::{self, Context, Shape};

/// For every held body asked, in the order of `bodies`, the place of the first body it shares a sub-shape with, over
/// however many bodies between them. A question the kernel cannot answer keeps every body together.
fn tied(cx: &Context, shapes: &[&Shape]) -> Vec<usize> {
    bridge::shares(cx, shapes).unwrap_or_else(|_| vec![0; shapes.len()])
}

/// The groups of `plan`, merged where they must stay on one thread, in the order of their first group; a group may
/// hold no held body (its nodes build from nothing).
pub(super) fn groups(cx: &Context, shapes: &HashMap<BodyKey, Shape>, plan: &ParcelPlan) -> Vec<Vec<BodyKey>> {
    let asked: Vec<Vec<BodyKey>> = plan
        .parcels
        .iter()
        .map(|p| {
            let mut bodies = p.bodies.clone();
            bodies.sort_unstable();
            bodies.dedup();
            bodies
        })
        .collect();
    let mut roots = qymcad_math::Groups::new(asked.len());
    // the first group each body is asked in: another group asking it joins that one
    let mut home: HashMap<BodyKey, usize> = HashMap::new();
    let mut held: Vec<BodyKey> = Vec::new();
    for (group, bodies) in asked.iter().enumerate() {
        for body in bodies {
            match home.entry(*body) {
                Entry::Occupied(first) => roots.join(qymcad_math::Joined { one: *first.get(), other: group }),
                Entry::Vacant(place) => {
                    place.insert(group);
                    held.push(*body);
                }
            }
        }
    }
    held.retain(|body| shapes.contains_key(body));
    let bodies: Vec<&Shape> = held.iter().filter_map(|body| shapes.get(body)).collect();
    for (body, first) in held.iter().zip(tied(cx, &bodies)) {
        if let (Some(one), Some(other)) = (held.get(first).and_then(|b| home.get(b)), home.get(body)) {
            roots.join(qymcad_math::Joined { one: *one, other: *other });
        }
    }
    let mut merged: Vec<Vec<BodyKey>> = Vec::new();
    let mut place_of: HashMap<usize, usize> = HashMap::new();
    // every group asking one body is merged into one, so a body once laid down stands where it belongs
    let mut laid: HashSet<BodyKey> = HashSet::new();
    for (group, bodies) in asked.into_iter().enumerate() {
        let top = roots.group(group);
        let place = *place_of.entry(top).or_insert_with(|| {
            merged.push(Vec::new());
            merged.len() - 1
        });
        if let Some(slot) = merged.get_mut(place) {
            slot.extend(bodies.into_iter().filter(|body| laid.insert(*body)));
        }
    }
    merged
}
