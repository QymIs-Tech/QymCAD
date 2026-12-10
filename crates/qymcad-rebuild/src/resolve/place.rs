//! THE SAME PLACE: whether an element stands where a pick saw it - the point within the rounding of a write in single
//! precision and the bend of the line an edge is drawn as, the way within the same tolerance. The one job owned here
//! is "judge a place seen", for the steps of the resolver by place, with the point a face is kept at and whether a
//! point lies on a face.

use qymcad_doc::{NameId, PlaceHint};
use qymcad_math::{Point3, tol};

use super::Live;

/// Where an element stands for a reference, the bend of the line it is drawn as there, and whether its direction has
/// a sense.
#[derive(Clone, Copy)]
pub(super) struct Standing {
    pub(super) hint: PlaceHint,
    pub(super) bend: Bend,
    pub(super) sense: Sense,
}

/// Whether the direction of an element has a sense: a face faces one way, and the face turned over at the same centre
/// is another face; an edge is drawn either way along it.
#[derive(Clone, Copy)]
pub(super) enum Sense {
    Facing,
    EitherWay,
}

/// HOW FAR ANOTHER DRAWING OF ONE CURVE MAY PUT ITS MIDDLE: a line drawn of a curve is a run of chords, and a
/// drawing with other points - the released kernel drew the edges of a body by the faces beside them, and this build
/// merges faces it split - has its middle on another chord. The middle of either stands off the curve by at most the
/// sag of a chord there, `off`; the direction of either chord lies within the turn of the line from the chord holding
/// the middle to its neighbours, `turn` (one less the cosine). Nothing for a straight line, whose every chord is the
/// line. Measured on the private propeller sample: 18 of the 66 edges of rounding 412 stood 0.03 to 1.4 um and
/// 2e-5 to 8e-5 of a turn off where the released program kept their picks, on edges drawn with 33 and 41 points
/// whose chords at the middle sag 1.1 to 4.5 um and turn 8e-5 to 1.3e-3 to their neighbours; the next edge stood
/// 2 mm away. Exact, the 18 were lost and the rounding was refused for the 48 left.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Bend {
    /// The sag of the chord holding the middle, mm.
    pub(super) off: f64,
    /// The turn of the line from that chord to its neighbours, one less the cosine.
    pub(super) turn: f64,
}

impl Bend {
    /// A place with no drawing behind it: exact.
    pub(super) const NONE: Bend = Bend { off: 0.0, turn: 0.0 };
}

/// Where an element stands now and where a pick saw it.
#[derive(Clone, Copy)]
pub(super) struct Sighting {
    pub(super) now: Standing,
    pub(super) seen: PlaceHint,
}

/// How far a place kept in single precision may stand off the same place in double: half the step of single
/// precision at the largest of its coordinates, in each of the three. 9.3e-4 mm 9 m out; under the cut of
/// [`tol::PLACE_EXACT`] within 4.8 m of the origin.
fn single_rounding(at: Point3) -> f64 {
    let largest = at.x.abs().max(at.y.abs()).max(at.z.abs());
    largest * f64::from(f32::EPSILON) / 2.0 * 3.0_f64.sqrt()
}

/// How far a place may stand off where a pick saw it and be the same place: the exact place, or the rounding of one
/// single-precision write of `at`, whichever is larger.
pub(super) fn reach(at: Point3) -> f64 {
    tol::PLACE_EXACT.mm.max(single_rounding(at))
}

/// Whether two ways whose cosine is `cosine` are the same way, the turn of `bend` allowed past the tolerance.
pub(super) fn turned_within(cosine: f64, bend: Bend) -> bool {
    cosine >= 1.0 - tol::SAME_WAY - bend.turn
}

/// Whether an element stands exactly where a pick saw it: the same point, and the same direction when both have one -
/// facing the same way for a face, either way along an edge - each within the bend of the line an edge is drawn as
/// ([`Bend`]).
pub(super) fn same_place(sighting: Sighting) -> bool {
    let Sighting { now: Standing { hint: now, bend, sense }, seen } = sighting;
    if now.at.distance(seen.at) > reach(seen.at) + bend.off {
        return false;
    }
    match (now.way, seen.way) {
        (Some(a), Some(b)) => {
            let cosine = a.get().dot(b.get());
            let along = match sense {
                Sense::Facing => cosine,
                Sense::EitherWay => cosine.abs(),
            };
            turned_within(along, bend)
        }
        (None, _) | (_, None) => true,
    }
}

/// A point asked of a face, and whether the face is flat or curved: what it is held within ([`Live::on_face`]).
#[derive(Clone, Copy)]
pub(super) enum OnFace {
    /// On a flat face.
    Flat(Point3),
    /// On a curved face.
    Curved(Point3),
}

impl Live<'_> {
    /// THE POINT A FACE IS KEPT AT BESIDE A PICK: its centre of area - on its axis for a round face
    /// ([`Live::round_face_holds`]), the place every file of schema 3 keeps for a flat one; for a curved face with no
    /// axis (a spline's), whose centre lies inside the curve, off it, the centre of its own triangle nearest that
    /// centre, the first of them in the order of the mesh: a point of the face it is found at again
    /// ([`Live::face_holds`]). Reported behaviour: a curved face with no axis, renamed, was not found where it was
    /// picked.
    pub(super) fn face_point(&self, name: NameId, face: &qymcad_mesh::NamedFace<NameId>) -> Point3 {
        let centre = face.face.centroid();
        if face.face.normal().is_some() || self.axes.contains_key(&name) || self.on_face(face, OnFace::Curved(centre)) {
            return centre;
        }
        let mesh = self.built.mesh();
        face.face
            .triangles()
            .iter()
            .filter_map(|t| mesh.placed(*t))
            .map(qymcad_mesh::Triangle3::centroid)
            .min_by(|one, other| one.distance(centre).total_cmp(&other.distance(centre)))
            .unwrap_or(centre)
    }

    /// Whether the point `at` lies on one of the triangles of `face`: within the reach a place kept in single precision
    /// stands off ([`reach`]) for a flat face, within the sag a mesh of a curved face may differ by
    /// ([`tol::SAG_MAX`]) for a curved one, whose surface stands off its triangles between their corners.
    pub(super) fn on_face(&self, face: &qymcad_mesh::NamedFace<NameId>, at: OnFace) -> bool {
        let (OnFace::Flat(point) | OnFace::Curved(point)) = at;
        let within = match at {
            OnFace::Flat(_) => reach(point),
            OnFace::Curved(_) => reach(point).max(tol::SAG_MAX.mm),
        };
        let mesh = self.built.mesh();
        face.face.triangles().iter().filter_map(|t| mesh.placed(*t)).any(|t| t.holds(point, within))
    }
}
