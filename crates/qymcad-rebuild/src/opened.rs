//! WHAT A FILE OF AN EARLIER SCHEMA SHOWS THE MOMENT IT OPENS: the meshes and faces its bundle kept of every body, laid
//! out as derived data, until the first rebuild makes the bodies again. The one job owned here is "kept bodies as
//! derived data a rebuild replaces".
//!
//! The released program opened its own files by showing the meshes it had saved beside the document; the rebuild of
//! this build makes every body again from the converted document (2-20 s on the shipped examples), and a file opened
//! with nothing to show until then opened 5-50 times slower than the released one. The derived data made here holds the
//! bodies only - every shape held nowhere ([`ShapeHeld::None`]), no node derived - so the scheduler sees every node
//! needing work, runs the rebuild on its workers at once, and the run's result replaces this whole when it lands. A
//! body is shown in the part of its node, hidden where the chain of its part says a later node consumes it, its faces
//! under the names the step of the document gave them and its edges where two of its faces meet
//! ([`crate::mesh_edges`]), so what a person points at before the rebuild lands is named as after.

use std::collections::BTreeMap;
use std::sync::Arc;

use qymcad_doc::{DocKey, DocView, NameTable};
use qymcad_kernel_port::{BodyVertex, EdgeLine, FaceName, GeomQuality, NameId, NewName};
use qymcad_mesh::{Built, FaceTriangles, Mesh, MeshRefusal};

use crate::chain::Chain;
use crate::derived::{DerivedParts, LighterMemo, Settle};
use crate::{
    AssemblyDerived, BodyDerived, BodyKey, Derived, DerivedRev, RebuildEnd, RebuildReport, ShapeHeld, Sheetness,
};

/// A body as a file of an earlier schema kept it: its mesh and its faces under the recipes of their names.
#[derive(Clone, Debug)]
pub struct KeptShape {
    /// The body.
    pub body: BodyKey,
    /// The mesh the file kept.
    pub mesh: Mesh,
    /// Its faces.
    pub faces: Vec<FaceTriangles<FaceName>>,
}

/// A kept body laid out for showing: its mesh with faces and edges, the lines and vertices drawn, the names it holds.
#[derive(Clone, Debug)]
pub struct ShownBody {
    body: BodyKey,
    built: Built<NameId>,
    lines: Vec<EdgeLine>,
    vertices: Vec<BodyVertex>,
    names: Vec<NewName>,
}

/// `kept` laid out for showing: every face named by the hash of its recipe, the edges found where two faces meet. The
/// bodies of a file are laid out each on its own, so the caller spreads them over the threads of its budget.
///
/// # Errors
///
/// The [`MeshRefusal`] of a face whose triangles the mesh does not hold.
pub fn shown_body(kept: KeptShape) -> Result<ShownBody, MeshRefusal> {
    let KeptShape { body, mesh, faces } = kept;
    let mut recipes = Vec::with_capacity(faces.len());
    let mut by_id = Vec::with_capacity(faces.len());
    for face in faces {
        let id = NameId::of_face(&face.name);
        recipes.push(NewName::Face { id, name: face.name });
        by_id.push(FaceTriangles { name: id, triangles: face.triangles });
    }
    let edges = crate::mesh_edges::feature_edges(&mesh, &by_id);
    recipes.extend(edges.names);
    let built = Built::new(mesh, by_id, edges.edges)?;
    Ok(ShownBody { body, built, lines: edges.lines, vertices: edges.vertices, names: recipes })
}

impl Derived {
    /// The derived data a file of an earlier schema shows until its first rebuild lands: `bodies` in the parts of
    /// their nodes of `view`, of no revision until the scheduler follows the head whose key is `key`
    /// ([`crate::Rebuilder::follow`]). `held` is every name the file's own table held, with its recipe: the
    /// references of the document are held by those names, and a rebuild that gives one of them otherwise translates
    /// it by its recipe, which only the table holds. A body of a node the document does not hold is left out; a name
    /// that clashes with one already taken is left to the rebuild.
    #[must_use]
    pub fn shown_until_rebuilt(view: DocView<'_>, key: DocKey, bodies: Vec<ShownBody>, held: &[NewName]) -> Derived {
        let chain = Chain::of(view);
        let mut names = NameTable::holding(held);
        let mut shown = BTreeMap::new();
        for body in bodies {
            let Some(owner) = view.node(body.body.node).map(|n| n.part) else { continue };
            for name in &body.names {
                let _taken = names.intern(name);
            }
            let derived = BodyDerived {
                built: Arc::new(body.built),
                sheet: Sheetness::Solid,
                surfaces: Arc::new(BTreeMap::new()),
                axes: Arc::new(BTreeMap::new()),
                normals: Arc::new(BTreeMap::new()),
                owner,
                consumed_by: None,
                shape: ShapeHeld::None,
                face_colours: Arc::new(BTreeMap::new()),
                lines: Arc::new(body.lines),
                vertices: Arc::new(body.vertices),
                lighter: LighterMemo::default(),
                boxes: crate::derived::BoxMemo::default(),
            };
            shown.insert(body.body, derived);
        }
        for (body, by) in &chain.consumed {
            if shown.contains_key(&BodyKey::own(*by))
                && let Some(derived) = shown.get_mut(body)
            {
                derived.consumed_by = Some(*by);
            }
        }
        let part_bodies = chain.part_bodies.into_iter().filter(|(_, body)| shown.contains_key(body)).collect();
        let parts = DerivedParts {
            rev: DerivedRev::at(0),
            for_doc: None,
            for_key: Some(key),
            nodes: BTreeMap::new(),
            bodies: shown,
            sketches: BTreeMap::new(),
            datums: BTreeMap::new(),
            part_bodies,
            assembly: AssemblyDerived::default(),
            names: Arc::new(names),
            sources: BTreeMap::new(),
            report: RebuildReport { ended: RebuildEnd::Done, ..RebuildReport::default() },
            // bound to the head it was laid out for, it is of the head's revision; owed a run, the scheduler runs
            // that revision once from it, and every node, derived by none, is built
            settle: Settle::Again,
            witnesses: Arc::default(),
            // the meshes an earlier schema kept were laid at the ordinary quality of the program that wrote them
            meshed_at: GeomQuality::Normal,
        };
        Derived::from_parts(parts)
    }
}
