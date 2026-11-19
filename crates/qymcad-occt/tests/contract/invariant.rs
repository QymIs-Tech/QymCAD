//! THE INVARIANTS every landed body keeps, checked after every row of the cross matrix: the bodies an operation read
//! are byte for byte what they were, the result is sound, every face is tessellated, the mesh holds the body's volume
//! within the sag of its tessellation, and no two neighbouring faces lie on one plane or one cylinder (a union that
//! left the seam of its two bodies standing).

use std::collections::HashMap;

use qymcad_kernel_port::{
    Answer, BodyBlobs, BodyKey, BodyKind, BoxReading, FaceAxis, FaceInfo, FaceOn, GeomQuality, Landed, NameId,
    Question, SurfaceKind, Validity,
};
use qymcad_math::{Box3, Length};

use super::fixture::Kernel;

/// How far two faces may stand apart and still be on one surface, mm: far below any feature the matrix builds and far
/// above the noise of a face's point (1e-12 on the bodies measured).
const ONE_SURFACE: f64 = 1e-6;

/// How many times the bound of the sag the mesh volume may stray: the sag bounds the distance of every triangle from
/// its face, and a band of that depth over the whole area bounds the volume between them; twice it leaves room for
/// the faces the mesher lays finer than asked.
const SAG_ROOM: f64 = 2.0;

/// The bytes of the bodies an operation reads, taken before it runs.
pub(crate) struct Held {
    /// The bodies.
    bodies: Vec<BodyKey>,
    /// Their bytes.
    blobs: BodyBlobs,
}

impl Held {
    /// The bytes of `bodies` as they stand.
    pub(crate) fn read(k: &mut Kernel, bodies: &[u64]) -> Held {
        let bodies: Vec<BodyKey> = bodies.iter().copied().map(BodyKey::from_bits).collect();
        let blobs = k.session().save_bodies(&bodies).expect("the bodies read are held");
        Held { bodies, blobs }
    }

    /// What changed in the bodies since they were read.
    pub(crate) fn changed(&self, k: &mut Kernel) -> Option<String> {
        let now = k.session().save_bodies(&self.bodies).expect("the bodies read are still held");
        let changed: Vec<BodyKey> = self
            .blobs
            .blobs
            .iter()
            .zip(&now.blobs)
            .filter(|(before, after)| before.shape != after.shape)
            .map(|(before, _)| before.body)
            .collect();
        (!changed.is_empty()).then(|| format!("the operation changed the bodies it read: {changed:?}"))
    }
}

/// Whether neighbouring faces on one surface are a fault of the result.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Neighbours {
    /// They are: a union or any other operation leaves one face per surface.
    OneFacePerSurface,
    /// They are made on purpose: a split of faces along a plane.
    SplitOnPurpose,
}

/// The faults of the body `landed` against every invariant.
pub(crate) fn faults(k: &Kernel, landed: &Landed, neighbours: Neighbours) -> Vec<String> {
    let body = landed.body;
    let mut faults = Vec::new();
    if let Answer::Validity(Validity::Broken) = k.ask(&Question::Validity { body }) {
        faults.push(String::from("the body landed is not sound"));
    }
    let faces = k.faces(body.bits());
    faults.extend(untessellated(landed, &faces));
    if let Answer::Kind(BodyKind::Solid) = k.ask(&Question::Kind { body }) {
        faults.extend(volume_off(k, landed));
    }
    if neighbours == Neighbours::OneFacePerSurface {
        faults.extend(one_surface(k, body, &faces));
    }
    faults
}

/// The faces of the body the display mesh has no triangle for.
fn untessellated(landed: &Landed, faces: &[FaceInfo]) -> Option<String> {
    let drawn: HashMap<NameId, usize> =
        landed.built.faces().iter().map(|f| (f.name, f.face.triangles().len())).collect();
    let bare: Vec<NameId> =
        faces.iter().filter(|f| drawn.get(&f.name).is_none_or(|count| *count == 0)).map(|f| f.name).collect();
    (!bare.is_empty()).then(|| format!("{} of {} faces have no triangle: {bare:?}", bare.len(), faces.len()))
}

/// The volume of the display mesh against the exact volume, within the sag of the tessellation over the whole area.
fn volume_off(k: &Kernel, landed: &Landed) -> Option<String> {
    let exact = k.volume(landed.body.bits());
    let mesh = landed.built.mesh();
    let area: f64 = landed.built.faces().iter().map(|f| f.face.area()).sum();
    let answer = k.ask(&Question::Bounds { body: landed.body, reading: BoxReading::Exact });
    let Answer::Bounds(Box3::Spanned(span)) = answer else { return Some(format!("a box answered {answer:?}")) };
    let diagonal = span.min.distance(span.max);
    let sag = GeomQuality::Normal.deflection(Length::mm(diagonal)).mm;
    let room = SAG_ROOM * area * sag + 1e-9 * exact.abs();
    let drawn = mesh.volume();
    ((drawn - exact).abs() > room)
        .then(|| format!("the mesh holds {drawn:.6} mm^3, the body {exact:.6}, more apart than {room:.6}"))
}

/// The surface a face lies on, as far as two faces on one surface are told apart.
#[derive(Clone, Copy, Debug)]
enum Surface {
    /// A plane through a point.
    Plane(FaceInfo),
    /// A cylinder about an axis, of a radius.
    Cylinder {
        /// The axis.
        axis: qymcad_math::AxisLine,
        /// The radius.
        radius: f64,
    },
    /// Any other: never compared.
    Other,
}

impl Surface {
    /// Whether two surfaces are one.
    fn same(self, other: Surface) -> bool {
        match (self, other) {
            (Surface::Plane(a), Surface::Plane(b)) => {
                let n = a.normal.get();
                (n - b.normal.get()).length() < ONE_SURFACE && n.dot(b.at - a.at).abs() < ONE_SURFACE
            }
            (Surface::Cylinder { axis: a, radius: r }, Surface::Cylinder { axis: b, radius: s }) => {
                a.direction.get().cross(b.direction.get()).length() < ONE_SURFACE
                    && a.distance(b.origin) < ONE_SURFACE
                    && (r - s).abs() < ONE_SURFACE
            }
            (Surface::Plane(_) | Surface::Cylinder { .. } | Surface::Other, _) => false,
        }
    }
}

/// Every pair of faces sharing an edge that lie on one plane or one cylinder.
fn one_surface(k: &Kernel, body: BodyKey, faces: &[FaceInfo]) -> Option<String> {
    let surface = |face: &FaceInfo| match face.kind {
        SurfaceKind::Plane => Surface::Plane(*face),
        SurfaceKind::Cylinder => {
            if let Answer::FaceAxis(FaceAxis::Axis { axis }) =
                k.ask(&Question::FaceAxis { face: FaceOn { body, face: face.name } })
            {
                Surface::Cylinder { axis, radius: (face.at - axis.nearest(face.at)).length() }
            } else {
                Surface::Other
            }
        }
        SurfaceKind::Cone | SurfaceKind::Sphere | SurfaceKind::Torus | SurfaceKind::Free => Surface::Other,
    };
    let mut by_edge: HashMap<NameId, Vec<usize>> = HashMap::new();
    for (place, face) in faces.iter().enumerate() {
        if let Answer::FaceEdges(edges) = k.ask(&Question::FaceEdges { face: FaceOn { body, face: face.name } }) {
            for edge in edges {
                by_edge.entry(edge).or_default().push(place);
            }
        }
    }
    let surfaces: Vec<Surface> = faces.iter().map(surface).collect();
    let mut pairs: Vec<String> = by_edge
        .values()
        .filter_map(|places| match places.as_slice() {
            [a, b] if a != b && surfaces[*a].same(surfaces[*b]) => {
                Some(format!("{:?} and {:?}", faces[*a].name, faces[*b].name))
            }
            _ => None,
        })
        .collect();
    pairs.sort();
    pairs.dedup();
    (!pairs.is_empty()).then(|| format!("neighbouring faces on one surface: {}", pairs.join(", ")))
}
