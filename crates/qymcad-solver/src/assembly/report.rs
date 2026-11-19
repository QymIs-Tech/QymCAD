//! WHAT A GROUP REPORTS where its bodies came to stand: the freedom left by the rank of its rows, the joints whose rows
//! follow from the others, the joints that do not hold, and the freedom of one body - the motions of the whole chain
//! that move it, not only the rank of its own columns (a body held rigidly to a free chain moves with the chain).
//! Every rank is [`qymcad_math::linalg::rank`] with the relative cut [`tol::RANK`].

use std::collections::BTreeMap;

use qymcad_math::linalg::{DenseMatrix, Entry, Place, Shape, SparseRows, rank, row_space_parts};
use qymcad_math::{Placement, tol};

use super::system::GroupSys;
use super::{MateKey, Violation};
use qymcad_math::lm::norm;
use qymcad_value::count32;

/// What is left of a unit step of a body in the null space at or under this length is held: a held step leaves about
/// 1e-12 of rounding, a free one at least the share of its motion the body takes, far above.
const HELD_STEP: f64 = 1e-6;

/// What a group reports of its joints.
pub(crate) struct Diagnosed {
    pub(crate) freedom: u32,
    pub(crate) redundant: Vec<MateKey>,
    pub(crate) violated: Vec<Violation>,
}

/// The freedom, the redundant and the violated joints of a group at `poses`. The lead of the pointer is no row and
/// can be neither.
pub(crate) fn diagnose(sys: &GroupSys, poses: &[Placement]) -> Diagnosed {
    let all = sys.jacobian(poses, 1.0);
    let full = rank(&all, tol::RANK).rank;
    let freedom = count32(sys.unknowns().saturating_sub(full));
    let mut owners: Vec<MateKey> = sys.prims.iter().map(|p| p.owner).collect();
    owners.dedup();
    let mut unique = Vec::new();
    for owner in owners {
        if !unique.contains(&owner) {
            unique.push(owner);
        }
    }
    let mut redundant = Vec::new();
    for owner in &unique {
        let without = sys.jacobian_where(poses, &|o| o != *owner);
        if rank(&without, tol::RANK).rank == full {
            redundant.push(*owner);
        }
    }
    let mut by_owner: BTreeMap<MateKey, Vec<f64>> = BTreeMap::new();
    for owned in sys.all_rows(poses) {
        if let Some(prim) = sys.prims.get(owned.prim) {
            by_owner.entry(prim.owner).or_default().push(owned.row.value);
        }
    }
    let violated = unique
        .iter()
        .filter_map(|owner| {
            let residual = norm(by_owner.get(owner)?);
            (residual >= tol::ASM_RESIDUAL.mm).then_some(Violation { mate: *owner, residual })
        })
        .collect();
    Diagnosed { freedom, redundant, violated }
}

/// The freedom of every body of the group at `poses`, by its place in the group: how many independent motions the
/// joints allow move it. Each unit step of a body is taken into the null space of the joint rows, and the rank of what
/// is left of its six steps on its own columns is its freedom. One decomposition of the rows takes every step of every
/// body ([`row_space_parts`]): one per step cost 535 ms for a chain of 20 hinges.
pub(crate) fn freedoms_of(sys: &GroupSys, poses: &[Placement], bodies: usize) -> Vec<u32> {
    let columns: Vec<Option<usize>> = (0..bodies).map(|b| sys.column(b)).collect();
    let units: Vec<usize> = columns.iter().flatten().flat_map(|column| (0..6).map(move |k| column + k)).collect();
    let steps: Vec<Vec<f64>> = (0..sys.unknowns())
        .map(|row| units.iter().map(|unit| if *unit == row { 1.0 } else { 0.0 }).collect())
        .collect();
    let j = sys.jacobian(poses, 1.0);
    let held = DenseMatrix::from_rows(&steps).and_then(|steps| row_space_parts(&j, &steps).ok());
    let Some(held) = held else { return vec![0; bodies] };
    let mut first_step = 0;
    columns
        .iter()
        .map(|column| {
            let Some(column) = *column else { return 0 };
            let mut own = SparseRows::new(Shape { rows: 6, columns: 6 });
            for k in 0..6 {
                let step = first_step + k;
                let free: Vec<f64> = (0..6)
                    .map(|m| {
                        let unit = if m == k { 1.0 } else { 0.0 };
                        unit - held.get(Place { row: column + m, column: step }).unwrap_or(0.0)
                    })
                    .collect();
                // a unit step the joints hold whole leaves rounding noise; scaled to unit length by the rank it would
                // count
                if norm(&free) <= HELD_STEP {
                    continue;
                }
                for (m, value) in free.into_iter().enumerate() {
                    own.push(Entry { row: k, column: m, value });
                }
            }
            first_step += 6;
            count32(rank(&own, tol::RANK).rank)
        })
        .collect()
}
