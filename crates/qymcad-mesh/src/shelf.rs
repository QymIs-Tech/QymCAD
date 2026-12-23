//! One copy of equal meshes. The one job owned here: a part standing many times in an assembly gives the same mesh at
//! every place, and the shelf hands every place the lists of the first, so what is made of the mesh - its hierarchy of
//! boxes, its buffer on the graphics card - is made once ([`Mesh::shares`]).

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use crate::{Built, Mesh};

/// How many vertices spread over a mesh its key reads: meshes alike in number and in these are compared whole.
const KEY_VERTICES: usize = 8;

/// The meshes seen, each kept once.
#[derive(Debug, Default)]
pub struct MeshShelf {
    held: HashMap<Key, Vec<Mesh>>,
}

/// What tells most meshes apart without reading them whole: how long their lists are and a few of their vertices.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Key {
    vertices: usize,
    triangles: usize,
    /// The digest of the vertices read.
    sampled: u64,
}

impl Key {
    fn of(mesh: &Mesh) -> Key {
        let vertices = mesh.vertices();
        let mut sampled = DefaultHasher::new();
        for p in vertices.iter().step_by(vertices.len().div_ceil(KEY_VERTICES).max(1)) {
            p.x.to_bits().hash(&mut sampled);
            p.y.to_bits().hash(&mut sampled);
            p.z.to_bits().hash(&mut sampled);
        }
        Key { vertices: vertices.len(), triangles: mesh.triangles().len(), sampled: sampled.finish() }
    }
}

impl MeshShelf {
    /// THE MESH EQUAL TO `mesh` THE SHELF HOLDS, sharing its lists; `mesh` itself, held from now on, when there is
    /// none.
    #[must_use]
    pub fn one_of(&mut self, mesh: Mesh) -> Mesh {
        let alike = self.held.entry(Key::of(&mesh)).or_default();
        if let Some(held) = alike.iter().find(|held| held.shares(&mesh) || **held == mesh) {
            return held.clone();
        }
        alike.push(mesh.clone());
        mesh
    }

    /// The body `built` with its mesh the one of the shelf ([`MeshShelf::one_of`]).
    #[must_use]
    pub fn body_of<T>(&mut self, built: Built<T>) -> Built<T> {
        built.with_mesh_of(self)
    }
}
