//! Who touches whom in a mesh: the sides of triangles as keys, the triangles at every side and at every vertex. The
//! one place these neighbourhoods are built, shared by the faces, the normals, the simplification and the cage.

use std::collections::HashMap;

use crate::mesh::{Mesh, Triangle, TriangleIndex, VertexIndex};

/// A side between two vertices, from one to the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Side {
    pub(crate) from: VertexIndex,
    pub(crate) to: VertexIndex,
}

/// A side without its direction: the lower vertex place first. Two triangles sharing a side give the same key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct EdgeKey {
    pub(crate) low: VertexIndex,
    pub(crate) high: VertexIndex,
}

impl Side {
    /// The key of the side, whichever way it runs.
    pub(crate) fn key(self) -> EdgeKey {
        if self.from <= self.to {
            EdgeKey { low: self.from, high: self.to }
        } else {
            EdgeKey { low: self.to, high: self.from }
        }
    }
}

impl Triangle {
    /// The three sides, in winding order: first to second, second to third, third to first.
    pub(crate) fn sides(self) -> impl Iterator<Item = Side> {
        let [first, second, third] = self.corners;
        [Side { from: first, to: second }, Side { from: second, to: third }, Side { from: third, to: first }]
            .into_iter()
    }
}

/// The triangles at every side of a mesh.
pub(crate) fn side_triangles(mesh: &Mesh) -> HashMap<EdgeKey, Vec<TriangleIndex>> {
    let mut sides: HashMap<EdgeKey, Vec<TriangleIndex>> = HashMap::new();
    for at in mesh.triangle_indices() {
        for side in mesh.triangle_at(at).sides() {
            sides.entry(side.key()).or_default().push(at);
        }
    }
    sides
}

/// The triangles around every vertex, as ranges of one list (vertex `v` owns `list[start[v]..start[v + 1]]`).
pub(crate) struct VertexStar {
    start: Vec<usize>,
    list: Vec<TriangleIndex>,
}

impl VertexStar {
    /// The star of every vertex of `mesh`.
    pub(crate) fn of(mesh: &Mesh) -> VertexStar {
        let count = mesh.vertices().len();
        let mut start = vec![0_usize; count + 1];
        for t in mesh.triangles() {
            for corner in t.corners {
                start[corner.slot() + 1] += 1;
            }
        }
        let mut sum = 0;
        for slot in &mut start {
            sum += *slot;
            *slot = sum;
        }
        let mut fill = start.clone();
        let mut list = vec![TriangleIndex::new(0); start[count]];
        for at in mesh.triangle_indices() {
            for corner in mesh.triangle_at(at).corners {
                list[fill[corner.slot()]] = at;
                fill[corner.slot()] += 1;
            }
        }
        VertexStar { start, list }
    }

    /// The triangles around vertex `v`, each once per corner it has there.
    pub(crate) fn around(&self, v: VertexIndex) -> &[TriangleIndex] {
        let from = self.start.get(v.slot()).copied().unwrap_or(0);
        let to = self.start.get(v.slot() + 1).copied().unwrap_or(from);
        self.list.get(from..to).unwrap_or(&[])
    }
}
