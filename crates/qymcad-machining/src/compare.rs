//! The copy of a part held against the body it is copied from as the CAD holds it now: the faces the body gained, the
//! faces it lost and the faces that stand elsewhere, by name - a copy keeps the names of the document, and the copy of
//! a bare mesh cut otherwise names its faces anew, those that stand where they stood told by their place - and the
//! volume and the box of each. The one job owned here: that comparison and its words, for the tool "Compare with the
//! CAD" ([`crate::compare_tool`]).

use std::collections::{BTreeMap, BTreeSet};

use qymcad_doc::NameId;
use qymcad_math::{Box3, Point3, Unit3, Volume, tol};
use qymcad_mesh::{Built, NamedFace};
use qymcad_phrase::{Arg, Measure, Phrase, Precision, Said, Tone, key};

/// How a face stands in the body now against the copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FaceChange {
    /// The body has it, the copy has not.
    Added,
    /// The copy has it, the body has not.
    Removed,
    /// Both have it; it stands elsewhere, faces another way or is another size.
    Moved,
}

/// One face changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FaceChanged {
    /// Its name: in the copy, or in the body for one added.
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

/// The place of each of `faces` by its name.
fn by_name(faces: &[Stands]) -> BTreeMap<NameId, usize> {
    faces.iter().enumerate().map(|(at, face)| (face.name, at)).collect()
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

/// How far apart the areas of one face of two shapes may come and the face still be as large. Both are read off meshes
/// laid by one rule, so a face nothing touched comes to the same number; a hole of 10 mm widened by 0.04 moves the area
/// of its wall by 4e-3.
const SAME_AREA: qymcad_math::Relative = qymcad_math::Relative::of(1e-4);

/// Where a face stands: its middle, the way it faces and how large it is.
struct Stands {
    name: NameId,
    at: Point3,
    way: Option<Unit3>,
    /// Its area, mm^2.
    area: f64,
}

impl Stands {
    /// Every face of `built`.
    fn all(built: &Built<NameId>) -> Vec<Stands> {
        let of = |face: &NamedFace<NameId>| Stands {
            name: face.name,
            at: face.face.centroid(),
            way: face.face.normal(),
            area: face.face.area(),
        };
        built.faces().iter().map(of).collect()
    }

    /// Whether `other` stands where it stands: its middle within [`tol::SAME_POINT`], facing the same way within
    /// [`tol::SAME_WAY`], as large within [`SAME_AREA`]: the wall of a hole widened has the middle it had and faces no one
    /// way.
    fn as_stands(&self, other: &Stands) -> bool {
        self.at.distance(other.at) <= tol::SAME_POINT.mm
            && (self.area - other.area).abs() <= SAME_AREA.share * self.area.max(other.area)
            && match (self.way, other.way) {
                (Some(one), Some(other)) => one.get().dot(other.get()) >= 1.0 - tol::SAME_WAY,
                (None, None) => true,
                (Some(_), None) | (None, Some(_)) => false,
            }
    }
}

/// Faces with no fellow by name, in the order of the X of their middles: the one standing in a place is found without a
/// look at them all, where a mesh cut otherwise names every face anew.
struct Unmatched<'a> {
    faces: Vec<&'a Stands>,
    /// Those a face was found to stand as.
    met: BTreeSet<NameId>,
}

impl<'a> Unmatched<'a> {
    /// `faces`, none of them met.
    fn of(mut faces: Vec<&'a Stands>) -> Unmatched<'a> {
        faces.sort_by(|one, other| one.at.x.total_cmp(&other.at.x));
        Unmatched { faces, met: BTreeSet::new() }
    }

    /// The name of one not met yet that stands where `face` stands, met from now on.
    fn meet(&mut self, face: &Stands) -> Option<NameId> {
        let within = tol::SAME_POINT.mm;
        let first = self.faces.partition_point(|one| one.at.x < face.at.x - within);
        let near = self.faces.iter().skip(first).take_while(|one| one.at.x <= face.at.x + within);
        let found = near.filter(|one| !self.met.contains(&one.name)).find(|one| face.as_stands(one))?.name;
        self.met.insert(found);
        Some(found)
    }
}

/// THE CHANGE FROM `shapes.was` TO `shapes.now`: a face of one name in both that stands where it stood
/// ([`Stands::as_stands`]) is the same; one of a name in both standing elsewhere is moved (a pocket made deeper: its
/// floor and its walls moved); one of a name in one alone is added or removed - but for one standing where a face of
/// the other stood, its name alone gone too, which is the same: the faces of a bare mesh cut otherwise are named anew.
pub(crate) fn shape_change(shapes: Compared<'_>) -> ShapeChange {
    let Compared { was, now } = shapes;
    let (old, new) = (Stands::all(was), Stands::all(now));
    let in_old = by_name(&old);
    let in_new = by_name(&new);
    let gained = || new.iter().filter(|face| !in_old.contains_key(&face.name));
    let mut unmatched = Unmatched::of(gained().collect());
    let mut faces = Vec::new();
    for face in &old {
        let change = match in_new.get(&face.name).and_then(|at| new.get(*at)) {
            Some(held) => (!face.as_stands(held)).then_some(FaceChange::Moved),
            None => unmatched.meet(face).is_none().then_some(FaceChange::Removed),
        };
        faces.extend(change.map(|change| FaceChanged { face: face.name, change }));
    }
    let added = gained().filter(|face| !unmatched.met.contains(&face.name));
    faces.extend(added.map(|face| FaceChanged { face: face.name, change: FaceChange::Added }));
    ShapeChange { faces, was: ShapeMeasure::of(was), now: ShapeMeasure::of(now) }
}

impl ShapeChange {
    /// How many faces changed so.
    pub(crate) fn count(&self, change: FaceChange) -> usize {
        self.named(change).count()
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
