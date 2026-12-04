//! The faces the history was silent about: named after a named neighbour in waves (a seam), and, the last rule, what
//! has no named neighbour by where it lies (a face of a body brought in from a file or made of a mesh).

use std::collections::{BTreeMap, HashMap};

use qymcad_kernel_port::{FaceName, FaceRole, NameId, NameSource, NodeKey};
use qymcad_value::{CellSide, grid_cell};

use super::order::{Orders, Ranked};
use super::pieces::neighbours;
use super::{Book, FaceNames, Grain, rounded};
use crate::bridge::naming::FacePlace;
use crate::bridge::{Label, NamingFacts};

/// In waves: a face in a corner has orphans for neighbours, and the faces the first wave names anchor the second.
/// Measured: on a shell of a shell exactly four corner faces stayed nameless in one pass; eight waves name them all.
const SEAM_WAVES: usize = 8;

/// A place is keyed to a micrometre and a normal to a thousandth: the same place gives the same key on every machine
/// and every rebuild.
const PLACE_KEY: Grain = Grain { per_unit: 1e3 };

/// ONE WAVE OF SEAMS after another: an orphan with a named neighbour is named after the smallest of them, its number
/// among the orphans of that neighbour told by its other named neighbours. The node is part of the name: two
/// operations both making "a seam at face N" met in one body would lead a reference to two places at once.
pub(super) fn seams(node: NodeKey, told: &NamingFacts, faces: &mut FaceNames, book: &mut Book<'_>) {
    let nb = neighbours(told);
    // the names worn, taken once and kept up to date as this rule gives them: no other rule writes a name meanwhile
    let mut worn = faces.worn_names();
    for _ in 0..SEAM_WAVES {
        let orphans = faces.orphans();
        if orphans.is_empty() {
            return;
        }
        // the named neighbours of every orphan, asked before any name of this wave is given, smallest first by the
        // order of names ([`super::order`]): the host the released program named a seam after
        let named_nb: BTreeMap<Label, Vec<Ranked>> = orphans
            .iter()
            .map(|f| {
                let mut v: Vec<Ranked> = nb
                    .get(f)
                    .into_iter()
                    .flatten()
                    .filter_map(|n| faces.name(*n))
                    .map(|n| book.face_ranked(n))
                    .collect();
                v.sort_unstable();
                v.dedup();
                (*f, v)
            })
            .collect();
        let mut groups: BTreeMap<Ranked, Vec<Label>> = BTreeMap::new();
        for (face, named) in &named_nb {
            if let Some(host) = named.first() {
                groups.entry(*host).or_default().push(*face);
            }
        }
        let mut gave = false;
        for (host, mut members) in groups {
            members.sort_by(|a, b| named_nb.get(a).cmp(&named_nb.get(b)).then(a.cmp(b)));
            for (k, face) in members.iter().enumerate() {
                let piece = u16::try_from(k).unwrap_or(u16::MAX);
                let name = FaceName {
                    node,
                    role: FaceRole::Seam,
                    source: NameSource::Name { name: host.id },
                    piece,
                    cut: None,
                };
                if !worn.contains(&NameId::of_face(&name)) {
                    let id = book.face_id(name);
                    faces.give(*face, id);
                    worn.insert(id);
                    gave = true;
                }
            }
        }
        if !gave {
            return;
        }
    }
}

/// THE KEY OF A PLACE: FNV-1a over the rounded point and normal, each value mixed in as the little-endian bytes of the
/// whole number of its steps (`i64`), fixed across machines and releases. The released program keyed a place this way,
/// so a face of a body brought in from a file is named alike in a document it saved and in a document made now:
/// mixed in as the bits of the rounded float, the key differed for every face (measured on a sample: a chamfer on a
/// body made of a mesh found its edge by no name, and a sketch on a face of it found the face only by its place).
struct PlaceKey {
    /// The hash so far.
    state: qymcad_math::Fnv64,
}

impl PlaceKey {
    /// One coordinate rounded to [`PLACE_KEY`] mixed in. The whole number of steps is read as it is up to the
    /// greatest coordinate of the program (ten metres in steps of a micrometre); past it, as the nearest step counted
    /// in cells of one step; a value with none (not finite) mixes in as zero, what the released program's cast made
    /// of NaN.
    fn mix(&mut self, value: f64) {
        let steps = grid_cell(rounded(value, PLACE_KEY), CellSide::UNIT)
            .or_else(|| {
                let step = 1.0 / PLACE_KEY.per_unit;
                CellSide::new(step).and_then(|cell| grid_cell(value + step * 0.5, cell))
            })
            .unwrap_or(0);
        self.state.bytes(&steps.to_le_bytes());
    }
}

/// What the rule of the place reads.
#[derive(Clone, Copy)]
pub(super) struct PlacedAsk<'a> {
    /// The node of the operation.
    pub(super) node: NodeKey,
    /// The factor a brought-in body came at.
    pub(super) scale: f64,
    /// The facts of the shape.
    pub(super) facts: &'a NamingFacts,
}

/// BY WHERE IT LIES, the last rule: a face with no history and no named neighbour - a body brought in from a file or
/// made of a mesh (measured: a cube made of a mesh held 6 of 6 faces on positional numbers). The place is told in the
/// frame of the file, divided by the factor the body came in at (rescaled, saved and opened, a fillet on it found no
/// edge otherwise). Two faces at one place, which two faces of a sound body are not, take the order of their labels;
/// a number another face wears is passed over, so every face leaves named.
pub(super) fn placed(ask: PlacedAsk<'_>, faces: &mut FaceNames, book: &mut Book<'_>) {
    let orphans = faces.orphans();
    if orphans.is_empty() {
        return;
    }
    let scale = if ask.scale.is_finite() && ask.scale > 0.0 { ask.scale } else { 1.0 };
    // the place of every face by its label, the first the facts list for a label as a walk of them found it
    let mut places: HashMap<Label, &FacePlace> = HashMap::new();
    for place in &ask.facts.face_places {
        places.entry(place.face).or_insert(place);
    }
    let mut by_key: BTreeMap<u64, Vec<Label>> = BTreeMap::new();
    for face in orphans {
        let Some(place) = places.get(&face) else { continue };
        let mut key = PlaceKey { state: qymcad_math::Fnv64::new() };
        key.mix(place.at.x / scale);
        key.mix(place.at.y / scale);
        key.mix(place.at.z / scale);
        key.mix(place.normal.x);
        key.mix(place.normal.y);
        key.mix(place.normal.z);
        by_key.entry(key.state.value()).or_default().push(face);
    }
    let mut worn = faces.worn_names();
    for (key, mut members) in by_key {
        members.sort_unstable();
        let mut piece: u16 = 0;
        for face in members {
            let name = loop {
                let name = FaceName {
                    node: ask.node,
                    role: FaceRole::Placed,
                    source: NameSource::Place { key },
                    piece,
                    cut: None,
                };
                piece = piece.saturating_add(1);
                if !worn.contains(&NameId::of_face(&name)) || piece == u16::MAX {
                    break name;
                }
            };
            let id = book.face_id(name);
            faces.give(face, id);
            worn.insert(id);
        }
    }
}
