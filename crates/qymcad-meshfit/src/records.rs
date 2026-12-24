//! What a recognition hands out: plain records the kernel turns into faces and the preview colours triangles by. No
//! record carries a bare array of numbers: every surface, edge curve and span has its fields named.

use qymcad_kernel_port::{KindCounts, RecognisedKinds};
use qymcad_math::measure::{Circle3, Cylinder};
use qymcad_math::{Angle, AxisLine, Length, Plane, Point3, Unit3};
use qymcad_mesh::Triangle3;

use crate::bspline::SurfaceSpline;
use crate::partition::Partition;
use crate::prep::Prepared;
use crate::surface::Surface;

/// The kind of surface a region lies on, as the person is told it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SurfaceKind {
    /// A plane.
    Plane,
    /// A cylinder.
    Cylinder,
    /// A cone.
    Cone,
    /// A sphere.
    Sphere,
    /// A torus.
    Torus,
    /// A smooth free form: a fitted B-spline wall, or a wall left for the kernel to fill.
    Free,
    /// A profile screwed about an axis: a thread's flank, an auger's flight, straight or rounded.
    Helix,
    /// A round wire wound about an axis: a spring.
    Coil,
}

/// The kind as the kernel tells the face of a body: a screw surface and a coil are free surfaces to it.
impl From<SurfaceKind> for qymcad_kernel_port::SurfaceKind {
    fn from(kind: SurfaceKind) -> qymcad_kernel_port::SurfaceKind {
        match kind {
            SurfaceKind::Plane => qymcad_kernel_port::SurfaceKind::Plane,
            SurfaceKind::Cylinder => qymcad_kernel_port::SurfaceKind::Cylinder,
            SurfaceKind::Cone => qymcad_kernel_port::SurfaceKind::Cone,
            SurfaceKind::Sphere => qymcad_kernel_port::SurfaceKind::Sphere,
            SurfaceKind::Torus => qymcad_kernel_port::SurfaceKind::Torus,
            SurfaceKind::Free | SurfaceKind::Helix | SurfaceKind::Coil => qymcad_kernel_port::SurfaceKind::Free,
        }
    }
}

/// What one triangle of the mesh as given was found to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TriangleKind {
    /// Dropped while preparing the mesh: no area, its corners welded into one, or a repeat of another triangle.
    Dropped,
    /// In a region no surface was found for: it stays a triangle of the mesh.
    Mesh,
    /// In a region lying on a surface of this kind.
    On(SurfaceKind),
}

/// The count of regions of `kind` in `counts`.
#[must_use]
pub fn regions_of(counts: &KindCounts, kind: SurfaceKind) -> u32 {
    match kind {
        SurfaceKind::Plane => counts.plane,
        SurfaceKind::Cylinder => counts.cylinder,
        SurfaceKind::Cone => counts.cone,
        SurfaceKind::Sphere => counts.sphere,
        SurfaceKind::Torus => counts.torus,
        SurfaceKind::Free => counts.free,
        SurfaceKind::Helix => counts.helix,
        SurfaceKind::Coil => counts.coil,
    }
}

/// One more region of `kind`, or of none, in `counts`.
pub(crate) fn count_one(counts: &mut KindCounts, kind: Option<SurfaceKind>) {
    let slot = match kind {
        Some(SurfaceKind::Plane) => &mut counts.plane,
        Some(SurfaceKind::Cylinder) => &mut counts.cylinder,
        Some(SurfaceKind::Cone) => &mut counts.cone,
        Some(SurfaceKind::Sphere) => &mut counts.sphere,
        Some(SurfaceKind::Torus) => &mut counts.torus,
        Some(SurfaceKind::Free) => &mut counts.free,
        Some(SurfaceKind::Helix) => &mut counts.helix,
        Some(SurfaceKind::Coil) => &mut counts.coil,
        None => &mut counts.mesh,
    };
    *slot = slot.saturating_add(1);
}

/// What a mesh is found to be, for a person to see before a body is built: [`crate::classify`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Classification {
    /// One per triangle of the mesh as given, in its order.
    pub kinds: Vec<TriangleKind>,
    /// The regions of each kind.
    pub counts: KindCounts,
}

/// Whether a border of the mesh closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closure {
    /// It comes back where it began.
    Closed,
    /// It runs into a side three triangles share and stops there.
    Broken,
}

/// A border of the mesh: a hole, or the rim of an open sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct BorderLoop {
    /// Its corners in the order the border runs.
    pub points: Vec<Point3>,
    /// Whether it closes.
    pub closure: Closure,
}

/// What preparing the mesh found and did: what the renderer reads to draw open borders, instead of preparing the mesh
/// again itself.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct PreparedReport {
    /// Every border.
    pub holes: Vec<BorderLoop>,
    /// Triangles dropped: no area, two corners welded into one, a repeat of another, or flat and hanging loose.
    pub dropped: u32,
    /// Sides three or more triangles share. No neighbour is chosen across them: which two belong together is a
    /// question the mesh does not answer.
    pub non_manifold: u32,
    /// Triangles whose winding was turned to face out of the solid.
    pub flipped: u32,
    /// How far the triangles stand from the surface they were cut from - the chord deflection the mesh was made with,
    /// read off the mesh itself; zero for a mesh with no smooth curve (a box is its corners and its planes).
    pub deflection: Length,
}

/// The surface of a face.
#[derive(Clone, Debug, PartialEq)]
pub enum RecognisedSurface {
    /// A plane; its normal is the one the fit found (see [`SurfaceFace::facing`]).
    Plane(Plane),
    /// A cylinder.
    Cylinder(Cylinder),
    /// A cone.
    Cone(Cone),
    /// A sphere.
    Sphere(Sphere),
    /// A torus.
    Torus(Torus),
    /// A straight profile screwed about an axis.
    Helix(HelixFace),
    /// A round profile screwed about an axis.
    RoundHelix(RoundHelixFace),
    /// A round wire wound about an axis.
    Coil(CoilFace),
    /// A smooth wall known to the last pole.
    Spline(SurfaceSpline),
    /// A smooth wall the kernel fills from its own border and the samples.
    Free(FreeForm),
}

impl RecognisedSurface {
    /// The kind the person is told.
    #[must_use]
    pub fn kind(&self) -> SurfaceKind {
        match self {
            RecognisedSurface::Plane(_) => SurfaceKind::Plane,
            RecognisedSurface::Cylinder(_) => SurfaceKind::Cylinder,
            RecognisedSurface::Cone(_) => SurfaceKind::Cone,
            RecognisedSurface::Sphere(_) => SurfaceKind::Sphere,
            RecognisedSurface::Torus(_) => SurfaceKind::Torus,
            RecognisedSurface::Helix(_) | RecognisedSurface::RoundHelix(_) => SurfaceKind::Helix,
            RecognisedSurface::Coil(_) => SurfaceKind::Coil,
            RecognisedSurface::Spline(_) | RecognisedSurface::Free(_) => SurfaceKind::Free,
        }
    }
}

/// A sphere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sphere {
    /// The centre.
    pub centre: Point3,
    /// The radius.
    pub radius: Length,
}

/// A cone, from its tip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cone {
    /// The tip.
    pub apex: Point3,
    /// From the tip into the cone.
    pub axis: Unit3,
    /// The angle between the axis and the cone's line.
    pub half_angle: Angle,
}

/// A torus.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Torus {
    /// The centre.
    pub centre: Point3,
    /// Square to the torus's middle plane.
    pub axis: Unit3,
    /// The radius of the tube's centre line.
    pub major: Length,
    /// The radius of the tube.
    pub minor: Length,
}

/// A screw motion: a point at angle `t` from `reference`, turning right-handed about the axis, rises `rise * t` along
/// it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screw {
    /// The axis.
    pub axis: AxisLine,
    /// Square to the axis: where angles are counted from.
    pub reference: Unit3,
    /// Millimetres gained per radian, negative for a left-hand screw.
    pub rise: f64,
}

/// A span of angles, whole turns included.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AngleSpan {
    /// The least.
    pub from: Angle,
    /// The greatest.
    pub to: Angle,
}

/// A span of lengths.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LengthSpan {
    /// The least.
    pub from: Length,
    /// The greatest.
    pub to: Length,
}

/// A straight profile screwed about an axis: a point at distance `r` from the axis, height `z` and angle `t` lies on
/// it where `radial * r + axial * (z - rise * t) = offset`, with `t` taken some whole number of turns on. (`radial`,
/// `axial`) is the unit normal of the profile's line in the cut through the axis; its own normal points that way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HelixFace {
    /// The screw.
    pub screw: Screw,
    /// The profile normal's part away from the axis.
    pub radial: f64,
    /// The profile normal's part along the axis, positive.
    pub axial: f64,
    /// Where the profile's line stands.
    pub offset: Length,
    /// The angles the region's corners span: the face is trimmed within them.
    pub turn: AngleSpan,
    /// The distances from the axis the region's corners span.
    pub reach: LengthSpan,
}

/// A circle screwed about an axis: a point lies on it where, taken the whole turns that bring `z - rise * t` nearest
/// `height`, its distance from the axis and `z - rise * t` lie `round` from (`middle`, `height`). Its own normal
/// points away from the circle's middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoundHelixFace {
    /// The screw.
    pub screw: Screw,
    /// The circle's middle: its distance from the axis.
    pub middle: Length,
    /// The circle's middle: its height, less the rise.
    pub height: Length,
    /// The circle's radius.
    pub round: Length,
    /// The angles about the axis the region's corners span.
    pub turn: AngleSpan,
    /// The angles round the circle the region's corners span, taken about their mean so that a piece across the
    /// angle's jump stays one piece.
    pub circle: AngleSpan,
}

/// A round wire wound about an axis: the wire's middle runs `radius` from the axis at angle `t`, `lift + rise * t`
/// along it; the surface is every point `wire` from that line, its normal pointing away from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoilFace {
    /// The screw.
    pub screw: Screw,
    /// The distance of the wire's middle from the axis.
    pub radius: Length,
    /// The height of the wire's middle at angle zero.
    pub lift: Length,
    /// The wire's radius.
    pub wire: Length,
    /// The angles along the wire the region's corners span.
    pub turn: AngleSpan,
}

/// A smooth wall no surface was fitted to: the kernel fills the face's own border through the samples.
#[derive(Clone, Debug, PartialEq)]
pub struct FreeForm {
    /// The mean of the region's normals, pointing out; every triangle of it faces within a right angle of it.
    pub normal: Unit3,
    /// Points of the wall: the middles of its triangles, at most 400, evenly picked.
    pub samples: Vec<Point3>,
}

/// Whether the surface's own normal - a plane's, away from the axis or the centre on the rest, the fitted way on a
/// spline - points out of the body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Facing {
    /// It points out.
    Out,
    /// It points in: the face is the surface turned over (a hole's wall).
    In,
}

/// Which way a loop runs an edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// The way the edge's points run.
    Along,
    /// Against it.
    Against,
}

/// An edge as a loop of a face runs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EdgeUse {
    /// The edge, by its place in [`Recognition::edges`].
    pub edge: usize,
    /// Which way.
    pub way: Way,
}

/// A loop of edges bounding a face. The face lies on its left seen from outside: the outer loop turns
/// anticlockwise, a hole's clockwise.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FaceLoop {
    /// The edges in order.
    pub uses: Vec<EdgeUse>,
}

/// A face on a fitted surface.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceFace {
    /// The surface.
    pub surface: RecognisedSurface,
    /// Its loops.
    pub loops: Vec<FaceLoop>,
    /// A point of the region itself, the middle of its widest triangle: the face built on the region must hold it.
    /// The middle of all its triangles need not lie in the region at all - on a washer it stood in the hole of each
    /// flat ring, and the ring's face was refused.
    pub inside: Point3,
    /// Whether the surface's own normal points out of the body.
    pub facing: Facing,
    /// The area of the region's triangles, mm^2: what the face built on it should take of its surface.
    pub region_area: f64,
}

/// A region no surface was found for: its triangles go in as flat faces.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshPatch {
    /// The triangles, wound outward.
    pub triangles: Vec<Triangle3>,
}

/// A face of the recognised body, by region.
#[derive(Clone, Debug, PartialEq)]
pub enum RecognisedFace {
    /// A face on a fitted surface.
    Surface(Box<SurfaceFace>),
    /// Triangles of the mesh.
    Mesh(MeshPatch),
}

impl RecognisedFace {
    /// The kind of the surface; `None` for triangles of the mesh.
    #[must_use]
    pub fn kind(&self) -> Option<SurfaceKind> {
        match self {
            RecognisedFace::Surface(face) => Some(face.surface.kind()),
            RecognisedFace::Mesh(_) => None,
        }
    }
}

/// What lies across an edge from the face on its left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeSide {
    /// A face, by its place in [`Recognition::faces`].
    Face(usize),
    /// Nothing: the mesh is open there.
    Open,
}

/// Where an edge ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeEnds {
    /// It closes on itself: a washer's round edge.
    Closed,
    /// It runs between two corners, by their places in [`Recognition::vertices`].
    Between {
        /// Where it starts.
        start: usize,
        /// Where it ends.
        end: usize,
    },
}

/// How closely a curve laid through an edge's points must hold them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// Within four tolerances: the edge's points lie on both faces, and a looser curve smooths their zigzag.
    Loose,
    /// Within one: an edge of a screw surface, where a curve let off by four tolerances bowed away between its points
    /// (a thread's root is faces 0.11 mm wide along helices of 105 mm; held loosely they took 89 to 105 % of their
    /// area, held closely 99.8 to 100.6 %).
    Close,
}

/// An ellipse: what a plane cuts a cylinder in at a slant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeEllipse {
    /// The centre.
    pub centre: Point3,
    /// Square to its plane.
    pub normal: Unit3,
    /// The direction of the major half-axis.
    pub major_direction: Unit3,
    /// The major half-axis.
    pub major: Length,
    /// The minor half-axis.
    pub minor: Length,
}

/// The curve an edge runs along.
#[derive(Clone, Debug, PartialEq)]
pub enum EdgeCurve {
    /// A straight line, its direction the way the edge's points run.
    Line(AxisLine),
    /// A circle.
    Circle(Circle3),
    /// An ellipse.
    Ellipse(EdgeEllipse),
    /// Straight between its points: the edge beside a region left as mesh, cut at the mesh's own corners, or an edge
    /// of a fitted wall, which runs through its points as they are.
    Polyline,
    /// A smooth curve through its points, held as said.
    Through(Hold),
}

/// An edge between two faces.
#[derive(Clone, Debug, PartialEq)]
pub struct RecognisedEdge {
    /// The face on the left of the edge as its points run, seen from outside the solid.
    pub left: usize,
    /// What lies on its right.
    pub right: EdgeSide,
    /// Where it ends.
    pub ends: EdgeEnds,
    /// The curve.
    pub curve: EdgeCurve,
    /// The points it runs through, in order; where it has ends, the first and the last are theirs.
    pub points: Vec<Point3>,
}

/// A mesh recognised: [`crate::recognise`].
#[derive(Clone, Debug, PartialEq)]
pub struct Recognition {
    /// One face per region.
    pub faces: Vec<RecognisedFace>,
    /// The edges between them.
    pub edges: Vec<RecognisedEdge>,
    /// The corners of the solid, placed on every surface meeting there.
    pub vertices: Vec<Point3>,
    /// What preparing the mesh found.
    pub prepared: PreparedReport,
    /// Border walks cut short on a side that three triangles share, where the loop of a face could not be followed
    /// round: each leaves its face with an open loop the kernel will refuse.
    pub broken_walks: u32,
}

impl Recognition {
    /// THE FACES OF EACH KIND the recognition holds after its rounds, and the triangles of the regions left as mesh:
    /// what the kernel builds from it ([`qymcad_kernel_port::KernelSession::recognised_kinds`]).
    #[must_use]
    pub fn kinds(&self) -> RecognisedKinds {
        let mut counts = KindCounts::default();
        let mut mesh_triangles: u32 = 0;
        for face in &self.faces {
            count_one(&mut counts, face.kind());
            if let RecognisedFace::Mesh(patch) = face {
                mesh_triangles =
                    mesh_triangles.saturating_add(u32::try_from(patch.triangles.len()).unwrap_or(u32::MAX));
            }
        }
        RecognisedKinds { counts, mesh_triangles }
    }
}

/// What building one face came to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FaceBuild {
    /// The face was built and took this much of its surface, mm^2.
    Built {
        /// The area, mm^2.
        area: f64,
    },
    /// No face was built.
    Failed,
}

/// What a trial of one face found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaceTried {
    /// Whether it was built, and how much it took.
    pub build: FaceBuild,
    /// Its sides no other face met in the sewing.
    pub unsewn: u32,
}

/// What a trial of a recognition's faces found, one record per face of [`Recognition::faces`], in order.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct FaceTrialReport {
    /// By face.
    pub faces: Vec<FaceTried>,
}

impl FaceTrialReport {
    /// Every side no second face met, over all faces.
    #[must_use]
    pub fn unsewn(&self) -> u64 {
        self.faces.iter().map(|face| u64::from(face.unsewn)).sum()
    }
}

/// The classification of every triangle of a mesh of `count` triangles from its regions.
pub(crate) fn classification(count: usize, prepared: &Prepared, partition: &Partition) -> Classification {
    let mut kinds = vec![TriangleKind::Dropped; count];
    let mut counts = KindCounts::default();
    for region in partition.ids() {
        let kind = partition.surface(region).map(Surface::kind);
        count_one(&mut counts, kind);
        let shown = kind.map_or(TriangleKind::Mesh, TriangleKind::On);
        for &t in partition.tris(region) {
            if let Some(slot) = prepared.origin.get(t).and_then(|&o| kinds.get_mut(o)) {
                *slot = shown;
            }
        }
    }
    Classification { kinds, counts }
}
