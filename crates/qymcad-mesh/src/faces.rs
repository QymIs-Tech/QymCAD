//! Faces of a mesh: groups of triangles with their area-weighted normal, centroid and area, found by angle or given
//! by the kernel, and the outline of a face laid flat.

use std::collections::BTreeMap;

use qymcad_math::{Angle, Frame3, Point2, Point3, Unit3, Vec3};

use crate::mesh::{Mesh, MeshRefusal, Triangle3, TriangleIndex};
use crate::stitch::{Link, NodePair, chains};
use crate::topology::side_triangles;
use crate::weld::{Weld, weld_distance};
use qymcad_value::real;

/// A face of a mesh: a group of its triangles, with what they make together.
///
/// Made only by [`Mesh::face_of`] and [`Mesh::faces_by_angle`], so its triangles are places of the mesh it was made
/// from and its sums agree with them.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshFace {
    triangles: Vec<TriangleIndex>,
    normal: Option<Unit3>,
    centroid: Point3,
    area: f64,
}

/// The outline of a face laid flat in a frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    /// The closed loops of the border, as points of the frame's plane, the start not repeated.
    pub loops: Vec<Vec<Point2>>,
    /// How many walks along the border ended without closing (see [`Outline::loops`]); zero for a face of a closed
    /// body.
    pub open_chains: usize,
}

impl MeshFace {
    /// The triangles of the face.
    #[must_use]
    pub fn triangles(&self) -> &[TriangleIndex] {
        &self.triangles
    }

    /// The area-weighted mean of the triangles' normals; `None` when they cancel out (a whole cylinder, a sphere) or
    /// the face has no area.
    #[must_use]
    pub fn normal(&self) -> Option<Unit3> {
        self.normal
    }

    /// The area-weighted mean of the triangles' centroids; the plain mean of them for a face with no area.
    #[must_use]
    pub fn centroid(&self) -> Point3 {
        self.centroid
    }

    /// The area, mm^2.
    #[must_use]
    pub fn area(&self) -> f64 {
        self.area
    }
}

impl Mesh {
    /// The face of the given triangles (the kernel's grouping of its own faces).
    ///
    /// # Errors
    ///
    /// [`MeshRefusal::EmptyFace`] for no triangles; [`MeshRefusal::TriangleOutOfRange`] for a triangle the mesh does
    /// not have.
    pub fn face_of(&self, triangles: Vec<TriangleIndex>) -> Result<MeshFace, MeshRefusal> {
        if triangles.is_empty() {
            return Err(MeshRefusal::EmptyFace);
        }
        if let Some(bad) = triangles.iter().find(|t| t.slot() >= self.triangles().len()) {
            return Err(MeshRefusal::TriangleOutOfRange { triangle: bad.get(), triangles: self.triangles().len() });
        }
        Ok(self.face_from(triangles))
    }

    /// The faces found by growing regions over shared sides: a triangle joins the region of a neighbour when its
    /// normal turns from the region's first triangle by no more than `within`. Largest face first.
    ///
    /// A triangle with no area turns no way: it joins the first region that reaches it and never starts one, so a
    /// sliver of a mesh file is neither a face of its own nor a hole in its neighbour's.
    #[must_use]
    pub fn faces_by_angle(&self, within: Angle) -> Vec<MeshFace> {
        let sides = side_triangles(self);
        let normals: Vec<Option<Unit3>> = self.placed_triangles().map(|t| t.facet().normal).collect();
        let cos = within.cos();
        let mut taken = vec![false; normals.len()];
        let mut faces = Vec::new();
        for seed in self.triangle_indices() {
            let Some(first) = normals[seed.slot()] else { continue };
            if taken[seed.slot()] {
                continue;
            }
            taken[seed.slot()] = true;
            let mut stack = vec![seed];
            let mut members = Vec::new();
            while let Some(at) = stack.pop() {
                members.push(at);
                for side in self.triangle_at(at).sides() {
                    for &next in sides.get(&side.key()).map_or(&[][..], Vec::as_slice) {
                        let joins = normals[next.slot()].is_none_or(|n| n.get().dot(first.get()) >= cos);
                        if !taken[next.slot()] && joins {
                            taken[next.slot()] = true;
                            stack.push(next);
                        }
                    }
                }
            }
            members.sort_unstable();
            faces.push(self.face_from(members));
        }
        faces.sort_by(|a, b| b.area.total_cmp(&a.area));
        faces
    }

    /// The border of `face` (the sides only one of its triangles has) stitched into loops and laid flat in `frame`.
    ///
    /// Sides are counted between welded corners, so a face of a mesh file whose triangles each carry their own
    /// corners still has only its true border. Welding is done in space, before the outline is laid flat, so two
    /// corners one above the other stay apart.
    ///
    /// # Errors
    ///
    /// [`MeshRefusal::TriangleOutOfRange`] when the face holds a triangle this mesh does not have (a face of another
    /// mesh).
    pub fn face_outline(&self, face: &MeshFace, frame: Frame3) -> Result<Outline, MeshRefusal> {
        let mut weld = Weld::new(weld_distance(self.bounds()));
        let mut count: BTreeMap<NodePair, usize> = BTreeMap::new();
        let mut order = Vec::new();
        for &at in &face.triangles {
            let placed = self
                .placed(at)
                .ok_or(MeshRefusal::TriangleOutOfRange { triangle: at.get(), triangles: self.triangles().len() })?;
            let nodes = placed.corners.map(|p| weld.node(p));
            for (k, &from) in nodes.iter().enumerate() {
                let to = nodes[(k + 1) % 3];
                let link = Link { from, to };
                let seen = count.entry(link.pair()).or_insert(0);
                if *seen == 0 {
                    order.push(link);
                }
                *seen += 1;
            }
        }
        let border: Vec<Link> = order.into_iter().filter(|l| count.get(&l.pair()) == Some(&1)).collect();
        let found = chains(&border, weld.points().len());
        let points = weld.points();
        let loops =
            found.closed.iter().map(|chain| chain.iter().map(|&n| frame.project(points[n])).collect()).collect();
        Ok(Outline { loops, open_chains: found.open })
    }

    /// The face of triangles known to be places of this mesh.
    pub(crate) fn face_from(&self, triangles: Vec<TriangleIndex>) -> MeshFace {
        let mut doubled = Vec3::ZERO;
        let mut weighted = Vec3::ZERO;
        let mut plain = Vec3::ZERO;
        let mut area = 0.0;
        for &at in &triangles {
            let placed: Triangle3 = self.place(self.triangle_at(at));
            let facet = placed.facet();
            doubled += placed.area_vector();
            weighted += facet.centroid.to_vec() * facet.area;
            plain += facet.centroid.to_vec();
            area += facet.area;
        }
        let centroid = if area > 0.0 {
            Point3::from_vec(weighted * (1.0 / area))
        } else {
            Point3::from_vec(plain * (1.0 / real(triangles.len().max(1))))
        };
        let normal = doubled.unit();
        MeshFace { triangles, normal, centroid, area }
    }
}
