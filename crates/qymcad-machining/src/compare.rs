//! The copy of a part held against the body it is copied from as the CAD holds it now: the faces the body gained, the
//! faces it lost and the faces that stand elsewhere, by name - a copy keeps the names of the document - and the volume
//! and the box of each. The one job owned here: that comparison and its words, for the tool "Compare with the CAD"
//! ([`crate::compare_tool`]).

use qymcad_doc::NameId;
use qymcad_math::{Box3, Volume, tol};
use qymcad_mesh::Built;
use qymcad_phrase::{Arg, Measure, Phrase, Precision, Said, Tone, key};

/// How a face stands in the body now against the copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FaceChange {
    /// The body has it, the copy has not.
    Added,
    /// The copy has it, the body has not.
    Removed,
    /// Both have it; it stands elsewhere or faces another way.
    Moved,
}

/// One face changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FaceChanged {
    /// Its name.
    pub(crate) face: NameId,
    /// How.
    pub(crate) change: FaceChange,
}

/// What a shape measures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ShapeMeasure {
    /// Its volume.
    pub(crate) volume: Volume,
    /// The box of its mesh, in the frame of the body the copy and the body share.
    pub(crate) extent: Box3,
}

impl ShapeMeasure {
    /// The measure of `built`.
    fn of(built: &Built<NameId>) -> ShapeMeasure {
        ShapeMeasure { volume: Volume::mm3(built.mesh().volume()), extent: built.mesh().bounds() }
    }
}

/// THE COPY AGAINST THE BODY: every face changed, and the measure of each.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ShapeChange {
    /// The faces changed: those of the copy in its order, then those the body gained in its order.
    pub(crate) faces: Vec<FaceChanged>,
    /// The copy measured.
    pub(crate) was: ShapeMeasure,
    /// The body measured.
    pub(crate) now: ShapeMeasure,
}

/// The two shapes compared, each in the frame of the body: the copy held, and the body it would be copied from now.
#[derive(Clone, Copy)]
pub(crate) struct Compared<'a> {
    /// The copy held.
    pub(crate) was: &'a Built<NameId>,
    /// The body now.
    pub(crate) now: &'a Built<NameId>,
}

/// THE CHANGE FROM `shapes.was` TO `shapes.now`: a face of one name in both that stands where it stood - its centre
/// within [`tol::SAME_POINT`], facing the way it faced within [`tol::SAME_WAY`] - is the same; one of a name in one
/// alone is added or removed; one of a name in both standing elsewhere is moved (a pocket made deeper: its floor and
/// its walls moved).
pub(crate) fn shape_change(shapes: Compared<'_>) -> ShapeChange {
    let Compared { was, now } = shapes;
    let in_now = |name: NameId| now.faces().iter().find(|face| face.name == name);
    let in_was = |name: NameId| was.faces().iter().any(|face| face.name == name);
    let mut faces = Vec::new();
    for old in was.faces() {
        let change = match in_now(old.name) {
            None => Some(FaceChange::Removed),
            Some(new) => {
                let off = old.face.centroid().distance(new.face.centroid()) > tol::SAME_POINT.mm;
                let turned = match (old.face.normal(), new.face.normal()) {
                    (Some(one), Some(other)) => one.get().dot(other.get()) < 1.0 - tol::SAME_WAY,
                    (None, None) => false,
                    (Some(_), None) | (None, Some(_)) => true,
                };
                (off || turned).then_some(FaceChange::Moved)
            }
        };
        faces.extend(change.map(|change| FaceChanged { face: old.name, change }));
    }
    let added = now.faces().iter().filter(|face| !in_was(face.name));
    faces.extend(added.map(|face| FaceChanged { face: face.name, change: FaceChange::Added }));
    ShapeChange { faces, was: ShapeMeasure::of(was), now: ShapeMeasure::of(now) }
}

impl ShapeChange {
    /// How many faces changed so.
    pub(crate) fn count(&self, change: FaceChange) -> usize {
        self.faces.iter().filter(|face| face.change == change).count()
    }

    /// The faces changed so, by name.
    pub(crate) fn named(&self, change: FaceChange) -> impl Iterator<Item = NameId> + '_ {
        self.faces.iter().filter(move |face| face.change == change).map(|face| face.face)
    }

    /// Whether nothing of the shape changed: no face, and the volume within what a rebuild holds the same
    /// ([`tol::REBUILT_WITHIN`]).
    pub(crate) fn same(&self) -> bool {
        self.faces.is_empty() && self.now.volume.stands_within(self.was.volume, tol::REBUILT_WITHIN)
    }
}

/// THE WORDS OF A CHANGE, a line each, for the bar of the tool.
pub(crate) enum ChangeSaid<'a> {
    /// The faces gained, lost and moved.
    Faces(&'a ShapeChange),
    /// The volume before and after.
    Volume(&'a ShapeChange),
    /// The sides of the box before and after.
    Size(&'a ShapeChange),
    /// The operations on the part: how many are carried onto the new copy, how many must be picked again.
    Operations {
        /// Carried.
        carried: usize,
        /// To be picked again.
        lost: usize,
    },
    /// Nothing changed.
    Same,
    /// The part is a sheet of a sketch: its change is its sketch and its thickness, which no faces compare.
    Sheet,
}

impl Said for ChangeSaid<'_> {
    fn phrase(&self) -> Phrase {
        let volume = |of: ShapeMeasure| Arg::Number(Measure { value: of.volume.mm3, precision: Precision::Whole });
        let sides = |of: ShapeMeasure| Arg::Phrase(Box::new(crate::sides::sides_said(of.extent.size())));
        match self {
            ChangeSaid::Faces(change) => Phrase::new(key!("cam-compare-faces"))
                .with("added", Arg::count(change.count(FaceChange::Added)))
                .with("removed", Arg::count(change.count(FaceChange::Removed)))
                .with("moved", Arg::count(change.count(FaceChange::Moved))),
            ChangeSaid::Volume(change) => {
                Phrase::new(key!("cam-compare-volume")).with("was", volume(change.was)).with("now", volume(change.now))
            }
            ChangeSaid::Size(change) => {
                Phrase::new(key!("cam-compare-size")).with("was", sides(change.was)).with("now", sides(change.now))
            }
            ChangeSaid::Operations { carried, lost } => Phrase::new(key!("cam-compare-operations"))
                .with("carried", Arg::count(*carried))
                .with("lost", Arg::count(*lost)),
            ChangeSaid::Same => Phrase::new(key!("cam-compare-same")),
            ChangeSaid::Sheet => Phrase::new(key!("cam-compare-sheet")),
        }
    }

    fn tone(&self) -> Tone {
        match self {
            ChangeSaid::Faces(_) | ChangeSaid::Volume(_) | ChangeSaid::Size(_) | ChangeSaid::Sheet => Tone::Info,
            ChangeSaid::Operations { lost, .. } => {
                if *lost == 0 {
                    Tone::Info
                } else {
                    Tone::Warning
                }
            }
            ChangeSaid::Same => Tone::Done,
        }
    }
}
