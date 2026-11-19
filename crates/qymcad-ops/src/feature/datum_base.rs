//! What a datum may stand on when it is placed on body geometry, judged from the body as last built: a plane is
//! offset from a flat face, an axis runs along a straight edge or along the axis of a round face. The one job owned
//! here: [`datum_base_refusal`], the door the datum tool asks while the person points, so a flat face or a curved
//! edge for an axis is refused at the pick, and the check of a datum made asks it too.
//!
//! A datum on a vertex takes any vertex and has no judge here. What the derived data does not know (a body not built,
//! a reference that does not resolve to one face or edge) is not judged: the rebuild says why, on the datum's node.

use qymcad_doc::{BodyRef, NameId, Refusal, RefusalPlace, TopoRef};
use qymcad_kernel_port::SurfaceKind;
use qymcad_math::tol;
use qymcad_mesh::{EdgeShape, MeshEdge};
use qymcad_phrase::{Phrase, key};

use crate::operation::said;
use crate::{DerivedFacts, FaceAxis};

/// What a datum placed on body geometry takes from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DatumOn {
    /// A plane offset from a face: the face is flat.
    PlaneFace,
    /// An axis along an edge: the edge is straight.
    AxisEdge,
    /// An axis along the axis of a face: the face is round (a cylinder, a cone, a sphere, a torus), with the axis the
    /// kernel read off its surface.
    AxisFace,
}

/// Body geometry picked for a datum to stand on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DatumBase<'a> {
    /// What the datum takes from it.
    pub on: DatumOn,
    /// The body it is a face or an edge of.
    pub body: BodyRef,
    /// The face or the edge.
    pub geometry: &'a TopoRef,
}

/// Why the geometry picked cannot carry the datum: a face that is not flat for a plane, an edge that is not straight
/// or a face with no axis for an axis. `None` when it can, or when the derived data does not know the geometry yet. The
/// refusal stands for the pick as a whole; the check of a datum made places it on the datum.
#[must_use]
pub fn datum_base_refusal(facts: &dyn DerivedFacts, base: DatumBase<'_>) -> Option<Refusal> {
    base_phrase(facts, base).map(|phrase| said(phrase, RefusalPlace::Whole))
}

/// The words of [`datum_base_refusal`], placed by the caller.
pub(super) fn base_phrase(facts: &dyn DerivedFacts, base: DatumBase<'_>) -> Option<Phrase> {
    match base.on {
        DatumOn::PlaneFace => {
            let face = facts.face_facts(base.body, base.geometry)?;
            let flat = matches!(face.surface, SurfaceKind::Plane);
            (!flat).then(|| Phrase::new(key!("rebuild-face-not-flat")))
        }
        DatumOn::AxisFace => match facts.face_facts(base.body, base.geometry)?.axis {
            FaceAxis::Round(_) => None,
            FaceAxis::NoAxis => Some(Phrase::new(key!("vp-ref-gives-no-axis"))),
        },
        DatumOn::AxisEdge => {
            let edge = facts.edge_facts(base.body, base.geometry)?.edge;
            (!straight(&edge)).then(|| Phrase::new(key!("vp-ref-gives-no-axis")))
        }
    }
}

/// Whether an edge as last built is straight: not a circle or an arc of one, of some length, and its middle by length
/// on the middle of its chord within the finest sag a laid curve is drawn with ([`tol::SAG_MIN`], 0.003 mm). An edge
/// bent less than that is drawn as a straight line at every zoom; a straight edge's middle lies on its chord to the
/// rounding of the tessellation, about 1e-12 of its length.
fn straight(edge: &MeshEdge<NameId>) -> bool {
    match edge.shape {
        EdgeShape::Circular(_) => false,
        EdgeShape::Straight => edge.start.distance(edge.end) > tol::SAME_POINT.mm,
        EdgeShape::Other => {
            edge.start.distance(edge.end) > tol::SAME_POINT.mm
                && edge.middle.distance(edge.start.lerp(edge.end, 0.5)) <= tol::SAG_MIN.mm
        }
    }
}
