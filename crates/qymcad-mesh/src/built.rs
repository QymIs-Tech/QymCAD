//! What the kernel hands back for a body: its mesh, its faces as groups of triangles and its edges, each carrying a
//! name of the kernel's choosing.
//!
//! The name is a type parameter: this crate knows no document and no naming, and a face or an edge is matched to the
//! person's picks by the kernel's names alone. Derived data: never stored, made again by a rebuild.

use qymcad_math::{Affine3, AxisLine, Length, Plane, Point3, Unit3, tol};

use crate::faces::MeshFace;
use crate::mesh::{Mesh, MeshRefusal, Triangle3, TriangleIndex};
use crate::shelf::MeshShelf;
use crate::transform::NormalMap;

/// A face as the kernel gives it: its name and the triangles laid for it.
#[derive(Clone, Debug, PartialEq)]
pub struct FaceTriangles<T> {
    /// The kernel's name of the face.
    pub name: T,
    /// The triangles of the face.
    pub triangles: Vec<TriangleIndex>,
}

/// A face of a [`Built`] body: its name and what its triangles make.
#[derive(Clone, Debug, PartialEq)]
pub struct NamedFace<T> {
    /// The kernel's name of the face.
    pub name: T,
    /// The face.
    pub face: MeshFace,
}

/// The circle a circular edge lies on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeCircle {
    /// The centre: where an axis connector or a datum on the rim of a hole anchors, rather than on the rim.
    pub centre: Point3,
    /// The normal of the circle's plane.
    pub axis: Unit3,
    /// The radius.
    pub radius: Length,
}

/// The shape of an edge as far as anchoring needs it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EdgeShape {
    /// A circle or an arc of one.
    Circular(EdgeCircle),
    /// A line: anchored at its middle along it, and an axis a pick takes.
    Straight,
    /// A spline or any other curve: anchored at its middle along its tangent.
    Other,
}

/// An edge of a body.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshEdge<T> {
    /// The kernel's name of the edge.
    pub name: T,
    /// The first point of the edge: where a vertex connector at its start anchors.
    pub start: Point3,
    /// The last point of the edge.
    pub end: Point3,
    /// The middle of the edge by length.
    pub middle: Point3,
    /// The direction of the edge at its middle.
    pub tangent: Unit3,
    /// Circle or not.
    pub shape: EdgeShape,
    /// The normal of a face at the edge's middle: the second axis of a connector on the edge, so its roll comes from
    /// the part and not from how the part happens to lie in the world. `None` for an edge with no face or a face
    /// with no normal there.
    pub face_normal: Option<Unit3>,
}

impl<T> MeshEdge<T> {
    /// The axis the edge gives a connector: the circle's centre and axis for a circular edge, its middle and tangent
    /// otherwise.
    #[must_use]
    pub fn axis(&self) -> AxisLine {
        match self.shape {
            EdgeShape::Circular(circle) => AxisLine { origin: circle.centre, direction: circle.axis },
            EdgeShape::Straight | EdgeShape::Other => AxisLine { origin: self.middle, direction: self.tangent },
        }
    }

    /// True for a circle or an arc.
    #[must_use]
    pub fn is_circular(&self) -> bool {
        matches!(self.shape, EdgeShape::Circular(_))
    }

    /// True for a line: an axis a pick takes too, laid through its two ends.
    #[must_use]
    pub fn is_straight(&self) -> bool {
        self.shape == EdgeShape::Straight
    }
}

impl<T: Clone> MeshEdge<T> {
    /// The edge moved by `by`. A circle stays a circle when the map keeps it round (the images of two square
    /// radii are square and of one length within [`tol::SAME_POINT`]); otherwise it became an ellipse and is
    /// [`EdgeShape::Other`].
    ///
    /// # Errors
    ///
    /// [`MeshRefusal::MapSingular`] when the map flattens space or holds a value that is not finite.
    pub fn transformed(&self, by: Affine3) -> Result<MeshEdge<T>, MeshRefusal> {
        let map = NormalMap::of(by.linear)?;
        let tangent = by.linear.apply(self.tangent.get()).unit().ok_or(MeshRefusal::MapSingular)?;
        let shape = match self.shape {
            EdgeShape::Circular(circle) => moved_circle(circle, by, &map),
            EdgeShape::Straight => EdgeShape::Straight,
            EdgeShape::Other => EdgeShape::Other,
        };
        Ok(MeshEdge {
            name: self.name.clone(),
            start: by.point(self.start),
            end: by.point(self.end),
            middle: by.point(self.middle),
            tangent,
            shape,
            face_normal: self.face_normal.and_then(|n| map.normal(n)),
        })
    }
}

fn moved_circle(circle: EdgeCircle, by: Affine3, map: &NormalMap) -> EdgeShape {
    let across = circle.axis.any_perpendicular();
    let other = circle.axis.get().cross(across.get());
    let first = by.linear.apply(across.get()) * circle.radius.mm;
    let second = by.linear.apply(other) * circle.radius.mm;
    let round = (first.length() - second.length()).abs() <= tol::SAME_POINT.mm
        && first.dot(second).abs() <= tol::SAME_POINT.mm * first.length().max(second.length());
    let centre = by.point(circle.centre);
    match map.normal(circle.axis) {
        Some(axis) if round => EdgeShape::Circular(EdgeCircle { centre, axis, radius: Length::mm(first.length()) }),
        Some(_) | None => EdgeShape::Other,
    }
}

/// A body's mesh with its faces and edges. Made only by [`Built::new`], which checks every face against the mesh.
#[derive(Clone, Debug, PartialEq)]
pub struct Built<T> {
    mesh: Mesh,
    faces: Vec<NamedFace<T>>,
    edges: Vec<MeshEdge<T>>,
}

impl<T> Built<T> {
    /// The body with the mesh `meshes` holds in place of its own equal one.
    pub(crate) fn with_mesh_of(self, meshes: &mut MeshShelf) -> Built<T> {
        Built { mesh: meshes.one_of(self.mesh), ..self }
    }

    /// The body of `mesh`, its faces made from the kernel's triangle groups.
    ///
    /// # Errors
    ///
    /// [`MeshRefusal::EmptyFace`] or [`MeshRefusal::TriangleOutOfRange`] for the first face that does not fit the
    /// mesh.
    pub fn new(mesh: Mesh, faces: Vec<FaceTriangles<T>>, edges: Vec<MeshEdge<T>>) -> Result<Built<T>, MeshRefusal> {
        let faces = faces
            .into_iter()
            .map(|f| mesh.face_of(f.triangles).map(|face| NamedFace { name: f.name, face }))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Built { mesh, faces, edges })
    }

    /// The mesh.
    #[must_use]
    pub fn mesh(&self) -> &Mesh {
        &self.mesh
    }

    /// The faces.
    #[must_use]
    pub fn faces(&self) -> &[NamedFace<T>] {
        &self.faces
    }

    /// The edges.
    #[must_use]
    pub fn edges(&self) -> &[MeshEdge<T>] {
        &self.edges
    }

    /// THE EDGE NAMED `name`: the one lookup of an edge by its name. `None` for a name no edge bears.
    #[must_use]
    pub fn edge_named(&self, name: &T) -> Option<&MeshEdge<T>>
    where
        T: PartialEq,
    {
        self.edges.iter().find(|edge| edge.name == *name)
    }

    /// THE CORNERS OF THE TRIANGLES OF THE FACES NAMED `name`, as built: the one walk the box, the span along an axis,
    /// the fitted sphere and the points in the world of a named face are read off. Empty for a name no face holds.
    pub fn face_corners<'a>(&'a self, name: &'a T) -> impl Iterator<Item = Point3> + 'a
    where
        T: PartialEq,
    {
        self.face_triangles(name).flat_map(|t| t.corners)
    }

    /// THE TRIANGLES OF THE FACES NAMED `name`, placed as built: what a fill of a named face is laid of, and the walk
    /// [`Built::face_corners`] reads. Empty for a name no face holds.
    pub fn face_triangles<'a>(&'a self, name: &'a T) -> impl Iterator<Item = Triangle3> + 'a
    where
        T: PartialEq,
    {
        self.faces
            .iter()
            .filter(move |face| face.name == *name)
            .flat_map(|face| face.face.triangles().iter())
            .filter_map(|t| self.mesh.placed(*t))
    }

    /// THE PLACE OF A FLAT FACE named `name`, in the frame of the body: its centre (the area-weighted centre of its
    /// triangles) and its outward normal - the one place a sketch is seated on a face from, a hole drilled from, and
    /// the outline of a face of a copy laid in. `None` for a name no face holds, or a face with no normal.
    #[must_use]
    pub fn face_plane(&self, name: &T) -> Option<Plane>
    where
        T: PartialEq,
    {
        let named = self.faces.iter().find(|face| face.name == *name)?;
        named.face.normal().map(|normal| Plane { origin: named.face.centroid(), normal })
    }

    /// The body taken apart: mesh, faces, edges.
    #[must_use]
    pub fn into_parts(self) -> BuiltParts<T> {
        BuiltParts { mesh: self.mesh, faces: self.faces, edges: self.edges }
    }
}

/// The parts of a [`Built`] body, taken apart by [`Built::into_parts`].
#[derive(Clone, Debug, PartialEq)]
pub struct BuiltParts<T> {
    /// The mesh.
    pub mesh: Mesh,
    /// The faces.
    pub faces: Vec<NamedFace<T>>,
    /// The edges.
    pub edges: Vec<MeshEdge<T>>,
}

impl<T: Clone> Built<T> {
    /// The body moved by `by`: the mesh as [`Mesh::transformed`] moves it, every face made again from its triangles
    /// (so its area, normal and centroid follow any scale or mirror), every edge as [`MeshEdge::transformed`] moves
    /// it.
    ///
    /// # Errors
    ///
    /// As [`Mesh::transformed`].
    pub fn transformed(&self, by: Affine3) -> Result<Built<T>, MeshRefusal> {
        if by == Affine3::IDENTITY {
            return Ok(self.clone());
        }
        let mesh = self.mesh.transformed(by)?;
        let faces = self
            .faces
            .iter()
            .map(|f| NamedFace { name: f.name.clone(), face: mesh.face_from(f.face.triangles().to_vec()) })
            .collect();
        let edges = self.edges.iter().map(|e| e.transformed(by)).collect::<Result<Vec<_>, _>>()?;
        Ok(Built { mesh, faces, edges })
    }
}
