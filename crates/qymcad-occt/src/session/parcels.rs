//! The division of the held bodies into parcels for a parallel wave: the groups the rebuild asks for, merged where
//! they would share a shape, so two threads never touch one shape. A body asked in two groups joins them; two bodies
//! sharing a sub-shape (a face, an edge, a vertex of one OCCT shape) join their groups too.

use std::collections::HashMap;

use qymcad_kernel_port::{BodyKey, ParcelPlan};

use crate::bridge::{self, Context, Shape, ShapePair, Sharing};

/// Two bodies asked about together.
#[derive(Clone, Copy)]
struct KeyPair {
    /// One.
    first: BodyKey,
    /// The other.
    second: BodyKey,
}

/// Whether two bodies must stay on one thread: one body, or two sharing a sub-shape. A question the kernel cannot
/// answer keeps them together.
fn together(cx: &Context, shapes: &HashMap<BodyKey, Shape>, pair: KeyPair) -> bool {
    if pair.first == pair.second {
        return true;
    }
    match (shapes.get(&pair.first), shapes.get(&pair.second)) {
        (Some(a), Some(b)) => !matches!(bridge::shares(cx, ShapePair { first: a, second: b }), Ok(Sharing::Apart)),
        (None, _) | (_, None) => false,
    }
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
    for i in 0..asked.len() {
        for j in (i + 1)..asked.len() {
            if roots.group(i) == roots.group(j) {
                continue;
            }
            let meet = asked[i]
                .iter()
                .any(|a| asked[j].iter().any(|b| together(cx, shapes, KeyPair { first: *a, second: *b })));
            if meet {
                roots.join(qymcad_math::Joined { one: i, other: j });
            }
        }
    }
    let mut merged: Vec<Vec<BodyKey>> = Vec::new();
    let mut place_of: HashMap<usize, usize> = HashMap::new();
    for (group, bodies) in asked.into_iter().enumerate() {
        let top = roots.group(group);
        let place = *place_of.entry(top).or_insert_with(|| {
            merged.push(Vec::new());
            merged.len() - 1
        });
        if let Some(slot) = merged.get_mut(place) {
            for body in bodies {
                if !slot.contains(&body) {
                    slot.push(body);
                }
            }
        }
    }
    merged
}
