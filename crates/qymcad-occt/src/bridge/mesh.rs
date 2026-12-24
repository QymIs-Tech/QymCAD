//! Triangles in and out: a shape tessellated, the edges of a shape with all the kernel knows of them, and a mesh made a
//! body of its flat faces. The result objects are read through their views, copied out and freed here. Wraps the
//! entries of `mesh.cpp` and `mesh_strays.cpp`.

#![expect(
    unsafe_code,
    reason = "the mesh entries of `crate::ffi`, and the reading of the views of the result objects they hand out, \
              which stay alive until this module frees them"
)]

use core::ptr::{self, NonNull};

use qymcad_kernel_port::{GeomQuality, Junction, Lean, MeshStep};
use qymcad_math::{Length, Point3, Unit3};
use qymcad_mesh::{EdgeCircle, EdgeShape, Mesh, Triangle, VertexIndex};

use crate::ffi::{
    Code, QymCurveShape, QymEdgeRow, QymEdges, QymEdgesView, QymFromMeshAsk, QymJunction, QymMesh, QymMeshFace,
    QymMeshView, QymPoint3, QymSlice, QymStatus, QymStraysAsk, QymTessellateAsk, QymTriangle, QymTrianglesHeld,
    QymVec3, qym_build_from_mesh, qym_edges_free, qym_edges_list, qym_edges_view, qym_mesh_free, qym_mesh_strays,
    qym_mesh_tessellate, qym_mesh_view,
};

use super::handles::shape_out;
use super::status::{Refused, check};
use super::{Context, Label, Shape, point_of, point_record, unit_of};

/// A face of a tessellation: its label and its run of triangles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TessFace {
    /// Its label.
    pub(crate) label: Label,
    /// The first of its triangles.
    pub(crate) first: u32,
    /// How many.
    pub(crate) count: u32,
}

/// A shape triangulated, copied out of the bridge.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Tessellation {
    /// The vertices.
    pub(crate) vertices: Vec<Point3>,
    /// The normal of the surface at every vertex, where it has one.
    pub(crate) normals: Vec<Option<Unit3>>,
    /// The triangles, wound outward.
    pub(crate) triangles: Vec<Triangle>,
    /// The faces, in the order of the shape's unique faces; a face that got no triangle has none in its run.
    pub(crate) faces: Vec<TessFace>,
}

/// One edge of a shape.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct EdgeRow {
    /// Its label.
    pub(crate) label: Label,
    /// Its first point.
    pub(crate) start: Point3,
    /// Its last point.
    pub(crate) end: Point3,
    /// The point at half its length.
    pub(crate) middle: Point3,
    /// Its direction at the middle; `None` for an edge whose curve OCCT could not sample (an offset curve whose
    /// basis starts degenerate throws when a point of it is asked for): it is listed with no points and no way.
    pub(crate) tangent: Option<Unit3>,
    /// Circle or not.
    pub(crate) shape: EdgeShape,
    /// The normal of a face beside it at its middle.
    pub(crate) face_normal: Option<Unit3>,
    /// Whether its two faces meet smoothly.
    pub(crate) junction: Junction,
    /// Its vertex at the start, by place in [`EdgeList::vertices`].
    pub(crate) start_vertex: Option<u32>,
    /// Its vertex at the end.
    pub(crate) end_vertex: Option<u32>,
    /// Its curve laid as points.
    pub(crate) polyline: Vec<Point3>,
    /// The faces on its sides as the shape holds them now, each once: two, one for a seam, none for an edge whose
    /// faces could not be asked.
    pub(crate) faces: Vec<Label>,
}

/// The edges of a shape and its vertices.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct EdgeList {
    /// The edges; degenerate edges are not listed.
    pub(crate) edges: Vec<EdgeRow>,
    /// The vertices.
    pub(crate) vertices: Vec<Point3>,
}

/// A tessellation the bridge handed out, freed on drop.
struct MeshGuard {
    /// The tessellation.
    ptr: NonNull<QymMesh>,
}

impl Drop for MeshGuard {
    fn drop(&mut self) {
        // SAFETY: the tessellation was handed out by `qym_mesh_tessellate` and is owned by this guard alone.
        let _freed: QymStatus = unsafe { qym_mesh_free(self.ptr.as_ptr()) };
    }
}

/// An edge listing the bridge handed out, freed on drop.
struct EdgesGuard {
    /// The listing.
    ptr: NonNull<QymEdges>,
}

impl Drop for EdgesGuard {
    fn drop(&mut self) {
        // SAFETY: the listing was handed out by `qym_edges_list` and is owned by this guard alone.
        let _freed: QymStatus = unsafe { qym_edges_free(self.ptr.as_ptr()) };
    }
}

/// The items of a slice of a view, copied out.
///
/// # Safety
///
/// `slice` was written by the C++ side into the view of a result object that stays alive and unchanged until this
/// returns.
unsafe fn copied<T: Copy>(slice: QymSlice<T>, step: &'static str) -> Result<Vec<T>, Refused> {
    // SAFETY: the caller's promise: the object the view belongs to lives while the items are copied.
    let items = unsafe { slice.read() };
    items.map(<[T]>::to_vec).ok_or_else(|| Refused::fault(step, "a view holds items behind a broken pointer"))
}

/// What a tessellation, or a copy, does with the triangles a shape holds already. A copy lets them go or keeps them
/// all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrianglesHeld {
    /// They are let go and laid anew at the step asked; a flat face bounded by straight edges keeps its own.
    Dropped,
    /// They are kept: the shape is a rigid copy of a body drawn before, and carries the triangles of that drawing.
    Carried,
}

impl TrianglesHeld {
    /// The choice as the bridge takes it.
    pub(super) fn code(self) -> Code<QymTrianglesHeld> {
        Code::of(match self {
            TrianglesHeld::Dropped => QymTrianglesHeld::Dropped,
            TrianglesHeld::Carried => QymTrianglesHeld::Carried,
        })
    }
}

/// The step of a tessellation, and what becomes of the triangles held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Laying {
    /// The step.
    pub(crate) step: MeshStep,
    /// The triangles held already.
    pub(crate) held: TrianglesHeld,
}

impl Laying {
    /// Every face laid anew at `step`.
    pub(crate) fn anew(step: MeshStep) -> Laying {
        Laying { step, held: TrianglesHeld::Dropped }
    }
}

/// `shape` triangulated as `laying` asks: within its deflection of the faces, its angle between neighbouring normals.
pub(crate) fn tessellate(cx: &Context, shape: &Shape, laying: Laying) -> Result<Tessellation, Refused> {
    let Laying { step: mesh, held } = laying;
    let step = "mesh/tessellate";
    // a face the asked angle leaves without triangles is tried at the angle of the ordinary quality
    let ask = QymTessellateAsk {
        shape: shape.ptr(),
        deflection: mesh.deflection.mm,
        angle: mesh.angle.to_radians(),
        fallback: GeomQuality::Normal.angle().to_radians(),
        held: held.code(),
    };
    let mut out: *mut QymMesh = ptr::null_mut();
    // SAFETY: the request and the shape it points to live for the call; `out` is a local the entry writes once.
    let status = unsafe { qym_mesh_tessellate(cx.record(), &raw const ask, &raw mut out) };
    check(&status, step)?;
    let guard =
        NonNull::new(out).map(|ptr| MeshGuard { ptr }).ok_or_else(|| Refused::fault(step, "Ok with no mesh"))?;
    let mut view = QymMeshView {
        vertices: QymSlice { ptr: ptr::null(), len: 0 },
        normals: QymSlice { ptr: ptr::null(), len: 0 },
        triangles: QymSlice { ptr: ptr::null(), len: 0 },
        faces: QymSlice { ptr: ptr::null(), len: 0 },
        faces_unmeshed: 0,
    };
    // SAFETY: the tessellation is alive while `guard` lives; the view is a local.
    let status = unsafe { qym_mesh_view(guard.ptr.as_ptr().cast_const(), &raw mut view) };
    check(&status, step)?;
    // SAFETY: the view belongs to the tessellation `guard` keeps alive until the end of this function.
    let (vertices, normals, triangles, faces) = unsafe {
        (
            copied::<QymPoint3>(view.vertices, step)?,
            copied::<QymVec3>(view.normals, step)?,
            copied::<QymTriangle>(view.triangles, step)?,
            copied::<QymMeshFace>(view.faces, step)?,
        )
    };
    drop(guard);
    let faces = faces
        .into_iter()
        .map(|f| {
            let label = Label::of(f.label).ok_or_else(|| Refused::fault(step, "a face label of no code"))?;
            Ok(TessFace { label, first: f.first, count: f.count })
        })
        .collect::<Result<Vec<_>, Refused>>()?;
    Ok(Tessellation {
        vertices: vertices.into_iter().map(point_of).collect(),
        normals: normals.into_iter().map(unit_of).collect(),
        triangles: triangles.into_iter().map(|t| Triangle { corners: t.corners.map(VertexIndex::new) }).collect(),
        faces,
    })
}

/// How far the triangles `shape` was given last ([`tessellate`]) stray from its faces, as the points they are measured
/// at see it; a point of a free face within `within` is told by an upper bound.
///
/// Refused as [`qymcad_kernel_port::RefusalReason::NotTessellated`] for a shape with a face left without triangles.
pub(crate) fn strays(cx: &Context, shape: &Shape, within: Length) -> Result<Length, Refused> {
    let ask = QymStraysAsk { shape: shape.ptr(), within: within.mm };
    let mut most = 0.0;
    // SAFETY: the request and the shape it points to live for the call; `most` is a local the entry writes.
    let status = unsafe { qym_mesh_strays(cx.record(), &raw const ask, &raw mut most) };
    check(&status, "mesh/strays")?;
    Ok(Length::mm(most))
}

/// The edges of `shape` with all the kernel knows of them.
pub(crate) fn edges(cx: &Context, shape: &Shape) -> Result<EdgeList, Refused> {
    let step = "mesh/edges";
    let mut out: *mut QymEdges = ptr::null_mut();
    // SAFETY: the context and the shape live for the call; `out` is a local the entry writes once.
    let status = unsafe { qym_edges_list(cx.record(), shape.ptr(), &raw mut out) };
    check(&status, step)?;
    let guard =
        NonNull::new(out).map(|ptr| EdgesGuard { ptr }).ok_or_else(|| Refused::fault(step, "Ok with no edges"))?;
    let mut view = QymEdgesView {
        edges: QymSlice { ptr: ptr::null(), len: 0 },
        points: QymSlice { ptr: ptr::null(), len: 0 },
        vertices: QymSlice { ptr: ptr::null(), len: 0 },
    };
    // SAFETY: the listing is alive while `guard` lives; the view is a local.
    let status = unsafe { qym_edges_view(guard.ptr.as_ptr().cast_const(), &raw mut view) };
    check(&status, step)?;
    // SAFETY: the view belongs to the listing `guard` keeps alive until the end of this function.
    let (rows, points, vertices) = unsafe {
        (
            copied::<QymEdgeRow>(view.edges, step)?,
            copied::<QymPoint3>(view.points, step)?,
            copied::<QymPoint3>(view.vertices, step)?,
        )
    };
    drop(guard);
    let edges = rows
        .into_iter()
        .filter_map(|row| edge_of(&row, &points, step).transpose())
        .collect::<Result<Vec<_>, Refused>>()?;
    Ok(EdgeList { edges, vertices: vertices.into_iter().map(point_of).collect() })
}

/// One edge row read; `None` for an edge whose curve gave no direction (a curve that throws when a point of it is
/// asked for, kept by the bridge with no line): it is not drawn and not picked, and the rest of the body is.
fn edge_of(row: &QymEdgeRow, points: &[QymPoint3], step: &'static str) -> Result<Option<EdgeRow>, Refused> {
    let label = Label::of(row.label).ok_or_else(|| Refused::fault(step, "an edge label of no code"))?;
    let tangent = unit_of(row.tangent);
    let shape = match row.circle.shape.get() {
        Some(QymCurveShape::Circular) => match unit_of(row.circle.axis) {
            Some(axis) => EdgeShape::Circular(EdgeCircle {
                centre: point_of(row.circle.centre),
                axis,
                radius: Length::mm(row.circle.radius),
            }),
            None => EdgeShape::Other,
        },
        Some(QymCurveShape::Other) => EdgeShape::Other,
        Some(QymCurveShape::Straight) => EdgeShape::Straight,
        None => return Err(Refused::fault(step, "a curve of no shape")),
    };
    let face_normal = row.face_normal.held().and_then(unit_of);
    let junction = match row.junction.get() {
        Some(QymJunction::Sharp) => Junction::Sharp { lean: None },
        Some(QymJunction::Convex) => Junction::Sharp { lean: Some(Lean::Convex) },
        Some(QymJunction::Concave) => Junction::Sharp { lean: Some(Lean::Concave) },
        Some(QymJunction::Smooth) => Junction::Smooth,
        Some(QymJunction::Seam) => Junction::Seam,
        None => return Err(Refused::fault(step, "a junction of no code")),
    };
    let first = usize::try_from(row.points_first).unwrap_or(usize::MAX);
    let count = usize::try_from(row.points_count).unwrap_or(0);
    let polyline = points
        .get(first..first.saturating_add(count))
        .ok_or_else(|| Refused::fault(step, "an edge's points run past the listing"))?
        .iter()
        .map(|p| point_of(*p))
        .collect();
    Ok(Some(EdgeRow {
        label,
        start: point_of(row.start),
        end: point_of(row.end),
        middle: point_of(row.middle),
        tangent,
        shape,
        face_normal,
        junction,
        start_vertex: row.start_vertex.held(),
        end_vertex: row.end_vertex.held(),
        polyline,
        // a side zeroed (a label of no kind) holds no face
        faces: [row.first_face, row.second_face].into_iter().filter_map(Label::of).collect(),
    }))
}

/// `mesh` made a body of its flat faces, sewn; a solid where it closes. Faces and edges are labelled Positional.
pub(crate) fn from_mesh(cx: &Context, mesh: &Mesh) -> Result<Shape, Refused> {
    let vertices: Vec<QymPoint3> = mesh.vertices().iter().map(|p| point_record(*p)).collect();
    let triangles: Vec<QymTriangle> =
        mesh.triangles().iter().map(|t| QymTriangle { corners: t.corners.map(VertexIndex::get) }).collect();
    let ask = QymFromMeshAsk { vertices: QymSlice::of(&vertices), triangles: QymSlice::of(&triangles) };
    shape_out("from-mesh/build", |out| {
        // SAFETY: the request and its lists live for the call; `out` points at a local the entry writes once.
        unsafe { qym_build_from_mesh(cx.record(), &raw const ask, out) }
    })
}
