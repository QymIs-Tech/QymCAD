//! THE EXPORT SET: which bodies a file written from the document holds, where each stands in the world and in what
//! form. The one job owned here is "say what an export writes": a body consumed by a later node is not written, a body
//! of a hidden component is not written, and every body is written where the solved assembly puts it, through the one
//! door of world placements ([`world_by`]).
//!
//! Reported behaviour: an export wrote the bodies of moved parts where they stood before the move, and a body
//! cut by a later node was written beside the result.

use qymcad_doc::Nest;
use std::collections::BTreeMap;
use std::sync::Arc;

use qymcad_doc::{BodyRef, ComponentRec, DocView, Id, NameId, Visibility, world_by};
use qymcad_math::{Placement, Rgb};

use crate::{BodyKey, Derived, ShapeHeld, Sheetness};

/// What an export writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportTarget {
    /// Every shown body of the document.
    Everything,
    /// The shown bodies of one component and the components inside it.
    Component(Id<ComponentRec>),
}

/// The form a body is written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExportShape {
    /// Its exact shape, held by the kernel or in the bundle.
    Exact,
    /// Its mesh: a body with no exact shape (a piece of a mesh file).
    Mesh,
    /// Its exact shape was lost and is built again by the next rebuild; written as its mesh until then.
    Stale,
}

/// One body an export writes.
#[derive(Clone, Debug, PartialEq)]
pub struct ExportItem {
    /// The body.
    pub body: BodyKey,
    /// The part it belongs to.
    pub owner: Id<ComponentRec>,
    /// Where it stands in the world.
    pub world: Placement,
    /// The form it is written in.
    pub shape: ExportShape,
    /// The colours single faces carry, by name ([`crate::BodyDerived::face_colours`]): what a writer of a format that
    /// holds face colours writes on the faces, the colour of the part on the rest.
    pub face_colours: Arc<BTreeMap<NameId, Rgb>>,
}

/// Every body an export writes, in the order of their keys.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExportSet {
    /// The bodies.
    pub items: Vec<ExportItem>,
}

/// Whether a component and every component above it is shown.
fn shown(view: DocView<'_>, component: Id<ComponentRec>) -> bool {
    view.components()
        .ancestry(component)
        .iter()
        .chain(core::iter::once(&component))
        .all(|c| view.component(*c).is_some_and(|rec| rec.visibility == Visibility::Shown))
}

/// A component and the component an export starts at.
#[derive(Clone, Copy)]
struct Inside {
    component: Id<ComponentRec>,
    root: Id<ComponentRec>,
}

/// Whether the component is the root or lies inside it.
fn inside(view: DocView<'_>, ask: Inside) -> bool {
    let Inside { component, root } = ask;
    view.components().within(Nest { inner: component, outer: root })
}

/// THE EXPORT SET of `target` in the document `view` shows, with the bodies and solved placements of `derived`.
#[must_use]
pub fn export_set(view: &DocView<'_>, derived: &Derived, target: ExportTarget) -> ExportSet {
    let view = *view;
    let items = derived
        .bodies()
        .iter()
        .filter(|(_, body)| body.consumed_by.is_none())
        .filter(|(_, body)| shown(view, body.owner))
        .filter(|(key, _)| view.body_marks().visibility(BodyRef::from(**key)) == Visibility::Shown)
        .filter(|(_, body)| match target {
            ExportTarget::Everything => true,
            ExportTarget::Component(root) => inside(view, Inside { component: body.owner, root }),
        })
        .filter_map(|(key, body)| {
            let world = world_by(&view, body.placed_by(), derived.assembly()).ok()?;
            let shape = shape_of(Held { sheet: body.sheet, shape: body.shape });
            Some(ExportItem {
                body: *key,
                owner: body.owner,
                world,
                shape,
                face_colours: Arc::clone(&body.face_colours),
            })
        })
        .collect();
    ExportSet { items }
}

/// What a body is made of and where its exact shape is.
#[derive(Clone, Copy, Debug)]
struct Held {
    sheet: Sheetness,
    shape: ShapeHeld,
}

/// HOW A BODY IS WRITTEN: a mesh by its mesh, a solid or a sheet whose exact shape the kernel or the bundle holds by
/// that shape, and one whose shape was lost with a thread by its mesh until the next rebuild builds it again.
fn shape_of(held: Held) -> ExportShape {
    match held.sheet {
        Sheetness::Mesh => ExportShape::Mesh,
        Sheetness::Solid | Sheetness::Sheet => match held.shape {
            ShapeHeld::InKernel | ShapeHeld::BlobOnly => ExportShape::Exact,
            ShapeHeld::None => ExportShape::Stale,
        },
    }
}

#[cfg(test)]
mod tests;
