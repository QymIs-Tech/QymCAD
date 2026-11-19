//! The surfaces of the 3D view a pick takes: the face under the pointer (as the face, its body, or the axis of a round
//! face) and the planes, datum and base. The one job owned here: what lies under the pointer itself, by the one ray of
//! the camera.

use qymcad_doc::{AnyId, ItemRef};
use qymcad_kernel_port::SurfaceKind;
use qymcad_scene::{DatumShape, DrawnSquare, PlaneMet};
use qymcad_select::SubRef;

use crate::space::FacesSeen;
use crate::space::probe::{Probe, SheetsAtTie, Surfaces};
use crate::{AxisRef, Hit, PlaneRef, WantKind};

/// The surface under the pointer the tool takes: the nearest seen from its front of an item its scope takes, as the
/// face, else as its body, else as the axis of the face when the face is round. Of a sheet and the face of a body it
/// lies on, the face of the body ([`Probe::surface_first`]); a tool that takes a sheet first
/// ([`WantKind::SheetFirst`]) takes the sheet.
pub(crate) fn surface(probe: &Probe<'_>) -> Option<Hit> {
    let wants = probe.wants;
    if !wants.takes(WantKind::Face) && !wants.takes(WantKind::Body) && !wants.takes(WantKind::Axis) {
        return None;
    }
    let sheets = if wants.takes(WantKind::SheetFirst) { SheetsAtTie::First } else { SheetsAtTie::After };
    // through the near faces a face is the back wall seen from inside, for a tool taking faces
    let behind = match probe.faces {
        FacesSeen::Through if wants.takes(WantKind::Face) => probe.surface_behind(),
        FacesSeen::Through | FacesSeen::Front => None,
    };
    let hit = behind.or_else(|| probe.surface_first(sheets))?;
    let face = hit.face.map(|name| SubRef::face(hit.body, name));
    if wants.takes(WantKind::Face)
        && let Some(face) = face
    {
        return Some(Hit::Face { item: hit.item, face, at: hit.at });
    }
    if wants.takes(WantKind::Body) {
        return Some(Hit::Body { item: hit.item });
    }
    let round = |face: &SubRef| probe.item(hit.item).and_then(|item| item.surface(face.name())).is_some_and(has_axis);
    face.filter(|f| wants.takes(WantKind::Axis) && round(f)).map(|face| Hit::Axis { axis: AxisRef::FaceAxis(face) })
}

/// Whether a face of this kind of surface has an axis a tool may take: a cylinder and a cone turn about one. A plane,
/// a sphere (every line through its centre is an axis of it), a torus and a free surface are offered no axis, as the
/// kernel answers none for them.
fn has_axis(kind: SurfaceKind) -> bool {
    match kind {
        SurfaceKind::Cylinder | SurfaceKind::Cone => true,
        SurfaceKind::Plane | SurfaceKind::Sphere | SurfaceKind::Torus | SurfaceKind::Free => false,
    }
}

/// The plane under the pointer, where no body is: the nearest datum or base plane whose drawn square the ray of sight
/// meets ahead of where the ray starts. Reported behaviour: the square of a base plane at the origin stood over the
/// faces a sketch was to be put on, and the depth of a plane was the depth of the middle of its square, not of the
/// point under the pointer, so a slanted plane came out nearer than the face it hid. A body under the pointer is taken
/// before any plane, and the depth of a plane is read where the ray meets it.
pub(crate) fn plane(probe: &Probe<'_>) -> Option<Hit> {
    if !probe.wants.takes(WantKind::DatumPlane) || probe.surface_at(probe.at, Surfaces::Hiding).is_some() {
        return None;
    }
    let mut best: Option<Taken> = None;
    let mut offer = |square: &DrawnSquare, plane: PlaneRef| {
        let Some(met) = ahead(probe, square) else { return };
        if best.as_ref().is_none_or(|b| met.t < b.met.t) {
            best = Some(Taken { met, plane });
        }
    };
    for datum in probe.scene.datums().iter().filter(|d| probe.takes_pass(d.look.pass)) {
        if let (DatumShape::Square(square), ItemRef::Record(AnyId::Plane(id))) = (datum.shape, datum.item) {
            offer(&square, PlaneRef::Datum(id));
        }
    }
    for base in probe.scene.base_planes().iter().filter(|_| probe.wants.takes(WantKind::Plane)) {
        offer(&base.square, PlaneRef::Base(base.plane));
    }
    best.map(|taken| Hit::Plane { plane: taken.plane, at: taken.met.at })
}

/// A plane met, and which.
struct Taken {
    met: PlaneMet,
    plane: PlaneRef,
}

/// Where the ray of sight under the pointer meets `square`, when it does ahead of where the ray starts.
fn ahead(probe: &Probe<'_>, square: &DrawnSquare) -> Option<PlaneMet> {
    square.meet(probe.ray(probe.at).line).filter(|met| probe.ahead(met.t))
}
