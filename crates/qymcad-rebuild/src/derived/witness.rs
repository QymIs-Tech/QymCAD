//! The witnesses of where faces stood: every face a reference found by its own name, where it stood and the faces it
//! shared an edge with, carried from run to run and kept in the cache of a saved file. The one job owned here: what a
//! later run looks a lost face up by.

use std::collections::BTreeMap;

use qymcad_doc::{NameId, PlaceHint};

use crate::BodyKey;

/// WHERE THE FACES REFERENCES NAME STOOD WHEN THEY WERE LAST FOUND BY NAME: every face a reference of a node resolved
/// by its own name, on the body the node read, with where it stood in that build. The place step of a later run asks
/// it before the place the pick saw, as the released program refreshed the place kept beside every face reference on
/// every resolution that found it (a witness has to speak about today's geometry): a face an edit moved, whose name a
/// later edit lost, is found where it stood the last time, not where it was picked. Carried from run to run and kept
/// in the cache section of a saved file, as the released program kept those places in its file; a face no run finds by
/// name keeps its last place.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Witnesses {
    places: BTreeMap<SeenAt, Seen>,
}

/// Where a face stood when last found by name, and the faces it shared an edge with then.
#[derive(Clone, Debug, PartialEq)]
struct Seen {
    place: PlaceHint,
    neighbours: Vec<NameId>,
}

/// A face of a body, as a witness keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct SeenAt {
    /// The body the reference read.
    pub(crate) body: BodyKey,
    /// The name of the face.
    pub(crate) name: NameId,
}

/// One face found by its name, where it stood and the faces it shared an edge with: what finds it by its neighbours
/// once its name and its place are both lost.
#[derive(Clone, Debug)]
pub(crate) struct Witness {
    /// The face.
    pub(crate) at: SeenAt,
    /// Where it stood.
    pub(crate) place: PlaceHint,
    /// The faces it shared an edge with, by name.
    pub(crate) neighbours: Vec<NameId>,
}

impl Witnesses {
    /// Where `at` stood when it was last found by name.
    pub(crate) fn place(&self, at: SeenAt) -> Option<PlaceHint> {
        self.places.get(&at).map(|seen| seen.place)
    }

    /// The faces `at` shared an edge with when it was last found by name; none where it was never found so.
    pub(crate) fn neighbours(&self, at: SeenAt) -> &[NameId] {
        self.places.get(&at).map_or(&[], |seen| seen.neighbours.as_slice())
    }

    /// Every face kept, with where it stood and its neighbours.
    pub(crate) fn all(&self) -> impl Iterator<Item = Witness> + '_ {
        self.places.iter().map(|(at, seen)| Witness { at: *at, place: seen.place, neighbours: seen.neighbours.clone() })
    }

    /// These witnesses with `seen` written over them.
    pub(crate) fn with(&self, seen: Vec<Witness>) -> Witnesses {
        let mut places = self.places.clone();
        places.extend(seen.into_iter().map(|w| (w.at, Seen { place: w.place, neighbours: w.neighbours })));
        Witnesses { places }
    }
}
