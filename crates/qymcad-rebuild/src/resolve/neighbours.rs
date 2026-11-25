//! A FACE FOUND BY ITS NEIGHBOURS: the faces a face shares an edge with, kept by a witness each time the face is found
//! by name, and the one face of a body those old neighbours name once the face's name and its place are both lost.
//! The one job owned here: the find by neighbours of the resolver, never a guess.

use qymcad_doc::NameId;

use super::Live;

/// The faces of the live body sharing an edge with `face`, by name: what a witness keeps to find it once its name and
/// its place are both lost.
pub(super) fn neighbours_of(face: NameId, live: &Live<'_>) -> Vec<NameId> {
    let mut out: Vec<NameId> = live
        .built
        .edges()
        .iter()
        .filter_map(|e| live.names.edge_name(e.name))
        .filter(|name| name.faces.holds(face))
        .map(|name| if name.faces.low() == face { name.faces.high() } else { name.faces.low() })
        .filter(|other| *other != face)
        .collect();
    out.sort();
    out.dedup();
    out
}

/// How many of the old neighbours of a lost face the face found by them shares an edge with, at least: two, so one
/// shared edge never decides; and at least half of those kept.
const NEIGHBOURS_AT_LEAST: usize = 2;

/// The faces a lost face was found among: its old neighbours `known`, and the faces it may be now `pool`.
#[derive(Clone, Copy)]
pub(super) struct Around<'a> {
    /// Its old neighbours.
    pub(super) known: &'a [NameId],
    /// The faces it may be now.
    pub(super) pool: &'a [NameId],
}

/// THE FACE OF `pool` A LOST FACE'S OLD NEIGHBOURS NAME: the one face sharing edges with the most of the faces in
/// `known`, at least [`NEIGHBOURS_AT_LEAST`] and half of them - the floor of a pocket an edit above renamed and moved,
/// still between its four walls. None where no face reaches that, or two reach it alike: never guessed.
pub(super) fn by_neighbours(around: Around<'_>, live: &Live<'_>) -> Option<NameId> {
    let Around { known, pool } = around;
    if known.len() < NEIGHBOURS_AT_LEAST {
        return None;
    }
    let floor = NEIGHBOURS_AT_LEAST.max(known.len().div_ceil(2));
    let mut best: Option<NameId> = None;
    let mut best_shared = 0;
    let mut tied = false;
    for face in pool {
        let shared = neighbours_of(*face, live).iter().filter(|n| known.contains(n)).count();
        if shared < floor {
            continue;
        }
        match shared.cmp(&best_shared) {
            std::cmp::Ordering::Greater => {
                best = Some(*face);
                best_shared = shared;
                tied = false;
            }
            std::cmp::Ordering::Equal => tied = true,
            std::cmp::Ordering::Less => {}
        }
    }
    if tied { None } else { best }
}
