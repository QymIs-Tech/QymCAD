//! Triangle meshes: what the kernel hands back for a body, what a mesh file brings in, and what the screen draws.
//!
//! - [`Mesh`]: vertices, [`Triangle`]s that index them and the surface's own normals. Private fields and one
//!   constructor, [`Mesh::new`], that refuses an index out of range or a coordinate that is not finite, so no later
//!   reading of a mesh can panic or meet NaN. Deserialisation goes through the same check.
//! - [`Mesh::volume`], [`Mesh::bounds`], [`Mesh::corner_normals`], [`Mesh::vertex_normals`],
//!   [`Mesh::faces_by_angle`], [`Mesh::face_of`], [`Mesh::face_outline`]: what is read off a mesh.
//! - [`Mesh::transformed`]: the one move of a mesh by an [`qymcad_math::Affine3`]; a mirror turns the winding over,
//!   so the triangles still face out of the body.
//! - [`Built`], [`MeshFace`], [`MeshEdge`]: a body's mesh with its faces and edges, each carrying a name of the
//!   kernel's choosing (a type parameter, so this crate knows nothing of the naming).
//! - [`triangulate`]: the one triangulation of a polygon with holes (section caps, profiles, polygons of mesh
//!   files); [`flatten`] lays a polygon in space onto its own plane first.
//! - [`Mesh::section`]: the cap of a plane section, from the mesh alone.
//! - [`Mesh::halves`]: a mesh cut by a plane into two meshes, each closed at the cut.
//! - [`Mesh::simplified`]: fewer triangles within a deviation.
//! - [`Mesh::of_heights`]: a field of heights over a bottom as a closed mesh, what is left of a block cut from above.
//! - [`Mesh::walls_lit`]: the steps of such a field lit as the outline they stand for.
//! - [`Mesh::turned`]: a body turned about Z from its outline as a closed mesh, a cutter drawn with no kernel.
//! - [`cylinders::analyse`]: what a cylindrical face or a rim says: radius, hole or shaft, which way it runs.
//! - [`Bvh`]: the one hierarchy of boxes, walked by a ray, by a reach and for the highest.
//! - [`MeshShelf`]: one copy of equal meshes, shared by every place a part stands at.
//! - [`Weld`], [`weld_distance`]: the one weld of points in space within a distance.
//! - [`subdiv`]: the subdivision cage and its Bezier patches, which the kernel builds smooth shells from.

mod borders;
mod built;
mod bvh;
mod faces;
mod halves;
mod heights;
mod lit;
mod mesh;
mod section;
mod shading;
mod shelf;
mod simplify;
mod stitch;
mod topology;
mod transform;
mod triangulate;
mod turned;
mod weld;

pub mod cylinders;
pub mod subdiv;

pub use borders::BorderRun;
pub use built::{Built, BuiltParts, EdgeCircle, EdgeShape, FaceTriangles, MeshEdge, NamedFace};
pub use bvh::{Bvh, HighestAsk, Line, Straightened, Visited, entry, span_of};
pub use faces::{MeshFace, Outline};
pub use halves::{HalvesTogether, MeshHalves, MeshSplitRefusal};
pub use heights::{Floors, HeightField};
pub use lit::HeightsAbout;
pub use mesh::{Facet, Mesh, MeshIdentity, MeshRefusal, Triangle, Triangle3, TriangleIndex, VertexIndex};
pub use section::{CapRegion, SectionCap};
pub use shelf::MeshShelf;
pub use simplify::Simplifying;
pub use triangulate::{
    Corner2, Ring, RingCorner, Triangle2, TriangulateRefusal, flatten, triangulate, triangulate_every_corner,
};
pub use weld::{Weld, weld_distance};
