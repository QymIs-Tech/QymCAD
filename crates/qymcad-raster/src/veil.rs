//! A CLOSED MESH LAID OVER THE VIEW AS A VEIL the model reads through, with the lines of its outline: the one way a
//! shape becomes a veil - the box of a stock ([`crate::box_veil`]), a round bar. The one job owned here: a mesh made a
//! veil.

use std::sync::Arc;

use qymcad_math::{Placement, Point3};
use qymcad_mesh::{Mesh, Triangle3};

use crate::{Dash, OverDepth, Overlay, Space, Stroke, VeilLook};

/// `mesh` LAID OVER THE VIEW in the frame `stands`: its triangles a veil hidden where the model stands in front - those
/// facing the eye, as every fill lays them - and the lines `outline`, points of that frame, over them. A click passes
/// through it.
#[must_use]
pub fn mesh_veil(mesh: &Mesh, stands: Placement, outline: &[Vec<Point3>], look: VeilLook) -> Vec<Overlay> {
    let triangles: Arc<[Triangle3]> = mesh.placed_triangles().map(|triangle| triangle.moved(stands)).collect();
    let stroke = Stroke { width: look.width, dash: Dash::Solid, depth: OverDepth::Hidden };
    let fill = Overlay::Triangles {
        space: Space::World,
        triangles,
        role: look.fill,
        cover: look.cover,
        depth: OverDepth::Hidden,
    };
    let lines = outline.iter().map(|points| Overlay::Lines {
        space: Space::World,
        points: points.iter().map(|point| stands.point(*point)).collect(),
        role: look.outline,
        stroke,
    });
    std::iter::once(fill).chain(lines).collect()
}
