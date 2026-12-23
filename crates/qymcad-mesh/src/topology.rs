//! Who touches whom in a mesh: the sides of triangles as keys, the triangles at every side and at every vertex. The
//! one place these neighbourhoods are built, shared by the faces, the normals, the simplification and the cage.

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

/// A side of a triangle, and which of the sides of the mesh it is: `slot` counts three for a triangle, in the order of
/// [`Triangle::sides`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct OnSide {
    key: EdgeKey,
    slot: u32,
}

/// The triangles at every side of a mesh, as ranges of one sorted list: a map with a list of its own at every side took
/// most of the cutting of a mesh of a million triangles into faces.
pub(crate) struct SideTriangles {
    /// Every side of every triangle, the ones of one key together.
    list: Vec<OnSide>,
    /// For each side of each triangle, the place in `list` where the sides of its key start.
    first: Vec<u32>,
}

/// The sides a triangle has.
const SIDES: usize = 3;

impl SideTriangles {
    /// The triangles at every side of `mesh`.
    pub(crate) fn of(mesh: &Mesh) -> SideTriangles {
        let mut list: Vec<OnSide> = mesh
            .triangles()
            .iter()
            .flat_map(|triangle| triangle.sides())
            .enumerate()
            .map(|(slot, side)| OnSide { key: side.key(), slot: qymcad_value::count32(slot) })
            .collect();
        list.sort_unstable();
        let mut first = vec![0; list.len()];
        let mut start = 0;
        for same in list.chunk_by(|a, b| a.key == b.key) {
            for side in same {
                if let Some(place) = usize::try_from(side.slot).ok().and_then(|slot| first.get_mut(slot)) {
                    *place = qymcad_value::count32(start);
                }
            }
            start += same.len();
        }
        SideTriangles { list, first }
    }

    /// The triangles at the sides of `at`, its own included, side by side in the order of [`Triangle::sides`].
    pub(crate) fn beside(&self, at: TriangleIndex) -> impl Iterator<Item = TriangleIndex> {
        let slots = at.slot() * SIDES..(at.slot() + 1) * SIDES;
        self.first.get(slots).unwrap_or(&[]).iter().flat_map(|first| {
            let from = usize::try_from(*first).ok().and_then(|from| self.list.get(from..)).unwrap_or(&[]);
            let key = from.first().map(|side| side.key);
            from.iter().take_while(move |side| Some(side.key) == key).map(|side| TriangleIndex::new(side.slot / 3))
        })
    }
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
